//! Curves and surfaces for openkernel.
//!
//! Every curve and surface is parametrised as the public XT format reference
//! describes, so a parameter value means the same thing in a file and in the
//! kernel. The natural tangent of a curve is the direction of increasing
//! parameter, and the natural normal of a surface is the direction of
//! `dR/du × dR/dv`.
#![forbid(unsafe_code)]

mod bspline;
mod curve;
mod curve_window;
mod error;
mod implicit;
mod intersect;
mod intersection_curve;
mod knots;
mod nurbs_curve;
mod nurbs_surface;
mod param;
mod samples;
mod seam;
mod sp_curve;
mod surface;
mod surface_restriction;
mod touch;
mod trimmed_curve;

pub use curve::{Circle, CurveDerivs, Ellipse, Line};
pub use error::GeomError;
pub use intersect::{
    intersect_curve_surface, intersect_surfaces, projected_spline_contacts, CurveMeeting,
    IntersectError, SurfaceMeeting,
};
pub use intersection_curve::{ChartPoint, IntersectionCurve};
pub use knots::KnotVector;
pub use nurbs_curve::NurbsCurve;
pub use nurbs_surface::{NurbsDirection, NurbsSurface, SurfaceDerivs2};
pub use param::ParamRange;
pub use seam::{PatchSide, SeamDeviation};
pub use sp_curve::SpCurve;
pub use surface::{Cone, Cylinder, Plane, Sphere, SurfaceDerivs, Torus};
pub use trimmed_curve::TrimmedCurve;

use openkernel_math::{Point3, Transform, Vec3};

/// A curve in 3-space.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Curve {
    Line(Line),
    Circle(Circle),
    Ellipse(Ellipse),
    Nurbs(NurbsCurve),
    /// A branch of the intersection of two surfaces.
    Intersection(IntersectionCurve),
    /// A bounded part of another curve.
    Trimmed(TrimmedCurve),
    /// A 2D curve in the parameter space of a surface.
    Sp(SpCurve),
}

impl Curve {
    /// Checks that the definition is well formed.
    pub fn validate(&self) -> Result<(), GeomError> {
        match self {
            Curve::Line(c) => c.validate(),
            Curve::Circle(c) => c.validate(),
            Curve::Ellipse(c) => c.validate(),
            // These are checked when they are built and cannot be changed.
            Curve::Nurbs(_) | Curve::Intersection(_) | Curve::Trimmed(_) | Curve::Sp(_) => Ok(()),
        }
    }

    pub fn point(&self, t: f64) -> Point3 {
        match self {
            // The point alone costs these much less than the derivatives.
            Curve::Nurbs(c) => c.point(t),
            Curve::Intersection(c) => c.point(t),
            Curve::Trimmed(c) => c.basis().point(t),
            Curve::Sp(c) => c.point(t),
            _ => self.derivs(t).point,
        }
    }

    /// The B-curve whose knots divide the curve's parameter, if there is
    /// one: the curve itself, the 2D curve of an SP-curve, or either as
    /// the basis of a trimmed curve.
    pub fn spline(&self) -> Option<&NurbsCurve> {
        match self {
            Curve::Nurbs(nurbs) => Some(nurbs),
            Curve::Sp(sp) => Some(sp.uv_curve()),
            Curve::Trimmed(trimmed) => trimmed.basis().spline(),
            _ => None,
        }
    }

    /// The parameters between which the curve is smooth, and the period
    /// they repeat with: the knots of a B-curve, those of the 2D curve of
    /// an SP-curve, and the chart points of an intersection curve. A
    /// trimmed curve has those of its basis, period included, since it
    /// may run past the seam of a periodic basis. Empty for the curves
    /// that are smooth throughout.
    pub fn breaks(&self) -> (Vec<f64>, Option<f64>) {
        match self {
            Curve::Intersection(held) => (
                held.chart().iter().map(|c| c.t).collect(),
                held.range().period(),
            ),
            Curve::Nurbs(nurbs) => (nurbs.knots().distinct().0, nurbs.range().period()),
            Curve::Sp(sp) => (sp.uv_curve().knots().distinct().0, sp.range().period()),
            Curve::Trimmed(trimmed) => trimmed.basis().breaks(),
            _ => (Vec::new(), None),
        }
    }

    /// The breaks strictly between two parameters, in order, with those
    /// a periodic curve repeats a period on.
    pub fn breaks_within(&self, low: f64, high: f64) -> Vec<f64> {
        let (breaks, period) = self.breaks();
        let mut inside: Vec<f64> = match period {
            Some(period) if period > 0.0 => (breaks.iter())
                .flat_map(|&t| {
                    let first = t + ((low - t) / period).ceil() * period;
                    let copies = ((high - first) / period).floor().max(-1.0) as i64 + 1;
                    (0..copies.min(1 << 20)).map(move |i| first + i as f64 * period)
                })
                .collect(),
            _ => breaks,
        };
        inside.retain(|&t| t > low && t < high);
        inside.sort_by(f64::total_cmp);
        inside.dedup();
        inside
    }

    /// The point and first two derivatives at `t`.
    pub fn derivs(&self, t: f64) -> CurveDerivs {
        match self {
            Curve::Line(c) => c.derivs(t),
            Curve::Circle(c) => c.derivs(t),
            Curve::Ellipse(c) => c.derivs(t),
            Curve::Nurbs(c) => c.derivs(t),
            Curve::Intersection(c) => c.derivs(t),
            Curve::Trimmed(c) => c.derivs(t),
            Curve::Sp(c) => c.derivs(t),
        }
    }

    /// The point and first derivative at `t`, without higher derivatives
    /// where the curve representation supports first-order evaluation.
    pub fn point_and_derivative(&self, t: f64) -> (Point3, Vec3) {
        match self {
            Curve::Nurbs(c) => c.point_and_derivative(t),
            Curve::Intersection(c) => c.point_and_derivative(t),
            Curve::Trimmed(c) => c.basis().point_and_derivative(t),
            _ => {
                let d = self.derivs(t);
                (d.point, d.d1)
            }
        }
    }

    /// The first derivative at `t`. Trim and periodic parameter conventions
    /// are the same as for the full derivative evaluation.
    pub fn derivative(&self, t: f64) -> Vec3 {
        self.point_and_derivative(t).1
    }

    /// The natural unit tangent at `t`, or `None` where the first derivative vanishes.
    pub fn tangent(&self, t: f64) -> Option<Vec3> {
        self.derivative(t).normalized()
    }

    pub fn range(&self) -> ParamRange {
        match self {
            Curve::Line(_) => ParamRange::UNBOUNDED,
            Curve::Circle(_) | Curve::Ellipse(_) => curve::CLOSED_CONIC,
            Curve::Nurbs(c) => c.range(),
            Curve::Intersection(c) => c.range(),
            Curve::Trimmed(c) => c.range(),
            Curve::Sp(c) => c.range(),
        }
    }

    /// The parameter of the point of the curve nearest to `p`.
    ///
    /// Exact for lines and circles. For an ellipse it is exact when `p` is on
    /// the curve, and for a NURBS curve it is a local search from a sampled
    /// start. Periodic curves report a parameter in the base range.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        match self {
            Curve::Line(c) => c.parameter_of(p),
            Curve::Circle(c) => c.parameter_of(p),
            Curve::Ellipse(c) => c.parameter_of(p),
            Curve::Nurbs(c) => c.parameter_of(p),
            Curve::Intersection(c) => c.parameter_of(p),
            Curve::Trimmed(c) => c.parameter_of(p),
            Curve::Sp(c) => c.parameter_of(p),
        }
    }

    /// The image of the curve under a similarity transformation.
    ///
    /// The image runs the same way as the original: the image of the point
    /// at `t` is at `t` on a circle, ellipse, NURBS curve or SP-curve, and
    /// at `t · scale` on a line. A trimmed curve follows its basis curve. An intersection curve is the exception under
    /// a reflection: see [`Curve::transformed_reversed`].
    pub fn transformed(&self, t: &Transform) -> Curve {
        self.transformed_reversed(t).0
    }

    /// The image of the curve under a similarity transformation, and
    /// whether the image runs the opposite way from the images of the
    /// curve's points, which an intersection curve may under a reflection.
    pub fn transformed_reversed(&self, t: &Transform) -> (Curve, bool) {
        match self {
            Curve::Line(c) => (Curve::Line(c.transformed(t)), false),
            Curve::Circle(c) => (Curve::Circle(c.transformed(t)), false),
            Curve::Ellipse(c) => (Curve::Ellipse(c.transformed(t)), false),
            Curve::Nurbs(c) => (Curve::Nurbs(c.transformed(t)), false),
            Curve::Intersection(c) => {
                let (image, reversed) = c.transformed(t);
                (Curve::Intersection(image), reversed)
            }
            Curve::Trimmed(c) => {
                let (image, reversed) = c.transformed(t);
                (Curve::Trimmed(image), reversed)
            }
            Curve::Sp(c) => (Curve::Sp(c.transformed(t)), false),
        }
    }

    /// The distance from `p` to the curve point at [`Curve::parameter_of`].
    pub fn distance_to(&self, p: Point3) -> f64 {
        self.point(self.parameter_of(p)).distance(p)
    }
}

/// A surface in 3-space.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Surface {
    Plane(Plane),
    Cylinder(Cylinder),
    Cone(Cone),
    Sphere(Sphere),
    Torus(Torus),
    Nurbs(NurbsSurface),
}

impl Surface {
    /// Checks that the definition is well formed.
    pub fn validate(&self) -> Result<(), GeomError> {
        match self {
            Surface::Plane(s) => s.validate(),
            Surface::Cylinder(s) => s.validate(),
            Surface::Cone(s) => s.validate(),
            Surface::Sphere(s) => s.validate(),
            Surface::Torus(s) => s.validate(),
            // A NURBS surface is checked when it is built and cannot be changed.
            Surface::Nurbs(_) => Ok(()),
        }
    }

    pub fn point(&self, u: f64, v: f64) -> Point3 {
        match self {
            Surface::Nurbs(s) => s.point(u, v),
            _ => self.derivs(u, v).point,
        }
    }

    /// The point and first partial derivatives at `(u, v)`.
    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        match self {
            Surface::Plane(s) => s.derivs(u, v),
            Surface::Cylinder(s) => s.derivs(u, v),
            Surface::Cone(s) => s.derivs(u, v),
            Surface::Sphere(s) => s.derivs(u, v),
            Surface::Torus(s) => s.derivs(u, v),
            Surface::Nurbs(s) => s.derivs(u, v),
        }
    }

    /// The natural unit normal at `(u, v)`: the direction of `dR/du × dR/dv`.
    ///
    /// `None` where the surface has no normal (the apex of a cone, the points
    /// where an apple or lemon torus meets its axis) or where a NURBS
    /// parametrisation is degenerate.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        match self {
            Surface::Plane(s) => Some(s.normal),
            Surface::Cylinder(s) => Some(s.normal(u)),
            Surface::Cone(s) => s.normal(u, v),
            Surface::Sphere(s) => Some(s.normal(u, v)),
            Surface::Torus(s) => s.normal(u, v),
            Surface::Nurbs(s) => s.normal(u, v),
        }
    }

    pub fn u_range(&self) -> ParamRange {
        match self {
            Surface::Plane(_) => ParamRange::UNBOUNDED,
            Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_) | Surface::Torus(_) => {
                ParamRange::TURN
            }
            Surface::Nurbs(s) => s.u_range(),
        }
    }

    pub fn v_range(&self) -> ParamRange {
        match self {
            Surface::Plane(_) | Surface::Cylinder(_) => ParamRange::UNBOUNDED,
            Surface::Cone(s) => ParamRange::bounded(s.apex_parameter(), f64::INFINITY),
            Surface::Sphere(_) => surface::LATITUDE,
            Surface::Torus(s) => s.v_range(),
            Surface::Nurbs(s) => s.v_range(),
        }
    }

    /// The parameters of the point of the surface nearest to `p`.
    ///
    /// Exact for planes, cylinders, spheres and tori. For a cone it is exact
    /// when `p` is on the surface, and for a NURBS surface it is a local
    /// search from a sampled start. Periodic directions report a parameter in
    /// the base range.
    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        match self {
            Surface::Plane(s) => s.parameters_of(p),
            Surface::Cylinder(s) => s.parameters_of(p),
            Surface::Cone(s) => s.parameters_of(p),
            Surface::Sphere(s) => s.parameters_of(p),
            Surface::Torus(s) => s.parameters_of(p),
            Surface::Nurbs(s) => s.parameters_of(p),
        }
    }

    /// The parameters of `p` as by [`Surface::parameters_of`], for a point
    /// near one whose parameters are known, as the next point along a
    /// curve in the surface is. A NURBS surface is searched from the guess
    /// first, which is quicker than from its samples, and where `p` is at
    /// a place the surface passes twice, such as a seam, the answer is the
    /// one on the side of the guess. So it is at the point where a torus
    /// with no hole closes, which is at both ends of its tube.
    pub fn parameters_near(&self, p: Point3, guess: (f64, f64)) -> (f64, f64) {
        match self {
            Surface::Nurbs(s) => {
                (s.parameters_near(p, guess)).unwrap_or_else(|| s.parameters_of(p))
            }
            Surface::Torus(s) if s.major_radius == s.minor_radius => {
                let (u, v) = s.parameters_of(p);
                let end = std::f64::consts::PI;
                if v * guess.1 < 0.0 && end - v.abs() <= 1e-9 {
                    (u, end.copysign(guess.1))
                } else {
                    (u, v)
                }
            }
            _ => self.parameters_of(p),
        }
    }

    /// The image of the surface under a similarity transformation.
    ///
    /// The natural normal of the image is the image of the natural normal,
    /// except where [`Surface::reflection_reverses_normal`] says otherwise.
    pub fn transformed(&self, t: &Transform) -> Surface {
        match self {
            Surface::Plane(s) => Surface::Plane(s.transformed(t)),
            Surface::Cylinder(s) => Surface::Cylinder(s.transformed(t)),
            Surface::Cone(s) => Surface::Cone(s.transformed(t)),
            Surface::Sphere(s) => Surface::Sphere(s.transformed(t)),
            Surface::Torus(s) => Surface::Torus(s.transformed(t)),
            Surface::Nurbs(s) => Surface::Nurbs(s.transformed(t)),
        }
    }

    /// How the parameters of a point change under a similarity
    /// transformation: the image of the point at `(u, v)` is at
    /// `(fu · u, fv · v)` on [`Surface::transformed`], where this returns
    /// `[fu, fv]`.
    ///
    /// Parameters that are lengths grow with the scale and angles do not.
    /// Under a reflection one parameter of an analytic surface runs the
    /// other way: `v` on a plane and `u` on the others. A NURBS surface
    /// keeps its parameters.
    pub fn parameter_factors(&self, t: &Transform) -> [f64; 2] {
        let (scale, hand) = (t.scale(), t.handedness());
        match self {
            Surface::Plane(_) => [scale, hand * scale],
            Surface::Cylinder(_) | Surface::Cone(_) => [hand, scale],
            Surface::Sphere(_) | Surface::Torus(_) => [hand, 1.0],
            Surface::Nurbs(_) => [1.0, 1.0],
        }
    }

    /// Whether the image of this surface under a reflection has its natural
    /// normal opposite to the image of the natural normal.
    ///
    /// True of a NURBS surface, whose image keeps its parametrisation.
    /// False of the analytic surfaces, whose images reverse one parameter
    /// instead.
    pub fn reflection_reverses_normal(&self) -> bool {
        matches!(self, Surface::Nurbs(_))
    }

    /// The distance from `p` to the surface point at [`Surface::parameters_of`].
    pub fn distance_to(&self, p: Point3) -> f64 {
        let (u, v) = self.parameters_of(p);
        self.point(u, v).distance(p)
    }
}

macro_rules! from_variant {
    ($enum:ident: $($variant:ident($ty:ty)),+) => {
        $(impl From<$ty> for $enum {
            fn from(g: $ty) -> $enum {
                $enum::$variant(g)
            }
        })+
    };
}

from_variant!(Curve: Line(Line), Circle(Circle), Ellipse(Ellipse), Nurbs(NurbsCurve), Intersection(IntersectionCurve), Trimmed(TrimmedCurve), Sp(SpCurve));
from_variant!(Surface: Plane(Plane), Cylinder(Cylinder), Cone(Cone), Sphere(Sphere), Torus(Torus), Nurbs(NurbsSurface));
mod surface_jets;
