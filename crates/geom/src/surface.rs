//! Analytic surfaces, parametrised as in the XT format reference.
//!
//! The natural normal of a surface is the direction of `dR/du × dR/dv`. With
//! these parametrisations it points away from the axis of a cylinder, away
//! from the centre of a sphere, out of the tube of a torus, and towards the
//! axis of a cone.

use crate::curve::{check_perpendicular, check_point, check_positive, check_unit};
use crate::error::{GeomError, Result};
use crate::param::{turn_angle, ParamRange};
use openkernel_math::{tol, Point3, Transform, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The position and first partial derivatives of a surface at a parameter pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceDerivs {
    pub point: Point3,
    pub du: Vec3,
    pub dv: Vec3,
}

/// The unit radial direction `X cos u + Y sin u` and the unit tangential
/// direction `Y cos u − X sin u` of a surface of revolution with the given
/// axis and x axis, where `Y = axis × x_axis`.
fn radial_frame(axis: Vec3, x_axis: Vec3, u: f64) -> (Vec3, Vec3) {
    let y_axis = axis.cross(x_axis);
    let (s, c) = u.sin_cos();
    (x_axis * c + y_axis * s, y_axis * c - x_axis * s)
}

/// The angle about `axis`, from `x_axis`, of the offset `d`, in `[0, 2π)`.
fn angle_about(axis: Vec3, x_axis: Vec3, d: Vec3) -> f64 {
    turn_angle(d.dot(axis.cross(x_axis)), d.dot(x_axis))
}

/// A plane, `R(u, v) = point + u·X + v·Y` with `Y = normal × x_axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    /// A point on the plane.
    pub point: Point3,
    /// The normal of the plane, a unit vector.
    pub normal: Vec3,
    /// The X axis of the plane, a unit vector.
    pub x_axis: Vec3,
}

impl Plane {
    pub fn new(point: Point3, normal: Vec3, x_axis: Vec3) -> Result<Plane> {
        let plane = Plane {
            point,
            normal,
            x_axis,
        };
        plane.validate()?;
        Ok(plane)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.point, "plane point")?;
        check_unit(self.normal, "plane normal")?;
        check_unit(self.x_axis, "plane x_axis")?;
        check_perpendicular(self.normal, self.x_axis, "plane normal", "plane x_axis")
    }

    pub fn y_axis(&self) -> Vec3 {
        self.normal.cross(self.x_axis)
    }

    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        let (x, y) = (self.x_axis, self.y_axis());
        SurfaceDerivs {
            point: self.point + x * u + y * v,
            du: x,
            dv: y,
        }
    }

    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        let d = p - self.point;
        (d.dot(self.x_axis), d.dot(self.y_axis()))
    }
}

/// A cylinder, `R(u, v) = point + r·X·cos u + r·Y·sin u + v·A` with `Y = axis × x_axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    /// A point on the axis.
    pub point: Point3,
    /// The direction of the axis, a unit vector.
    pub axis: Vec3,
    pub radius: f64,
    /// The X axis, a unit vector perpendicular to the axis.
    pub x_axis: Vec3,
}

impl Cylinder {
    pub fn new(point: Point3, axis: Vec3, radius: f64, x_axis: Vec3) -> Result<Cylinder> {
        let cylinder = Cylinder {
            point,
            axis,
            radius,
            x_axis,
        };
        cylinder.validate()?;
        Ok(cylinder)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.point, "cylinder point")?;
        check_unit(self.axis, "cylinder axis")?;
        check_unit(self.x_axis, "cylinder x_axis")?;
        check_perpendicular(self.axis, self.x_axis, "cylinder axis", "cylinder x_axis")?;
        check_positive(self.radius, "cylinder radius")
    }

    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        let (radial, tangential) = radial_frame(self.axis, self.x_axis, u);
        SurfaceDerivs {
            point: self.point + radial * self.radius + self.axis * v,
            du: tangential * self.radius,
            dv: self.axis,
        }
    }

    pub fn normal(&self, u: f64) -> Vec3 {
        radial_frame(self.axis, self.x_axis, u).0
    }

    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        let d = p - self.point;
        (angle_about(self.axis, self.x_axis, d), d.dot(self.axis))
    }
}

/// Half of a cone, `R(u, v) = point + v·A + (X cos u + Y sin u)(r + v·tan a)`
/// with `Y = axis × x_axis` and `a` the half angle.
///
/// The axis points from the apex into the half of the cone in use: the
/// radius grows as `v` grows and the surface moves along the axis. The apex
/// is at `v = −r / tan a`, behind `point`. The natural normal points away
/// from the axis, as a cylinder's does.
///
/// The public XT reference prints `point − v·A`. Files written by
/// Parasolid do not follow that: see `ARCHITECTURE.md`, section 8.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// A point on the axis.
    pub point: Point3,
    /// The direction of the axis, a unit vector.
    pub axis: Vec3,
    /// The radius of the cone at `point`.
    pub radius: f64,
    pub sin_half_angle: f64,
    pub cos_half_angle: f64,
    /// The X axis, a unit vector perpendicular to the axis.
    pub x_axis: Vec3,
}

impl Cone {
    pub fn new(
        point: Point3,
        axis: Vec3,
        radius: f64,
        half_angle: f64,
        x_axis: Vec3,
    ) -> Result<Cone> {
        let (sin_half_angle, cos_half_angle) = half_angle.sin_cos();
        let cone = Cone {
            point,
            axis,
            radius,
            sin_half_angle,
            cos_half_angle,
            x_axis,
        };
        cone.validate()?;
        Ok(cone)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.point, "cone point")?;
        check_unit(self.axis, "cone axis")?;
        check_unit(self.x_axis, "cone x_axis")?;
        check_perpendicular(self.axis, self.x_axis, "cone axis", "cone x_axis")?;
        if !self.radius.is_finite() {
            return Err(GeomError::NotFinite("cone radius"));
        }
        if self.radius < 0.0 {
            return Err(GeomError::OutOfRange("cone radius"));
        }
        let (s, c) = (self.sin_half_angle, self.cos_half_angle);
        if !(s.is_finite() && c.is_finite()) {
            return Err(GeomError::NotFinite("cone half angle"));
        }
        if (s * s + c * c - 1.0).abs() > tol::UNIT || s <= 0.0 || c <= 0.0 {
            return Err(GeomError::OutOfRange("cone half angle"));
        }
        Ok(())
    }

    fn tan_half_angle(&self) -> f64 {
        self.sin_half_angle / self.cos_half_angle
    }

    /// The value of `v` at the apex.
    pub fn apex_parameter(&self) -> f64 {
        -self.radius / self.tan_half_angle()
    }

    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        let (radial, tangential) = radial_frame(self.axis, self.x_axis, u);
        let tan = self.tan_half_angle();
        let rho = self.radius + v * tan;
        SurfaceDerivs {
            point: self.point + self.axis * v + radial * rho,
            du: tangential * rho,
            dv: radial * tan + self.axis,
        }
    }

    /// The natural unit normal, or `None` at the apex.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let rho = self.radius + v * self.tan_half_angle();
        if rho.abs() <= tol::LINEAR {
            return None;
        }
        let radial = radial_frame(self.axis, self.x_axis, u).0;
        let outward = radial * self.cos_half_angle - self.axis * self.sin_half_angle;
        Some(if rho > 0.0 { outward } else { -outward })
    }

    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        let d = p - self.point;
        (angle_about(self.axis, self.x_axis, d), d.dot(self.axis))
    }

    /// The normal foot on the regular positive half of this cone.
    /// Unlike chart inversion, an off-surface normal foot changes height.
    /// The caller must keep the contact clear of the apex.
    pub fn normal_foot_parameters(&self, p: Point3) -> (f64, f64) {
        let d = p - self.point;
        let along = d.dot(self.axis);
        let radial = (d - self.axis * along).norm();
        // A cone's normal has an axial component, so projecting a rolling
        // centre cannot use the axial-coordinate-preserving chart inverse.
        let distance = (radial - self.radius) * self.cos_half_angle - along * self.sin_half_angle;
        (
            angle_about(self.axis, self.x_axis, d),
            along + distance * self.sin_half_angle,
        )
    }
}

/// A sphere, `R(u, v) = centre + (X cos u + Y sin u)·r·cos v + r·A·sin v`
/// with `Y = axis × x_axis`.
///
/// `u` is longitude in `[0, 2π)` and `v` is latitude in `[−π/2, π/2]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub centre: Point3,
    pub radius: f64,
    /// The A axis through the poles, a unit vector.
    pub axis: Vec3,
    /// The X axis, a unit vector perpendicular to the axis.
    pub x_axis: Vec3,
}

impl Sphere {
    pub fn new(centre: Point3, radius: f64, axis: Vec3, x_axis: Vec3) -> Result<Sphere> {
        let sphere = Sphere {
            centre,
            radius,
            axis,
            x_axis,
        };
        sphere.validate()?;
        Ok(sphere)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.centre, "sphere centre")?;
        check_unit(self.axis, "sphere axis")?;
        check_unit(self.x_axis, "sphere x_axis")?;
        check_perpendicular(self.axis, self.x_axis, "sphere axis", "sphere x_axis")?;
        check_positive(self.radius, "sphere radius")
    }

    /// Choose a pole away from complete circular trims. Parallel rims
    /// become latitudes. For two tilted rims, try placing opposite
    /// poles inside the two small caps, independent of edge sense.
    /// Return None when retaining the existing frame.
    pub fn frame_for_rims(&self, rims: &[&crate::Circle]) -> Option<Self> {
        let (&first, rest) = rims.split_first()?;
        let (axis, x) = if rest
            .iter()
            .all(|c| first.normal.cross(c.normal).norm() <= 1e-12)
        {
            (first.normal, first.x_axis)
        } else {
            let &[other] = rest else { return None };
            let cap = |c: &crate::Circle| {
                let h = (c.centre - self.centre).dot(c.normal);
                (c.normal * h.signum(), c.radius.atan2(h.abs()))
            };
            let (a, alpha) = cap(first);
            let (b, beta) = cap(other);
            // Walk from a towards -b to equalize the angular clearances
            // alpha-t and beta-(angle-t). Stop at the smaller cap centre
            // when one cap lies inside the reflection of the other.
            let cross = a.cross(-b);
            let angle = cross.norm().atan2(a.dot(-b));
            if angle >= alpha + beta {
                return None;
            }
            let x = cross.normalized()?;
            let t = (0.5 * (angle + alpha - beta)).clamp(0., angle);
            let axis = (a * t.cos() + x.cross(a) * t.sin()).normalized()?;
            (axis, x)
        };
        if self.axis.cross(axis).norm() <= 1e-12 {
            return None;
        }
        Self::new(self.centre, self.radius, axis, x).ok()
    }

    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        let (radial, tangential) = radial_frame(self.axis, self.x_axis, u);
        let (sv, cv) = v.sin_cos();
        SurfaceDerivs {
            point: self.centre + (radial * cv + self.axis * sv) * self.radius,
            du: tangential * (self.radius * cv),
            dv: (self.axis * cv - radial * sv) * self.radius,
        }
    }

    /// The natural unit normal. Defined everywhere, including the poles.
    pub fn normal(&self, u: f64, v: f64) -> Vec3 {
        let radial = radial_frame(self.axis, self.x_axis, u).0;
        let (sv, cv) = v.sin_cos();
        radial * cv + self.axis * sv
    }

    /// The parameters of the point on the sphere nearest to `p`.
    ///
    /// At a pole, and at the centre, the longitude is reported as zero.
    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        let d = p - self.centre;
        let height = d.dot(self.axis);
        let planar = (d - self.axis * height).norm();
        (angle_about(self.axis, self.x_axis, d), height.atan2(planar))
    }
}

/// A torus, `R(u, v) = centre + (X cos u + Y sin u)(a + b·cos v) + b·A·sin v`
/// with `Y = axis × x_axis`, major radius `a` and minor radius `b`.
///
/// A doughnut has `a > b`. An apple (`0 < a <= b`) is the outer part of a
/// self-intersecting torus and a lemon (`a < 0`, `|a| < b`) is the inner part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torus {
    pub centre: Point3,
    /// The axis of revolution, a unit vector.
    pub axis: Vec3,
    pub major_radius: f64,
    pub minor_radius: f64,
    /// The X axis, a unit vector perpendicular to the axis.
    pub x_axis: Vec3,
}

impl Torus {
    pub fn new(
        centre: Point3,
        axis: Vec3,
        major_radius: f64,
        minor_radius: f64,
        x_axis: Vec3,
    ) -> Result<Torus> {
        let torus = Torus {
            centre,
            axis,
            major_radius,
            minor_radius,
            x_axis,
        };
        torus.validate()?;
        Ok(torus)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.centre, "torus centre")?;
        check_unit(self.axis, "torus axis")?;
        check_unit(self.x_axis, "torus x_axis")?;
        check_perpendicular(self.axis, self.x_axis, "torus axis", "torus x_axis")?;
        check_positive(self.minor_radius, "torus minor_radius")?;
        let a = self.major_radius;
        if !a.is_finite() {
            return Err(GeomError::NotFinite("torus major_radius"));
        }
        // a = 0 is a sphere, and a lemon needs |a| < b.
        if a == 0.0 || a <= -self.minor_radius {
            return Err(GeomError::OutOfRange("torus major_radius"));
        }
        Ok(())
    }

    /// The range of `v`: a full turn for a doughnut, and the part of the tube
    /// circle on the kept side of the axis for an apple or a lemon.
    pub fn v_range(&self) -> ParamRange {
        if self.major_radius > self.minor_radius {
            ParamRange::TURN
        } else {
            let limit = (-self.major_radius / self.minor_radius)
                .clamp(-1.0, 1.0)
                .acos();
            ParamRange::bounded(-limit, limit)
        }
    }

    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        let (radial, tangential) = radial_frame(self.axis, self.x_axis, u);
        let (sv, cv) = v.sin_cos();
        let rho = self.major_radius + self.minor_radius * cv;
        SurfaceDerivs {
            point: self.centre + radial * rho + self.axis * (self.minor_radius * sv),
            du: tangential * rho,
            dv: (self.axis * cv - radial * sv) * self.minor_radius,
        }
    }

    /// The natural unit normal, or `None` where the surface meets the axis.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let (sv, cv) = v.sin_cos();
        let rho = self.major_radius + self.minor_radius * cv;
        if rho.abs() <= tol::LINEAR {
            return None;
        }
        let radial = radial_frame(self.axis, self.x_axis, u).0;
        let out_of_tube = radial * cv + self.axis * sv;
        Some(if rho > 0.0 { out_of_tube } else { -out_of_tube })
    }

    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        let d = p - self.centre;
        let height = d.dot(self.axis);
        let planar = (d - self.axis * height).norm();
        let across = planar - self.major_radius;
        let v = if self.v_range().periodic {
            turn_angle(height, across)
        } else {
            height.atan2(across)
        };
        (angle_about(self.axis, self.x_axis, d), v)
    }
}

/// The latitude range of a sphere.
pub(crate) const LATITUDE: ParamRange = ParamRange::bounded(-FRAC_PI_2, FRAC_PI_2);

// Images under a similarity transformation. The axis and X axis of each
// surface are carried over as they are, so the natural normal of the image
// is the image of the natural normal, reflection or not. Under a reflection
// `Y = axis × X` becomes the opposite of the image of `Y`, so one parameter
// of the image runs the other way: `v` on a plane, `u` on the others.

impl Plane {
    /// The image of the plane. See the note on reflections above.
    pub fn transformed(&self, t: &Transform) -> Plane {
        let (normal, x_axis) = t.axes(self.normal, self.x_axis);
        Plane {
            point: t.point(self.point),
            normal,
            x_axis,
        }
    }
}

impl Cylinder {
    /// The image of the cylinder. See the note on reflections above.
    pub fn transformed(&self, t: &Transform) -> Cylinder {
        let (axis, x_axis) = t.axes(self.axis, self.x_axis);
        Cylinder {
            point: t.point(self.point),
            axis,
            radius: t.length(self.radius),
            x_axis,
        }
    }
}

impl Cone {
    /// The image of the cone. See the note on reflections above.
    pub fn transformed(&self, t: &Transform) -> Cone {
        let (axis, x_axis) = t.axes(self.axis, self.x_axis);
        Cone {
            point: t.point(self.point),
            axis,
            radius: t.length(self.radius),
            x_axis,
            ..*self
        }
    }
}

impl Sphere {
    /// The image of the sphere. See the note on reflections above.
    pub fn transformed(&self, t: &Transform) -> Sphere {
        let (axis, x_axis) = t.axes(self.axis, self.x_axis);
        Sphere {
            centre: t.point(self.centre),
            radius: t.length(self.radius),
            axis,
            x_axis,
        }
    }
}

impl Torus {
    /// The image of the torus. See the note on reflections above.
    pub fn transformed(&self, t: &Transform) -> Torus {
        let (axis, x_axis) = t.axes(self.axis, self.x_axis);
        Torus {
            centre: t.point(self.centre),
            axis,
            major_radius: t.length(self.major_radius),
            minor_radius: t.length(self.minor_radius),
            x_axis,
        }
    }
}
