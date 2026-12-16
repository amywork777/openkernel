//! Neutral-plane draft of planar and axial round walls.
use crate::offset::{rebuild_surfaces, OffsetError};
use openkernel_geom::{Cone, Cylinder, Plane, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, BodyKind, FaceId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum DraftError {
    BadAngle,
    BadDirection,
    BadNeutralPlane,
    NotAFace(FaceId),
    Unsupported(FaceId, &'static str),
    Rebuild(OffsetError),
}
impl fmt::Display for DraftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadAngle => write!(
                f,
                "draft angle must be finite and smaller than a right angle"
            ),
            Self::BadDirection => write!(f, "draft pull direction must be finite and nonzero"),
            Self::BadNeutralPlane => write!(
                f,
                "draft neutral plane must be valid and perpendicular to pull"
            ),
            Self::NotAFace(_) => write!(f, "draft selection contains a missing face"),
            Self::Unsupported(_, why) => write!(f, "unsupported draft: {why}"),
            Self::Rebuild(e) => write!(f, "draft reconstruction: {e}"),
        }
    }
}
impl std::error::Error for DraftError {}

/// Add `angle` radians of draft to selected walls, holding their intersection
/// with `neutral` fixed. A positive angle moves material inward along `pull`;
/// on a bore it increases the radius along that direction. Negative angles
/// reverse the taper. The neutral plane must be perpendicular to pull.
///
/// Supports planar walls and cylinders/cones parallel to pull, including
/// already tapered walls. Caps and unselected surfaces stay fixed. Rebuilds
/// their shared edges and vertices without changing topology. Collapses,
/// unsupported walls and inconsistent intersections return errors.
pub fn draft_faces(
    body: &Body,
    faces: &[FaceId],
    neutral: &Plane,
    pull: Vec3,
    angle: f64,
) -> Result<Body, DraftError> {
    if !angle.is_finite() || angle.abs() >= std::f64::consts::FRAC_PI_2 {
        return Err(DraftError::BadAngle);
    }
    let pull = pull
        .normalized()
        .filter(|_| pull.is_finite())
        .ok_or(DraftError::BadDirection)?;
    if neutral.validate().is_err() || neutral.normal.cross(pull).norm() > 1e-10 {
        return Err(DraftError::BadNeutralPlane);
    }
    if body.kind() != BodyKind::Solid {
        return Err(DraftError::Rebuild(OffsetError::NotSolid));
    }
    let selected: BTreeSet<_> = faces.iter().copied().collect();
    if let Some(&f) = selected.iter().find(|&&f| !body.contains(f)) {
        return Err(DraftError::NotAFace(f));
    }
    if angle == 0.0 || selected.is_empty() {
        return Ok(body.clone());
    }
    let mut moved = BTreeMap::new();
    for face in body.faces() {
        let unsupported = |why| DraftError::Unsupported(face, why);
        let s = body
            .face(face)
            .surface
            .and_then(|id| body.surface(id).def.as_basic())
            .ok_or(unsupported("missing surface"))?;
        if !selected.contains(&face) {
            moved.insert(face, s.clone());
            continue;
        }
        let sign = body
            .face_orientation(face)
            .ok_or(unsupported("missing orientation"))?
            .sign();
        let new = match s {
            Surface::Plane(p) => {
                let outward = p.normal * sign;
                let flat = (outward - pull * outward.dot(pull))
                    .normalized()
                    .ok_or(unsupported("a cap parallel to the neutral plane"))?;
                let tilt = outward.dot(pull).atan2(outward.dot(flat)) + angle;
                if tilt.abs() >= std::f64::consts::FRAC_PI_2 - 1e-10 {
                    return Err(unsupported("wall would turn past a cap"));
                }
                let fixed = neutral.point
                    + flat * ((p.point - neutral.point).dot(outward) / outward.dot(flat));
                let normal = (flat * tilt.cos() + pull * tilt.sin()) * sign;
                let x = pull
                    .cross(flat)
                    .normalized()
                    .ok_or(unsupported("no neutral intersection"))?;
                Surface::Plane(
                    Plane::new(fixed, normal, x)
                        .map_err(|_| unsupported("invalid drafted plane"))?,
                )
            }
            Surface::Cylinder(_) | Surface::Cone(_) => {
                let (point, axis, x, radius, slope) = match s {
                    Surface::Cylinder(c) => (c.point, c.axis, c.x_axis, c.radius, 0.0),
                    Surface::Cone(c) => (
                        c.point,
                        c.axis,
                        c.x_axis,
                        c.radius,
                        c.sin_half_angle / c.cos_half_angle,
                    ),
                    _ => unreachable!(),
                };
                if axis.cross(pull).norm() > 1e-10 {
                    return Err(unsupported("round wall axis is not parallel to pull"));
                }
                let v = (neutral.point - point).dot(pull) / axis.dot(pull);
                let fixed = point + axis * v;
                let radius = radius + v * slope;
                if radius <= body.res_linear() {
                    return Err(unsupported("neutral section reaches the axis"));
                }
                let tilt = -sign * (slope * axis.dot(pull)).atan() + angle;
                if tilt.abs() >= std::f64::consts::FRAC_PI_2 - 1e-10 {
                    return Err(unsupported("wall would turn past a cap"));
                }
                if tilt.abs() < 1e-14 {
                    Surface::Cylinder(
                        Cylinder::new(fixed, pull, radius, x)
                            .map_err(|_| unsupported("invalid drafted cylinder"))?,
                    )
                } else {
                    let axis = pull * (-sign * tilt).signum();
                    Surface::Cone(
                        Cone::new(fixed, axis, radius, tilt.abs(), x)
                            .map_err(|_| unsupported("invalid drafted cone"))?,
                    )
                }
            }
            _ => {
                return Err(unsupported(
                    "only planar and axial cylindrical/conical walls are supported",
                ))
            }
        };
        moved.insert(face, new);
    }
    rebuild_surfaces(body, moved, body.res_linear()).map_err(DraftError::Rebuild)
}
