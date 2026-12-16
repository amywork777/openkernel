//! Export-only cubic approximations. The in-memory intersection stays exact.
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
    // A space spline need not lie on every adjacent analytic support (for
    // example, a tolerant edge). Do not refine an impossible projection.
    if !(0..=16).all(|i| {
        surface
            .signed_distance(branch.point(master.domain().at(i as f64 / 16.)))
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
    let (cuts, _) = master.knots().distinct();
    let mut pending: Vec<_> = cuts.windows(2).rev().map(|p| (p[0], p[1], 0)).collect();
    let mut points = Vec::new();
    let mut knots = vec![master.domain().low; 4];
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
        let c = [p, p + dp * ((b - a) / 3.), q - dq * ((b - a) / 3.), q];
        let accurate = (1..16).all(|k| {
            let t = k as f64 / 16.;
            let u = 1. - t;
            let uv = c[0] * u.powi(3)
                + c[1] * (3. * u * u * t)
                + c[2] * (3. * u * t * t)
                + c[3] * t.powi(3);
            surface
                .point(uv.x, uv.y)
                .distance(branch.point(a + (b - a) * t))
                <= 0.25 * tolerance
        });
        if !accurate {
            let mid = (a + b) * 0.5;
            if depth == 20 || mid == a || mid == b {
                return Err(failed());
            }
            pending.push((mid, b, depth + 1));
            pending.push((a, mid, depth + 1));
            continue;
        }
        if points.is_empty() {
            points.push(c[0]);
        } else {
            knots.extend([a; 3]);
        }
        points.extend_from_slice(&c[1..]);
    }
    knots.extend([master.domain().high; 4]);
    NurbsCurve::new(
        3,
        KnotVector::new(knots).map_err(|_| failed())?,
        points,
        None,
    )
    .map_err(|_| failed())
}
