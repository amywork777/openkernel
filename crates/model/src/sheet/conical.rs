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
