//! Sections of blends that are not arcs of circles.
//!
//! A blend with a section of its own is made as a chamfer is
//! (`chamfer.rs`): it meets each face along a line a given distance from
//! the edge, and its tool is the material between the edge and the new
//! face. Only the side of the tool's outline that joins the two faces
//! differs, a curve where a chamfer has a straight line. This module makes
//! that curve in the plane across the edge.

use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::{Point3, Vec3};

/// Sines of angles below this are zero.
const FLAT: f64 = 1e-9;

/// The shape of a blend across its edge, between the two lines along
/// which it meets the faces.
///
/// Every shape leaves each face along the face, so the blend is tangent
/// to both. The corner of a section is the point where the two faces'
/// tangents at those lines cross: the edge itself between flat faces.
#[derive(Clone, Debug, PartialEq)]
pub enum BlendSection {
    /// A conic. Half way along, it crosses the line from the middle of
    /// the chord between its ends to the corner, `rho` of the way there:
    /// a parabola at one half, part of an ellipse below that and of a
    /// hyperbola above. `rho` lies strictly between nought and one.
    Conic { rho: f64 },
    /// The conic that is an arc of a circle when it meets both faces
    /// equally far from the corner, and the arc of an ellipse that is
    /// that circle stretched when it does not: a quarter of an ellipse
    /// between faces at a right angle.
    Elliptic,
    /// A quartic that leaves each face with the face's own curvature, so
    /// that the blend carries each face on without a jump in curvature:
    /// it sets off straight from a flat face, and turns most in the
    /// middle.
    Curvature,
    /// A Bézier curve given by its control points, and weights if it is
    /// rational, in the frame of the corner: `[1, 0]` is the end on the
    /// face named with the edge, `[0, 1]` the end on the other and
    /// `[0, 0]` the corner. The curve runs from the first to the second, and no
    /// control point may lie outside the triangle of those three. The
    /// curve is taken as given: it is tangent to a face only if its
    /// control points make it so.
    Bezier {
        points: Vec<[f64; 2]>,
        weights: Option<Vec<f64>>,
    },
}

/// Where a section meets the two faces, in the plane across the edge.
pub(crate) struct Ends {
    /// The section's end on each face.
    pub(crate) at: [Point3; 2],
    /// The way along each face, in the plane, from the edge and on past
    /// the section's end, a unit vector there.
    pub(crate) leaving: [Vec3; 2],
    /// The curvature of each face's outline in the plane at the
    /// section's end: towards its centre of curvature, as long as one
    /// over its radius, and nothing for a flat face.
    pub(crate) curvature: [Vec3; 2],
}

impl Ends {
    /// The corner, and how far it is back from each end.
    fn corner(&self) -> Option<(Point3, [f64; 2])> {
        let [first, second] = self.leaving;
        let across = first.cross(second);
        let size = across.dot(across);
        if size.sqrt() <= FLAT {
            return None;
        }
        // at[0] − s first = at[1] − t second, crossed with each tangent.
        let apart = self.at[0] - self.at[1];
        let s = apart.cross(second).dot(across) / size;
        let t = apart.cross(first).dot(across) / size;
        (s > 0.0 && t > 0.0).then(|| (self.at[0] - first * s, [s, t]))
    }
}

impl BlendSection {
    /// Whether the section is one that can be made at all.
    pub(crate) fn sound(&self) -> bool {
        match self {
            BlendSection::Conic { rho } => rho.is_finite() && *rho > 0.0 && *rho < 1.0,
            BlendSection::Elliptic | BlendSection::Curvature => true,
            BlendSection::Bezier { points, weights } => {
                let inside = |p: &[f64; 2]| {
                    p.iter().all(|c| c.is_finite() && *c >= -FLAT) && p[0] + p[1] <= 1.0 + FLAT
                };
                let ends = |p: &[f64; 2], q: [f64; 2]| {
                    (p[0] - q[0]).abs() <= FLAT && (p[1] - q[1]).abs() <= FLAT
                };
                points.len() >= 2
                    && points.iter().all(inside)
                    && ends(&points[0], [1.0, 0.0])
                    && ends(&points[points.len() - 1], [0.0, 1.0])
                    && weights.as_ref().map_or(true, |weights| {
                        weights.len() == points.len()
                            && weights.iter().all(|w| w.is_finite() && *w > 0.0)
                    })
            }
        }
    }

    /// The same section named from its other face: a curve given from one
    /// face to the other, given from the other to the one. The other
    /// shapes are the same either way.
    pub(crate) fn turned_about(&self) -> BlendSection {
        match self {
            BlendSection::Bezier { points, weights } => BlendSection::Bezier {
                points: points.iter().rev().map(|p| [p[1], p[0]]).collect(),
                weights: (weights.as_ref()).map(|weights| weights.iter().rev().copied().collect()),
            },
            other => other.clone(),
        }
    }

    /// The section between `ends`, from the first face to the second.
    /// `None` if the faces' tangents there do not cross behind both ends,
    /// or the section is not sound.
    pub(crate) fn curve(&self, ends: &Ends) -> Option<NurbsCurve> {
        if !self.sound() {
            return None;
        }
        let (corner, back) = ends.corner()?;
        let [first, second] = ends.at;
        let (points, weights) = match self {
            BlendSection::Conic { rho } => (
                vec![first, corner, second],
                Some(vec![1.0, rho / (1.0 - rho), 1.0]),
            ),
            BlendSection::Elliptic => {
                // An arc of a circle is the conic whose middle weight is
                // the cosine of half the angle it turns through. It turns
                // from −leaving[0] to leaving[1].
                let turn = -ends.leaving[0].dot(ends.leaving[1]);
                let weight = (0.5 * (1.0 + turn)).max(0.0).sqrt();
                if weight <= FLAT {
                    return None;
                }
                (vec![first, corner, second], Some(vec![1.0, weight, 1.0]))
            }
            BlendSection::Curvature => {
                // The curvature of a Bézier curve of degree n at its start
                // is (n − 1)/n times the distance of its third control
                // point from its first leg, over the square of that leg.
                // With the second and fourth points half way to the
                // corner, the middle one stands off each tangent by 4/3 of
                // the face's curvature times the square of half the way
                // back: at the corner itself between flat faces.
                let mut middle = corner;
                for (k, back) in back.into_iter().enumerate() {
                    let (along, other) = (ends.leaving[k], ends.leaving[1 - k]);
                    let square = other - along * other.dot(along);
                    let sine = square.norm();
                    if sine <= FLAT {
                        return None;
                    }
                    let leg = 0.5 * back;
                    let off = 4.0 / 3.0 * leg * leg * ends.curvature[k].dot(square / sine);
                    middle += other * (off / sine);
                }
                (
                    vec![
                        first,
                        first.lerp(corner, 0.5),
                        middle,
                        second.lerp(corner, 0.5),
                        second,
                    ],
                    None,
                )
            }
            BlendSection::Bezier { points, weights } => (
                (points.iter())
                    .map(|p| corner + (first - corner) * p[0] + (second - corner) * p[1])
                    .collect(),
                weights.clone(),
            ),
        };
        let degree = points.len() - 1;
        let knots = KnotVector::bezier(degree, 0.0, 1.0).ok()?;
        NurbsCurve::new(degree, knots, points, weights).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(distances: [f64; 2]) -> Ends {
        Ends {
            at: [
                Point3::new(distances[0], 0.0, 0.0),
                Point3::new(0.0, distances[1], 0.0),
            ],
            leaving: [Vec3::X, Vec3::Y],
            curvature: [Vec3::ZERO; 2],
        }
    }

    /// The curvature of a plane curve at a parameter, signed about z.
    fn curvature(curve: &NurbsCurve, t: f64) -> f64 {
        let at = curve.derivs(t);
        at.d1.cross(at.d2).z / at.d1.norm().powi(3)
    }

    #[test]
    fn an_elliptic_section_is_a_circle_or_that_circle_stretched() {
        for distances in [[2.0, 2.0], [1.0, 3.0], [0.25, 0.01]] {
            let curve = BlendSection::Elliptic.curve(&square(distances)).unwrap();
            for i in 0..=16 {
                let p = curve.point(i as f64 / 16.0);
                let (x, y) = (1.0 - p.x / distances[0], 1.0 - p.y / distances[1]);
                assert!((x * x + y * y - 1.0).abs() < 1e-14, "{distances:?} {i}");
            }
        }
        // Between faces at 60 degrees, met equally far from the corner,
        // it is the circle that touches both there.
        let slant = Vec3::new(0.5, 0.75f64.sqrt(), 0.0);
        let ends = Ends {
            at: [
                Point3::new(2.0, 0.0, 0.0),
                Point3::new(0.0, 0.0, 0.0) + slant * 2.0,
            ],
            leaving: [Vec3::X, slant],
            curvature: [Vec3::ZERO; 2],
        };
        let curve = BlendSection::Elliptic.curve(&ends).unwrap();
        let radius = 2.0 * (30f64.to_radians()).tan();
        let centre = Point3::new(2.0, radius, 0.0);
        for i in 0..=16 {
            let p = curve.point(i as f64 / 16.0);
            assert!((p.distance(centre) - radius).abs() < 1e-14);
        }
    }

    #[test]
    fn a_conic_crosses_the_way_to_the_corner_at_rho() {
        for rho in [0.1, 2f64.sqrt() - 1.0, 0.5, 0.9] {
            let curve = (BlendSection::Conic { rho })
                .curve(&square([3.0, 1.0]))
                .unwrap();
            // From the middle of the chord, (1.5, 0.5), to the corner.
            let p = curve.point(0.5);
            assert!((p.x - 1.5 * (1.0 - rho)).abs() < 1e-14);
            assert!((p.y - 0.5 * (1.0 - rho)).abs() < 1e-14);
            let (start, end) = (curve.derivs(0.0).d1, curve.derivs(1.0).d1);
            assert!(start.y.abs() < 1e-14 && start.x < 0.0);
            assert!(end.x.abs() < 1e-14 && end.y > 0.0);
        }
        // A parabola: √(x/3) + √y = 1.
        let curve = (BlendSection::Conic { rho: 0.5 })
            .curve(&square([3.0, 1.0]))
            .unwrap();
        for i in 0..=16 {
            let p = curve.point(i as f64 / 16.0);
            assert!(((p.x / 3.0).sqrt() + p.y.sqrt() - 1.0).abs() < 1e-14);
        }
    }

    #[test]
    fn a_curvature_section_leaves_each_face_with_its_curvature() {
        let flat = BlendSection::Curvature.curve(&square([3.0, 3.0])).unwrap();
        assert!(curvature(&flat, 0.0).abs() < 1e-14 && curvature(&flat, 1.0).abs() < 1e-14);
        // It curves most in the middle: 1/√2 where it reaches three.
        assert!((curvature(&flat, 0.5).abs() - 0.5f64.sqrt()).abs() < 1e-13);
        // A wall that is a circle of radius 5 about (0, 5), met at an
        // angle θ round from the edge at the origin, and a flat one up
        // the y axis turned to cross the first at the origin.
        for (radius, sign) in [(5.0, 1.0), (5.0, -1.0), (40.0, 1.0)] {
            let theta = 0.3f64;
            let centre = Point3::new(0.0, sign * radius, 0.0);
            let on = Point3::new(
                radius * theta.sin(),
                sign * radius * (1.0 - theta.cos()),
                0.0,
            );
            let along = Vec3::new(theta.cos(), sign * theta.sin(), 0.0);
            let up = Vec3::new(-0.6, 0.8, 0.0);
            let ends = Ends {
                at: [on, Point3::new(0.0, 0.0, 0.0) + up * 1.5],
                leaving: [along, up],
                curvature: [(centre - on) / (radius * radius), Vec3::ZERO],
            };
            let curve = BlendSection::Curvature.curve(&ends).unwrap();
            // The curve runs back along the wall, so about z it turns the
            // other way from the wall followed away from the edge.
            assert!(
                (curvature(&curve, 0.0) + sign / radius).abs() < 1e-13,
                "{radius} {sign}: {}",
                curvature(&curve, 0.0)
            );
            assert!(curvature(&curve, 1.0).abs() < 1e-13);
            let start = curve.derivs(0.0).d1.normalized().unwrap();
            assert!(start.distance(-along) < 1e-14);
        }
    }

    #[test]
    fn a_given_section_is_placed_in_the_corner_and_unsound_ones_refused() {
        let line = BlendSection::Bezier {
            points: vec![[1.0, 0.0], [0.0, 1.0]],
            weights: None,
        };
        let curve = line.curve(&square([2.0, 4.0])).unwrap();
        assert!(curve.point(0.25).distance(Point3::new(1.5, 1.0, 0.0)) < 1e-14);
        let outside = BlendSection::Bezier {
            points: vec![[1.0, 0.0], [0.6, 0.6], [0.0, 1.0]],
            weights: None,
        };
        assert!(!outside.sound() && outside.curve(&square([1.0, 1.0])).is_none());
        let wrong_end = BlendSection::Bezier {
            points: vec![[1.0, 0.0], [0.0, 0.0], [0.0, 0.9]],
            weights: None,
        };
        assert!(!wrong_end.sound());
        let weightless = BlendSection::Bezier {
            points: vec![[1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
            weights: Some(vec![1.0, 0.0, 1.0]),
        };
        assert!(!weightless.sound());
        for rho in [0.0, 1.0, -0.5, f64::NAN] {
            assert!(!(BlendSection::Conic { rho }).sound());
        }
        // Faces that do not cross behind the ends have no corner.
        let parallel = Ends {
            at: [Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 1.0, 0.0)],
            leaving: [Vec3::X, Vec3::X],
            curvature: [Vec3::ZERO; 2],
        };
        assert!(BlendSection::Elliptic.curve(&parallel).is_none());
    }
}
