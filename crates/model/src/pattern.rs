//! Copies of a solid, moved and united with it: rows, rings and mirror
//! images.

use crate::boolean::{unite, BooleanError};
use openkernel_math::{Point3, Transform, Vec3};
use openkernel_topo::Body;

/// A copy of a body under a transformation. The body is not changed.
pub fn copy_under(body: &Body, placement: &Transform) -> Body {
    let mut copy = body.clone();
    copy.transform(placement);
    copy
}

/// A solid united with a copy of itself under each of `placements`.
///
/// Copies that overlap or touch the solid or each other become one piece
/// with it, and faces that carry on from each other become one face.
/// Copies that stand clear are separate pieces of the one body.
pub fn pattern(body: &Body, placements: &[Transform]) -> Result<Body, BooleanError> {
    let mut whole = body.clone();
    for placement in placements {
        whole = unite(&whole, &copy_under(body, placement))?;
    }
    Ok(whole)
}

/// A row of `count` of a solid, the solid itself the first, each `step`
/// on from the one before, united.
pub fn linear_pattern(body: &Body, step: Vec3, count: usize) -> Result<Body, BooleanError> {
    let placements: Vec<Transform> = (1..count)
        .map(|i| Transform::translation(step * i as f64))
        .collect();
    pattern(body, &placements)
}

/// A ring of `count` of a solid, the solid itself the first, each turned
/// by `angle` radians on from the one before about the axis through
/// `point` along `axis`, united.
pub fn circular_pattern(
    body: &Body,
    point: Point3,
    axis: Vec3,
    angle: f64,
    count: usize,
) -> Result<Body, BooleanError> {
    let placements = (1..count)
        .map(|i| Transform::rotation(point, axis, angle * i as f64))
        .collect::<Option<Vec<Transform>>>()
        .ok_or(BooleanError::Unsupported("an axis with no direction"))?;
    pattern(body, &placements)
}

/// The mirror image of a solid in the plane through `point` square to
/// `normal`, as a body of its own.
pub fn mirror_image(body: &Body, point: Point3, normal: Vec3) -> Result<Body, BooleanError> {
    let placement = Transform::reflection(point, normal)
        .ok_or(BooleanError::Unsupported("a plane with no normal"))?;
    Ok(copy_under(body, &placement))
}

/// A solid united with its mirror image in the plane through `point`
/// square to `normal`.
pub fn mirror(body: &Body, point: Point3, normal: Vec3) -> Result<Body, BooleanError> {
    unite(body, &mirror_image(body, point, normal)?)
}
