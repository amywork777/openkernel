//! Outward-rounded rational tensor jets on a single knot-span rectangle.
use super::{NurbsSurface, I};
use openkernel_math::Interval;
pub(super) type V = [I; 3];
pub(super) fn dot(a: V, b: V) -> I {
    (0..3).fold(I::exact(0.), |sum, i| sum.add(a[i].mul(b[i])))
}
pub(super) fn cross(a: V, b: V) -> V {
    [
        a[1].mul(b[2]).sub(a[2].mul(b[1])),
        a[2].mul(b[0]).sub(a[0].mul(b[2])),
        a[0].mul(b[1]).sub(a[1].mul(b[0])),
    ]
}
pub(super) fn square(x: I) -> I {
    let low = if x.lo <= 0. && x.hi >= 0. {
        0.
    } else {
        {
            let a = x.lo.abs().min(x.hi.abs());
            super::down(a * a).max(0.)
        }
    };
    I {
        lo: low,
        hi: {
            let a = x.lo.abs().max(x.hi.abs());
            super::up(a * a)
        },
    }
}
pub(super) fn norm(a: V) -> I {
    let q = a.into_iter().map(square).fold(I::exact(0.), I::add);
    I {
        lo: super::down(q.lo.max(0.).sqrt()).max(0.),
        hi: super::up(q.hi.sqrt()),
    }
}
fn basis(knots: &[f64], degree: usize, span: usize, domain: Interval) -> Vec<I> {
    let zero = I::exact(0.);
    let mut old = vec![zero; knots.len() - 1];
    old[span] = I::exact(1.);
    let t = I {
        lo: domain.low,
        hi: domain.high,
    };
    for p in 1..=degree {
        let mut next = vec![zero; knots.len() - p - 1];
        let len = next.len();
        for i in span.saturating_sub(p)..=span.min(len - 1) {
            for (at, a, den, sign) in [
                (
                    i,
                    t.sub(I::exact(knots[i])),
                    I::exact(knots[i + p]).sub(I::exact(knots[i])),
                    1.,
                ),
                (
                    i + 1,
                    I::exact(knots[i + p + 1]).sub(t),
                    I::exact(knots[i + p + 1]).sub(I::exact(knots[i + 1])),
                    -1.,
                ),
            ] {
                if (sign > 0. && knots[i + p] == knots[i])
                    || (sign < 0. && knots[i + p + 1] == knots[i + 1])
                {
                    continue;
                }
                let factor = a.div_positive(den);
                next[i] = next[i].add(factor.mul(old[at]));
            }
        }
        old = next;
    }
    old
}
pub(super) struct Jets {
    pub du: V,
    pub dv: V,
    pub duu: V,
    pub duv: V,
    pub dvv: V,
}

#[derive(Clone)]
struct Net {
    degree: [usize; 2],
    counts: [usize; 2],
    knots: [Vec<f64>; 2],
    order: [usize; 2],
    controls: Vec<[I; 4]>,
}
impl Net {
    fn insert(&mut self, axis: usize, t: f64) -> Option<()> {
        let p = self.degree[axis];
        let knots = &self.knots[axis];
        let multiplicity = knots.iter().filter(|&&k| k == t).count();
        if multiplicity >= p {
            return Some(());
        }
        let span = knots.partition_point(|&k| k <= t).checked_sub(1)?;
        let mut counts = self.counts;
        counts[axis] += 1;
        let mut controls = Vec::with_capacity(counts[0] * counts[1]);
        for i in 0..counts[0] {
            for j in 0..counts[1] {
                let index = if axis == 0 { i } else { j };
                let get = |at| {
                    self.controls[if axis == 0 {
                        at * self.counts[1] + j
                    } else {
                        i * self.counts[1] + at
                    }]
                };
                let value = if index <= span - p {
                    get(index)
                } else if index > span - multiplicity {
                    get(index - 1)
                } else {
                    let alpha = I::exact(t)
                        .sub(I::exact(knots[index]))
                        .div_positive(I::exact(knots[index + p]).sub(I::exact(knots[index])));
                    let left = get(index - 1);
                    let right = get(index);
                    std::array::from_fn(|c| {
                        I::exact(1.)
                            .sub(alpha)
                            .mul(left[c])
                            .add(alpha.mul(right[c]))
                    })
                };
                controls.push(value);
            }
        }
        self.knots[axis].insert(span + 1, t);
        self.counts = counts;
        self.controls = controls;
        Some(())
    }
    fn derivative(&self, axis: usize) -> Option<Self> {
        let p = self.degree[axis];
        if p == 0 {
            return None;
        }
        let mut result = self.clone();
        result.degree[axis] -= 1;
        result.counts[axis] -= 1;
        result.order[axis] += 1;
        let k = &self.knots[axis];
        result.knots[axis] = k[1..k.len() - 1].to_vec();
        result.controls.clear();
        for i in 0..result.counts[0] {
            for j in 0..result.counts[1] {
                let index = if axis == 0 { i } else { j };
                let den = I::exact(k[index + p + 1]).sub(I::exact(k[index + 1]));
                let factor = I::exact(p as f64).div_positive(den);
                let at = i * self.counts[1] + j;
                let next = at + if axis == 0 { self.counts[1] } else { 1 };
                result.controls.push(std::array::from_fn(|c| {
                    self.controls[next][c].sub(self.controls[at][c]).mul(factor)
                }));
            }
        }
        Some(result)
    }
    fn value(&self, spans: [usize; 2], domains: [Interval; 2]) -> [I; 4] {
        let spans = [spans[0] - self.order[0], spans[1] - self.order[1]];
        let bu = basis(&self.knots[0], self.degree[0], spans[0], domains[0]);
        let bv = basis(&self.knots[1], self.degree[1], spans[1], domains[1]);
        let mut h = [I::exact(0.); 4];
        for (i, u) in bu
            .iter()
            .enumerate()
            .take(spans[0] + 1)
            .skip(spans[0] - self.degree[0])
        {
            for (j, v) in bv
                .iter()
                .enumerate()
                .take(spans[1] + 1)
                .skip(spans[1] - self.degree[1])
            {
                let weight = u.mul(*v);
                for (out, control) in h.iter_mut().zip(self.controls[i * self.counts[1] + j]) {
                    *out = out.add(control.mul(weight));
                }
            }
        }
        h
    }
}
pub(super) struct Evaluator {
    nets: [Option<Net>; 6],
}
impl Evaluator {
    /// Positive rational basis functions form a convex combination. Interval
    /// knot insertion restricts the homogeneous net without fitting or losing
    /// rounding errors; its Euclidean control hull encloses the whole image.
    pub fn hull(&self, domains: [Interval; 2]) -> Option<V> {
        let mut net = self.nets[0].as_ref()?.clone();
        for (axis, d) in domains.iter().enumerate() {
            for t in [d.low, d.high] {
                while net.knots[axis].iter().filter(|&&k| k == t).count() < net.degree[axis] {
                    net.insert(axis, t)?;
                }
            }
        }
        let ranges: [_; 2] = std::array::from_fn(|axis| {
            let k = &net.knots[axis];
            let start = k.partition_point(|&x| x <= domains[axis].low) - net.degree[axis] - 1;
            let end = k.partition_point(|&x| x < domains[axis].high);
            start..end
        });
        let mut points = Vec::new();
        for i in ranges[0].clone() {
            for j in ranges[1].clone() {
                let h = net.controls[i * net.counts[1] + j];
                if h[3].lo <= 0. || !h[3].finite() {
                    return None;
                }
                let point = std::array::from_fn::<_, 3, _>(|c| h[c].div_positive(h[3]));
                if !point.iter().all(|x| x.finite() && x.lo <= x.hi) {
                    return None;
                }
                points.push(point);
            }
        }
        (!points.is_empty()).then(|| std::array::from_fn(|i| I::hull(points.iter().map(|p| p[i]))))
    }
    /// Project homogeneous control nets before interval evaluation, retaining
    /// cancellation along a fixed direction without rounding it to a new spline.
    pub fn projected(&self, axis: openkernel_math::Vec3) -> Self {
        let vector = [I::exact(axis.x), I::exact(axis.y), I::exact(axis.z)];
        Self {
            nets: self.nets.clone().map(|net| {
                net.map(|mut net| {
                    for control in &mut net.controls {
                        control[0] = dot([control[0], control[1], control[2]], vector);
                        control[1] = I::exact(0.);
                        control[2] = I::exact(0.);
                    }
                    net
                })
            }),
        }
    }
    pub fn new(s: &NurbsSurface) -> Self {
        let origin = s.points()[0];
        let controls = s
            .points()
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let w = I::exact(s.weights().map_or(1., |w| w[i]));
                [
                    I::exact(p.x).sub(I::exact(origin.x)).mul(w),
                    I::exact(p.y).sub(I::exact(origin.y)).mul(w),
                    I::exact(p.z).sub(I::exact(origin.z)).mul(w),
                    w,
                ]
            })
            .collect();
        let base = Net {
            degree: [s.u_degree(), s.v_degree()],
            counts: [s.counts().0, s.counts().1],
            knots: [
                s.u_knots().as_slice().to_vec(),
                s.v_knots().as_slice().to_vec(),
            ],
            order: [0, 0],
            controls,
        };
        let u = base.derivative(0);
        let v = base.derivative(1);
        let uu = u.as_ref().and_then(|n| n.derivative(0));
        let uv = u.as_ref().and_then(|n| n.derivative(1));
        let vv = v.as_ref().and_then(|n| n.derivative(1));
        Self {
            nets: [Some(base), u, v, uu, uv, vv],
        }
    }
    pub fn evaluate(&self, spans: [usize; 2], domains: [Interval; 2]) -> Option<Jets> {
        let h: [[I; 4]; 6] = std::array::from_fn(|i| {
            self.nets[i]
                .as_ref()
                .map_or([I::exact(0.); 4], |n| n.value(spans, domains))
        });
        let w = h[0][3];
        if w.lo <= 0. || !w.finite() {
            return None;
        }
        let point: V = std::array::from_fn(|i| h[0][i].div_positive(w));
        let d = |row: usize| {
            std::array::from_fn(|i| h[row][i].sub(point[i].mul(h[row][3])).div_positive(w))
        };
        let du: V = d(1);
        let dv: V = d(2);
        let second = |row: usize, a: V, b: V, wa: I, wb: I| {
            std::array::from_fn(|i| {
                h[row][i]
                    .sub(point[i].mul(h[row][3]))
                    .sub(a[i].mul(wa))
                    .sub(b[i].mul(wb))
                    .div_positive(w)
            })
        };
        Some(Jets {
            du,
            dv,
            duu: second(3, du, du, h[1][3], h[1][3]),
            duv: second(4, du, dv, h[2][3], h[1][3]),
            dvv: second(5, dv, dv, h[2][3], h[2][3]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{KnotVector, NurbsDirection};
    use openkernel_math::Vec3;
    #[test]
    fn intervals_enclose_analytic_polynomial_and_rational_jets() {
        let d = NurbsDirection {
            degree: 2,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            count: 3,
        };
        let controls = (0..3)
            .flat_map(|i| (0..3).map(move |j| Vec3::new(i as f64 / 2., j as f64 / 2., 0.)))
            .collect();
        let weights = (0..3).flat_map(|i| [1. + i as f64; 3]).collect();
        let n = NurbsSurface::new(d.clone(), d, controls, Some(weights)).unwrap();
        let eval = Evaluator::new(&n);
        for width in [0., 0.01, 0.1] {
            let domain = [Interval::new(0.5 - width, 0.5 + width); 2];
            let j = eval.evaluate([2, 2], domain).unwrap();
            // x=(2u+u²)/(1+2u), y=v. At u=1/2, x'=7/8,
            // x''=-3/4; all cross derivatives and z derivatives vanish.
            for (bounds, expected) in [
                (j.du, [0.875, 0., 0.]),
                (j.dv, [0., 1., 0.]),
                (j.duu, [-0.75, 0., 0.]),
                (j.duv, [0.; 3]),
                (j.dvv, [0.; 3]),
            ] {
                for (b, value) in bounds.into_iter().zip(expected) {
                    assert!(
                        b.lo <= value && b.hi >= value,
                        "{b:?} does not enclose {value}"
                    );
                }
            }
        }
        for domain in [
            [Interval::new(0.1, 0.8), Interval::new(0.2, 0.7)],
            [Interval::new(0., 1.); 2],
        ] {
            let hull = eval.hull(domain).unwrap();
            let axis = Vec3::new(0.3, -0.7, 0.2);
            let projected = eval.projected(axis).hull(domain).unwrap()[0];
            for i in 0..=20 {
                for j in 0..=20 {
                    let p = n.point(domain[0].at(i as f64 / 20.), domain[1].at(j as f64 / 20.));
                    for c in 0..3 {
                        assert!(hull[c].lo <= p[c] && p[c] <= hull[c].hi);
                    }
                    assert!(projected.lo <= p.dot(axis) && p.dot(axis) <= projected.hi);
                }
            }
        }
    }
}
