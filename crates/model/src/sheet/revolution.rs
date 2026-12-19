//! Closed meridians have no physical boundary after a full revolution.
use super::{bad, finish, Body, BodyKind, ModelError, NurbsCurve, NurbsSurface, Sense};
use openkernel_math::Vec3;

pub(super) fn closed(
    profile: &NurbsCurve,
    surface: NurbsSurface,
    origin: Vec3,
    axis: Vec3,
) -> Result<Body, ModelError> {
    let axis = axis.normalized().ok_or(bad("invalid revolution axis"))?;
    let first = profile.point(profile.domain().low) - origin;
    let radial = (first - axis * first.dot(axis))
        .normalized()
        .ok_or(bad("closed meridian touches the revolution axis"))?;
    let plane_normal = axis.cross(radial);
    let mut body = Body::new(BodyKind::Sheet);
    let magnitude = profile
        .points()
        .iter()
        .fold(origin.norm().max(1.), |m, p| m.max(p.norm()));
    // Positive rational basis functions bound the complete meridian by its
    // control hull. A positive radial projection excludes axis contact between
    // samples as well as at them; the plane check allows only roundoff.
    if profile.points().iter().any(|p| {
        let q = *p - origin;
        q.dot(plane_normal).abs() > 64. * f64::EPSILON * magnitude
            || q.dot(radial) <= body.res_linear()
    }) {
        return Err(bad(
            "closed revolution needs an axis-free planar meridian hull",
        ));
    }
    let domain = profile.domain();
    let knots: Vec<_> = profile
        .knots()
        .distinct()
        .0
        .into_iter()
        .filter(|t| *t >= domain.low && *t <= domain.high)
        .collect();
    for span in knots.windows(2) {
        for i in 0..=4 {
            let v = span[0] + (span[1] - span[0]) * i as f64 / 4.;
            if profile.derivs(v).d1.norm() * domain.length() <= body.res_linear()
                || surface.normal(surface.u_domain().low, v).is_none()
            {
                return Err(bad("singular closed revolution meridian"));
            }
        }
    }
    let size = surface.points().iter().fold(body.res_size(), |size, p| {
        size.max(2. * p.x.abs())
            .max(2. * p.y.abs())
            .max(2. * p.z.abs())
    });
    body.set_resolution(size, body.res_linear())
        .map_err(|_| bad("invalid closed revolution size box"))?;
    let shell = body.add_shell(body.exterior());
    let sid = body.add_surface(surface, Sense::Positive);
    body.add_face(Some(sid), Sense::Positive, shell, shell);
    finish(body)
}

// A pole is a collapsed support boundary, not a physical edge. Reuse the
// topology layer's complete control-hull classifier, so construction, outline
// validation and integration agree without a second collapse tolerance.
pub(super) fn open(surface: NurbsSurface) -> Result<Body, ModelError> {
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let sid = body.add_surface(surface.clone(), Sense::Positive);
    let face = body.add_face(Some(sid), Sense::Positive, shell, shell);
    let poles = body
        .face_outline_from(face, |_| None)
        .ok_or(bad("revolution support has no parameter outline"))?
        .poles;
    let (u, v) = (surface.u_domain(), surface.v_domain());
    let mut wires = Vec::new();
    if poles[0].is_none() {
        wires.push(vec![NurbsCurve::segment(
            Vec3::new(u.low, v.low, 0.),
            Vec3::new(u.high, v.low, 0.),
        )?]);
    }
    if poles[1].is_none() {
        wires.push(vec![NurbsCurve::segment(
            Vec3::new(u.high, v.high, 0.),
            Vec3::new(u.low, v.high, 0.),
        )?]);
    }
    let size = surface.points().iter().fold(body.res_size(), |size, p| {
        size.max(2. * p.x.abs())
            .max(2. * p.y.abs())
            .max(2. * p.z.abs())
    });
    if !wires.is_empty() {
        body = super::trimming::wire_sheet(&surface.into(), &wires)?;
    }
    body.set_resolution(size, body.res_linear())
        .map_err(|_| bad("invalid revolution size box"))?;
    finish(body)
}
