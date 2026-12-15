//! Restrict mismatched Bezier spans to their common projected range.
//! A monotone coordinate on each arc makes the interval restriction
//! exhaustive. The two coordinate functions need not have equal speeds.
use super::{aligned_contacts, Arc};
use openkernel_geom::NurbsCurve;
use openkernel_math::Vec3;

impl Arc {
    fn monotone(&self, axis: Vec3, eps: f64) -> Option<(f64, f64)> {
        let first = self.poles.first()?.0.dot(axis);
        let last = self.poles.last()?.0.dot(axis);
        let sign = (last - first).signum();
        ((last - first).abs() > eps
            && self
                .poles
                .windows(2)
                .all(|w| (w[1].0 - w[0].0).dot(axis) * sign >= 0.))
        .then_some((first, last))
    }

    // Positive weights and ordered projected controls make bisection
    // valid even where the endpoint velocity vanishes.
    fn clipped(
        &self,
        curve: &NurbsCurve,
        axis: Vec3,
        range: (f64, f64),
        bounds: [f64; 2],
    ) -> Option<Self> {
        let (start, end) = range;
        let parameter = |x: f64| {
            if x == start {
                return 0.;
            }
            if x == end {
                return 1.;
            }
            let (mut l, mut h) = (0., 1.);
            for _ in 0..54 {
                let m = (l + h) * 0.5;
                let u = curve.point(self.span.at(m)).dot(axis);
                if (u < x) == (start < end) {
                    l = m;
                } else {
                    h = m;
                }
            }
            (l + h) * 0.5
        };
        let [mut lo, mut hi] = bounds.map(parameter);
        if start > end {
            std::mem::swap(&mut lo, &mut hi);
        }
        if lo >= hi {
            return None;
        }
        let [left, _] = self.split(hi);
        let [_, arc] = left.split(lo / hi);
        Some(arc)
    }

    // Elevate in homogeneous coordinates to retain the original speed.
    fn elevate(&mut self, degree: usize) {
        while self.poles.len() <= degree {
            let n = self.poles.len();
            self.poles.push(self.poles[n - 1]);
            for i in (1..n).rev() {
                let (p, w) = self.poles[i - 1];
                let (q, v) = self.poles[i];
                let a = i as f64 / n as f64;
                let weight = a * w + (1. - a) * v;
                self.poles[i] = (p.lerp(q, (1. - a) * v / weight), weight);
            }
        }
    }
}

// If A has an affine coordinate, the matching parameter on A is
// a rational function U/W of the parameter on B. Evaluate A(U/W)-B
// by de Casteljau on polynomials. Each blend adds one power of W
// to the cleared denominator. Keep differences local to the two arcs.
fn composition(
    a: &Arc,
    b: &Arc,
    axis: Vec3,
    eps: f64,
    curve: &NurbsCurve,
) -> Option<Vec<(f64, f64)>> {
    let (p, q) = (a.poles.len() - 1, b.poles.len() - 1);
    if p == 0 || q == 0 || (p + 1) * q > 32 {
        return None;
    }
    let (origin, weight) = a.poles[0];
    let span = (a.poles[p].0 - origin).dot(axis);
    let parameter = |x: Vec3| (x - origin).dot(axis) / span;
    if span.abs() <= eps
        || !a.poles.iter().enumerate().all(|(i, &(x, w))| {
            (w / weight - 1.).abs() <= 64. * f64::EPSILON
                && (parameter(x) - i as f64 / p as f64).abs() <= 128. * f64::EPSILON
        })
    {
        return None;
    }
    let max_w = b.poles.iter().map(|x| x.1).fold(0., f64::max);
    let map: Vec<_> = b
        .poles
        .iter()
        .map(|&(x, w)| {
            let t = parameter(x);
            [(1. - t) * (w / max_w), t * (w / max_w)]
        })
        .collect();
    let mut rows: Vec<Vec<_>> = a
        .poles
        .iter()
        .map(|&(x, _)| {
            b.poles
                .iter()
                .map(|&(y, w)| (x - y) * (w / max_w))
                .collect()
        })
        .collect();
    let choose = |n: usize| {
        let mut c = vec![1.; n + 1];
        for i in 1..=n {
            c[i] = c[i - 1] * (n + 1 - i) as f64 / i as f64;
        }
        c
    };
    let basis = choose(q);
    while rows.len() > 1 {
        let m = rows[0].len() - 1;
        let (left, product) = (choose(m), choose(m + q));
        rows = rows
            .windows(2)
            .map(|pair| {
                let mut row = vec![Vec3::ZERO; m + q + 1];
                for i in 0..=m {
                    for (j, &[u, v]) in map.iter().enumerate() {
                        row[i + j] += (pair[0][i] * u + pair[1][i] * v)
                            * (left[i] * basis[j] / product[i + j]);
                    }
                }
                row
            })
            .collect();
    }
    let largest = rows[0]
        .iter()
        .max_by(|x, y| x.norm_squared().total_cmp(&y.norm_squared()))?;
    if largest.norm() <= eps {
        return None;
    }
    let coefficients: Vec<_> = rows[0].iter().map(|d| d.dot(*largest)).collect();
    let mut hits = Vec::new();
    super::super::roots(&coefficients, 0., 1., &mut |s| {
        let v = b.span.at(s);
        let t = parameter(curve.point(v)).clamp(0., 1.);
        hits.push((a.span.at(t), v));
    });
    Some(hits)
}

pub(super) fn contacts(
    a: &Arc,
    b: &Arc,
    trim: &NurbsCurve,
    iso: &NurbsCurve,
    eps: f64,
    found: &mut Vec<f64>,
) -> bool {
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let (Some(x), Some(y)) = (a.monotone(axis, eps), b.monotone(axis, eps)) else {
            continue;
        };
        let lo = x.0.min(x.1).max(y.0.min(y.1));
        let hi = x.0.max(x.1).min(y.0.max(y.1));
        if hi - lo <= eps {
            continue;
        }
        let (Some(mut left), Some(mut right)) = (
            a.clipped(trim, axis, x, [lo, hi]),
            b.clipped(iso, axis, y, [lo, hi]),
        ) else {
            continue;
        };
        let pairs = composition(&left, &right, axis, eps, iso).or_else(|| {
            composition(&right, &left, axis, eps, trim)
                .map(|pairs| pairs.into_iter().map(|(a, b)| (b, a)).collect())
        });
        if let Some(pairs) = pairs {
            for (u, v) in pairs {
                if trim.point(u).distance(iso.point(v)) <= eps {
                    found.push(u);
                }
            }
            return true;
        }
        let degree = left.poles.len().max(right.poles.len()) - 1;
        left.elevate(degree);
        right.elevate(degree);
        if aligned_contacts(&left, &right, trim, iso, eps, found) {
            return true;
        }
    }
    false
}
