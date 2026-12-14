use crate::{tol, Point3, Vec3};
use std::fmt;

/// A right-handed orthonormal coordinate frame: an origin, a z axis and an x
/// axis. The y axis is `z × x`.
///
/// This is the axis convention of the analytic geometry in the XT format,
/// where every circle, cylinder, sphere and so on stores an axis (or normal)
/// and an x axis, and derives y as their cross product.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    origin: Point3,
    z: Vec3,
    x: Vec3,
}

/// Why a frame could not be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// An axis is not of unit length.
    NotUnit,
    /// The z and x axes are not perpendicular.
    NotPerpendicular,
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::NotUnit => write!(f, "frame axis is not a unit vector"),
            FrameError::NotPerpendicular => write!(f, "frame axes are not perpendicular"),
        }
    }
}

impl std::error::Error for FrameError {}

impl Frame {
    /// The world frame: origin at zero, z along Z, x along X.
    pub const fn world() -> Frame {
        Frame {
            origin: Vec3::ZERO,
            z: Vec3::Z,
            x: Vec3::X,
        }
    }

    /// A frame from an origin, a unit z axis and a unit x axis perpendicular to it.
    pub fn new(origin: Point3, z: Vec3, x: Vec3) -> Result<Frame, FrameError> {
        check_axes(z, x)?;
        Ok(Frame { origin, z, x })
    }

    /// A frame with the given origin and z direction and an arbitrary x axis.
    ///
    /// Returns `None` if `z` has no direction.
    pub fn from_z(origin: Point3, z: Vec3) -> Option<Frame> {
        let z = z.normalized()?;
        let x = z.any_perpendicular()?;
        Some(Frame { origin, z, x })
    }

    /// The world frame moved to `origin`.
    pub fn at(origin: Point3) -> Frame {
        Frame {
            origin,
            ..Frame::world()
        }
    }

    pub fn origin(&self) -> Point3 {
        self.origin
    }

    pub fn x(&self) -> Vec3 {
        self.x
    }

    pub fn y(&self) -> Vec3 {
        self.z.cross(self.x)
    }

    pub fn z(&self) -> Vec3 {
        self.z
    }

    /// The world position of the point with coordinates `(x, y, z)` in this frame.
    pub fn point(&self, x: f64, y: f64, z: f64) -> Point3 {
        self.origin + self.vector(x, y, z)
    }

    /// The world vector with components `(x, y, z)` in this frame.
    pub fn vector(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.x * x + self.y() * y + self.z * z
    }

    /// The coordinates of world point `p` in this frame.
    pub fn local(&self, p: Point3) -> Vec3 {
        let d = p - self.origin;
        Vec3::new(d.dot(self.x), d.dot(self.y()), d.dot(self.z))
    }
}

/// Checks that `z` and `x` are unit vectors and perpendicular, to [`tol::UNIT`].
pub(crate) fn check_axes(z: Vec3, x: Vec3) -> Result<(), FrameError> {
    if !z.is_unit(tol::UNIT) || !x.is_unit(tol::UNIT) {
        return Err(FrameError::NotUnit);
    }
    if z.dot(x).abs() > tol::UNIT {
        return Err(FrameError::NotPerpendicular);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_frame_is_right_handed() {
        let f = Frame::world();
        assert_eq!(f.y(), Vec3::Y);
        assert_eq!(f.point(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn rejects_bad_axes() {
        assert_eq!(
            Frame::new(Vec3::ZERO, Vec3::Z * 2.0, Vec3::X),
            Err(FrameError::NotUnit)
        );
        assert_eq!(
            Frame::new(Vec3::ZERO, Vec3::Z, Vec3::Z),
            Err(FrameError::NotPerpendicular)
        );
    }

    #[test]
    fn local_inverts_point() {
        let f = Frame::from_z(Vec3::new(1.0, -2.0, 0.5), Vec3::new(1.0, 1.0, 1.0)).unwrap();
        let p = f.point(0.3, -0.7, 2.0);
        let l = f.local(p);
        assert!((l - Vec3::new(0.3, -0.7, 2.0)).norm() < 1e-14);
    }
}
