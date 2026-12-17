//! Exact cone normal motion, with UV reanchoring only when required.
use super::{bad, Body, ModelError};
use openkernel_geom::Cone;
use openkernel_math::{Transform, Vec3};

pub(super) fn offset(sheet: &Body, cone: &Cone, distance: f64) -> Result<Body, ModelError> {
    let mut wires = super::curved::wires(sheet)?;
    let low = wires
        .iter()
        .flatten()
        .flat_map(|c| c.points())
        .map(|p| p.y)
        .fold(f64::INFINITY, f64::min);
    let tan = cone.sin_half_angle / cone.cos_half_angle;
    let radius = cone.radius + distance * cone.cos_half_angle;
    // Positive rational trim control nets bound the whole boundary in V.
    // Linear V reaches its minimum on that boundary, including periodic bands.
    let source_min = cone.radius + low * tan;
    if source_min <= sheet.res_linear()
        || source_min + distance * cone.cos_half_angle <= sheet.res_linear()
    {
        return Err(bad("cone offset reaches or crosses its apex"));
    }
    // A valid trimmed band may survive beyond collapse of the untrimmed
    // reference circle. Reanchor the exact support and translate its UV trims.
    let anchor = if radius < 0. { low } else { 0. };
    let shifted = Cone::new(
        cone.point + cone.axis * (anchor - distance * cone.sin_half_angle),
        cone.axis,
        radius + anchor * tan,
        cone.sin_half_angle.atan2(cone.cos_half_angle),
        cone.x_axis,
    )?;
    if anchor != 0. {
        let uv_shift = Transform::translation(Vec3::Y * -anchor);
        for curve in wires.iter_mut().flatten() {
            *curve = curve.transformed(&uv_shift);
        }
    }
    super::trimming::wire_sheet(&shifted.into(), &wires)
}

// Keep circular analytic isoparameters exact through STEP. Exchanging only a
// pcurve makes readers reconstruct a spatial spline at their own tolerance,
// which is too loose for thin periodic layer volume comparisons.
pub(super) fn circular_rim(
    surface: &super::Surface,
    uv: &openkernel_geom::NurbsCurve,
) -> Result<Option<openkernel_geom::TrimmedCurve>, ModelError> {
    use openkernel_geom::{Circle, NurbsCurve, TrimmedCurve};
    if uv.degree() != 1 || uv.points().len() != 2 || uv.weights().is_some() {
        return Ok(None);
    }
    let points = uv.points();
    let meridian = matches!(
        surface,
        super::Surface::Sphere(_) | super::Surface::Torus(_)
    ) && points[0].x == points[1].x
        && points[0].y != points[1].y;
    if !meridian && (points[0].y != points[1].y || points[0].x == points[1].x) {
        return Ok(None);
    }
    let v = points[0].y;
    let (start, end) = if meridian {
        (points[0].y, points[1].y)
    } else {
        (points[0].x, points[1].x)
    };
    let direction = if end > start { 1. } else { -1. };
    let (centre, axis, x_axis, radius) = match surface {
        super::Surface::Cylinder(cylinder) => (
            cylinder.point + cylinder.axis * v,
            cylinder.axis,
            cylinder.x_axis,
            cylinder.radius,
        ),
        super::Surface::Cone(cone) => (
            cone.point + cone.axis * v,
            cone.axis,
            cone.x_axis,
            cone.radius + v * cone.sin_half_angle / cone.cos_half_angle,
        ),
        super::Surface::Sphere(sphere) if meridian => {
            let u = points[0].x;
            let radial = sphere.x_axis * u.cos() + sphere.axis.cross(sphere.x_axis) * u.sin();
            (
                sphere.centre,
                radial.cross(sphere.axis),
                radial,
                sphere.radius,
            )
        }
        super::Surface::Sphere(sphere) => (
            sphere.centre + sphere.axis * (sphere.radius * v.sin()),
            sphere.axis,
            sphere.x_axis,
            sphere.radius * v.cos(),
        ),
        super::Surface::Torus(torus) if meridian => {
            let u = points[0].x;
            let radial = torus.x_axis * u.cos() + torus.axis.cross(torus.x_axis) * u.sin();
            (
                torus.centre + radial * torus.major_radius,
                radial.cross(torus.axis),
                radial,
                torus.minor_radius,
            )
        }
        super::Surface::Torus(torus) => (
            torus.centre + torus.axis * (torus.minor_radius * v.sin()),
            torus.axis,
            torus.x_axis,
            torus.major_radius + torus.minor_radius * v.cos(),
        ),
        _ => return Ok(None),
    };
    let circle = Circle::new(centre, axis * direction, x_axis, radius)?;
    let arc = NurbsCurve::arc(&circle, start * direction, end * direction)?;
    let domain = arc.domain();
    Ok(Some(TrimmedCurve::new(
        arc.into(),
        domain.low,
        domain.high,
    )?))
}
