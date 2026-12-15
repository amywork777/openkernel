//! Cutting a solid in two along a plane.

use crate::boolean::{intersect, subtract, BooleanError};
use crate::primitives::block;
use crate::query::Probe;
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_topo::Body;

/// The two parts of a solid on either side of a plane.
#[derive(Clone, Debug)]
pub struct Halves {
    /// What is on the side the normal points to, if anything is.
    pub above: Option<Body>,
    /// What is on the other side, if anything is.
    pub below: Option<Body>,
}

/// Cuts a solid along the plane through `point` square to `normal`.
///
/// Each side comes back as one body, of several pieces if the plane
/// leaves it in several, with a flat face where the cut was. A plane
/// that misses the solid leaves all of it on one side. The solid itself
/// is not changed.
pub fn split_by_plane(body: &Body, point: Point3, normal: Vec3) -> Result<Halves, BooleanError> {
    let tool = above_plane(body, point, normal)?;
    let side = |found: Result<Body, BooleanError>| match found {
        Ok(part) => Ok(Some(part)),
        Err(BooleanError::Empty) => Ok(None),
        Err(error) => Err(error),
    };
    Ok(Halves {
        above: side(intersect(body, &tool))?,
        below: side(subtract(body, &tool))?,
    })
}

/// A finite half-space cutter enclosing the positive side of this body.
pub(crate) fn above_plane(body: &Body, point: Point3, normal: Vec3) -> Result<Body, BooleanError> {
    let normal = normal
        .normalized()
        .ok_or(BooleanError::Unsupported("a plane with no normal"))?;
    let bounds = Probe::new(body)
        .map_err(|_| BooleanError::MissingGeometry)?
        .bounds();
    // A block standing on the plane that holds everything above it.
    let middle = bounds.min.lerp(bounds.max, 0.5);
    let across = bounds.min.distance(bounds.max);
    let foot = middle - normal * (middle - point).dot(normal);
    let reach = across + (middle - point).dot(normal).abs();
    let frame = Frame::from_z(foot, normal).ok_or(BooleanError::MissingGeometry)?;
    block(&frame, 4.0 * reach, 4.0 * reach, 2.0 * reach)
        .map_err(|_| BooleanError::Unsupported("a solid with no size"))
}
