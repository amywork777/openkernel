//! Explicit scalar-field offsets and ruled draft generators.
use super::{bad, support, Body, ModelError, NurbsCurve, NurbsSurface, Surface};
use openkernel_geom::KnotVector;
use openkernel_math::{Interval, Vec3};

/// Variable signed normal displacement. `distances` is a scalar tensor spline
/// in the same UV chart (values in x, y=z=0). Its finite domain bounds the fit;
/// the sheet's trims are retained. Fit and sampled fold checks use the body's
/// resolution. Distant self-intersections are not globally certified.
pub fn variable_offset_sheet(sheet: &Body, distances: &NurbsSurface) -> Result<Body, ModelError> {
    if let Some((canonical, sign)) = super::editing::canonical(sheet)? {
        let (nu, nv) = distances.counts();
        let field = NurbsSurface::new(
            openkernel_geom::NurbsDirection {
                degree: distances.u_degree(),
                knots: distances.u_knots().clone(),
                count: nu,
            },
            openkernel_geom::NurbsDirection {
                degree: distances.v_degree(),
                knots: distances.v_knots().clone(),
                count: nv,
            },
            distances.points().iter().map(|p| *p * sign).collect(),
            distances.weights().map(<[f64]>::to_vec),
        )?;
        let mut result = variable_offset_sheet(&canonical, &field)?;
        if sign < 0. {
            result.reverse_orientation();
        }
        return super::finish(result);
    }
    let s = support(sheet)?;
    if distances.points().iter().any(|p| p.y != 0. || p.z != 0.) {
        return Err(bad("offset field must be scalar in x"));
    }
    let (u, v) = (distances.u_domain(), distances.v_domain());
    if let Surface::Nurbs(n) = s {
        if u.low < n.u_domain().low
            || u.high > n.u_domain().high
            || v.low < n.v_domain().low
            || v.high > n.v_domain().high
        {
            return Err(bad("offset field is outside the spline support"));
        }
        // A trimmed face may use only a finite subwindow of its spline
        // support. Fit that window, but never discard trims outside it.
        let wires = super::curved::wires(sheet)?;
        if (wires.is_empty() && (n.u_domain() != u || n.v_domain() != v))
            || wires
                .iter()
                .flatten()
                .flat_map(|c| c.points())
                .any(|p| p.x < u.low || p.x > u.high || p.y < v.low || p.y > v.high)
        {
            return Err(bad("offset field does not cover the sheet trims"));
        }
    }
    // Periodicity belongs to the finite fit window, not just its support.
    // A partial cylinder/torus patch must not close its unrelated endpoints.
    let full_period = |window: Interval, range: openkernel_geom::ParamRange| {
        range.period().is_some_and(|period| {
            (window.length() - period).abs() <= 64. * f64::EPSILON * period.abs().max(1.)
        })
    };
    // A constant field on a complete analytic support is an exact normal
    // offset. Fitting invents singular polar derivatives and cannot rebuild
    // the legitimately empty boundary of a closed face.
    if sheet.face(sheet.faces().next().unwrap()).loops.is_empty()
        && matches!(s, Surface::Sphere(_) | Surface::Torus(_))
        && distances
            .points()
            .iter()
            .all(|p| p.x == distances.points()[0].x)
    {
        let covers_support = full_period(u, s.u_range())
            && if matches!(s, Surface::Sphere(_)) {
                v == s.v_range().interval
            } else {
                full_period(v, s.v_range())
            };
        if !covers_support {
            return Err(bad("offset field does not cover the closed support"));
        }
        return super::offset_sheet(sheet, distances.points()[0].x);
    }
    // Constant fields on trimmed spheres are exact too, including polar
    // patches whose UV normal is singular at their boundary. Check the
    // complete trim control nets before bypassing finite-domain fitting.
    if matches!(s, Surface::Sphere(_))
        && distances
            .points()
            .iter()
            .all(|p| p.x == distances.points()[0].x)
    {
        let wires = super::curved::wires(sheet)?;
        if wires
            .iter()
            .flatten()
            .flat_map(|c| c.points())
            .any(|p| p.x < u.low || p.x > u.high || p.y < v.low || p.y > v.high)
        {
            return Err(bad("offset field does not cover the sheet trims"));
        }
        return super::offset_sheet(sheet, distances.points()[0].x);
    }
    let degree = (5.max(distances.u_degree()), 5.max(distances.v_degree()));
    let union = |field: &KnotVector,
                 other: Option<&KnotVector>,
                 degree: usize,
                 window: Interval|
     -> Result<KnotVector, ModelError> {
        let (mut values, _) = field.distinct();
        if let Some(k) = other {
            values.extend(k.distinct().0);
            values.sort_by(f64::total_cmp);
            values.dedup();
        }
        // Only source spans inside the field's finite window belong in
        // the fit. Exterior source knots would expand it past the field.
        values.retain(|&t| t >= window.low && t <= window.high);
        values.extend([window.low, window.high]);
        values.sort_by(f64::total_cmp);
        values.dedup();
        let n = values.len();
        Ok(KnotVector::from_distinct(
            &values,
            &(0..n)
                .map(|i| if i == 0 || i + 1 == n { degree + 1 } else { 2 })
                .collect::<Vec<_>>(),
        )?)
    };
    let (uk, vk) = if let Surface::Nurbs(n) = s {
        (Some(n.u_knots()), Some(n.v_knots()))
    } else {
        (None, None)
    };
    let mut target = |u: f64, v: f64| {
        Some((
            s.point(u, v) + s.normal(u, v)? * distances.point(u, v).x,
            1.,
        ))
    };
    let fit = NurbsSurface::approximating(
        (degree.0, union(distances.u_knots(), uk, degree.0, u)?),
        (degree.1, union(distances.v_knots(), vk, degree.1, v)?),
        (full_period(u, s.u_range()), full_period(v, s.v_range())),
        (true, true),
        sheet.res_linear() * 0.25,
        &mut target,
    )?;
    // Independent quarter-span probes complement the fitter's midpoint tests.
    let probes = |knots: &KnotVector| {
        let (k, _) = knots.distinct();
        k.windows(2)
            .flat_map(|w| (0..=4).map(move |i| w[0] + (w[1] - w[0]) * i as f64 / 4.))
            .collect::<Vec<_>>()
    };
    for a in probes(fit.u_knots()) {
        for b in probes(fit.v_knots()) {
            let expected = target(a, b).ok_or(bad("singular offset support"))?.0;
            if fit.derivs(a, b).du.dot(s.derivs(a, b).du) <= 0.
                || fit.point(a, b).distance(expected) > sheet.res_linear() * 0.5
                || fit
                    .normal(a, b)
                    .zip(s.normal(a, b))
                    .map_or(true, |(a, b)| a.dot(b) <= 0.)
            {
                return Err(bad("variable offset folds or exceeds tolerance"));
            }
        }
    }
    if sheet.face(sheet.faces().next().unwrap()).loops.is_empty()
        && fit.is_periodic() == (true, true)
    {
        // A complete doubly periodic fit has no physical boundary. Rebuilding
        // an empty trim list invents a failure instead of retaining that face.
        let mut body = Body::new(super::BodyKind::Sheet);
        let size = fit.points().iter().fold(sheet.res_size(), |size, p| {
            size.max(2. * p.x.abs())
                .max(2. * p.y.abs())
                .max(2. * p.z.abs())
        });
        body.set_resolution(size, sheet.res_linear())
            .map_err(|_| bad("invalid closed offset resolution"))?;
        let shell = body.add_shell(body.exterior());
        let sid = body.add_surface(fit, super::Sense::Positive);
        body.add_face(Some(sid), super::Sense::Positive, shell, shell);
        return super::editing::inherit(sheet, body);
    }
    super::editing::inherit(
        sheet,
        super::trimming::wire_sheet(&fit.into(), &super::curved::wires(sheet)?)?,
    )
}
fn seed(k: &KnotVector, p: usize) -> Result<KnotVector, ModelError> {
    let (values, _) = k.distinct();
    let last = values.len() - 1;
    Ok(KnotVector::from_distinct(
        &values,
        &(0..values.len())
            .map(|i| if i == 0 || i == last { p + 1 } else { p })
            .collect::<Vec<_>>(),
    )?)
}

/// Draft a smooth planar NURBS rail along `pull` for `height` model units.
/// Positive radians taper towards the rail's left, viewed along pull. Rails
/// lie perpendicular to pull. Each generator makes the specified angle with
/// pull; periodic rails produce open-ended periodic sheets.
pub fn draft_sheet(
    rail: &NurbsCurve,
    pull: Vec3,
    height: f64,
    angle: f64,
) -> Result<Body, ModelError> {
    let pull = pull
        .normalized()
        .filter(|_| pull.is_finite())
        .ok_or(bad("invalid draft pull"))?;
    if !height.is_finite()
        || height <= 0.
        || !angle.is_finite()
        || angle.abs() >= std::f64::consts::FRAC_PI_2
    {
        return Err(bad("invalid draft height or angle"));
    }
    let origin = rail.point(rail.domain().low);
    if rail
        .points()
        .iter()
        .any(|p| (*p - origin).dot(pull).abs() > 1e-8)
    {
        return Err(bad("draft rail must lie perpendicular to pull"));
    }
    let target = |u: f64, v: f64| {
        let d = rail.derivs(u);
        let outward = d.d1.cross(pull).normalized()?;
        Some((d.point + (pull - outward * angle.tan()) * v, rail.weight(u)))
    };
    let p = rail.degree().max(5);
    let u = rail.domain();
    let v = Interval::new(0., height);
    let fit = NurbsSurface::approximating(
        (p, seed(rail.knots(), p)?),
        (1, KnotVector::bezier(1, 0., height)?),
        (rail.is_periodic(), false),
        (true, false),
        1e-9,
        &mut |u, v| target(u, v),
    )?;
    let (knots, _) = fit.u_knots().distinct();
    for span in knots.windows(2) {
        for i in 0..=4 {
            let t = span[0] + (span[1] - span[0]) * i as f64 / 4.;
            let normal = fit.normal(t, 0.).ok_or(bad("singular draft rail"))?;
            if fit.normal(t, height).map_or(true, |n| n.dot(normal) <= 0.) {
                return Err(bad("draft reaches a cusp"));
            }
        }
    }
    if rail.is_periodic() {
        let bottom = NurbsCurve::segment(Vec3::new(u.low, 0., 0.), Vec3::new(u.high, 0., 0.))?;
        let top = NurbsCurve::segment(Vec3::new(u.high, height, 0.), Vec3::new(u.low, height, 0.))?;
        super::trimming::wire_sheet(&fit.into(), &[vec![bottom], vec![top]])
    } else {
        super::surface_sheet(&fit.into(), u, v)
    }
}
