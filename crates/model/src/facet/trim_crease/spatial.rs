//! Localize intersections of two spatial rational splines by subdividing
//! positive-weight Bezier hulls. Keep the trim parameter, even for a
//! folded surface whose inverse projection has more than one answer.
use super::{near, spans};
mod overlap;
use openkernel_geom::NurbsCurve;
use openkernel_math::{Aabb, Interval, Vec3};

struct Arc {
    poles: Vec<(Vec3, f64)>,
    span: Interval,
    bounds: Aabb,
}

impl Arc {
    fn new(poles: Vec<(Vec3, f64)>, span: Interval) -> Self {
        let bounds = Aabb::from_points(poles.iter().map(|p| p.0)).unwrap();
        Self {
            poles,
            span,
            bounds,
        }
    }

    fn pieces(curve: &NurbsCurve) -> Vec<Self> {
        let mut arcs = vec![];
        spans(curve, |p, w, a, b| {
            arcs.push(Self::new(
                p.iter().copied().zip(w.iter().copied()).collect(),
                Interval::new(a, b),
            ));
        });
        arcs
    }

    fn diameter(&self) -> f64 {
        self.bounds.min.distance(self.bounds.max)
    }

    fn split(&self, t: f64) -> [Self; 2] {
        let mut a = self.poles.clone();
        let mut b = a.clone();
        let n = a.len();
        for k in 1..n {
            for i in (k..n).rev() {
                let (x, w) = a[i - 1];
                let (y, v) = a[i];
                let weight = (1. - t) * w + t * v;
                a[i] = (x.lerp(y, t * v / weight), weight);
            }
            b[n - k - 1] = a[n - 1];
        }
        let mid = self.span.at(t);
        [
            Self::new(a, Interval::new(self.span.low, mid)),
            Self::new(b, Interval::new(mid, self.span.high)),
        ]
    }

    fn disjoint(&self, other: &Self, eps: f64) -> bool {
        (0..3).any(|i| {
            self.bounds.min[i] > other.bounds.max[i] + eps
                || other.bounds.min[i] > self.bounds.max[i] + eps
        }) || self.separated(other, eps)
            || other.separated(self, eps)
    }

    // Test an additional separating plane perpendicular to the offset
    // from this chord. Axis-aligned boxes alone lose nearly all pruning
    // on two long, nearly parallel diagonals.
    fn separated(&self, other: &Self, eps: f64) -> bool {
        let p = self.poles[0].0;
        let d = self.poles.last().unwrap().0 - p;
        let q = other.poles[0].0.lerp(other.poles.last().unwrap().0, 0.5);
        let Some(n) = d.cross(q - p).cross(d).normalized() else {
            return false;
        };
        let height = |(x, _): &(Vec3, f64)| (*x - p).dot(n);
        let high = self.poles.iter().map(height).fold(0., f64::max);
        other.poles.iter().all(|x| height(x) > high + eps)
    }
}

fn intersect(
    a: &Arc,
    b: &Arc,
    eps: f64,
    size: f64,
    depth: usize,
    budget: &mut usize,
    out: &mut Vec<(f64, f64)>,
) {
    if *budget == 0 {
        return;
    }
    *budget -= 1;
    if depth > 0 && a.disjoint(b, eps) {
        return;
    }
    let (la, lb) = (a.diameter(), b.diameter());
    if la.max(lb) <= size {
        out.push((a.span.at(0.5), b.span.at(0.5)));
        return;
    }
    if depth >= 100 {
        return;
    }
    if la >= lb {
        for half in a.split(0.5) {
            intersect(&half, b, eps, size, depth + 1, budget, out);
        }
    } else {
        for half in b.split(0.5) {
            intersect(a, &half, eps, size, depth + 1, budget, out);
        }
    }
}

// At contact the two-tangent solve is singular. Align the points
// along A' and drive A' x B' to zero. The first equation gives
// dv = k du + h. Substitution in the derivative of the cross product
// leaves a scalar least-squares step along the shared tangent.
fn grazing(
    a: &NurbsCurve,
    b: &NurbsCurve,
    mut u: f64,
    mut v: f64,
    eps: f64,
    radius: f64,
) -> Option<f64> {
    let start = a.point(u);
    for _ in 0..12 {
        let (p, q) = (a.derivs(u), b.derivs(v));
        let dot = p.d1.dot(q.d1);
        let cross = p.d1.cross(q.d1);
        if dot == 0. || cross.norm() > 1e-3 * dot.abs() {
            return None;
        }
        let offset = p.point - q.point;
        if cross.norm() <= 1e-12 * dot.abs() && offset.norm() <= eps {
            return Some(u);
        }
        let k = p.d1.norm_squared() / dot;
        let h = offset.dot(p.d1) / dot;
        let dv = p.d1.cross(q.d2);
        let slope = p.d2.cross(q.d1) + dv * k;
        let denom = slope.norm_squared();
        if denom <= f64::MIN_POSITIVE {
            return None;
        }
        let du = -(cross + dv * h).dot(slope) / denom;
        if !du.is_finite() {
            return None;
        }
        u = a.domain().clamp(u + du);
        v = b.domain().clamp(v + k * du + h);
        if a.point(u).distance(start) > radius {
            return None;
        }
    }
    None
}

// Solve A'(u) du - B'(v) dv = B(v)-A(u) in the tangent plane.
// In particular, don't emit every close pair on shallow crossings.
fn refine(a: &NurbsCurve, b: &NurbsCurve, mut u: f64, mut v: f64, eps: f64) -> Option<f64> {
    for _ in 0..24 {
        let (p, q) = (a.derivs(u), b.derivs(v));
        let d = q.point - p.point;
        let normal = p.d1.cross(q.d1);
        let denom = normal.norm_squared();
        if denom <= f64::MIN_POSITIVE {
            break;
        }
        let x = a.domain().clamp(u + d.cross(q.d1).dot(normal) / denom);
        let y = b.domain().clamp(v + d.cross(p.d1).dot(normal) / denom);
        if x == u && y == v {
            break;
        }
        (u, v) = (x, y);
    }
    (a.point(u).distance(b.point(v)) <= eps).then_some(u)
}

// A shared, strictly monotone projection makes this reduction
// exhaustive. Find a direction orthogonal to all corresponding
// displacements, then check the projected controls in order.
fn synchronized(a: &Arc, diff: &[Vec3], largest: Vec3, eps: f64) -> bool {
    let Some(axis) = largest.normalized() else {
        return false;
    };
    let reject = |d: Vec3| d - axis * d.dot(axis);
    let residual = diff
        .iter()
        .copied()
        .map(reject)
        .max_by(|x, y| x.norm_squared().total_cmp(&y.norm_squared()))
        .unwrap();
    let chord = a.poles.last().unwrap().0 - a.poles[0].0;
    let normal = if residual.norm() <= eps {
        reject(chord)
    } else {
        axis.cross(residual)
    };
    let Some(mut n) = normal.normalized() else {
        return false;
    };
    if n.dot(chord) < 0. {
        n = -n;
    }
    diff.iter().all(|p| n.dot(*p).abs() <= eps)
        && a.poles
            .windows(2)
            .all(|pair| n.dot(pair[1].0 - pair[0].0) > 4. * eps)
}

// With matching curvature the region within roundoff of a contact
// can consume the entire hull budget. Try both span orientations
// and a projective parameter change v = k t / (1-t + k t).
// It multiplies weight i by k^i after clearing denominators.
// If the resulting weights agree up to scale, the numerator of
// the difference is just the weighted difference of control points.
// This yields candidates only. Check both original curves in 3D.
fn aligned_contacts(
    a: &Arc,
    b: &Arc,
    trim: &NurbsCurve,
    iso: &NurbsCurve,
    eps: f64,
    found: &mut Vec<f64>,
) -> bool {
    if a.poles.len() != b.poles.len() || a.poles.len() < 2 {
        return false;
    }
    let n = a.poles.len() - 1;
    for reversed in [false, true] {
        let pole = |i| b.poles[if reversed { n - i } else { i }];
        let ratio = |i: usize| a.poles[i].1 / pole(i).1;
        let k = (ratio(n) / ratio(0)).powf(1. / n as f64);
        if !k.is_finite()
            || k <= 0.
            || !(0..=n).all(|i| {
                let q = ratio(0) * k.powi(i as i32) / ratio(i);
                (q - 1.).abs() <= 128. * f64::EPSILON
            })
        {
            continue;
        }
        let diff: Vec<_> = (0..=n).map(|i| a.poles[i].0 - pole(i).0).collect();
        let largest = diff
            .iter()
            .max_by(|x, y| x.norm_squared().total_cmp(&y.norm_squared()))
            .unwrap();
        // Coincident in either direction, including at a different speed.
        if largest.norm() <= eps {
            return true;
        }
        if !synchronized(a, &diff, *largest, eps) {
            continue;
        }
        let c: Vec<_> = diff
            .iter()
            .zip(&a.poles)
            .map(|(d, (_, w))| d.dot(*largest) * w)
            .collect();
        super::roots(&c, 0., 1., &mut |t| {
            let u = a.span.at(t);
            let v = k * t / (1. - t + k * t);
            let v = b.span.at(if reversed { 1. - v } else { v });
            if trim.point(u).distance(iso.point(v)) <= eps {
                found.push(u);
            }
        });
        return true;
    }
    false
}

pub(in crate::facet) fn hits(
    trim: &NurbsCurve,
    iso: &NurbsCurve,
    middle: f64,
    tol: f64,
    out: &mut Vec<f64>,
) {
    if trim == iso {
        return;
    }
    let (a, b) = (Arc::pieces(trim), Arc::pieces(iso));
    let mut candidates = vec![];
    let mut found = vec![];
    let eps = (tol * 1e-5)
        .max(64. * f64::EPSILON * trim.points().iter().map(|p| p.norm()).fold(1., f64::max))
        .min(tol / 8.);
    let mut remaining = 131072;
    'pairs: for x in &a {
        for y in &b {
            // Prune and solve at span level before paying for recursive
            // subdivision. Near a quartic contact the hulls can overlap
            // for thousands of nodes even when a direct solve exists.
            if remaining == 0 {
                break 'pairs;
            }
            if x.disjoint(y, eps)
                || aligned_contacts(x, y, trim, iso, eps, &mut found)
                || overlap::contacts(x, y, trim, iso, eps, &mut found)
            {
                remaining -= 1;
                continue;
            }
            // Coincident spans have no isolated contacts. Do not emit
            // a partial run of arbitrary vertices on exhausting the cap.
            let limit = 4096.min(remaining);
            let mut budget = limit;
            candidates.clear();
            // Near parallelism the entire O(sqrt(eps * length))
            // neighborhood can survive the separating-plane tests.
            // Switch to local refinement before it consumes the budget.
            let size = (eps * x.diameter().min(y.diameter())).sqrt().max(tol / 8.);
            intersect(x, y, eps, size, 0, &mut budget, &mut candidates);
            remaining -= limit - budget;
            if budget != 0 {
                for &(u, v) in &candidates {
                    let t = grazing(trim, iso, u, v, eps, 4. * size)
                        .or_else(|| refine(trim, iso, u, v, eps));
                    found.extend(t);
                }
            }
        }
    }
    found.sort_by(f64::total_cmp);
    found.dedup_by(|a, b| trim.point(*a).distance(trim.point(*b)) <= tol);
    out.extend(
        found
            .into_iter()
            .map(|t| near(t, middle, trim.range().period())),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::KnotVector;

    #[test]
    fn clustered_spatial_crossings_preserve_both_parameter_directions() {
        check_spatial([0.451, 0.465, 0.479, 0.493], 4);
    }

    #[test]
    fn clustered_spatial_tangencies_in_both_directions() {
        check_spatial([0.451, 0.451, 0.479, 0.479], 2);
        check_spatial([0.451, 0.465, 0.465, 0.493], 3);
    }

    #[test]
    fn higher_order_spatial_contacts() {
        check_spatial([0.473; 4], 1);
        check_with_speed([0.473; 4], 1, 2.5);
        check_with_speed([0.451, 0.451, 0.451, 0.493], 2, 0.4);
        check_spatial([0.451, 0.451, 0.451, 0.493], 2);
    }

    #[test]
    fn quartic_contacts_survive_a_long_run_of_spans() {
        // Every span has one fourth-order contact in the middle.
        // A single expensive contact must not starve later spans.
        let n = 48;
        let breaks: Vec<_> = (0..=n).map(|i| i as f64).collect();
        let mut mult = vec![4; n + 1];
        mult[0] = 5;
        mult[n] = 5;
        let knots = KnotVector::from_distinct(&breaks, &mult).unwrap();
        let curve = |height: f64| {
            let poles = (0..=4 * n)
                .map(|i| {
                    let x = i as f64 / (4 * n) as f64;
                    Vec3::new(x, 0., if i % 2 == 0 { height } else { -height })
                })
                .collect();
            NurbsCurve::new(4, knots.clone(), poles, None).unwrap()
        };
        let trim = curve(0.001);
        let iso = curve(0.);
        let mut out = vec![];
        hits(&trim, &iso, 0.5, 1e-8, &mut out);
        assert_eq!(out.len(), n);
        for (i, t) in out.into_iter().enumerate() {
            assert!((t - (i as f64 + 0.5)).abs() < 1e-8);
        }
    }

    #[test]
    fn small_endpoint_weight_preserves_a_nearby_crossing() {
        // Two roots on the full circle, only (+0.8, 0.6) on this quadrant.
        // The first coefficient has a factor of w0², even for an exact miss
        // at t=0. A global threshold can snap the first root onto that end.
        let conic = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
            Some(vec![1., 1., 2.]),
        )
        .unwrap();
        let line = NurbsCurve::new(
            1,
            KnotVector::bezier(1, 0., 1.).unwrap(),
            vec![Vec3::new(0.800000001, 0.6, 0.), Vec3::new(-0.9, 0.6, 0.)],
            Some(vec![0.001, 1.]),
        )
        .unwrap();
        for (trim, iso) in [(&conic, &line), (&line, &conic)] {
            let mut out = vec![];
            hits(trim, iso, 0.5, 1e-8, &mut out);
            assert_eq!(out.len(), 1, "{out:?}");
            assert!(trim.point(out[0]).distance(Vec3::new(0.8, 0.6, 0.)) < 1e-12);
        }
    }

    #[test]
    fn quadratic_crease_and_quartic_trim_with_independent_speeds() {
        // C(u) = (1-u², 2u, 0)/(1+u²). Displace C(t²) in or out
        // of the conic plane by (t-r)^4/(1+t^4). Neither span has
        // an affine coordinate, even though they touch at u = r².
        let r = 0.61_f64;
        let conic = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
            Some(vec![1., 1., 2.]),
        )
        .unwrap();
        for axis in [Vec3::X, Vec3::Z] {
            let weights = vec![1., 1., 1., 1., 2.];
            let points = [0., 0., 1. / 3., 1., 2.]
                .into_iter()
                .enumerate()
                .map(|(i, y)| {
                    let delta = (-r).powi(4 - i as i32) * (1. - r).powi(i as i32);
                    (Vec3::new(if i == 4 { 0. } else { 1. }, y, 0.) + axis * delta) / weights[i]
                })
                .collect();
            let other = NurbsCurve::new(
                4,
                KnotVector::bezier(4, 0., 1.).unwrap(),
                points,
                Some(weights),
            )
            .unwrap();
            let miss = NurbsCurve::new(
                4,
                other.knots().clone(),
                other.points().iter().map(|&p| p + axis * 1e-6).collect(),
                other.weights().map(|w| w.to_vec()),
            )
            .unwrap();
            let mut misses = vec![];
            hits(&conic, &miss, 0.5, 1e-8, &mut misses);
            assert!(misses.is_empty());
            for (a, b) in [
                (conic.clone(), other.clone()),
                (
                    conic.insert_knot(r * r).unwrap(),
                    other.insert_knot(r).unwrap(),
                ),
                (conic.elevated(5).unwrap(), other.clone()),
                (
                    conic.insert_knot(0.81).unwrap(),
                    other.insert_knot(0.16).unwrap(),
                ),
            ] {
                for (trim, iso, expected) in [
                    (&a, &b, r * r),
                    (&b, &a, r),
                    (&b.reversed(), &a.reversed(), 1. - r),
                ] {
                    let mut out = Vec::new();
                    hits(trim, iso, 0.5, 1e-8, &mut out);
                    assert_eq!(out.len(), 1, "{axis:?} {out:?}");
                    assert!((out[0] - expected).abs() < 1e-8, "{out:?}");
                }
            }
        }
    }

    #[test]
    fn nonlinear_rational_speed_matches_a_parabolic_crease() {
        // (x, x², 0) meets (t²/W, t⁴/W², (t-r)⁴/W²), W = 1+t.
        let r = 0.43_f64;
        let x = r * r / (1. + r);
        let iso = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::ZERO, Vec3::X * 0.5, Vec3::new(1., 1., 0.)],
            None,
        )
        .unwrap();
        let weights = vec![1., 1.5, 13. / 6., 3., 4.];
        let poles = [0., 0., 1. / 6., 0.75, 2.]
            .into_iter()
            .enumerate()
            .map(|(i, u)| {
                Vec3::new(
                    u,
                    if i == 4 { 1. } else { 0. },
                    (-r).powi(4 - i as i32) * (1. - r).powi(i as i32),
                ) / weights[i]
            })
            .collect();
        let trim = NurbsCurve::new(
            4,
            KnotVector::bezier(4, 0., 1.).unwrap(),
            poles,
            Some(weights),
        )
        .unwrap();
        for (a, b, expected) in [
            (&trim, &iso, r),
            (&iso, &trim, x),
            (&trim.reversed(), &iso, 1. - r),
        ] {
            let mut out = vec![];
            hits(a, b, 0.5, 1e-8, &mut out);
            assert_eq!(out.len(), 1);
            assert!((out[0] - expected).abs() < 1e-8);
        }
    }

    fn check_spatial(roots: [f64; 4], count: usize) {
        check_with_speed(roots, count, 1.);
    }

    fn check_with_speed(roots: [f64; 4], count: usize, speed: f64) {
        // Distinct space curves with a common rational denominator.
        // Perturb one numerator in a fixed direction by a quartic.
        let mut c = vec![400.];
        for r in roots {
            let n = c.len();
            let mut next = vec![0.; n + 1];
            for (i, v) in c.into_iter().enumerate() {
                next[i] -= v * r * (n - i) as f64 / n as f64;
                next[i + 1] += v * (1. - r) * (i + 1) as f64 / n as f64;
            }
            c = next;
        }
        let arc = |alter: bool, reverse: bool, shift: f64| {
            let mut w = vec![1., 0.9, 1.1, 0.8, 1.];
            let mut pts: Vec<_> = c
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    let y = i as f64 / 4.;
                    let x = if alter { t / w[i] } else { 0. };
                    Vec3::new(y * y + x, y, y * y * y + shift)
                })
                .collect();
            if alter {
                for (i, weight) in w.iter_mut().enumerate() {
                    *weight *= speed.powi(i as i32);
                }
            }
            if reverse {
                pts.reverse();
                w.reverse();
            }
            NurbsCurve::new(4, KnotVector::bezier(4, 0., 1.).unwrap(), pts, Some(w)).unwrap()
        };
        let iso = arc(false, false, 0.);
        for backwards in [false, true] {
            let trim = arc(true, backwards, 0.);
            let mut out = vec![];
            hits(&trim, &iso, 0.5, 1e-8, &mut out);
            assert_eq!(out.len(), count, "{out:?}");
            for r in roots {
                assert!(out
                    .iter()
                    .any(|&t| trim.point(t).distance(iso.point(r)) < 1e-8));
            }
            // Unrelated knot partitions and homogeneous degree elevation
            // must not create or lose contacts on the same geometry.
            let split = trim.insert_knot(0.27).unwrap();
            let split_iso = iso.insert_knot(0.63).unwrap();
            for degree in 4..=if speed == 1. { 5 } else { 4 } {
                let split_iso = split_iso.elevated(degree).unwrap();
                let mut other = vec![];
                hits(&split, &split_iso, 0.5, 1e-8, &mut other);
                assert_eq!(other.len(), count);
                for (a, b) in out.iter().zip(other) {
                    assert!(trim.point(*a).distance(split.point(b)) < 1e-8);
                }
            }
            out.clear();
            hits(&trim, &arc(false, false, 1e-5), 0.5, 1e-8, &mut out);
            assert!(out.is_empty());
        }
        let mut out = vec![];
        hits(&iso, &arc(false, true, 0.), 0.5, 1e-8, &mut out);
        assert!(out.is_empty());
    }
}
