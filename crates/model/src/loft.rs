//! Lofts: a solid through a run of flat sections.
//!
//! The wall is one face on a surface skinned through the sections, and the
//! two ends are flat faces in the planes of the first and last sections.

use crate::primitives::{ModelError, Solid};
use openkernel_geom::{Curve, NurbsCurve, NurbsSurface, Plane};
use openkernel_math::{tol, Point3, Vec3};
use openkernel_topo::{Body, Sense};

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

/// A closed flat section.
pub(crate) struct Section {
    /// The centre of a circle or ellipse, and the mean of points along a
    /// spline.
    pub(crate) centre: Point3,
    /// The normal of the plane of the curve, which the curve as it was
    /// given runs anticlockwise about.
    pub(crate) normal: Vec3,
    /// A direction in the plane: the x axis of a circle or ellipse, and
    /// from the centre to the start of a spline.
    x_axis: Vec3,
    pub(crate) shape: Shape,
}

pub(crate) enum Shape {
    /// `centre + a cos t + b sin t`.
    Conic { a: Vec3, b: Vec3 },
    /// A closed smooth spline, marked periodic.
    Spline(NurbsCurve),
}

/// How many points to each knot span a spline section is looked at by.
const PER_SPAN: usize = 8;

impl Section {
    pub(crate) fn of(curve: &Curve) -> Result<Section, ModelError> {
        curve.validate()?;
        match curve {
            Curve::Circle(circle) => Ok(Section {
                centre: circle.centre,
                normal: circle.normal,
                x_axis: circle.x_axis,
                shape: Shape::Conic {
                    a: circle.x_axis * circle.radius,
                    b: circle.y_axis() * circle.radius,
                },
            }),
            Curve::Ellipse(ellipse) => Ok(Section {
                centre: ellipse.centre,
                normal: ellipse.normal,
                x_axis: ellipse.x_axis,
                shape: Shape::Conic {
                    a: ellipse.x_axis * ellipse.major_radius,
                    b: ellipse.y_axis() * ellipse.minor_radius,
                },
            }),
            Curve::Nurbs(spline) => Section::of_spline(spline),
            _ => Err(ModelError::Unsupported(
                "lofts through sections other than whole circles, ellipses and closed splines",
            )),
        }
    }

    fn of_spline(spline: &NurbsCurve) -> Result<Section, ModelError> {
        if !spline.is_closed() {
            return Err(ModelError::BadProfile("a section of a loft is not closed"));
        }
        // Smooth where it closes and at every knot: the tangent keeps its
        // direction across each.
        let (knots, _) = spline.knots().distinct();
        let domain = spline.domain();
        let knots: Vec<f64> = (knots.into_iter())
            .filter(|&k| k >= domain.low && k <= domain.high)
            .collect();
        let span = domain.high - domain.low;
        let tangent = |t: f64| spline.derivs(t).d1.normalized();
        let turns = |before: f64, after: f64| match (tangent(before), tangent(after)) {
            (Some(a), Some(b)) => a.cross(b).norm() > 1e-6 || a.dot(b) < 0.0,
            _ => true,
        };
        let step = 1e-9 * span;
        let cornered = turns(domain.high - step, domain.low + step)
            || (knots.iter())
                .filter(|&&k| k > domain.low && k < domain.high)
                .any(|&k| turns(k - step, k + step));
        if cornered {
            return Err(ModelError::Unsupported(
                "lofts through spline sections with corners",
            ));
        }
        // Points along it, the last short of the start.
        let mut points = Vec::with_capacity(PER_SPAN * knots.len());
        for pair in knots.windows(2) {
            for step in 0..PER_SPAN {
                let t = pair[0] + (pair[1] - pair[0]) * step as f64 / PER_SPAN as f64;
                points.push(spline.point(t));
            }
        }
        let centre = points.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / points.len() as f64;
        // Twice the area the points go round, as a vector along the
        // normal they go anticlockwise about.
        let mut area = Vec3::ZERO;
        for (k, &p) in points.iter().enumerate() {
            let next = points[(k + 1) % points.len()];
            area += (p - centre).cross(next - centre);
        }
        let size = (points.iter())
            .map(|p| p.distance(centre))
            .fold(0.0, f64::max);
        let Some(normal) = area
            .normalized()
            .filter(|_| area.norm() > 1e-9 * size * size)
        else {
            return Err(ModelError::BadProfile(
                "a section of a loft encloses no area",
            ));
        };
        let flat = tol::LINEAR.max(1e-9 * size);
        if (spline.points().iter()).any(|&p| (p - centre).dot(normal).abs() > flat) {
            return Err(ModelError::Unsupported(
                "lofts through sections that are not flat",
            ));
        }
        let out = points[0] - centre;
        let x_axis =
            (out - normal * out.dot(normal))
                .normalized()
                .ok_or(ModelError::BadProfile(
                    "a section of a loft starts at its centre",
                ))?;
        Ok(Section {
            centre,
            normal,
            x_axis,
            shape: Shape::Spline(spline.clone().with_periodic(true)?),
        })
    }
}

/// The least cosine of the angle between the plane of a section and the
/// way the loft goes through it, about a twentieth of a degree.
const EDGE_ON: f64 = 1e-3;

/// A solid through `sections` in order, each a whole circle, a whole
/// ellipse or a closed flat spline that is smooth all the way round and
/// does not cross itself.
///
/// The wall is one face on a spline surface, periodic round the sections
/// and interpolated from section to section. Through circles and ellipses
/// alone it is of degree two round each section. With a spline among the
/// sections, they are all raised to the highest degree among them and
/// given each other's knots ([`NurbsCurve::made_alike`]), a circle or
/// ellipse among them being written with degree four so that the wall
/// has no crease ([`NurbsCurve::smooth_conic`]), and a point of
/// one section is joined to the point of the next at the same fraction of
/// the way along its parameter range. The ends are flat faces in the
/// planes of the first and last sections, and the two rims are ring edges
/// on those two curves as they were given. There are no vertices.
///
/// Every section is taken to run anticlockwise about the way the loft
/// advances through it, whichever way its curve was given: from its centre
/// towards the next centre for the first section, from the one before for
/// the last, and from the one before to the next for those between. A
/// section whose plane holds that direction is refused, as are sections
/// that would fold the wall over itself.
///
/// With [`LoftOptions::align`], each circle or ellipse starts at the point
/// that best follows the section before, at the angle about its centre
/// for which the two outlines agree most closely. Two ellipses a quarter
/// turn apart then make a loft without twist. A spline always starts
/// where its curve does, and a circle or ellipse beside one is turned to
/// start in the direction the spline starts in from its centre.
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

    // Each section as the ring the wall goes through: run anticlockwise
    // about the advance, and a circle or ellipse turned to follow its
    // neighbour. The first spline, if there is one, is where the turning
    // starts from, forwards and backwards.
    let from = (given.iter())
        .position(|section| matches!(section.shape, Shape::Spline(_)))
        .unwrap_or(0);
    let order = (from..count)
        .map(|k| (k, k.checked_sub(1).filter(|_| k > from)))
        .chain((0..from).rev().map(|k| (k, Some(k + 1))));
    let mut rings: Vec<Option<Ring>> = (0..count).map(|_| None).collect();
    for (k, beside) in order {
        let section = &given[k];
        let ring = match &section.shape {
            Shape::Spline(spline) if forward[k] => Ring::Spline(spline.clone()),
            Shape::Spline(spline) => Ring::Spline(spline.reversed()),
            Shape::Conic { a, b } => {
                let (mut a, mut b) = (*a, if forward[k] { *b } else { -*b });
                let beside = beside.and_then(|at| rings[at].as_ref().map(|ring| (at, ring)));
                // `a cos θ + b sin θ` and its partner a quarter turn on
                // are the same curve started an angle θ further round.
                let turn = match beside.filter(|_| options.align) {
                    // The sum of the products of the matching
                    // half-diameters is greatest at this θ.
                    Some((_, &Ring::Conic(pa, pb))) => {
                        Some((pa.dot(b) - pb.dot(a)).atan2(pa.dot(a) + pb.dot(b)))
                    }
                    // The start points the way the spline's start does.
                    Some((at, Ring::Spline(spline))) => {
                        let start = spline.point(spline.domain().low) - given[at].centre;
                        Some(
                            (start.dot(b) / b.norm_squared())
                                .atan2(start.dot(a) / a.norm_squared()),
                        )
                    }
                    None => None,
                };
                if let Some(turn) = turn {
                    let (sin, cos) = turn.sin_cos();
                    (a, b) = (a * cos + b * sin, b * cos - a * sin);
                }
                Ring::Conic(a, b)
            }
        };
        rings[k] = Some(ring);
    }
    // Beside a spline, a circle or ellipse is written with weights that
    // join smoothly: the quadratic form would crease the wall at its
    // quarter turns, where the slopes of its weights jump.
    let mixed = given
        .iter()
        .any(|section| matches!(section.shape, Shape::Spline(_)));
    let mut curves = Vec::with_capacity(count);
    for (section, ring) in given.iter().zip(rings) {
        curves.push(match ring {
            Some(Ring::Conic(a, b)) if mixed => NurbsCurve::smooth_conic(section.centre, a, b)?,
            Some(Ring::Conic(a, b)) => NurbsCurve::conic(section.centre, a, b)?,
            Some(Ring::Spline(spline)) => spline,
            None => return Err(ModelError::BadProfile("a loft needs two sections or more")),
        });
    }
    if mixed {
        curves = NurbsCurve::made_alike(&curves)?;
    }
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
        // A spline is marked as closing on itself, as a ring edge's curve must.
        let rim = match &section.shape {
            Shape::Spline(spline) => Curve::Nurbs(spline.clone()),
            Shape::Conic { .. } => sections[end].clone(),
        };
        let rim = solid.body.add_curve(rim, Sense::Positive);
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

/// A section made ready for the wall.
enum Ring {
    /// The half-diameters a circle or ellipse is built on.
    Conic(Vec3, Vec3),
    Spline(NurbsCurve),
}

/// Whether a surface skinned through flat rings fails, at any of a grid of
/// samples, to move on through the plane of its own ring.
///
/// A curve of constant `v` on such a surface is a ring, flat or nearly,
/// and the surface is regular with its normal pointing out of the rings
/// just where its derivative across the rings has a positive part along
/// the normal the ring goes anticlockwise about.
fn folds(surface: &NurbsSurface) -> bool {
    const ACROSS: usize = 6;
    let stations = |knots: Vec<f64>, each: usize, last: bool| {
        let mut stations = Vec::with_capacity(each * knots.len());
        for pair in knots.windows(2) {
            for step in 0..each {
                stations.push(pair[0] + (pair[1] - pair[0]) * step as f64 / each as f64);
            }
        }
        stations.extend(knots.last().filter(|_| last));
        stations
    };
    // Round a ring: the quarters of a circle or ellipse are a span each,
    // and a spline has spans of its own.
    let round = stations(surface.u_knots().distinct().0, PER_SPAN, false);
    stations(surface.v_knots().distinct().0, ACROSS, true)
        .into_iter()
        .any(|v| {
            let at: Vec<_> = round.iter().map(|&u| surface.derivs(u, v)).collect();
            let middle = at.iter().fold(Vec3::ZERO, |sum, d| sum + d.point) / at.len() as f64;
            let mut normal = Vec3::ZERO;
            for (k, d) in at.iter().enumerate() {
                let next = at[(k + 1) % at.len()].point;
                normal += (d.point - middle).cross(next - middle);
            }
            let scale = normal.norm();
            at.iter().any(|derivs| {
                // Not less than a thousandth of a radian clear of the plane.
                let onward = derivs.dv.dot(normal);
                onward.is_nan() || onward <= 1e-3 * derivs.dv.norm() * scale
            })
        })
}
