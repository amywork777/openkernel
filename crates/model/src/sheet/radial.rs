//! Exact radial layers and regularized closed radial envelopes.
use super::{bad, finish, Body, BodyKind, Curve, ModelError, Sense, Surface};
use crate::{Profile, ProfileSide};

pub(super) fn thicken(sheet: &Body, distance: f64) -> Result<Option<Body>, ModelError> {
    if sheet.kind() != BodyKind::Sheet || sheet.faces().count() != 1 {
        return Ok(None);
    }
    let f = sheet.faces().next().unwrap();
    let Some(support) = sheet
        .face(f)
        .surface
        .and_then(|id| sheet.surface(id).def.as_basic())
    else {
        return Ok(None);
    };
    if !openkernel_topo::check(sheet).is_empty()
        || sheet.face_orientation(f) != Some(Sense::Positive)
        || sheet.edges().any(|e| sheet.edge(e).tolerance.is_some())
        || sheet
            .vertices()
            .any(|v| sheet.vertex(v).tolerance.is_some())
    {
        return Ok(None);
    }
    if sheet.face(f).loops.is_empty() {
        return closed(sheet, support, distance);
    }
    let Surface::Sphere(s) = support else {
        return Ok(None);
    };
    let fins: Vec<_> = sheet
        .face(f)
        .loops
        .iter()
        .flat_map(|&lp| sheet.loop_(lp).fins().iter().copied())
        .collect();
    let [fin] = fins.as_slice() else {
        return Ok(None);
    };
    let edge = sheet.fin(*fin).edge;
    let Some((curve, _)) = sheet.edge_curve(edge) else {
        return Ok(None);
    };
    let mut basis = curve;
    while let Curve::Trimmed(t) = basis {
        basis = t.basis();
    }
    let Curve::Circle(circle) = basis else {
        return Ok(None);
    };
    let Some(span) = sheet.edge_interval(edge) else {
        return Ok(None);
    };
    let eps = sheet.res_linear();
    if ((span.end - span.start).abs() - std::f64::consts::TAU).abs()
        > 32. * f64::EPSILON * std::f64::consts::TAU
        || (circle.centre - s.centre).cross(circle.normal).norm() > eps
    {
        return Ok(None);
    }
    let t = span.at(0.5);
    let normal = (curve.point(t) - s.centre) / s.radius;
    let tangent = curve.derivative(t) * (span.end - span.start) * sheet.fin(*fin).sense.sign();
    let into = normal.cross(tangent).dot(circle.normal);
    if into == 0. || !into.is_finite() {
        return Ok(None);
    }
    let axis = circle.normal * into.signum();
    let h = (circle.centre - s.centre).dot(axis);
    if (h.hypot(circle.radius) - s.radius).abs() > eps || h.abs() >= s.radius {
        return Ok(None);
    }
    let make = |radius: f64| -> Result<Body, ModelError> {
        let rim = s.centre + (circle.x_axis * circle.radius + axis * h) * (radius / s.radius);
        let pole = s.centre + axis * radius;
        let profile = Profile::new(
            s.centre,
            circle.x_axis.cross(axis),
            &[
                ProfileSide::Line { to: rim },
                ProfileSide::Arc {
                    to: pole,
                    centre: s.centre,
                    anticlockwise: true,
                },
                ProfileSide::Line { to: s.centre },
            ],
        )?;
        crate::revolve(&profile, s.centre, axis)
    };
    let base = make(s.radius)?;
    let target = s.radius + distance;
    let solid = if distance < 0. {
        if target <= eps {
            base
        } else {
            crate::subtract(&base, &make(target)?)
                .map_err(|_| bad("spherical normal layer subtraction"))?
        }
    } else {
        crate::subtract(&make(target)?, &base)
            .map_err(|_| bad("spherical normal layer subtraction"))?
    };
    finish(solid).map(Some)
}

fn closed(sheet: &Body, support: &Surface, distance: f64) -> Result<Option<Body>, ModelError> {
    use openkernel_geom::{Sphere, Torus};
    let (radius, centre, reach) = match support {
        Surface::Sphere(s) => (s.radius, s.centre, s.radius + distance.max(0.)),
        Surface::Torus(t) if t.major_radius > t.minor_radius => (
            t.minor_radius,
            t.centre,
            t.major_radius + t.minor_radius + distance.max(0.),
        ),
        _ => return Ok(None),
    };
    let make = |r: f64| -> Result<Body, ModelError> {
        let surface: Surface = match support {
            Surface::Sphere(s) => Sphere::new(s.centre, r, s.axis, s.x_axis)?.into(),
            Surface::Torus(t) => {
                if (r - t.major_radius).abs() <= sheet.res_linear() {
                    return Err(ModelError::Unsupported(
                        "normal offset has a non-manifold horn pinch",
                    ));
                }
                // The torus natural domain retains only the positive-radius
                // meridian branch. For r > R this removes the overlapping
                // spindle lobe and closes the central hole at two poles.
                Torus::new(t.centre, t.axis, t.major_radius, r, t.x_axis)?.into()
            }
            _ => unreachable!(),
        };
        let mut solid = crate::primitives::Solid::new();
        solid.outward_face(surface);
        let size = sheet.res_size().max(2. * (centre.norm() + reach));
        solid
            .body
            .set_resolution(size, sheet.res_linear())
            .map_err(|_| bad("radial layer resolution"))?;
        finish(solid.body)
    };
    let base = make(radius)?;
    let target = radius + distance;
    let result = if distance < 0. {
        if target <= sheet.res_linear() {
            base
        } else {
            crate::subtract(&base, &make(target)?).map_err(|_| bad("radial layer subtraction"))?
        }
    } else {
        crate::subtract(&make(target)?, &base).map_err(|_| bad("radial layer subtraction"))?
    };
    finish(result).map(Some)
}
