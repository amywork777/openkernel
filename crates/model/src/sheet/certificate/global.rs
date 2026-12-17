//! Cover all pairs of parameters: local monotonicity or disjoint images.
use super::jets::{dot, Evaluator, V};
use super::{NurbsSurface, I};
use openkernel_math::{Interval, Vec3};

type Rect = [Interval; 2];
struct Proof<'a> {
    surface: &'a NurbsSurface,
    evaluator: Evaluator,
    spans: Vec<([usize; 2], Rect)>,
    whole: Rect,
    budget: usize,
}
pub(super) fn injective(surface: &NurbsSurface) -> bool {
    injective_in(surface, [surface.u_domain(), surface.v_domain()])
}
fn build(surface: &NurbsSurface, whole: Rect) -> Option<Proof<'_>> {
    if whole
        .iter()
        .zip([surface.u_domain(), surface.v_domain()])
        .any(|(r, d)| {
            !r.low.is_finite()
                || !r.high.is_finite()
                || r.low >= r.high
                || r.low < d.low
                || r.high > d.high
        })
    {
        return None;
    }
    if surface.is_periodic() != (false, false) {
        return None;
    }
    for (degree, knots, domain) in [
        (surface.u_degree(), surface.u_knots(), surface.u_domain()),
        (surface.v_degree(), surface.v_knots(), surface.v_domain()),
    ] {
        if degree == 0
            || knots.as_slice().iter().any(|&t| {
                t > domain.low
                    && t < domain.high
                    && knots.as_slice().iter().filter(|&&x| x == t).count() > degree
            })
        {
            return None;
        }
    }
    let mut spans = Vec::new();
    for u in surface.u_degree()..surface.counts().0 {
        for v in surface.v_degree()..surface.counts().1 {
            let uk = surface.u_knots().as_slice();
            let vk = surface.v_knots().as_slice();
            if uk[u] < uk[u + 1] && vk[v] < vk[v + 1] {
                spans.push((
                    [u, v],
                    [
                        Interval::new(uk[u], uk[u + 1]),
                        Interval::new(vk[v], vk[v + 1]),
                    ],
                ));
            }
        }
    }
    Some(Proof {
        surface,
        evaluator: Evaluator::new(surface),
        spans,
        whole,
        budget: 65536,
    })
}
pub(super) fn injective_in(surface: &NurbsSurface, whole: Rect) -> bool {
    build(surface, whole).is_some_and(|mut proof| proof.pair(whole, whole, 0))
}

/// A single fixed projection suffices for an atlas chart. Avoid running the
/// global all-pairs search repeatedly on hulls that may contain real crossings.
pub(super) fn projected_in(surface: &NurbsSurface, whole: Rect) -> bool {
    build(surface, whole).is_some_and(|proof| proof.monotone(whole))
}

/// Whole-support image exclusion, including shapes whose control hulls overlap.
pub(super) fn separate(a: &NurbsSurface, b: &NurbsSurface) -> bool {
    let da = [a.u_domain(), a.v_domain()];
    let db = [b.u_domain(), b.v_domain()];
    let (Some(pa), Some(pb)) = (build(a, da), build(b, db)) else {
        return false;
    };
    let mut pending = vec![(da, db, 0)];
    let mut budget = 65536;
    while let Some((a, b, depth)) = pending.pop() {
        if budget == 0 || depth == 32 {
            return false;
        }
        budget -= 1;
        if pa.disjoint(a, &pb, b) {
            continue;
        }
        let size =
            |r: Rect, d: Rect| (r[0].length() / d[0].length()) * (r[1].length() / d[1].length());
        if size(a, da) >= size(b, db) {
            let Some(parts) = pa.split(a) else {
                return false;
            };
            pending.extend(parts.map(|part| (part, b, depth + 1)));
        } else {
            let Some(parts) = pb.split(b) else {
                return false;
            };
            pending.extend(parts.map(|part| (a, part, depth + 1)));
        }
    }
    true
}
impl Proof<'_> {
    fn bounds(&self, rect: Rect) -> Option<V> {
        self.evaluator.hull(rect)
    }
    fn projected_bounds(&self, rect: Rect, axis: Vec3) -> Option<I> {
        Some(self.evaluator.projected(axis).hull(rect)?[0])
    }
    fn disjoint(&self, a: Rect, other: &Proof<'_>, b: Rect) -> bool {
        let offset: V = std::array::from_fn(|i| {
            I::exact(other.surface.points()[0][i]).sub(I::exact(self.surface.points()[0][i]))
        });
        if let (Some(x), Some(y)) = (self.bounds(a), other.bounds(b)) {
            let y: V = std::array::from_fn(|i| y[i].add(offset[i]));
            if (0..3).any(|i| x[i].hi < y[i].lo || y[i].hi < x[i].lo) {
                return true;
            }
        }
        let x = self.surface.derivs(a[0].at(0.5), a[1].at(0.5));
        let y = other.surface.derivs(b[0].at(0.5), b[1].at(0.5));
        // Candidate separating planes are heuristic; interval bounds of the
        // entire images, including the translated origins, establish exclusion.
        [x.du.cross(x.dv), y.du.cross(y.dv), y.point - x.point]
            .into_iter()
            .any(|axis| {
                let Some(axis) = axis.normalized() else {
                    return false;
                };
                let (Some(x), Some(y)) = (
                    self.projected_bounds(a, axis),
                    other.projected_bounds(b, axis),
                ) else {
                    return false;
                };
                let y = y.add(super::project(
                    other.surface.points()[0],
                    self.surface.points()[0],
                    axis,
                ));
                x.finite() && y.finite() && (x.hi < y.lo || y.hi < x.lo)
            })
    }
    fn monotone(&self, rect: Rect) -> bool {
        let j = self.surface.derivs(rect[0].at(0.5), rect[1].at(0.5));
        let Some(n) = j.du.cross(j.dv).normalized() else {
            return false;
        };
        // The rounded dual frame is just a candidate fixed linear projection.
        // Only interval tests below establish the proof, never this sample.
        let x = j.dv.cross(n);
        let y = n.cross(j.du);
        let axes = [x / x.dot(j.du), y / y.dot(j.dv)];
        let mut budget = 1024;
        self.spans.iter().all(|&(spans, domain)| {
            let part = std::array::from_fn(|i| {
                Interval::new(
                    rect[i].low.max(domain[i].low),
                    rect[i].high.min(domain[i].high),
                )
            });
            !part.iter().all(|r| r.low < r.high) || self.positive(spans, part, axes, 0, &mut budget)
        })
    }
    fn positive(
        &self,
        spans: [usize; 2],
        rect: Rect,
        axes: [Vec3; 2],
        depth: usize,
        budget: &mut usize,
    ) -> bool {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        if let Some(j) = self.evaluator.evaluate(spans, rect) {
            let project =
                |v: V, axis: Vec3| dot(v, [I::exact(axis.x), I::exact(axis.y), I::exact(axis.z)]);
            let a = project(j.du, axes[0]);
            let d = project(j.dv, axes[1]);
            let b = project(j.dv, axes[0])
                .add(project(j.du, axes[1]))
                .mul(I::exact(0.5));
            let det = a.mul(d).sub(super::jets::square(b));
            if [a, b, d, det].iter().all(|i| i.finite()) {
                if a.lo > 0. && d.lo > 0. && det.lo > 0. {
                    return true;
                }
                if a.hi < 0. || d.hi < 0. || det.hi < 0. {
                    return false;
                }
            }
        }
        if depth == 12 {
            return false;
        }
        let Some(parts) = self.split(rect) else {
            return false;
        };
        parts
            .into_iter()
            .all(|r| self.positive(spans, r, axes, depth + 1, budget))
    }

    fn split(&self, rect: Rect) -> Option<[Rect; 2]> {
        let axis = usize::from(
            rect[1].length() / self.whole[1].length() > rect[0].length() / self.whole[0].length(),
        );
        let mid = rect[axis].at(0.5);
        if !(mid > rect[axis].low && mid < rect[axis].high) {
            return None;
        }
        let mut parts = [rect; 2];
        parts[0][axis].high = mid;
        parts[1][axis].low = mid;
        Some(parts)
    }
    fn pair(&mut self, a: Rect, b: Rect, depth: usize) -> bool {
        if self.budget == 0 || depth == 32 {
            return false;
        }
        self.budget -= 1;
        if a != b && self.disjoint(a, self, b) {
            return true;
        }
        let union = std::array::from_fn(|i| {
            Interval::new(a[i].low.min(b[i].low), a[i].high.max(b[i].high))
        });
        // A fixed projection with positive symmetric Jacobian on this convex
        // rectangle separates every distinct parameter pair in it, including
        // pairs arbitrarily close to the diagonal or to a shared cell side.
        if self.monotone(union) {
            return true;
        }
        if a == b {
            let Some([left, right]) = self.split(a) else {
                return false;
            };
            self.pair(left, left, depth + 1)
                && self.pair(right, right, depth + 1)
                && self.pair(left, right, depth + 1)
        } else {
            let size = |r: Rect| {
                (r[0].length() / self.whole[0].length()) * (r[1].length() / self.whole[1].length())
            };
            let (a, b) = if size(a) >= size(b) { (a, b) } else { (b, a) };
            let Some(parts) = self.split(a) else {
                return false;
            };
            parts.into_iter().all(|part| self.pair(part, b, depth + 1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{Circle, KnotVector, NurbsCurve, NurbsDirection};
    #[test]
    fn a_closed_nonperiodic_chart_cannot_pass_the_global_proof() {
        let c =
            NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.).unwrap()).unwrap();
        let mut points = c.points().to_vec();
        let first = points[0];
        *points.last_mut().unwrap() = first;
        let n = NurbsSurface::new(
            NurbsDirection {
                degree: c.degree(),
                knots: c.knots().clone(),
                count: c.points().len(),
            },
            NurbsDirection {
                degree: 1,
                knots: KnotVector::bezier(1, 0., 1.).unwrap(),
                count: 2,
            },
            points.iter().flat_map(|&p| [p, p + Vec3::Z]).collect(),
            c.weights()
                .map(|w| w.iter().flat_map(|&w| [w, w]).collect()),
        )
        .unwrap();
        assert_eq!(
            n.point(n.u_domain().low, 0.5),
            n.point(n.u_domain().high, 0.5)
        );
        assert!(!injective(&n));
    }
}
