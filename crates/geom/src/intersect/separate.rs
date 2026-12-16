//! Conservative separation of two spline surfaces by rational Bezier hulls.
//! A failed proof falls through to the ordinary intersection tracer.
use crate::{bspline::Homogeneous, NurbsCurve, NurbsSurface};
use openkernel_math::Vec3;

#[derive(Clone)]
struct Patch {
    degrees: [usize; 2],
    poles: Vec<Homogeneous>,
}

impl Patch {
    fn point(&self, i: usize, j: usize) -> Vec3 {
        let h = self.poles[i * (self.degrees[1] + 1) + j];
        Vec3::new(h[0], h[1], h[2]) / h[3]
    }
    fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.poles
            .iter()
            .map(|h| Vec3::new(h[0], h[1], h[2]) / h[3])
    }
    fn normal(&self) -> Option<Vec3> {
        let p = self.point(0, 0);
        (self.point(self.degrees[0], 0) - p)
            .cross(self.point(0, self.degrees[1]) - p)
            .normalized()
    }
    fn variation(&self) -> (f64, usize) {
        let mut bends = [0_f64; 2];
        let mut lengths = [0_f64; 2];
        for axis in 0..2 {
            for row in 0..=self.degrees[1 - axis] {
                let at = |k| {
                    if axis == 0 {
                        self.point(k, row)
                    } else {
                        self.point(row, k)
                    }
                };
                let p = at(0);
                let d = at(self.degrees[axis]) - p;
                lengths[axis] = lengths[axis].max(d.norm());
                if let Some(unit) = d.normalized() {
                    for k in 1..self.degrees[axis] {
                        bends[axis] = bends[axis].max((at(k) - p).cross(unit).norm());
                    }
                }
            }
        }
        let axis = usize::from(bends[1] > bends[0]);
        if bends[axis] > 1e-10 * lengths[0].max(lengths[1]) {
            (bends[axis], axis)
        } else {
            let axis = usize::from(lengths[1] > lengths[0]);
            (lengths[axis] * 1e-10, axis)
        }
    }
    fn split(&self, axis: usize) -> [Self; 2] {
        let mut halves = [self.clone(), self.clone()];
        let p = self.degrees[axis];
        let index = |k, row| {
            if axis == 0 {
                k * (self.degrees[1] + 1) + row
            } else {
                row * (self.degrees[1] + 1) + k
            }
        };
        for row in 0..=self.degrees[1 - axis] {
            let mut work: Vec<_> = (0..=p).map(|k| self.poles[index(k, row)]).collect();
            halves[0].poles[index(0, row)] = work[0];
            halves[1].poles[index(p, row)] = work[p];
            for level in 1..=p {
                for k in 0..=p - level {
                    work[k] = std::array::from_fn(|c| (work[k][c] + work[k + 1][c]) * 0.5);
                }
                halves[0].poles[index(level, row)] = work[0];
                halves[1].poles[index(p - level, row)] = work[p - level];
            }
        }
        halves
    }
}

fn refine(curve: NurbsCurve) -> Option<NurbsCurve> {
    let mut c = curve.clamped().ok()?;
    let (knots, mult) = c.knots().distinct();
    for (&t, &n) in knots
        .iter()
        .zip(&mult)
        .skip(1)
        .take(knots.len().saturating_sub(2))
    {
        for _ in n..c.degree() {
            c = c.insert_knot(t).ok()?;
        }
    }
    Some(c)
}

fn patches(s: &NurbsSurface) -> Option<Vec<Patch>> {
    let (nu, nv) = s.counts();
    let (pu, pv) = (s.u_degree(), s.v_degree());
    let refined = |knots: &crate::KnotVector, p: usize| {
        let distinct = knots.distinct().0.len();
        distinct.saturating_mul(p).saturating_add(1)
    };
    if pu > 8 || pv > 8 || refined(s.u_knots(), pu).saturating_mul(refined(s.v_knots(), pv)) > 65536
    {
        return None;
    }
    let mut columns = Vec::new();
    for j in 0..nv {
        let points = (0..nu).map(|i| s.points()[i * nv + j]).collect();
        let weights = s
            .weights()
            .map(|w| (0..nu).map(|i| w[i * nv + j]).collect());
        columns.push(refine(
            NurbsCurve::new(pu, s.u_knots().clone(), points, weights).ok()?,
        )?);
    }
    let mut rows = Vec::new();
    for i in 0..columns[0].points().len() {
        let points = columns.iter().map(|c| c.points()[i]).collect();
        let weights = s
            .weights()
            .map(|_| columns.iter().map(|c| c.weights().unwrap()[i]).collect());
        rows.push(refine(
            NurbsCurve::new(pv, s.v_knots().clone(), points, weights).ok()?,
        )?);
    }
    let spans = |c: &NurbsCurve| {
        (c.degree()..c.points().len())
            .filter(|&i| c.knots().as_slice()[i] < c.knots().as_slice()[i + 1])
            .collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for u in spans(&columns[0]) {
        for v in spans(&rows[0]) {
            let mut poles = Vec::new();
            for row in &rows[u - pu..=u] {
                for j in v - pv..=v {
                    poles.push(crate::bspline::homogeneous(
                        row.points()[j],
                        row.weights().map_or(1., |w| w[j]),
                    ));
                }
            }
            out.push(Patch {
                degrees: [pu, pv],
                poles,
            });
        }
    }
    Some(out)
}

fn apart(a: &Patch, b: &Patch, tolerance: f64) -> bool {
    let origin = a.point(0, 0);
    let scale = a
        .points()
        .chain(b.points())
        .map(|p| p.norm())
        .fold(0_f64, f64::max);
    let margin = tolerance + 256. * f64::EPSILON * scale;
    let range = |patch: &Patch, axis: Vec3| {
        patch
            .points()
            .map(|p| (p - origin).dot(axis))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                (lo.min(x), hi.max(x))
            })
    };
    [
        Some(Vec3::X),
        Some(Vec3::Y),
        Some(Vec3::Z),
        a.normal(),
        b.normal(),
    ]
    .into_iter()
    .flatten()
    .any(|axis| {
        let (x, y) = (range(a, axis), range(b, axis));
        x.0 > y.1 + margin || y.0 > x.1 + margin
    })
}

fn prove(a: &Patch, b: &Patch, tolerance: f64, depth: usize, budget: &mut usize) -> bool {
    if apart(a, b, tolerance) {
        return true;
    }
    if depth == 18 || *budget == 0 {
        return false;
    }
    *budget -= 1;
    let (x, y) = (a.variation(), b.variation());
    if x.0 >= y.0 {
        a.split(x.1)
            .iter()
            .all(|child| prove(child, b, tolerance, depth + 1, budget))
    } else {
        b.split(y.1)
            .iter()
            .all(|child| prove(a, child, tolerance, depth + 1, budget))
    }
}

pub(super) fn separated(a: &NurbsSurface, b: &NurbsSurface, tolerance: f64) -> bool {
    let (Some(a), Some(b)) = (patches(a), patches(b)) else {
        return false;
    };
    if a.len().saturating_mul(b.len()) > 65536 {
        return false;
    }
    let mut budget = 16384;
    a.iter()
        .all(|a| b.iter().all(|b| prove(a, b, tolerance, 0, &mut budget)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{KnotVector, NurbsDirection};
    use openkernel_math::Transform;

    fn net(rational: bool) -> NurbsSurface {
        let u = NurbsDirection {
            degree: 3,
            knots: KnotVector::new((0..12).map(|i| i as f64 - 3.).collect()).unwrap(),
            count: 8,
        };
        let v = NurbsDirection {
            degree: 2,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            count: 3,
        };
        let points = (0..8)
            .flat_map(|i| {
                (0..3).map(move |j| {
                    Vec3::new(
                        i as f64 * 0.1,
                        j as f64 * 0.2,
                        0.02 * (i as f64).powi(2) + 0.03 * (j as f64).powi(2),
                    )
                })
            })
            .collect();
        let weights = rational.then(|| {
            (0..8)
                .flat_map(|i| [0.7 + 0.1 * (i % 3) as f64; 3])
                .collect()
        });
        NurbsSurface::new(u, v, points, weights).unwrap()
    }

    #[test]
    fn bezier_extraction_and_subdivision_preserve_rational_unclamped_nets() {
        for rational in [false, true] {
            let s = net(rational);
            let patches = patches(&s).unwrap();
            assert_eq!(patches.len(), 5);
            for (i, p) in patches.iter().enumerate() {
                let quarter = p.split(0)[0].split(1)[0].clone();
                let centre = quarter.point(3, 2);
                assert!(centre.distance(s.point(i as f64 + 0.5, 0.5)) < 1e-13);
            }
        }
    }

    #[test]
    fn separation_proof_keeps_crossing_and_near_touching_patches() {
        for rational in [false, true] {
            let s = net(rational);
            let shifted = s.transformed(&Transform::translation(Vec3::Z * 0.01));
            let nearly = s.transformed(&Transform::translation(Vec3::Z * 1e-10));
            let middle = s.point(2.5, 0.5);
            let crossed = s.transformed(&Transform::reflection(middle, Vec3::Z).unwrap());
            let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 1.7)
                .unwrap()
                .then(&Transform::translation(Vec3::new(2., -3., 1.)));
            for transform in [Transform::IDENTITY, t] {
                let a = s.transformed(&transform);
                assert!(separated(&a, &shifted.transformed(&transform), 1e-8));
                assert!(!separated(&a, &nearly.transformed(&transform), 1e-8));
                assert!(!separated(&a, &crossed.transformed(&transform), 1e-8));
            }
        }
    }
}
