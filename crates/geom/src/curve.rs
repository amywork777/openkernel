//! Analytic curves, parametrised as in the XT format reference.

use crate::error::{GeomError, Result};
use crate::param::{turn_angle, ParamRange};
use openkernel_math::{tol, Point3, Transform, Vec3};

/// The position and first two derivatives of a curve at a parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveDerivs {
    pub point: Point3,
    pub d1: Vec3,
    pub d2: Vec3,
}

pub(crate) fn check_point(p: Vec3, what: &'static str) -> Result<()> {
    p.is_finite()
        .then_some(())
        .ok_or(GeomError::NotFinite(what))
}

pub(crate) fn check_unit(v: Vec3, what: &'static str) -> Result<()> {
    check_point(v, what)?;
    v.is_unit(tol::UNIT)
        .then_some(())
        .ok_or(GeomError::NotUnit(what))
}

pub(crate) fn check_perpendicular(
    a: Vec3,
    b: Vec3,
    an: &'static str,
    bn: &'static str,
) -> Result<()> {
    (a.dot(b).abs() <= tol::UNIT)
        .then_some(())
        .ok_or(GeomError::NotPerpendicular(an, bn))
}

pub(crate) fn check_positive(x: f64, what: &'static str) -> Result<()> {
    if !x.is_finite() {
        return Err(GeomError::NotFinite(what));
    }
    (x > 0.0).then_some(()).ok_or(GeomError::OutOfRange(what))
}

/// A straight line, `R(t) = point + t · direction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// A point on the line.
    pub point: Point3,
    /// The direction of the line, a unit vector.
    pub direction: Vec3,
}

impl Line {
    pub fn new(point: Point3, direction: Vec3) -> Result<Line> {
        let line = Line { point, direction };
        line.validate()?;
        Ok(line)
    }

    /// The line through `from` towards `to`, with `from` at `t = 0`.
    ///
    /// Returns `None` if the points coincide.
    pub fn through(from: Point3, to: Point3) -> Option<Line> {
        Some(Line {
            point: from,
            direction: (to - from).normalized()?,
        })
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.point, "line point")?;
        check_unit(self.direction, "line direction")
    }

    pub fn point(&self, t: f64) -> Point3 {
        self.point + self.direction * t
    }

    pub fn derivs(&self, t: f64) -> CurveDerivs {
        CurveDerivs {
            point: self.point(t),
            d1: self.direction,
            d2: Vec3::ZERO,
        }
    }

    /// The parameter of the point on the line nearest to `p`.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        (p - self.point).dot(self.direction)
    }
}

/// A circle, `R(t) = centre + r·X·cos t + r·Y·sin t` with `Y = normal × x_axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub centre: Point3,
    /// The normal of the plane of the circle, a unit vector.
    pub normal: Vec3,
    /// The X axis in the plane of the circle, a unit vector.
    pub x_axis: Vec3,
    pub radius: f64,
}

impl Circle {
    pub fn new(centre: Point3, normal: Vec3, x_axis: Vec3, radius: f64) -> Result<Circle> {
        let circle = Circle {
            centre,
            normal,
            x_axis,
            radius,
        };
        circle.validate()?;
        Ok(circle)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.centre, "circle centre")?;
        check_unit(self.normal, "circle normal")?;
        check_unit(self.x_axis, "circle x_axis")?;
        check_perpendicular(self.normal, self.x_axis, "circle normal", "circle x_axis")?;
        check_positive(self.radius, "circle radius")
    }

    pub fn y_axis(&self) -> Vec3 {
        self.normal.cross(self.x_axis)
    }

    pub fn point(&self, t: f64) -> Point3 {
        self.derivs(t).point
    }

    pub fn derivs(&self, t: f64) -> CurveDerivs {
        let (s, c) = t.sin_cos();
        let radial = (self.x_axis * c + self.y_axis() * s) * self.radius;
        let tangent = (self.y_axis() * c - self.x_axis * s) * self.radius;
        CurveDerivs {
            point: self.centre + radial,
            d1: tangent,
            d2: -radial,
        }
    }

    /// The parameter, in `[0, 2π)`, of the point on the circle nearest to `p`.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        let d = p - self.centre;
        turn_angle(d.dot(self.y_axis()), d.dot(self.x_axis))
    }
}

/// An ellipse, `R(t) = centre + a·X·cos t + b·Y·sin t` with `Y = normal × x_axis`.
///
/// `X` is the major axis, `a` the major radius and `b` the minor radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipse {
    pub centre: Point3,
    /// The normal of the plane of the ellipse, a unit vector.
    pub normal: Vec3,
    /// The major axis, a unit vector.
    pub x_axis: Vec3,
    pub major_radius: f64,
    pub minor_radius: f64,
}

impl Ellipse {
    pub fn new(
        centre: Point3,
        normal: Vec3,
        x_axis: Vec3,
        major_radius: f64,
        minor_radius: f64,
    ) -> Result<Ellipse> {
        let ellipse = Ellipse {
            centre,
            normal,
            x_axis,
            major_radius,
            minor_radius,
        };
        ellipse.validate()?;
        Ok(ellipse)
    }

    pub fn validate(&self) -> Result<()> {
        check_point(self.centre, "ellipse centre")?;
        check_unit(self.normal, "ellipse normal")?;
        check_unit(self.x_axis, "ellipse x_axis")?;
        check_perpendicular(self.normal, self.x_axis, "ellipse normal", "ellipse x_axis")?;
        check_positive(self.major_radius, "ellipse major_radius")?;
        check_positive(self.minor_radius, "ellipse minor_radius")?;
        (self.major_radius >= self.minor_radius)
            .then_some(())
            .ok_or(GeomError::OutOfRange(
                "ellipse minor_radius exceeds major_radius",
            ))
    }

    pub fn y_axis(&self) -> Vec3 {
        self.normal.cross(self.x_axis)
    }

    pub fn point(&self, t: f64) -> Point3 {
        self.derivs(t).point
    }

    pub fn derivs(&self, t: f64) -> CurveDerivs {
        let (s, c) = t.sin_cos();
        let (x, y) = (
            self.x_axis * self.major_radius,
            self.y_axis() * self.minor_radius,
        );
        let radial = x * c + y * s;
        CurveDerivs {
            point: self.centre + radial,
            d1: y * c - x * s,
            d2: -radial,
        }
    }

    /// The parameter, in `[0, 2π)`, of `p` if it lies on the ellipse.
    ///
    /// For a point off the ellipse this is the parameter of a nearby point,
    /// not necessarily the nearest one.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        let d = p - self.centre;
        turn_angle(
            d.dot(self.y_axis()) / self.minor_radius,
            d.dot(self.x_axis) / self.major_radius,
        )
    }
}

/// The parameter range shared by circles and ellipses.
pub(crate) const CLOSED_CONIC: ParamRange = ParamRange::TURN;

impl Line {
    /// The image of the line. The parameter of the image of a point is the
    /// parameter of the point times the scale.
    pub fn transformed(&self, t: &Transform) -> Line {
        let direction = t.direction(self.direction);
        Line {
            point: t.point(self.point),
            direction: direction.normalized().unwrap_or(direction),
        }
    }
}

impl Circle {
    /// The image of the circle, with the image of each point at the same
    /// parameter. Under a reflection the normal is the opposite of the
    /// image of the normal, which keeps `Y = normal × X` the image of `Y`.
    pub fn transformed(&self, t: &Transform) -> Circle {
        let (normal, x_axis) = t.axes(self.normal * t.handedness(), self.x_axis);
        Circle {
            centre: t.point(self.centre),
            normal,
            x_axis,
            radius: t.length(self.radius),
        }
    }
}

impl Ellipse {
    /// The image of the ellipse, with the image of each point at the same
    /// parameter, as for [`Circle::transformed`].
    pub fn transformed(&self, t: &Transform) -> Ellipse {
        let (normal, x_axis) = t.axes(self.normal * t.handedness(), self.x_axis);
        Ellipse {
            centre: t.point(self.centre),
            normal,
            x_axis,
            major_radius: t.length(self.major_radius),
            minor_radius: t.length(self.minor_radius),
        }
    }
}
