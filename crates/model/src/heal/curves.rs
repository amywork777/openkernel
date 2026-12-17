//! Whole-span bounds used by imported-edge repairs. No model-specific thresholds.
use openkernel_geom::{Curve, KnotVector, NurbsCurve};

/// Recover a missing wrap only at a closed, direction-continuous seam. This
/// changes no control points, weights, knots or finite-domain evaluations.
pub(super) fn periodic_chart(n: &NurbsCurve, tolerance: f64) -> Option<NurbsCurve> {
    let d = n.domain();
    if n.is_periodic() || n.point(d.low).distance(n.point(d.high)) > tolerance {
        return None;
    }
    let a = n.derivs(d.low).d1.normalized()?;
    let b = n.derivs(d.high).d1.normalized()?;
    if a.distance(b) > openkernel_math::tol::UNIT {
        return None;
    }
    n.clone().with_periodic(true).ok()
}

fn basis(c: &Curve) -> &Curve {
    if let Curve::Trimmed(t) = c {
        basis(t.basis())
    } else {
        c
    }
}

/// Exact restriction by knot insertion, including reversed parameter intervals.
fn span(n: &NurbsCurve, start: f64, end: f64) -> Option<NurbsCurve> {
    let (lo, hi) = (start.min(end), start.max(end));
    let d = n.domain();
    if lo < d.low || hi > d.high || lo >= hi {
        return None;
    }
    let p = n.degree();
    let mut n = n.clone();
    for t in [lo, hi] {
        let count = n.knots().as_slice().iter().filter(|&&k| k == t).count();
        for _ in count..p {
            n = n.insert_knot(t).ok()?;
        }
    }
    let k = n.knots().as_slice();
    let a = k.partition_point(|&v| v <= lo) - 1;
    let b = k.partition_point(|&v| v < hi);
    let mut knots = vec![lo; p + 1];
    knots.extend_from_slice(&k[a + 1..b]);
    knots.extend(vec![hi; p + 1]);
    let out = NurbsCurve::new(
        p,
        KnotVector::new(knots).ok()?,
        n.points()[a - p..b].to_vec(),
        n.weights().map(|w| w[a - p..b].to_vec()),
    )
    .ok()?;
    (if start > end { out.reversed() } else { out })
        .over(0., 1.)
        .ok()
}

fn spline(c: &Curve, a: f64, b: f64) -> Option<NurbsCurve> {
    match basis(c) {
        Curve::Line(l) => NurbsCurve::segment(l.point(a), l.point(b)).ok(),
        Curve::Circle(c) => NurbsCurve::arc(c, a, b).ok()?.over(0., 1.).ok(),
        Curve::Nurbs(n) => span(n, a, b),
        _ => None,
    }
}

/// Compare common rational basis coefficients. Positive basis weights imply
/// a convex bound on both control-point displacement and weight perturbation.
pub(super) fn bound(a: &Curve, ia: [f64; 2], b: &Curve, ib: [f64; 2]) -> Option<f64> {
    if let (Curve::Circle(a), Curve::Circle(b)) = (basis(a), basis(b)) {
        let da = ia[1] - ia[0];
        let db = ib[1] - ib[0];
        let va = a.point(ia[0]) - a.centre;
        let vb = b.point(ib[0]) - b.centre;
        let wa = a.derivs(ia[0]).d1 * da.signum();
        let wb = b.derivs(ib[0]).d1 * db.signum();
        return Some(
            a.centre.distance(b.centre)
                + va.distance(vb)
                + wa.distance(wb)
                + b.radius * (da.abs() - db.abs()).abs(),
        );
    }
    let mut a = spline(a, ia[0], ia[1])?;
    let mut b = spline(b, ib[0], ib[1])?;
    let degree = a.degree().max(b.degree());
    a = a.elevated(degree).ok()?;
    b = b.elevated(degree).ok()?;
    let mut knots = Vec::<(f64, usize)>::new();
    for c in [&a, &b] {
        let (values, counts) = c.knots().distinct();
        for (value, count) in values.into_iter().zip(counts) {
            if value <= 0. || value >= 1. {
                continue;
            }
            if let Some((_, held)) = knots.iter_mut().find(|(k, _)| *k == value) {
                *held = (*held).max(count);
            } else {
                knots.push((value, count));
            }
        }
    }
    knots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for c in [&mut a, &mut b] {
        for &(k, count) in &knots {
            let held = c.knots().as_slice().iter().filter(|&&v| v == k).count();
            for _ in held..count {
                *c = c.insert_knot(k).ok()?;
            }
        }
    }
    if a.knots() != b.knots() {
        return None;
    }
    let displacement = a
        .points()
        .iter()
        .zip(b.points())
        .map(|(p, q)| p.distance(*q))
        .fold(0., f64::max);
    let weights = |c: &NurbsCurve| {
        c.weights().map_or_else(
            || vec![1.; c.points().len()],
            |w| w.iter().map(|v| v / w[0]).collect(),
        )
    };
    let ratios = weights(&a)
        .into_iter()
        .zip(weights(&b))
        .map(|(x, y)| x / y)
        .collect::<Vec<_>>();
    let low = ratios.iter().copied().fold(f64::INFINITY, f64::min);
    let high = ratios.iter().copied().fold(0., f64::max);
    let diameter = b
        .points()
        .iter()
        .map(|p| 2. * p.distance(b.points()[0]))
        .fold(0., f64::max);
    let bound = displacement + diameter * ((high - low) / low);
    (low > 0. && bound.is_finite()).then_some(bound)
}

/// Certify that every point of a spline lies within a tube about an analytic
/// support. Subdivision tightens convex control-hull bounds; exhaustion rejects.
pub(super) fn within_support(
    n: &NurbsCurve,
    interval: [f64; 2],
    support: &Curve,
    tolerance: f64,
) -> bool {
    fn panel(n: &NurbsCurve, support: &Curve, tol: f64, depth: usize) -> bool {
        let certified = match support {
            Curve::Line(l) => n
                .points()
                .iter()
                .all(|&p| (p - l.point).cross(l.direction).norm() <= tol),
            Curve::Circle(c) => {
                let mid = n.point((n.domain().low + n.domain().high) / 2.);
                let v = mid - c.centre;
                let radial = v - c.normal * v.dot(c.normal);
                let Some(axis) = radial.normalized() else {
                    return false;
                };
                let (mut low, mut high, mut height) = (f64::INFINITY, 0_f64, 0_f64);
                for &p in n.points() {
                    let v = p - c.centre;
                    let z = v.dot(c.normal);
                    let r = v - c.normal * z;
                    low = low.min(r.dot(axis));
                    high = high.max(r.norm());
                    height = height.max(z.abs());
                }
                low > 0. && height.hypot((low - c.radius).abs().max((high - c.radius).abs())) <= tol
            }
            _ => return false,
        };
        if certified {
            return true;
        }
        let d = n.domain();
        let mid = (d.low + d.high) / 2.;
        if support.distance_to(n.point(mid)) > tol || depth == 18 {
            return false;
        }
        match (span(n, d.low, mid), span(n, mid, d.high)) {
            (Some(a), Some(b)) => {
                panel(&a, support, tol, depth + 1) && panel(&b, support, tol, depth + 1)
            }
            _ => false,
        }
    }
    span(n, interval[0], interval[1]).is_some_and(|n| panel(&n, support, tolerance, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{Circle, Line};
    use openkernel_math::Vec3;

    #[test]
    fn periodic_recovery_rejects_corners_stationary_seams_and_excess_gaps() {
        let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap();
        let closed = NurbsCurve::circle(&circle)
            .unwrap()
            .with_periodic(false)
            .unwrap();
        assert!(periodic_chart(&closed, 1e-9).is_some());
        for (index, point) in [
            (1, Vec3::new(0., 1., 0.)),
            (1, closed.points()[0]),
            (closed.points().len() - 1, Vec3::new(1. + 2e-9, 0., 0.)),
        ] {
            let mut points = closed.points().to_vec();
            points[index] = point;
            let bad = NurbsCurve::new(
                closed.degree(),
                closed.knots().clone(),
                points,
                closed.weights().map(|w| w.to_vec()),
            )
            .unwrap();
            assert!(periodic_chart(&bad, 1e-9).is_none());
        }
    }

    #[test]
    fn bounds_cover_interior_bulges_weights_and_reversed_subspans() {
        let knots = KnotVector::new(vec![0., 0., 0., 1., 1., 1.]).unwrap();
        let points = vec![Vec3::ZERO, Vec3::new(0.5, 1., 0.), Vec3::X];
        let a = NurbsCurve::new(2, knots.clone(), points.clone(), None).unwrap();
        let b = NurbsCurve::new(2, knots, points, Some(vec![1., 2., 1.])).unwrap();
        let line = Curve::Line(Line::new(Vec3::ZERO, Vec3::X).unwrap());
        assert!(bound(&Curve::Nurbs(a.clone()), [0., 1.], &line, [0., 1.]).unwrap() > 0.1);
        assert!(!within_support(&a, [0., 1.], &line, 0.1));
        let ca = Curve::Nurbs(a.clone());
        let cb = Curve::Nurbs(b.clone());
        let limit = bound(&ca, [0.2, 0.8], &cb, [0.8, 0.2]).unwrap();
        for i in 0..=100 {
            let t = i as f64 / 100.;
            assert!(a.point(0.2 + 0.6 * t).distance(b.point(0.8 - 0.6 * t)) <= limit);
        }
        let scaled = NurbsCurve::new(
            2,
            b.knots().clone(),
            b.points().to_vec(),
            Some(vec![7., 14., 7.]),
        )
        .unwrap();
        assert!(bound(&cb, [0., 1.], &Curve::Nurbs(scaled), [0., 1.]).unwrap() < 1e-14);
        let split = a.insert_knot(0.4).unwrap().elevated(3).unwrap();
        assert!(bound(&ca, [0.1, 0.9], &Curve::Nurbs(split), [0.1, 0.9]).unwrap() < 1e-13);
    }

    #[test]
    fn support_certificate_rejects_radial_and_out_of_plane_errors() {
        let c = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap();
        let exact = NurbsCurve::arc(&c, 0., std::f64::consts::FRAC_PI_2).unwrap();
        let support = Curve::Circle(c);
        assert!(within_support(
            &exact,
            [exact.domain().low, exact.domain().high],
            &support,
            1e-5
        ));
        for offset in [Vec3::Z * 2e-4, Vec3::X * 2e-4] {
            let moved = NurbsCurve::new(
                exact.degree(),
                exact.knots().clone(),
                exact.points().iter().map(|p| *p + offset).collect(),
                exact.weights().map(|w| w.to_vec()),
            )
            .unwrap();
            assert!(!within_support(
                &moved,
                [moved.domain().low, moved.domain().high],
                &support,
                1e-5
            ));
        }
    }
}
