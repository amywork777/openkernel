//! Lofts: a solid through a run of flat sections.
//!
//! The wall is one face on a surface skinned through the sections, and the
//! two ends are flat faces in the planes of the first and last sections.

use crate::primitives::{ModelError, Solid};
use openkernel_geom::{Curve, NurbsCurve, NurbsSurface, Plane};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, Sense};
use std::f64::consts::TAU;

/// How a loft is carried from one section to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct LoftOptions {
    /// Turn the start of each section to follow the section before with the
    /// least twist. Without this each section starts where its curve does.
    pub align: bool,
    /// The degree of the wall across the sections, lowered to fit when
    /// there are few of them.
    pub degree: usize,
    /// The parameter of each section across the loft, increasing. Without
    /// them the parameters grow with the distance between the sections.
    pub parameters: Option<Vec<f64>>,
}

impl Default for LoftOptions {
    fn default() -> LoftOptions {
        LoftOptions {
            align: true,
            degree: 3,
            parameters: None,
        }
    }
}

/// A closed section as `centre + a cos t + b sin t`.
struct Section {
    centre: Point3,
    a: Vec3,
    b: Vec3,
    /// The normal of the plane of the curve as it was given.
    normal: Vec3,
    /// The x axis of the curve as it was given.
    x_axis: Vec3,
}

impl Section {
    fn of(curve: &Curve) -> Result<Section, ModelError> {
        curve.validate()?;
        match curve {
            Curve::Circle(circle) => Ok(Section {
                centre: circle.centre,
                a: circle.x_axis * circle.radius,
                b: circle.y_axis() * circle.radius,
                normal: circle.normal,
                x_axis: circle.x_axis,
            }),
            Curve::Ellipse(ellipse) => Ok(Section {
                centre: ellipse.centre,
                a: ellipse.x_axis * ellipse.major_radius,
                b: ellipse.y_axis() * ellipse.minor_radius,
                normal: ellipse.normal,
                x_axis: ellipse.x_axis,
            }),
            _ => Err(ModelError::Unsupported(
                "lofts through sections other than whole circles and ellipses",
            )),
        }
    }
}

/// The least cosine of the angle between the plane of a section and the
/// way the loft goes through it, about a twentieth of a degree.
const EDGE_ON: f64 = 1e-3;

/// A solid through `sections` in order, each a whole circle or ellipse.
///
/// The wall is one face on a rational surface: of degree two round each
/// section, periodic, and interpolated from section to section. The ends
/// are flat faces in the planes of the first and last sections, and the two
/// rims are ring edges on those two curves as they were given. There are no
/// vertices.
///
/// Every section is taken to run anticlockwise about the way the loft
/// advances through it, whichever way its curve was given: from its centre
/// towards the next centre for the first section, from the one before for
/// the last, and from the one before to the next for those between. A
/// section whose plane holds that direction is refused, as are sections
/// that would fold the wall over itself.
///
/// With [`LoftOptions::align`], each section starts at the point that best
/// follows the section before, at the angle about its centre for which the
/// two outlines agree most closely. Two ellipses a quarter turn apart then
/// make a loft without twist.
pub fn loft(sections: &[Curve], options: &LoftOptions) -> Result<Body, ModelError> {
    let count = sections.len();
    if count < 2 {
        return Err(ModelError::BadProfile("a loft needs two sections or more"));
    }
    if options.degree == 0 {
        return Err(ModelError::BadDimension("loft degree"));
    }
    let mut given = Vec::with_capacity(count);
    for curve in sections {
        given.push(Section::of(curve)?);
    }

    // Whether each curve, as given, runs anticlockwise about the advance.
    let mut forward = Vec::with_capacity(count);
    for k in 0..count {
        let from = given[k.saturating_sub(1)].centre;
        let to = given[(k + 1).min(count - 1)].centre;
        let Some(advance) = (to - from).normalized() else {
            return Err(ModelError::BadProfile(
                "the centres of the sections do not advance",
            ));
        };
        let facing = given[k].normal.dot(advance);
        if facing.abs() < EDGE_ON {
            return Err(ModelError::BadProfile(
                "a section is edge on to the way the loft goes",
            ));
        }
        forward.push(facing > 0.0);
    }

    // The half-diameters each ring is built on.
    let mut rings: Vec<(Vec3, Vec3)> = Vec::with_capacity(count);
    for (section, &forward) in given.iter().zip(&forward) {
        let (mut a, mut b) = (section.a, section.b);
        if !forward {
            b = -b;
        }
        if let Some(&(pa, pb)) = rings.last().filter(|_| options.align) {
            // `a cos θ + b sin θ` and its partner a quarter turn on are the
            // same curve started an angle θ further round. The sum of the
            // products of the matching half-diameters is greatest at this θ.
            let turn = (pa.dot(b) - pb.dot(a)).atan2(pa.dot(a) + pb.dot(b));
            let (sin, cos) = turn.sin_cos();
            (a, b) = (a * cos + b * sin, b * cos - a * sin);
        }
        rings.push((a, b));
    }
    let curves = (given.iter().zip(&rings))
        .map(|(section, &(a, b))| NurbsCurve::conic(section.centre, a, b))
        .collect::<Result<Vec<_>, _>>()?;
    let surface = NurbsSurface::skin(&curves, options.parameters.as_deref(), options.degree)?;
    if folds(&surface) {
        return Err(ModelError::BadProfile(
            "the sections fold the wall of the loft over itself",
        ));
    }
    let extremes = surface.points().to_vec();

    let mut solid = Solid::new();
    let side = solid.outward_face(surface);
    for (end, last) in [(0, false), (count - 1, true)] {
        let section = &given[end];
        // Out of the material is back along the advance at the first
        // section and on along it at the last.
        let out = if forward[end] == last {
            section.normal
        } else {
            -section.normal
        };
        let cap = solid.outward_face(Plane::new(section.centre, out, section.x_axis)?);
        let rim = solid.body.add_curve(sections[end].clone(), Sense::Positive);
        let rim = solid.body.add_edge(None, Some(rim));
        // The curve as given runs anticlockwise about its own normal, so
        // it keeps the cap on its left just when that normal points out.
        let on_cap = if forward[end] == last {
            Sense::Positive
        } else {
            Sense::Negative
        };
        solid.add_loop(cap, &[(rim, on_cap)])?;
        solid.add_loop(side, &[(rim, on_cap.flipped())])?;
    }
    solid.finish(&extremes)
}

/// Whether a surface skinned through flat rings fails, at any of a grid of
/// samples, to move on through the plane of its own ring.
///
/// Every curve of constant `v` on such a surface is a flat ring, and the
/// surface is regular with its normal pointing out of the rings just where
/// its derivative across the rings has a positive part along their normal.
fn folds(surface: &NurbsSurface) -> bool {
    const ROUND: usize = 24;
    const PER_SPAN: usize = 6;
    let (knots, _) = surface.v_knots().distinct();
    let mut stations = vec![knots[0]];
    for pair in knots.windows(2) {
        for step in 1..=PER_SPAN {
            stations.push(pair[0] + (pair[1] - pair[0]) * step as f64 / PER_SPAN as f64);
        }
    }
    stations.into_iter().any(|v| {
        // The ring's normal, from two of its tangents a quarter turn apart.
        let normal = (surface.derivs(0.0, v).du).cross(surface.derivs(TAU / 4.0, v).du);
        let scale = normal.norm();
        (0..ROUND).any(|i| {
            let derivs = surface.derivs(TAU * i as f64 / ROUND as f64, v);
            // Not less than a thousandth of a radian clear of the plane.
            let onward = derivs.dv.dot(normal);
            onward.is_nan() || onward <= 1e-3 * derivs.dv.norm() * scale
        })
    })
}
