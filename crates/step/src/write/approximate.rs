//! Export-only space and parameter fits. The in-memory intersection stays exact.
use crate::{Error, Result};
use openkernel_geom::{IntersectionCurve, KnotVector, NurbsCurve};
use openkernel_math::{Interval, Vec3};

fn failed() -> Error {
    Error::Unsupported("intersection spline could not meet export tolerance".into())
}

/// Preserve relative accuracy of small curved features as well as body resolution.
pub(super) fn default_tolerance(branch: &IntersectionCurve, resolution: f64) -> f64 {
    let first = branch.chart()[0].point;
    let extent = branch
        .chart()
        .iter()
        .map(|p| p.point.distance(first))
        .fold(0.0, f64::max);
    (0.01 * resolution).min(1e-10 * extent)
}

pub(super) fn intersection(
    branch: &IntersectionCurve,
    span: Interval,
    tolerance: f64,
) -> Result<NurbsCurve> {
    if !(tolerance.is_finite() && tolerance > 0.0 && span.low < span.high) {
        return Err(failed());
    }
    let scale = branch
        .chart()
        .iter()
        .map(|p| p.point.norm())
        .fold(0.0, f64::max);
    if tolerance < 32.0 * f64::EPSILON * scale {
        return Err(failed());
    }
    let domain = branch.domain();
    let mut cuts = vec![span.low, span.high];
    for point in branch.chart() {
        if branch.is_closed() {
            let first = ((span.low - point.t) / domain.length()).ceil() as i64;
            let last = ((span.high - point.t) / domain.length()).floor() as i64;
            if last - first > 2 {
                return Err(failed());
            }
            for k in first..=last {
                let t = point.t + k as f64 * domain.length();
                if t > span.low && t < span.high {
                    cuts.push(t);
                }
            }
        } else if point.t > span.low && point.t < span.high {
            cuts.push(point.t);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut segments: Vec<(f64, [Vec3; 4])> = vec![];
    let mut pending: Vec<_> = cuts.windows(2).rev().map(|p| (p[0], p[1], 0)).collect();
    while let Some((a, b, depth)) = pending.pop() {
        if segments.len() + pending.len() > 65536 {
            return Err(failed());
        }
        let mut first = branch.derivs(a);
        let mut last = branch.derivs(b);
        // A chart join may change parameter speed. Use this span's speed
        // on both sides of its Hermite segment, including the periodic seam.
        let middle = 0.5 * (a + b);
        let t = if branch.is_closed() {
            domain.low + (middle - domain.low).rem_euclid(domain.length())
        } else {
            middle
        };
        let index = branch
            .chart()
            .partition_point(|p| p.t <= t)
            .saturating_sub(1)
            .min(branch.chart().len() - 2);
        let tangent = branch.chart()[index].tangent;
        let speed = branch.derivs(middle).d1.dot(tangent);
        first.d1 = first.d1 * (speed / first.d1.dot(tangent));
        last.d1 = last.d1 * (speed / last.d1.dot(tangent));
        let controls = [
            first.point,
            first.point + first.d1 * ((b - a) / 3.0),
            last.point - last.d1 * ((b - a) / 3.0),
            last.point,
        ];
        let at = |t: f64| {
            let u = 1.0 - t;
            controls[0] * (u * u * u)
                + controls[1] * (3.0 * u * u * t)
                + controls[2] * (3.0 * u * t * t)
                + controls[3] * (t * t * t)
        };
        // Check against solved intersection points, not its polygonal chart.
        // A margin leaves room between probes and for STEP roundoff.
        let accurate = (1..16).all(|k| {
            let t = k as f64 / 16.0;
            let p = at(t);
            p.distance(branch.point(a + (b - a) * t)) <= 0.25 * tolerance
                && branch
                    .surfaces()
                    .iter()
                    .all(|s| s.signed_distance(p).abs() <= 0.25 * tolerance)
        });
        if accurate {
            segments.push((a, controls));
        } else {
            let middle = 0.5 * (a + b);
            if depth == 20 || middle == a || middle == b {
                return Err(failed());
            }
            pending.push((middle, b, depth + 1));
            pending.push((a, middle, depth + 1));
        }
    }
    let mut knots = vec![span.low; 4];
    let mut points = vec![];
    for (i, (a, p)) in segments.iter().enumerate() {
        if i == 0 {
            points.push(p[0]);
        } else {
            knots.extend([*a; 3]);
        }
        points.extend_from_slice(&p[1..]);
    }
    knots.extend([span.high; 4]);
    let closed = branch.is_closed()
        && (span.length() - domain.length()).abs() <= 16.0 * f64::EPSILON * domain.length();
    if closed {
        let first = points[0];
        *points.last_mut().ok_or_else(failed)? = first;
    }
    NurbsCurve::new(
        3,
        KnotVector::new(knots).map_err(|_| failed())?,
        points,
        None,
    )
    .and_then(|s| s.with_periodic(closed))
    .map_err(|_| failed())
}

/// Parameter-space companion, checked in model units after lifting to the support.
pub(super) fn trace(
    branch: &openkernel_geom::Curve,
    master: &NurbsCurve,
    surface: &openkernel_geom::Surface,
    tolerance: f64,
) -> Result<NurbsCurve> {
    let (cuts, _) = master.knots().distinct();
    trace_interval(branch, master.domain(), &cuts, surface, tolerance)
}

/// Project a bounded analytic arc without extending it through unused poles.
/// Keep the space curve's parameter and check every supplied source span.
pub(super) fn trace_interval(
    branch: &openkernel_geom::Curve,
    domain: Interval,
    cuts: &[f64],
    surface: &openkernel_geom::Surface,
    tolerance: f64,
) -> Result<NurbsCurve> {
    // A space spline need not lie on every adjacent analytic support (for
    // example, a tolerant edge). Do not refine an impossible projection.
    if !(0..=16).all(|i| {
        surface
            .signed_distance(branch.point(domain.at(i as f64 / 16.)))
            .abs()
            <= tolerance
    }) {
        return Err(failed());
    }
    let periods = [surface.u_range().period(), surface.v_range().period()];
    let unwrap = |p: Vec3, near: Vec3| {
        let mut a = [p.x, p.y];
        for (i, n) in [near.x, near.y].into_iter().enumerate() {
            if let Some(period) = periods[i] {
                a[i] += ((n - a[i]) / period).round() * period;
            }
        }
        Vec3::new(a[0], a[1], 0.)
    };
    let eval = |t| {
        let c = branch.derivs(t);
        let (u, v) = surface.parameters_of(c.point);
        let d = surface.derivs(u, v);
        let (uu, uv, vv) = (d.du.dot(d.du), d.du.dot(d.dv), d.dv.dot(d.dv));
        let det = uu * vv - uv * uv;
        if det <= 1e-24 * uu * vv {
            return Err(failed());
        }
        let (cu, cv) = (c.d1.dot(d.du), c.d1.dot(d.dv));
        Ok((
            Vec3::new(u, v, 0.),
            Vec3::new((vv * cu - uv * cv) / det, (uu * cv - uv * cu) / det, 0.),
        ))
    };
    // The master may contain thousands of fitting knots even when its UV
    // trace is simple. Start with the whole domain, but retain every source
    // span as a validation interval. A coarse fit may never skip a short
    // feature merely because its knots were omitted from the output.
    let mut pending = vec![(domain.low, domain.high, 0)];
    let mut points = Vec::new();
    let mut knots = vec![domain.low; 6];
    while let Some((a, b, depth)) = pending.pop() {
        if points.len() + pending.len() > 262144 {
            return Err(failed());
        }
        let (mut p, dp) = eval(a)?;
        if let Some(&last) = points.last() {
            p = unwrap(p, last);
        }
        let (q, dq) = eval(b)?;
        let q = unwrap(q, p);
        let h = b - a;
        let (middle, dm) = eval(a + h * 0.5)?;
        let middle = unwrap(middle, (p + q) * 0.5);
        // Quintic Hermite at the endpoints and midpoint. Using first jets
        // avoids numerical second derivatives and follows high-order master
        // parameterisations without proliferating cubic spans.
        let c1 = dp * (h / 5.);
        let c4 = q - p - dq * (h / 5.);
        let sum = ((middle - p) * 32. - c1 * 5. - c4 * 5. - (q - p)) / 10.;
        let difference = (dm * (16. * h / 5.) + c1 * 3. - c4 * 3. - (q - p)) / 2.;
        let c = [
            p,
            p + c1,
            p + (sum - difference) * 0.5,
            p + (sum + difference) * 0.5,
            p + c4,
            q,
        ];
        let first = cuts.partition_point(|&t| t <= a);
        let last = cuts.partition_point(|&t| t < b);
        let mut left = a;
        let accurate = cuts[first..last].iter().copied().chain([b]).all(|right| {
            let valid = (0..=16).all(|k| {
                let at = left + (right - left) * (k as f64 / 16.);
                let t = (at - a) / (b - a);
                let u = 1. - t;
                let uv = c[0] * u.powi(5)
                    + c[1] * (5. * u.powi(4) * t)
                    + c[2] * (10. * u.powi(3) * t.powi(2))
                    + c[3] * (10. * u.powi(2) * t.powi(3))
                    + c[4] * (5. * u * t.powi(4))
                    + c[5] * t.powi(5);
                surface.point(uv.x, uv.y).distance(branch.point(at)) <= 0.25 * tolerance
            });
            left = right;
            valid
        });
        if !accurate {
            // Split at a source knot first; only count bisections inside a
            // single source span against the refinement depth limit.
            let (mid, next_depth) = if first < last {
                (cuts[first + (last - first) / 2], 0)
            } else {
                ((a + b) * 0.5, depth + 1)
            };
            if next_depth > 20 || mid == a || mid == b {
                return Err(failed());
            }
            pending.push((mid, b, next_depth));
            pending.push((a, mid, next_depth));
            continue;
        }
        if points.is_empty() {
            points.push(c[0]);
        } else {
            // Both spans use the same projected first jet at this knot.
            // Removing the shared Bezier endpoint gives multiplicity four
            // (C1) without changing either polynomial. Keeping multiplicity
            // five invents a corner and makes downstream trim intersection
            // algorithms process every fitting station as a separate arc.
            points.pop();
            knots.extend([a; 4]);
        }
        points.extend_from_slice(&c[1..]);
    }
    knots.extend([domain.high; 6]);
    NurbsCurve::new(
        5,
        KnotVector::new(knots).map_err(|_| failed())?,
        points,
        None,
    )
    .map_err(|_| failed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{Circle, Curve, Cylinder, Plane, Surface};

    fn check_trace(curve: &NurbsCurve, support: &Surface, uv: &NurbsCurve, tolerance: f64) {
        let (cuts, _) = curve.knots().distinct();
        for pair in cuts.windows(2) {
            for i in 0..=31 {
                let t = pair[0] + (pair[1] - pair[0]) * (i as f64 / 31.);
                let p = uv.point(t);
                assert!(support.point(p.x, p.y).distance(curve.point(t)) <= tolerance);
            }
        }
    }

    #[test]
    fn bounded_circle_trace_does_not_extend_through_unused_sphere_poles() {
        use openkernel_geom::Sphere;
        let support = Surface::Sphere(Sphere::new(Vec3::ZERO, 1., Vec3::Z, Vec3::X).unwrap());
        let rim = Curve::Circle(Circle::new(Vec3::ZERO, Vec3::X, Vec3::Y, 1.).unwrap());
        // The complete circle passes through both chart poles. This arc does not.
        let domain = Interval::new(-0.3, 0.3);
        let uv = trace_interval(&rim, domain, &[domain.low, domain.high], &support, 1e-10).unwrap();
        assert_eq!(uv.domain(), domain);
        for i in 0..=128 {
            let t = domain.at(i as f64 / 128.);
            let p = uv.point(t);
            assert!(support.point(p.x, p.y).distance(rim.point(t)) < 1e-12);
        }
    }

    #[test]
    fn redundant_master_knots_do_not_inflate_planar_traces() {
        let support = Surface::Plane(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap());
        let mut curve = NurbsCurve::new(
            3,
            KnotVector::bezier(3, 0., 1.).unwrap(),
            vec![
                Vec3::ZERO,
                Vec3::new(0.2, 0.7, 0.),
                Vec3::new(0.8, -0.5, 0.),
                Vec3::X,
            ],
            None,
        )
        .unwrap();
        for i in 1..400 {
            curve = curve.insert_knot(i as f64 / 400.).unwrap();
        }
        let uv = trace(&Curve::Nurbs(curve.clone()), &curve, &support, 1e-9).unwrap();
        assert!(uv.points().len() <= 6);
        check_trace(&curve, &support, &uv, 1e-12);
    }

    #[test]
    fn short_source_spans_are_checked_when_coarsening() {
        // A local hump lies between the ordinary whole-domain probe points.
        // Its source knots must remain validation boundaries even when an
        // otherwise straight trace could be represented by one segment.
        let cuts = [0., 0.500001, 0.500002, 0.500003, 1.];
        let heights = [0., 0., 0.01, 0., 0.];
        let mut knots = vec![0.; 4];
        let mut points = vec![Vec3::ZERO];
        for i in 0..4 {
            let (a, b) = (cuts[i], cuts[i + 1]);
            if i > 0 {
                knots.extend([a; 3]);
            }
            points.extend([
                Vec3::new(a + (b - a) / 3., heights[i], 0.),
                Vec3::new(b - (b - a) / 3., heights[i + 1], 0.),
                Vec3::new(b, heights[i + 1], 0.),
            ]);
        }
        knots.extend([1.; 4]);
        let curve = NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap();
        let support = Surface::Plane(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap());
        let uv = trace(&Curve::Nurbs(curve.clone()), &curve, &support, 1e-8).unwrap();
        check_trace(&curve, &support, &uv, 3e-9);
        assert!((uv.point(0.500002).y - 0.01).abs() < 1e-9);
    }

    #[test]
    fn unclamped_master_uses_its_valid_domain_only() {
        let points = (0..11)
            .map(|i| {
                let angle = std::f64::consts::TAU * (i % 8) as f64 / 8.;
                Vec3::new(angle.cos(), angle.sin(), 0.)
            })
            .collect();
        let curve = NurbsCurve::new(
            3,
            KnotVector::new((0..15).map(|i| i as f64 - 3.).collect()).unwrap(),
            points,
            None,
        )
        .unwrap();
        let surface = Surface::Plane(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap());
        let uv = trace(&Curve::Nurbs(curve.clone()), &curve, &surface, 1e-8).unwrap();
        assert_eq!(uv.domain(), curve.domain());
        for i in 0..=1024 {
            let t = curve.domain().at(i as f64 / 1024.);
            let p = uv.point(t);
            assert!(surface.point(p.x, p.y).distance(curve.point(t)) < 3e-9);
        }
    }

    #[test]
    fn rational_closed_traces_keep_winding_and_lift_accuracy() {
        for radius in [0.01, 10.] {
            let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, radius).unwrap();
            let mut curve = NurbsCurve::circle(&circle).unwrap();
            let domain = curve.domain();
            for i in 1..256 {
                let t = domain.at(i as f64 / 256.);
                if !curve.knots().as_slice().contains(&t) {
                    curve = curve.insert_knot(t).unwrap();
                }
            }
            let support =
                Surface::Cylinder(Cylinder::new(Vec3::ZERO, Vec3::Z, radius, Vec3::X).unwrap());
            for curve in [curve.clone(), curve.reversed()] {
                let tolerance = radius * 1e-7;
                let uv = trace(&Curve::Nurbs(curve.clone()), &curve, &support, tolerance).unwrap();
                check_trace(&curve, &support, &uv, tolerance * 0.3);
                let (_, multiplicities) = uv.knots().distinct();
                assert!(multiplicities[1..multiplicities.len() - 1]
                    .iter()
                    .all(|&m| m < uv.degree()));
                assert!(
                    ((uv.point(domain.high).x - uv.point(domain.low).x).abs()
                        - std::f64::consts::TAU)
                        .abs()
                        < 1e-12
                );
            }
        }
    }
}
