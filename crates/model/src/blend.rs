//! Edge blends: rounding edges as a ball of constant radius would if it
//! were rolled along them, touching the faces on both sides.
//!
//! A convex edge loses the material the ball cannot reach, and a concave
//! one gains the material the ball leaves room for. Either is a small
//! solid of its own, the tool: along a straight edge between two planes,
//! the corner between the faces and the ball's cylinder; round a circular
//! edge, the same corner turned about the axis, with a torus for the
//! ball. Where three blended edges meet at a corner the ball comes to
//! rest touching three faces, and the tool there is the corner outside a
//! sphere. The body is cut by its convex tools and joined to its concave
//! ones with the ordinary boolean operations, so a blend runs out
//! through whatever it meets at its ends.

mod alternating;
pub use alternating::MixedOrder;
mod corner;
pub(crate) mod mitre;
mod narrow;
mod network;
pub use network::{blend_setback_network, blend_variable_network};
mod rectangular;
mod rim;
pub(crate) mod section;
mod swing;
pub use corner::blend_corner;
mod variable;
pub(crate) use variable::round_through_axis;
pub use variable::{blend_variable, blend_variable_chain};

use crate::boolean::{subtract, unite, BooleanError};
use crate::primitives::{ModelError, Solid};
use crate::query::{Enclosure, Probe};
use crate::rolled::{is_ring, roll_ring};
use crate::sweep::{extrude, revolve, revolve_through, Profile, ProfileCurve, ProfileSide};
use openkernel_geom::{
    Circle, Cone, Curve, Cylinder, Line, NurbsCurve, NurbsSurface, Plane, Sphere, Surface, Torus,
};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, BodyKind, EdgeId, FaceId, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Normal contacts for rolling centres, distinct from chart inversion.
fn contact_parameters(surface: &Surface, centre: Point3) -> (f64, f64) {
    match surface {
        Surface::Cone(cone) => cone.normal_foot_parameters(centre),
        _ => surface.parameters_of(centre),
    }
}

/// Sines of angles below this are zero.
const FLAT: f64 = 1e-9;

/// Why edges could not be blended.
#[derive(Clone, Debug, PartialEq)]
pub enum BlendError {
    /// The radius is zero, negative or not finite.
    BadRadius,
    /// The setback distance is zero, negative or not finite.
    BadSetback,
    /// The edge is not in the body.
    NotAnEdge(EdgeId),
    /// The faces at the edge already run smoothly into each other.
    Smooth(EdgeId),
    /// The radius is too large for the edge: blends at its two ends would
    /// overlap, or the ball does not fit.
    TooLarge(EdgeId),
    /// The edge or a corner at its end is of a kind not blended yet.
    Unsupported(EdgeId, &'static str),
    /// A tool could not be built.
    Tool(ModelError),
    /// A tool could not be cut from the body or joined to it.
    Boolean(BooleanError),
}

impl fmt::Display for BlendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlendError::BadSetback => write!(f, "the setback must be positive and finite"),
            BlendError::BadRadius => write!(f, "the radius must be positive and finite"),
            BlendError::NotAnEdge(_) => write!(f, "an edge is not in the body"),
            BlendError::Smooth(_) => write!(f, "the faces at an edge already meet smoothly"),
            BlendError::TooLarge(_) => write!(f, "the radius is too large for an edge"),
            BlendError::Unsupported(_, what) => write!(f, "not blended yet: {what}"),
            BlendError::Tool(e) => write!(f, "a blend tool could not be built: {e}"),
            BlendError::Boolean(e) => write!(f, "a blend could not be applied: {e}"),
        }
    }
}

impl std::error::Error for BlendError {}

impl From<ModelError> for BlendError {
    fn from(e: ModelError) -> BlendError {
        BlendError::Tool(e)
    }
}

impl From<BooleanError> for BlendError {
    fn from(e: BooleanError) -> BlendError {
        BlendError::Boolean(e)
    }
}

/// An edge to blend, with what the ball needs to know about it.
#[derive(Clone)]
pub(crate) struct Rolled {
    pub(crate) edge: EdgeId,
    pub(crate) faces: [FaceId; 2],
    /// A point of the edge, and the way out of the material through each
    /// face there.
    pub(crate) point: Point3,
    pub(crate) normals: [Vec3; 2],
    /// Whether the ball rolls inside the material and removes the edge.
    pub(crate) convex: bool,
    pub(crate) shape: Shape,
    /// What each face is, seen across the edge in the plane through
    /// `point` square to it.
    pub(crate) walls: [Wall; 2],
    /// At a knife edge, where the two faces leave the edge the same way,
    /// back to back, and their normals do not span the plane across it:
    /// the direction of the edge, and the way from it into both faces.
    pub(crate) knife: Option<[Vec3; 2]>,
    /// Whether this is an arc that the blend of a corner's odd edge left,
    /// whose own blend is to turn on past its end into the wall there.
    pub(crate) runs_out: bool,
}

/// A face as seen across a straight edge: a line, or a circle when the
/// face is on a cylinder whose axis runs along the edge.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Wall {
    Flat,
    Round { axis: Point3, radius: f64 },
}

#[derive(Clone, Copy)]
pub(crate) enum Shape {
    /// A straight edge between two planes, from one vertex to the other.
    Straight { ends: [VertexId; 2] },
    /// A whole circle between two surfaces turned about its axis.
    Round { centre: Point3, axis: Vec3 },
    /// Part of a circle between surfaces turned about its axis, from the
    /// first vertex to the second anticlockwise about the axis through
    /// `angle`.
    Arc {
        centre: Point3,
        axis: Vec3,
        ends: [VertexId; 2],
        angle: f64,
    },
}

impl Rolled {
    /// From the edge into each face, square to the edge.
    pub(crate) fn across_faces(&self) -> Option<[Vec3; 2]> {
        // Project the other face normal into each tangent plane. A ball
        // of arbitrary radius may not fit beside a cylindrical wall.
        if let Some([_, into]) = self.knife {
            return Some([into; 2]);
        }
        let [a, b] = self.normals;
        let sign = if self.convex { -1.0 } else { 1.0 };
        let across = |n: Vec3, other: Vec3| ((other - n * other.dot(n)) * sign).normalized();
        Some([across(a, b)?, across(b, a)?])
    }

    /// From the edge to the centre of the ball: equally far behind both
    /// faces for a convex edge, in front of both for a concave one.
    pub(crate) fn to_centre(&self, radius: f64) -> Vec3 {
        if let Some(centre) = self.round_centre(self.point, radius) {
            return centre - self.point;
        }
        let [a, b] = self.normals;
        let reach = (a + b) * (radius / (1.0 + a.dot(b)));
        if self.convex {
            -reach
        } else {
            reach
        }
    }

    /// The same edge seen at another point of it.
    pub(crate) fn at(&self, body: &Body, point: Point3) -> Option<Rolled> {
        let normals = [
            outward(body, self.faces[0], point)?,
            outward(body, self.faces[1], point)?,
        ];
        Some(Rolled {
            point,
            normals,
            ..self.clone()
        })
    }

    /// Whether a face beside the edge is on a cylinder.
    pub(crate) fn has_round_wall(&self) -> bool {
        self.walls.iter().any(|w| matches!(w, Wall::Round { .. }))
    }

    /// The centre of the ball across the edge at `point` when a face is on
    /// a cylinder along the edge: where the two faces, each moved the
    /// radius towards the ball, cross nearest the edge.
    fn round_centre(&self, point: Point3, radius: f64) -> Option<Point3> {
        if !self.has_round_wall() {
            return None;
        }
        let side = if self.convex { -radius } else { radius };
        // Each moved face, as a line (a point and the normal of the line)
        // or a circle (centre and radius), in the plane across the edge.
        enum Moved {
            Line(Point3, Vec3),
            Circle(Point3, f64),
        }
        let moved = |k: usize| -> Option<Moved> {
            let n = self.normals[k];
            match self.walls[k] {
                Wall::Flat => Some(Moved::Line(point + n * side, n)),
                Wall::Round { axis, radius: r } => {
                    let axis = self.across(point, axis);
                    // Outward away from the axis on a boss, towards it in
                    // a hole.
                    let away = (point - axis).dot(n).signum();
                    let r = r + away * side;
                    (r > 0.0).then_some(Moved::Circle(axis, r))
                }
            }
        };
        let (a, b) = (moved(0)?, moved(1)?);
        let along = self.along()?;
        let candidates: Vec<Point3> = match (a, b) {
            (Moved::Line(..), Moved::Line(..)) => return None,
            (Moved::Line(p, n), Moved::Circle(c, r)) | (Moved::Circle(c, r), Moved::Line(p, n)) => {
                // Points on the line closest to c, then either way along it.
                let dir = n.cross(along);
                let foot = c + n * (p - c).dot(n);
                let h2 = r * r - (foot - c).dot(foot - c);
                if h2 < 0.0 {
                    return None;
                }
                let h = h2.sqrt();
                vec![foot + dir * h, foot - dir * h]
            }
            (Moved::Circle(c0, r0), Moved::Circle(c1, r1)) => {
                let d = c1 - c0;
                let dist = d.norm();
                if dist <= 1e-12 {
                    return None;
                }
                let x = (dist * dist + r0 * r0 - r1 * r1) / (2.0 * dist);
                let h2 = r0 * r0 - x * x;
                if h2 < 0.0 {
                    return None;
                }
                let u = d / dist;
                let w = along.cross(u);
                let base = c0 + u * x;
                let h = h2.sqrt();
                vec![base + w * h, base - w * h]
            }
        };
        if let Some([_, into]) = self.knife {
            // The two crossings are as far from a knife edge as each
            // other, one in the material and one in the air beyond it.
            return (candidates.into_iter()).find(|&c| (c - point).dot(into) > 0.0);
        }
        candidates
            .into_iter()
            .min_by(|p, q| p.distance(point).total_cmp(&q.distance(point)))
    }

    /// The direction of a straight edge.
    fn along(&self) -> Option<Vec3> {
        if let Some([along, _]) = self.knife {
            return Some(along);
        }
        let [a, b] = self.normals;
        a.cross(b).normalized()
    }

    /// A point of a cylinder's axis brought into the plane across the edge
    /// at `point`.
    pub(crate) fn across(&self, point: Point3, axis: Point3) -> Point3 {
        match self.along() {
            Some(along) => axis + along * (point - axis).dot(along),
            None => axis,
        }
    }

    /// Where the ball centred at `centre` touches face `k`.
    fn touch(&self, k: usize, point: Point3, centre: Point3) -> Point3 {
        match self.walls[k] {
            Wall::Flat => {
                let n = self.normals[k];
                centre - n * (centre - point).dot(n)
            }
            Wall::Round { axis, radius } => {
                let axis = self.across(point, axis);
                axis + (centre - axis).normalized().unwrap_or(self.normals[k]) * radius
            }
        }
    }

    /// The outline of the tool in the plane across the edge at `point`:
    /// the edge, the two places where the ball touches the faces, and the
    /// ball's arc between them.
    fn section(&self, point: Point3, along: Vec3, radius: f64) -> Result<Profile, ModelError> {
        let centre = point + self.to_centre(radius);
        let [first, second] = [0, 1].map(|k| self.touch(k, point, centre));
        let anticlockwise = (first - centre).cross(second - centre).dot(along) > 0.0;
        self.tool_profile(
            point,
            along,
            first,
            ProfileSide::Arc {
                to: second,
                centre,
                anticlockwise,
            },
        )
    }

    /// Close the blend arc or chamfer line along the two original walls.
    pub(crate) fn tool_profile(
        &self,
        point: Point3,
        along: Vec3,
        first: Point3,
        join: ProfileSide,
    ) -> Result<Profile, ModelError> {
        let (ProfileSide::Line { to: second } | ProfileSide::Arc { to: second, .. }) = join;
        self.tool_outline(point, along, [first, second], join.into())
    }

    /// As [`Rolled::tool_profile`], for a join that may be a spline: from
    /// `ends[0]` on the first face to `ends[1]` on the second.
    pub(crate) fn tool_outline(
        &self,
        point: Point3,
        along: Vec3,
        ends: [Point3; 2],
        join: ProfileCurve,
    ) -> Result<Profile, ModelError> {
        let [first, second] = ends;
        let side = |k: usize, from: Point3, to: Point3| match self.walls[k] {
            Wall::Flat => ProfileSide::Line { to },
            Wall::Round { axis, .. } => {
                let centre = self.across(point, axis);
                ProfileSide::Arc {
                    to,
                    centre,
                    anticlockwise: (from - centre).cross(to - centre).dot(along) > 0.0,
                }
            }
        };
        Profile::with_curves(
            point,
            along,
            &[
                side(0, point, first).into(),
                join,
                side(1, second, point).into(),
            ],
        )
    }

    /// The steps from the edge to where the ball touches the faces.
    fn contacts(&self, radius: f64) -> mitre::Reach<'_> {
        let centre = self.point + self.to_centre(radius);
        let steps = [0, 1].map(|k| self.touch(k, self.point, centre) - self.point);
        mitre::Reach {
            held: self,
            steps,
            round: true,
        }
    }

    /// How far the tool's outline reaches from the edge.
    fn reach(&self, radius: f64) -> f64 {
        let offset = self.to_centre(radius);
        (offset - self.normals[0] * offset.dot(self.normals[0])).norm()
    }
}

/// The way out of the material through a face at a point of it.
pub(crate) fn outward(body: &Body, face: FaceId, point: Point3) -> Option<Vec3> {
    let orientation = body.face_orientation(face)?;
    let surface = body.surface(body.face(face).surface?).def.as_basic()?;
    Some(surface.normal_near(point)? * orientation.sign())
}

fn surface_of(body: &Body, face: FaceId) -> Option<&Surface> {
    body.surface(body.face(face).surface?).def.as_basic()
}

/// Whether a surface is one of revolution about the axis, with a straight
/// profile: a plane square to it, or a cylinder or cone about it.
fn turned_straight(surface: &Surface, centre: Point3, axis: Vec3) -> bool {
    let along = |d: Vec3| d.cross(axis).norm() <= FLAT;
    let on_axis = |p: Point3| (p - centre).cross(axis).norm() <= 1e-9;
    match surface {
        Surface::Plane(s) => along(s.normal),
        Surface::Cylinder(s) => along(s.axis) && on_axis(s.point),
        Surface::Cone(s) => along(s.axis) && on_axis(s.point),
        _ => false,
    }
}

pub(crate) fn analyse(body: &Body, edge: EdgeId) -> Result<Rolled, BlendError> {
    let unsupported = |what| BlendError::Unsupported(edge, what);
    let held = body.edge(edge);
    let &[fin, other] = &held.fins[..] else {
        return Err(unsupported("an edge that does not join two faces"));
    };
    let faces = [body.fin_face(fin), body.fin_face(other)];
    if faces[0] == faces[1] {
        return Err(unsupported("an edge with one face on both sides"));
    }
    let (curve, _) =
        (held.curve.and_then(|_| body.edge_curve(edge))).ok_or(unsupported("a tolerant edge"))?;
    let interval = body
        .edge_interval(edge)
        .ok_or(unsupported("an edge without bounds"))?;
    let at = interval.at(0.5);
    let derivs = curve.derivs(at);
    let point = derivs.point;
    let way = (derivs.d1 * (interval.end - interval.start).signum())
        .normalized()
        .ok_or(unsupported("an edge with no direction"))?;
    let normal = |face| outward(body, face, point).ok_or(unsupported("a face with no normal"));
    let normals = [normal(faces[0])?, normal(faces[1])?];
    // The first fin keeps its face on its left seen from outside, so this
    // points into the first face from the edge. The second face falls
    // away from it at a convex edge and rises from it at a concave one.
    let into_first = normals[0].cross(way * body.fin(fin).sense.sign());
    let rise = normals[1].dot(into_first);
    // Faces with one tangent plane at the edge either carry on into each
    // other, and there is nothing to round, or lie back to back with the
    // material between them thinning to nothing: a knife edge, which the
    // ball takes away like any other convex edge.
    let mut knife = None;
    if rise.abs() <= 1e-6 {
        if normals[0].dot(normals[1]) > 0.0 {
            return Err(BlendError::Smooth(edge));
        }
        knife = Some([way, into_first]);
    }
    let surfaces = [surface_of(body, faces[0]), surface_of(body, faces[1])];
    let [Some(first), Some(second)] = surfaces else {
        return Err(unsupported("a face with no surface"));
    };
    let mut walls = [Wall::Flat; 2];
    let shape = match (curve, held.ends) {
        (Curve::Line(line), Some(ends)) => {
            let wall = |surface: &Surface| match surface {
                Surface::Plane(_) => Some(Wall::Flat),
                Surface::Cylinder(c) if c.axis.cross(line.direction).norm() <= FLAT => {
                    Some(Wall::Round {
                        axis: c.point,
                        radius: c.radius,
                    })
                }
                _ => None,
            };
            let (Some(a), Some(b)) = (wall(first), wall(second)) else {
                return Err(unsupported(
                    "a straight edge that is not between planes and cylinders along it",
                ));
            };
            walls = [a, b];
            Shape::Straight { ends }
        }
        (Curve::Circle(circle), None) => {
            let (centre, axis) = (circle.centre, circle.normal);
            if !(turned_straight(first, centre, axis) && turned_straight(second, centre, axis)) {
                return Err(unsupported(
                    "a circular edge that is not between planes, cylinders and cones about its axis",
                ));
            }
            Shape::Round { centre, axis }
        }
        (Curve::Circle(circle), Some(ends)) => {
            let (centre, axis) = (circle.centre, circle.normal);
            if !(turned_straight(first, centre, axis) && turned_straight(second, centre, axis)) {
                return Err(unsupported(
                    "part of a circle that is not between planes, cylinders and cones about its axis",
                ));
            }
            // How far anticlockwise about the axis from one point to another.
            let turn = |from: Point3, to: Point3| {
                let (a, b) = (from - centre, to - centre);
                let angle = axis.dot(a.cross(b)).atan2(a.dot(b));
                if angle <= 1e-12 {
                    angle + std::f64::consts::TAU
                } else {
                    angle
                }
            };
            let [p0, p1] = ends.map(|v| body.position(v));
            if turn(p0, point) < turn(p0, p1) {
                Shape::Arc {
                    centre,
                    axis,
                    ends,
                    angle: turn(p0, p1),
                }
            } else {
                Shape::Arc {
                    centre,
                    axis,
                    ends: [ends[1], ends[0]],
                    angle: turn(p1, p0),
                }
            }
        }
        _ => return Err(unsupported("an edge that is neither straight nor a circle")),
    };
    // Two planes back to back enclose nothing, and the surfaces turned
    // about a circular edge that are known here cannot touch along it.
    let round = walls.iter().any(|w| matches!(w, Wall::Round { .. }));
    if knife.is_some() && !(matches!(shape, Shape::Straight { .. }) && round) {
        return Err(unsupported(
            "a knife edge that is not straight beside a cylinder along it",
        ));
    }
    Ok(Rolled {
        edge,
        faces,
        point,
        normals,
        convex: rise < 0.0 || knife.is_some(),
        shape,
        walls,
        knife,
        runs_out: false,
    })
}

/// The solution of `rows[i] · x = rhs[i]`.
pub(crate) fn solve(rows: [Vec3; 3], rhs: [f64; 3]) -> Option<Vec3> {
    let [a, b, c] = rows;
    let det = a.dot(b.cross(c));
    if det.abs() <= 1e-12 {
        return None;
    }
    Some((b.cross(c) * rhs[0] + c.cross(a) * rhs[1] + a.cross(b) * rhs[2]) / det)
}

/// A corner where three blended straight edges meet and the ball rests
/// against three planes.
struct Corner {
    vertex: Point3,
    /// From the vertex to the ball's centre.
    to_centre: Vec3,
    /// The direction of each edge away from the vertex.
    edges: [Vec3; 3],
    /// The way out of the material through the face opposite each edge:
    /// the one the other two edges lie in.
    normals: [Vec3; 3],
    convex: bool,
}

impl Corner {
    /// How far along edge `i` the ball's centre is: where that edge's
    /// blend hands over to the corner's.
    fn foot(&self, i: usize) -> f64 {
        self.edges[i].dot(self.to_centre)
    }

    /// The corner outside the ball: bounded by the three faces, by the
    /// three planes through the ball's centre square to the edges, and
    /// by the ball.
    fn tool(&self, radius: f64) -> Result<Body, ModelError> {
        if (0..3).any(|i| self.foot(i) <= 1e-9 * radius) {
            return self.tool_past(radius);
        }
        let centre = self.vertex + self.to_centre;
        // Points 0: the vertex; 1 to 3: where each edge's blend ends;
        // 4 to 6: where the ball touches each face.
        let mut points = vec![self.vertex];
        points.extend((0..3).map(|i| self.vertex + self.edges[i] * self.foot(i)));
        points
            .extend((0..3).map(|k| centre - self.normals[k] * self.to_centre.dot(self.normals[k])));
        let mut sewing = Sewing::new(points);
        let way_out = if self.convex { 1.0 } else { -1.0 };
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            // The part of the face opposite edge k.
            let x_axis = self.edges[i];
            let plane = Plane::new(self.vertex, self.normals[k], x_axis)?;
            sewing.face(
                plane.into(),
                self.normals[k] * way_out,
                &[(0, None), (1 + i, None), (4 + k, None), (1 + j, None)],
            )?;
            // The plane across edge k, where its blend arrives.
            let x_axis = (self.edges[k].any_perpendicular())
                .ok_or(ModelError::BadProfile("an edge has no direction"))?;
            let plane = Plane::new(centre, self.edges[k], x_axis)?;
            sewing.face(
                plane.into(),
                self.edges[k],
                &[(1 + k, None), (4 + i, Some(centre)), (4 + j, None)],
            )?;
        }
        // The ball. Its poles and seam are kept away from the patch.
        let middle = ((0..3).map(|k| sewing.points[4 + k] - centre))
            .fold(Vec3::ZERO, |sum, v| sum + v)
            .normalized()
            .ok_or(ModelError::BadProfile("a corner has no middle"))?;
        let bad = ModelError::BadProfile("a corner's faces are parallel");
        let axis = (self.normals[0] - self.normals[1])
            .normalized()
            .ok_or(bad)?;
        let axis = (axis - middle * axis.dot(middle)).normalized().ok_or(bad)?;
        let sphere = Sphere::new(centre, radius, axis, -middle)?;
        sewing.face(
            sphere.into(),
            -middle,
            &[(4, Some(centre)), (5, Some(centre)), (6, Some(centre))],
        )?;
        sewing.solid.finish(&sewing.points)
    }
}

impl Corner {
    /// The corner outside the ball where the plane across an edge, through
    /// the ball's centre, does not cross that edge: the centre is behind
    /// the vertex as the edge goes, as it is where the edge is sharp and
    /// the faces it lies in are wide open at the vertex. The edge's blend
    /// then starts before the vertex and takes it, and the plane across
    /// cuts the other two edges instead.
    ///
    /// The piece is still what the three faces and the three planes
    /// across enclose, less the ball; only its corners are others. They
    /// are found as the points where three of the six planes meet within
    /// the other three, and each plane's part is the ring of the corners
    /// that lie in it. The ball's centre is such a point, and no corner of
    /// the tool: in a plane across, the ball's arc takes its place between
    /// the two points where the ball touches the faces.
    fn tool_past(&self, radius: f64) -> Result<Body, ModelError> {
        let near = 1e-9 * radius;
        let way_out = if self.convex { 1.0 } else { -1.0 };
        // Each plane's way out of the piece and how far out it is, from
        // the vertex: the faces, then the planes across the edges.
        let mut planes = [(Vec3::ZERO, 0.0); 6];
        for k in 0..3 {
            planes[k] = (self.normals[k] * way_out, 0.0);
            planes[3 + k] = (self.edges[k], self.foot(k));
        }
        // Points 0 to 2: where the ball touches each face.
        let mut points: Vec<Vec3> = (0..3)
            .map(|k| self.to_centre - self.normals[k] * self.to_centre.dot(self.normals[k]))
            .collect();
        for a in 0..6 {
            for b in a + 1..6 {
                for c in b + 1..6 {
                    let rows = [planes[a].0, planes[b].0, planes[c].0];
                    let Some(p) = solve(rows, [planes[a].1, planes[b].1, planes[c].1]) else {
                        continue;
                    };
                    let within = planes.iter().all(|(n, d)| n.dot(p) - d <= near);
                    let known = points.iter().any(|q| q.distance(p) <= near);
                    if within && !known && p.distance(self.to_centre) > near {
                        points.push(p);
                    }
                }
            }
        }
        let centre = self.vertex + self.to_centre;
        let mut sewing = Sewing::new(points.iter().map(|&p| self.vertex + p).collect());
        let bad = ModelError::BadProfile("a corner's faces are parallel");
        for (side, &(normal, out)) in planes.iter().enumerate() {
            // The corners in this plane, in order round it. In a plane
            // across, the ball's centre is a corner of what the planes
            // enclose and so within the ring of the others.
            let mut ring: Vec<usize> = (0..points.len())
                .filter(|&i| (normal.dot(points[i]) - out).abs() <= near)
                .collect();
            if ring.len() < 3 {
                return Err(ModelError::BadProfile("a corner has no room"));
            }
            let mut middle = ring.iter().fold(Vec3::ZERO, |sum, &i| sum + points[i]);
            if side >= 3 {
                middle += self.to_centre;
            }
            let middle = middle / (ring.len() + usize::from(side >= 3)) as f64;
            let x_axis = normal.any_perpendicular().ok_or(bad)?;
            let y_axis = normal.cross(x_axis);
            let angle = |i: usize| {
                let from = points[i] - middle;
                from.dot(y_axis).atan2(from.dot(x_axis))
            };
            ring.sort_by(|&i, &j| angle(i).total_cmp(&angle(j)));
            let count = ring.len();
            let ring: Vec<(usize, Option<Point3>)> = (0..count)
                .map(|at| {
                    let (from, to) = (ring[at], ring[(at + 1) % count]);
                    // Both on the ball: the arc between them.
                    let arc = side >= 3 && from < 3 && to < 3;
                    (from, arc.then_some(centre))
                })
                .collect();
            let plane = if side < 3 {
                let x_axis = self.edges[(side + 1) % 3];
                Plane::new(self.vertex, self.normals[side], x_axis)?
            } else {
                Plane::new(centre, normal, x_axis)?
            };
            sewing.face(plane.into(), normal, &ring)?;
        }
        // The ball, as where no edge's plane passes the vertex by.
        let middle = ((0..3).map(|k| points[k] - self.to_centre))
            .fold(Vec3::ZERO, |sum, v| sum + v)
            .normalized()
            .ok_or(ModelError::BadProfile("a corner has no middle"))?;
        let axis = (self.normals[0] - self.normals[1])
            .normalized()
            .ok_or(bad)?;
        let axis = (axis - middle * axis.dot(middle)).normalized().ok_or(bad)?;
        let sphere = Sphere::new(centre, radius, axis, -middle)?;
        sewing.face(
            sphere.into(),
            -middle,
            &[(0, Some(centre)), (1, Some(centre)), (2, Some(centre))],
        )?;
        sewing.solid.finish(&sewing.points)
    }
}

/// A solid put together from faces given as rings of numbered points.
struct Sewing {
    solid: Solid,
    points: Vec<Point3>,
    vertices: Vec<VertexId>,
    /// The edge between two points, and the point it starts from. Two
    /// arcs between the same two points are told apart by their mark.
    edges: BTreeMap<(usize, usize, usize), (EdgeId, usize)>,
}

/// A side of a ring that is not straight: an arc about `centre`. It goes
/// the short way round unless `about` says which way its plane faces,
/// when it goes anticlockwise about that, however far.
#[derive(Clone, Copy)]
struct Bend {
    centre: Point3,
    about: Option<Vec3>,
    /// Arcs that may join the same two points carry different marks.
    mark: usize,
}

impl Bend {
    fn short(centre: Point3) -> Bend {
        Bend {
            centre,
            about: None,
            mark: 0,
        }
    }
}

impl Sewing {
    fn new(points: Vec<Point3>) -> Sewing {
        let mut solid = Solid::new();
        let vertices = (points.iter())
            .map(|&p| {
                let point = solid.body.add_point(p);
                solid.body.add_vertex(point)
            })
            .collect();
        Sewing {
            solid,
            points,
            vertices,
            edges: BTreeMap::new(),
        }
    }

    /// The edge from point `a` to point `b`: straight, or round a centre.
    /// Made the first time it is asked for.
    fn edge(
        &mut self,
        a: usize,
        b: usize,
        round: Option<Bend>,
    ) -> Result<(EdgeId, Sense), ModelError> {
        let key = (a.min(b), a.max(b), round.map_or(0, |bend| bend.mark));
        if let Some(&(edge, from)) = self.edges.get(&key) {
            let sense = if from == a {
                Sense::Positive
            } else {
                Sense::Negative
            };
            return Ok((edge, sense));
        }
        let (from, to) = (self.points[a], self.points[b]);
        let bad = ModelError::BadProfile("two corners of a tool are in one place");
        let curve: Curve = match round {
            None => Line::new(from, (to - from).normalized().ok_or(bad)?)?.into(),
            Some(bend) => {
                let (start, end) = (from - bend.centre, to - bend.centre);
                let spanned = start.cross(end);
                // The two radii say best which plane the arc lies in, where
                // they span one and the arc goes the short way between them.
                let normal = match bend.about {
                    Some(about) if spanned.dot(about) <= 1e-6 * start.norm() * end.norm() => {
                        let x = start.normalized().ok_or(bad)?;
                        (about - x * about.dot(x)).normalized().ok_or(bad)?
                    }
                    _ => spanned.normalized().ok_or(bad)?,
                };
                let x_axis = start.normalized().ok_or(bad)?;
                Circle::new(bend.centre, normal, x_axis, start.norm())?.into()
            }
        };
        let curve = self.solid.body.add_curve(curve, Sense::Positive);
        let ends = [self.vertices[a], self.vertices[b]];
        let edge = self.solid.body.add_edge(Some(ends), Some(curve));
        self.edges.insert(key, (edge, a));
        Ok((edge, Sense::Positive))
    }

    /// A face on `surface` whose way out of the material is `outward`,
    /// bounded by the ring of points given. Each point comes with the
    /// centre of the arc that leads from it to the next, if that side is
    /// not straight.
    fn face(
        &mut self,
        surface: Surface,
        outward: Vec3,
        ring: &[(usize, Option<Point3>)],
    ) -> Result<(), ModelError> {
        let ring: Vec<(usize, Option<Bend>)> = (ring.iter())
            .map(|&(point, centre)| (point, centre.map(Bend::short)))
            .collect();
        self.face_round(surface, outward, &ring, None)?;
        Ok(())
    }

    /// A face as [Sewing::face] makes, whose sides may bend any way a
    /// [Bend] can. `inside` is a point of the face, wanted where the ring
    /// goes so far round that its corners do not say where the face is.
    fn face_round(
        &mut self,
        surface: Surface,
        outward: Vec3,
        ring: &[(usize, Option<Bend>)],
        inside: Option<Point3>,
    ) -> Result<FaceId, ModelError> {
        // The ring must run anticlockwise seen from outside.
        let count = ring.len();
        let origin = self.points[ring[0].0];
        let mut area = Vec3::ZERO;
        for i in 1..count - 1 {
            let (a, b) = (self.points[ring[i].0], self.points[ring[i + 1].0]);
            area += (a - origin).cross(b - origin);
        }
        // An arc that may go a long way round adds what lies between it
        // and its chord.
        for i in 0..count {
            let (a, Some(bend)) = ring[i] else { continue };
            let Some(about) = bend.about else { continue };
            let (start, end) = (
                self.points[a] - bend.centre,
                self.points[ring[(i + 1) % count].0] - bend.centre,
            );
            let turn = about.dot(start.cross(end)).atan2(start.dot(end));
            let turn = if turn < 0.0 {
                turn + std::f64::consts::TAU
            } else {
                turn
            };
            area += about * (start.norm() * end.norm() * (turn - turn.sin()));
        }
        let forwards = area.dot(outward) > 0.0;
        let mut uses = Vec::with_capacity(count);
        for i in 0..count {
            let (a, round) = ring[i];
            let (b, _) = ring[(i + 1) % count];
            let (edge, sense) = self.edge(a, b, round)?;
            uses.push((edge, sense));
        }
        if !forwards {
            uses.reverse();
            for used in &mut uses {
                used.1 = used.1.flipped();
            }
        }
        let middle = inside.unwrap_or_else(|| {
            (ring.iter().map(|&(i, _)| self.points[i])).fold(Vec3::ZERO, |sum, p| sum + p)
                / count as f64
        });
        let sense = match surface.normal_near(middle) {
            Some(normal) if normal.dot(outward) < 0.0 => Sense::Negative,
            _ => Sense::Positive,
        };
        let face = self.solid.face(surface, sense);
        self.solid.add_loop(face, &uses)?;
        Ok(face)
    }
}

/// Rounds edges of a solid with a ball of the given radius.
///
/// Each edge must be a straight edge between two planar faces, a whole
/// circle between faces that are planes, cylinders or cones about its
/// axis, or any other ring edge, which has no vertices: the rim of a
/// solid lofted through splines, say. A convex edge is rounded off and a
/// concave one filled in. The blend of a ring edge between faces of other
/// kinds is a spline surface fitted to the surface the ball sweeps, to
/// within the precision of the body. A regular spline rail may also
/// span several consecutive edges on a pair of walls. A change of
/// face is allowed when the supports join as in [blend_variable_chain].
/// Where three of the edges meet at a corner of three planes, all convex
/// or all concave, the corner becomes part of a sphere. Elsewhere a blend
/// runs on to the end of its edge and out through the faces there. Two
/// straight edges that turn a corner whose third edge bends the other way,
/// as at the foot of a square boss, run on until their blends meet.
///
/// Where two convex edges and a concave one meet at a corner of three
/// planes, or two concave and a convex one, the odd edge is blended first
/// and runs out through the face the other two lie in; there it leaves an
/// arc that carries the other two on smoothly, and the three are blended
/// as one run, round the odd edge's blend on a torus. An isolated mixed
/// corner with an oblique end instead turns on a fitted surface.
///
/// Where a convex edge and a concave one meet at such a corner and the third
/// edge there is not among the edges given, the odd edge of the three is
/// still blended first, whole. The other blend then goes round the arc it
/// leaves and on past the end of the arc, turning about the arc's axis,
/// until the wall beside the corner has cut it off. An edge that meets one
/// made first and is like it, where another edge is left sharp, is made
/// with it. A convex edge and a concave one that turn a corner of the face
/// between them anywhere else are refused.
///
/// Closed curved networks use fitted rolling strips and shared tangent-ball
/// caps, including compatible vertices with four or more supports. Convex
/// polyhedral networks can split higher-valence vertices in their offset core.
/// Mixed trivalent curved corners blend the odd-convexity edge first and
/// continue across its G1 support seams. Conflicting mixed-corner precedence,
/// mixed vertices above valence three, singular envelopes and collapsed rails
/// reject the transaction. Other incomplete curved networks remain unsupported.
///
/// The rim of a flat face whose other faces stand square to it may be made
/// of lines, arcs and splines in any order, and its corners be smooth or
/// stand out sharply, whether the edges are convex or hollow. A run of such
/// edges may also stop at a corner, against a wall square to the face.
///
/// The body is not changed: the result is a new body.
pub fn blend_edges(body: &Body, edges: &[EdgeId], radius: f64) -> Result<Body, BlendError> {
    blend_edges_ordered(body, edges, radius, MixedOrder::ConvexFirst)
}

/// Rounds edges as [blend_edges] does, with the caller's choice of which
/// edges go first where three convex and three concave straight edges
/// between planes alternate round one vertex.
///
/// No ball touches all six faces of such a corner. The family rolled first
/// runs on through the vertex until its three rounds cut each other; the
/// second family then rolls along its own edges and on between those
/// rounds, and closes on the ball that touches all three. Rounding the
/// convex edges first leaves a hollow part of a sphere in the middle, and
/// filling the concave edges first a raised one. [blend_edges] rounds the
/// convex edges first. The order makes no difference anywhere else.
pub fn blend_edges_ordered(
    body: &Body,
    edges: &[EdgeId],
    radius: f64,
    order: MixedOrder,
) -> Result<Body, BlendError> {
    let chosen: BTreeSet<EdgeId> = edges.iter().copied().collect();
    // The tool of an arc cannot be carried on round an inward corner, but a
    // round that is made in place can.
    if turns_back(body, &chosen) {
        match rim::rounded(body, &chosen, radius) {
            Err(BlendError::Unsupported(..)) => {}
            made => return made,
        }
    }
    // Where the routes below give up on the rim of a flat face, the ball
    // may still roll round it at one height.
    blended(body, edges, radius, order).or_else(|error| rim::instead(body, &chosen, radius, error))
}

/// Whether two of the edges, not both straight, turn a corner of three where
/// the third edge bends the other way.
fn turns_back(body: &Body, chosen: &BTreeSet<EdgeId>) -> bool {
    let curved = |edge: EdgeId| !matches!(body.edge_curve(edge), Some((Curve::Line(_), _)));
    let bends = |edge: EdgeId| analyse(body, edge).ok().map(|held| held.convex);
    let ends: BTreeSet<VertexId> = (chosen.iter())
        .filter(|&&e| body.contains(e) && curved(e))
        .flat_map(|&e| body.edge_ends(e).into_iter().flatten())
        .collect();
    ends.into_iter().any(|vertex| {
        let around = body.edges_at(vertex);
        let (ours, others): (Vec<_>, Vec<_>) = around.iter().partition(|e| chosen.contains(e));
        let (&[&a, &b], &[&upright]) = (&ours[..], &others[..]) else {
            return false;
        };
        match (bends(a), bends(b), bends(upright)) {
            (Some(a), Some(b), Some(upright)) => a == b && a != upright,
            _ => false,
        }
    })
}

fn blended(
    body: &Body,
    edges: &[EdgeId],
    radius: f64,
    order: MixedOrder,
) -> Result<Body, BlendError> {
    if !(radius.is_finite() && radius > 0.0) {
        return Err(BlendError::BadRadius);
    }
    let chosen: BTreeSet<EdgeId> = edges.iter().copied().collect();
    if let Some(&edge) = chosen.iter().find(|&&e| !body.contains(e)) {
        return Err(BlendError::NotAnEdge(edge));
    }
    if let Some(result) = alternating::try_round(body, &chosen, radius, order) {
        return result;
    }
    if chosen.len() > 1 && chosen.iter().all(|&e| variable::free_form_ring(body, e)) {
        return crate::rolled::roll_rings(
            body,
            &chosen.iter().copied().collect::<Vec<_>>(),
            radius,
        );
    }
    // Closed rims have no shared corner vertices. Recompute each rolling
    // surface on the current body so separated free-form rings can be
    // treated together without inventing an analytic corner network.
    if chosen.iter().all(|&e| crate::rolled::is_ring(body, e))
        && chosen.iter().any(|&e| variable::free_form_ring(body, e))
    {
        let mut result = body.clone();
        for edge in chosen {
            result = if variable::free_form_ring(&result, edge) {
                roll_ring(&result, edge, radius)?
            } else {
                blend_edges(&result, &[edge], radius)?
            };
        }
        return Ok(result);
    }
    if let [edge] = edges {
        if let Some(result) = variable::fitted_edge(body, *edge, [radius; 2]) {
            return result;
        }
    }
    if chosen.len() > 1 {
        if let Some(ordered) = variable::chain::ordered(body, &chosen) {
            match blend_variable_chain(body, &ordered, [radius; 2]) {
                Ok(result) => return Ok(result),
                Err(error) => {
                    return network::try_round(body, &chosen, radius).unwrap_or(Err(error))
                }
            }
        }
    }
    if let Some(result) = network::try_round(body, &chosen, radius) {
        return result;
    }
    let usual = || {
        // The edges that go first for a reason of their own take with
        // them the like edges they meet, and those the ones they meet.
        let mut ahead = BTreeSet::new();
        let mixed = loop {
            let (mixed, thirds) = mixed_corners(body, &chosen, radius, &ahead)?;
            let first: BTreeSet<EdgeId> = (mixed.iter().map(|m| m.primary))
                .chain(ahead.iter().copied())
                .collect();
            let mut more = met_alike(body, &chosen, &first);
            more.extend(thirds);
            if more.is_empty() {
                break mixed;
            }
            ahead.extend(more);
        };
        if mixed.is_empty() && ahead.is_empty() {
            return match blend_once(body, edges, radius) {
                Err(e @ BlendError::Boolean(_)) => {
                    rectangular::rounded(body, &chosen, radius).ok_or(e)
                }
                other => other,
            };
        }
        staged(body, &chosen, &mixed, &ahead, radius, radius)
    };
    // Where every edge of a convex solid with flat faces is rounded, what
    // is left is every ball of the radius that fits inside it. Edge by
    // edge that cannot be had where corners are not square or a face is
    // rounded away altogether; its inward parallel core grown again gives
    // it whole.
    usual().or_else(|error| match network::try_convex(body, &chosen, radius) {
        Some(Ok(whole)) => Ok(whole),
        _ => Err(error),
    })
}

/// Round the three full edges at a trivalent planar corner. The first
/// radius applies to the primary edge and the second to both neighbours.
/// At a corner of one convexity the primary must meet the end plane
/// at right angles. A mixed corner also accepts an oblique plane.
/// The primary radius must be larger unless the other two edges have
/// the opposite convexity.
/// Equal radii retain the ordinary spherical or mixed corner treatment.
pub fn blend_vertex(
    body: &Body,
    vertex: VertexId,
    primary: EdgeId,
    radii: [f64; 2],
) -> Result<Body, BlendError> {
    let [first, side] = radii;
    if !radii.iter().all(|r| r.is_finite() && *r > 0.) {
        return Err(BlendError::BadRadius);
    }
    if !body.contains(primary) {
        return Err(BlendError::NotAnEdge(primary));
    }
    let bad = |what| BlendError::Unsupported(primary, what);
    if !body
        .edge_ends(primary)
        .is_some_and(|ends| ends.contains(&vertex))
    {
        return Err(bad("a vertex outside the primary edge"));
    }
    let around = body.edges_at(vertex);
    if around.len() != 3 {
        return Err(bad("a non-trivalent vertex"));
    }
    if first == side {
        return blend_edges(body, &around, first);
    }
    let held = analyse(body, primary)?;
    let along = ahead_at(body, &held, vertex).ok_or(bad("no primary direction"))?;
    let mut opposite = 0;
    let mut oblique = false;
    for &edge in &around {
        let wall = analyse(body, edge)?;
        if !matches!(wall.shape, Shape::Straight { .. }) || wall.has_round_wall() {
            return Err(bad("a vertex with curved walls"));
        }
        if edge != primary {
            let d = ahead_at(body, &wall, vertex).ok_or(bad("missing side direction"))?;
            oblique |= d.dot(along).abs() > FLAT;
        }
        opposite += usize::from(wall.convex != held.convex);
    }
    // On like edges the centreline of the second ball turns on a
    // circle of radius first-side. On opposite edges it is first+side.
    if opposite == 1 {
        return Err(bad("a side pair with different convexities"));
    }
    if opposite == 0 && oblique {
        return Err(bad("a non-square end of the primary edge"));
    }
    if opposite == 0 && first < side {
        return Err(bad("a smaller primary radius"));
    }
    let corner = StagedCorner {
        oblique: oblique.then_some(vertex),
        primary,
        along,
        centre: body.position(vertex) + held.to_centre(first),
    };
    staged(
        body,
        &around.into_iter().collect(),
        &[corner],
        &BTreeSet::new(),
        first,
        side,
    )
}

/// Blends in two passes: first the odd edge of each staged corner and the
/// edges that go `ahead` with them, then the rest as they are in the body
/// the first pass leaves, with the arcs the staged corners left for them
/// to go round.
fn staged(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    corners: &[StagedCorner],
    ahead: &BTreeSet<EdgeId>,
    first_radius: f64,
    radius: f64,
) -> Result<Body, BlendError> {
    if let [corner] = corners {
        let whole = |v: &VertexId| {
            chosen.len() == 3 && body.edges_at(*v).iter().all(|e| chosen.contains(e))
        };
        if let Some(v) = corner.oblique.filter(whole) {
            let edges: Vec<_> = chosen.iter().copied().collect();
            let rounds = [0, 1, 2].map(|i| {
                let e = edges[i];
                (
                    e,
                    if e == corner.primary {
                        first_radius
                    } else {
                        radius
                    },
                )
            });
            return corner::planar(body, v, rounds);
        }
    }
    let primary: BTreeSet<EdgeId> = (corners.iter().map(|m| m.primary))
        .chain(ahead.iter().copied())
        .collect();
    let first = blend_once(
        body,
        &primary.iter().copied().collect::<Vec<_>>(),
        first_radius,
    )?;
    // The rest of the edges as they are in the new body, and the arcs the
    // primary edges left between them.
    let mut rest = Vec::new();
    for &edge in chosen.difference(&primary) {
        let found = descendants(body, edge, &first);
        if found.is_empty() {
            return Err(BlendError::Unsupported(
                edge,
                "an edge that a blend at a staged corner takes away",
            ));
        }
        rest.extend(found);
    }
    let mut arcs = BTreeSet::new();
    for corner in corners {
        let arc = (first.edges())
            .find(|&e| match first.edge_curve(e) {
                Some((Curve::Circle(c), _)) => {
                    (c.radius - first_radius).abs() <= 1e-7 * (1. + first_radius)
                        && c.normal.cross(corner.along).norm() < 1e-7
                        && c.centre.distance(corner.centre) <= 1e-7 * (1.0 + first_radius)
                }
                _ => false,
            })
            .ok_or(BlendError::Unsupported(
                corner.primary,
                "a staged corner whose blend leaves no arc",
            ))?;
        rest.push(arc);
        arcs.insert(arc);
    }
    rest.sort();
    rest.dedup();
    blend_once_out(&first, &rest, radius, &Stops::new(), &arcs)
}

/// The edges of `after` that lie along `edge` of `before`: on its curve and
/// within its extent, or retaining resolvable overlap on an identical carrier.
/// A staged roll can extend a neighbouring rail through its old vertex.
fn descendants(before: &Body, edge: EdgeId, after: &Body) -> Vec<EdgeId> {
    let (Some((curve, _)), Some(span)) = (before.edge_curve(edge), before.edge_interval(edge))
    else {
        return Vec::new();
    };
    let ends = [curve.point(span.start), curve.point(span.end)];
    let size = ends[0].distance(ends[1]).max(1.0);
    let chord = 1e-6 * size;
    let Some(line) = before.edge_polyline(edge, chord, 0.05) else {
        return Vec::new();
    };
    let near = |p: Point3| {
        line.points.windows(2).any(|w| {
            let (a, b) = (w[0], w[1]);
            let d = b - a;
            let t = ((p - a).dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            p.distance(a + d * t) <= 2.0 * chord + 1e-9 * size
        })
    };
    let on_curve = |p: Point3| {
        let t = match curve {
            Curve::Line(l) => l.parameter_of(p),
            Curve::Circle(c) => c.parameter_of(p),
            _ => return near(p),
        };
        curve.point(t).distance(p) <= 1e-9 * size
    };
    (after.edges())
        .filter(|&e| {
            let (Some((c, _)), Some(s)) = (after.edge_curve(e), after.edge_interval(e)) else {
                return false;
            };
            if c == curve {
                let (lo, hi) = (span.start.min(span.end), span.start.max(span.end));
                let (mut a, mut b) = (s.start.min(s.end), s.start.max(s.end));
                if let Some(period) = curve.range().period() {
                    let shift = ((0.5 * (lo + hi - a - b)) / period).round() * period;
                    a += shift;
                    b += shift;
                }
                let (low, high) = (lo.max(a), hi.min(b));
                if high <= low {
                    return false;
                }
                // A chord sum is a conservative lower bound on common arc
                // length. Endpoint-only contact is not rail inheritance.
                let points: Vec<_> = (0..=4)
                    .map(|i| curve.point(low + (high - low) * i as f64 / 4.))
                    .collect();
                return points.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()
                    > before.res_linear().max(after.res_linear());
            }
            [0.0, 0.5, 1.0].iter().all(|&f| {
                let p = c.point(s.start + f * (s.end - s.start));
                on_curve(p) && near(p)
            })
        })
        .collect()
}

/// A corner where one edge is blended ahead of the other two.
struct StagedCorner {
    /// An elliptical end needs the direct three-edge construction.
    oblique: Option<VertexId>,
    /// The edge blended first.
    primary: EdgeId,
    /// Its direction, and where its ball's centre crosses the plane of the
    /// other two.
    along: Vec3,
    centre: Point3,
}

/// The corners at which one edge is blended ahead of the other two, given
/// the edges that are blended `ahead` for a reason of their own. A corner
/// with one of its three edges left sharp is among them when the odd edge
/// is chosen: it goes first for the one other that is.
///
/// With them, the edges that must go ahead as well before the corners can
/// be relied on: the third edge of a corner all alike whose other two go
/// first. The caller adds them to `ahead` and asks again.
fn mixed_corners(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
    ahead: &BTreeSet<EdgeId>,
) -> Result<(Vec<StagedCorner>, Vec<EdgeId>), BlendError> {
    let mut found: Vec<StagedCorner> = Vec::new();
    let mut seen = BTreeSet::new();
    // Edges that must be blended in the second pass: those that are not
    // odd at some mixed corner.
    let mut later = BTreeSet::new();
    // The corners whose three edges are all alike.
    let mut alike: Vec<(VertexId, Vec<EdgeId>)> = Vec::new();
    let mut vertices = BTreeSet::new();
    for &edge in chosen {
        if let Some(ends) = body.edge(edge).ends {
            vertices.extend(ends);
        }
    }
    for vertex in vertices {
        let around = body.edges_at(vertex);
        let ours = around.iter().filter(|e| chosen.contains(e)).count();
        if around.len() != 3 || ours < 2 {
            continue;
        }
        let mut all = Vec::with_capacity(3);
        for &edge in &around {
            match analyse(body, edge) {
                Ok(held)
                    if matches!(held.shape, Shape::Straight { .. }) && !held.has_round_wall() =>
                {
                    all.push(held)
                }
                _ => break,
            }
        }
        if all.len() != 3 {
            continue;
        }
        let convex = all.iter().filter(|h| h.convex).count();
        if convex == 0 || convex == 3 {
            if ours == 3 {
                alike.push((vertex, around));
            }
            continue;
        }
        let k = (0..3)
            .find(|&k| all[k].convex == (convex == 1))
            .expect("one edge differs");
        let held = &all[k];
        // Where one of the three is left sharp and it is the odd one, the
        // other two are alike and meet as two like edges do anywhere.
        if !chosen.contains(&held.edge) {
            continue;
        }
        let unsupported = |what| BlendError::Unsupported(held.edge, what);
        let Shape::Straight { ends } = held.shape else {
            unreachable!("checked to be straight");
        };
        let far = if ends[0] == vertex { ends[1] } else { ends[0] };
        let position = body.position(vertex);
        let along = (body.position(far) - position)
            .normalized()
            .ok_or(unsupported("an edge of no length"))?;
        let there = held
            .at(body, position)
            .ok_or(unsupported("a face with no normal"))?;
        let centre = position + there.to_centre(radius);
        for (i, other) in all.iter().enumerate() {
            if i != k && chosen.contains(&other.edge) {
                later.insert(other.edge);
            }
        }
        if seen.insert((held.edge, vertex)) {
            let oblique = all.iter().any(|other| {
                other.edge != held.edge
                    && ahead_at(body, other, vertex).is_some_and(|d| d.dot(along).abs() > FLAT)
            });
            found.push(StagedCorner {
                oblique: oblique.then_some(vertex),
                primary: held.edge,
                along,
                centre,
            });
        }
    }
    if let Some(m) = found.iter().find(|m| later.contains(&m.primary)) {
        return Err(BlendError::Unsupported(
            m.primary,
            "an edge that is odd at one mixed corner and not at another",
        ));
    }
    if let Some(&edge) = ahead.iter().find(|edge| later.contains(edge)) {
        return Err(BlendError::Unsupported(
            edge,
            "an edge that goes first at one corner and second at another",
        ));
    }
    // An edge that is odd at one end may come at the other to a corner
    // all alike. Blended first it runs out through the face across that
    // corner and leaves an arc there, as it does at its mixed corner, and
    // the other two edges then carry on round that arc: a round as tight
    // as the corner it turns, which is the ball the three would have met
    // in. Where all three are blended first they meet in the ball at once.
    // Two of the three cannot be alone: they would mitre, and the third
    // would have no arc to go round. It goes first with them.
    let first: BTreeSet<EdgeId> = (found.iter().map(|m| m.primary))
        .chain(ahead.iter().copied())
        .collect();
    let mut thirds = Vec::new();
    for (vertex, around) in alike {
        let odd: Vec<EdgeId> = (around.iter().copied())
            .filter(|e| first.contains(e))
            .collect();
        let edge = match odd[..] {
            [] | [_, _, _] => continue,
            [edge] => edge,
            _ => {
                thirds.extend(around.iter().copied().filter(|e| !first.contains(e)));
                continue;
            }
        };
        let held = analyse(body, edge)?;
        let unsupported = |what| BlendError::Unsupported(edge, what);
        let Shape::Straight { ends } = held.shape else {
            return Err(unsupported("an edge that is not straight"));
        };
        let far = if ends[0] == vertex { ends[1] } else { ends[0] };
        let position = body.position(vertex);
        let along = (body.position(far) - position)
            .normalized()
            .ok_or(unsupported("an edge of no length"))?;
        let there = held
            .at(body, position)
            .ok_or(unsupported("a face with no normal"))?;
        found.push(StagedCorner {
            oblique: None,
            primary: edge,
            along,
            centre: position + there.to_centre(radius),
        });
    }
    Ok((found, thirds))
}

/// Refuses a round and a fill that turn a corner of the face between them.
///
/// Each lies where the other would rest: the fill on what the round takes
/// of the face, and the round under the fill. Rolled each on its own they
/// leave the fill standing out over the round's cut, its underside bare,
/// which is no blend of either edge. An end given a stop by the caller is
/// the caller's to join up.
fn unlike_at_a_corner(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    stops: &Stops,
) -> Result<(), BlendError> {
    match unlike_pairs(body, rolled, stops).first() {
        Some(&(_, [a, _])) => Err(BlendError::Unsupported(
            a,
            "a round and a fill that turn a corner of the face between them",
        )),
        None => Ok(()),
    }
}

/// The chosen edges that must go with those blended `first`: each meets one
/// of them, alike, at a corner that is not all chosen.
///
/// Two fills, or two rounds, that meet where another edge is left sharp are
/// joined there when they are rolled together. Rolled one after the other
/// the second would be made on what the first left of its edge, and stop a
/// radius short of the corner. A corner of three edges all chosen has an
/// order of its own, given by [mixed_corners].
fn met_alike(body: &Body, chosen: &BTreeSet<EdgeId>, first: &BTreeSet<EdgeId>) -> Vec<EdgeId> {
    let convex = |edge: EdgeId| analyse(body, edge).ok().map(|held| held.convex);
    let mut found = Vec::new();
    for &edge in first {
        let (Some(ends), Some(way)) = (body.edge(edge).ends, convex(edge)) else {
            continue;
        };
        for vertex in ends {
            let around = body.edges_at(vertex);
            if around.len() == 3 && around.iter().all(|e| chosen.contains(e)) {
                continue;
            }
            found.extend(
                around.into_iter().filter(|&e| {
                    chosen.contains(&e) && !first.contains(&e) && convex(e) == Some(way)
                }),
            );
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Each round and fill that turn a corner of the face between them, with
/// the vertex they do it at.
fn unlike_pairs(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    stops: &Stops,
) -> Vec<(VertexId, [EdgeId; 2])> {
    // The way an edge leaves one of its ends, and the ways from it into
    // its two faces there.
    let leaving = |held: &Rolled, vertex: VertexId| -> Option<(Vec3, [Vec3; 2])> {
        let position = body.position(vertex);
        let along = match held.shape {
            Shape::Straight { ends } => {
                let far = if ends[0] == vertex { ends[1] } else { ends[0] };
                (body.position(far) - position).normalized()?
            }
            Shape::Arc {
                centre, axis, ends, ..
            } => {
                let round = axis.cross(position - centre).normalized()?;
                if ends[0] == vertex {
                    round
                } else {
                    -round
                }
            }
            Shape::Round { .. } => return None,
        };
        Some((along, held.at(body, position)?.across_faces()?))
    };
    let mut meeting: BTreeMap<VertexId, Vec<&Rolled>> = BTreeMap::new();
    for held in rolled.values() {
        let (Shape::Straight { ends } | Shape::Arc { ends, .. }) = held.shape else {
            continue;
        };
        for vertex in ends {
            meeting.entry(vertex).or_default().push(held);
        }
    }
    let mut found = Vec::new();
    for (vertex, edges) in meeting {
        for (n, a) in edges.iter().enumerate() {
            for b in &edges[n + 1..] {
                let stopped = |h: &Rolled| stops.contains_key(&(h.edge, vertex));
                if a.convex == b.convex || a.edge == b.edge || stopped(a) || stopped(b) {
                    continue;
                }
                let Some(i) = a.faces.iter().position(|f| b.faces.contains(f)) else {
                    continue;
                };
                let Some(j) = b.faces.iter().position(|&f| f == a.faces[i]) else {
                    continue;
                };
                let (Some((along_a, into_a)), Some((along_b, into_b))) =
                    (leaving(a, vertex), leaving(b, vertex))
                else {
                    continue;
                };
                if into_a[i].dot(along_b) > FLAT || into_b[j].dot(along_a) > FLAT {
                    found.push((vertex, [a.edge, b.edge]));
                }
            }
        }
    }
    found
}

fn blend_once(body: &Body, edges: &[EdgeId], radius: f64) -> Result<Body, BlendError> {
    blend_once_ending(body, edges, radius, &Stops::new())
}

/// Planes that the tools of straight edges are to end in, each for one
/// edge at one of its vertices: a point of the plane, and the way square to
/// it away from what the tool keeps.
pub(crate) type Stops = BTreeMap<(EdgeId, VertexId), (Point3, Vec3)>;

/// [`blend_once`], with the ends of some straight edges' tools given by the
/// caller, who knows what the rules for an edge on its own cannot: that
/// more is to be made of the end afterwards.
fn blend_once_ending(
    body: &Body,
    edges: &[EdgeId],
    radius: f64,
    stops: &Stops,
) -> Result<Body, BlendError> {
    blend_once_out(body, edges, radius, stops, &BTreeSet::new())
}

/// [`blend_once_ending`], with the arcs among the edges that the odd edge
/// of a corner left when it was blended before them. The blend of such an
/// arc does not stop where the arc ends beside an edge left sharp: it
/// turns on into the wall there ([`turned_out`]).
fn blend_once_out(
    body: &Body,
    edges: &[EdgeId],
    radius: f64,
    stops: &Stops,
    arcs: &BTreeSet<EdgeId>,
) -> Result<Body, BlendError> {
    if !(radius.is_finite() && radius > 0.0) {
        return Err(BlendError::BadRadius);
    }
    let chosen: BTreeSet<EdgeId> = edges.iter().copied().collect();
    let mut rolled = BTreeMap::new();
    // Ring edges of other kinds than a tool can be made for, which are
    // rounded where they are.
    let mut rings = Vec::new();
    for &edge in &chosen {
        if !body.contains(edge) {
            return Err(BlendError::NotAnEdge(edge));
        }
        match analyse(body, edge) {
            Ok(mut held) => {
                held.runs_out = arcs.contains(&edge);
                // A plane bisector cannot substitute for a missing
                // intersection of the offset cylindrical walls.
                if held.has_round_wall() && held.round_centre(held.point, radius).is_none() {
                    return Err(BlendError::TooLarge(edge));
                }
                rolled.insert(edge, held);
            }
            Err(BlendError::Unsupported(..)) if is_ring(body, edge) => rings.push(edge),
            Err(e) => return Err(e),
        }
    }

    unlike_at_a_corner(body, &rolled, stops)?;

    // Strips too narrow for the ball, between two edges it is rolled
    // along, are swallowed: one tool takes both edges and the strip.
    let narrow::Swallowed {
        tools: swallows,
        edges: swallowed,
    } = narrow::tools(body, &rolled, radius)?;
    for edge in &swallowed {
        rolled.remove(edge);
    }

    // Runs of edges that carry on smoothly into each other, which get one
    // tool each.
    let chains = chains(body, &rolled);
    let chained: BTreeSet<EdgeId> = (chains.iter())
        .flat_map(|c| c.links.iter().map(|l| l.0))
        .collect();

    // Vertices where two rounds swing about an edge left sharp.
    let swings = swing::find(body, &rolled, &chosen, radius)?;

    // Corners where three blended edges meet.
    let mut corners: BTreeMap<VertexId, Corner> = BTreeMap::new();
    for held in rolled.values() {
        let Shape::Straight { ends } = held.shape else {
            continue;
        };
        for vertex in ends {
            if corners.contains_key(&vertex) {
                continue;
            }
            let around = body.edges_at(vertex);
            if around.len() != 3 || !around.iter().all(|e| chosen.contains(e)) {
                continue;
            }
            if around.iter().any(|e| swallowed.contains(e)) {
                return Err(BlendError::Unsupported(
                    held.edge,
                    "a blend corner at the end of a face too narrow for the ball",
                ));
            }
            let unsupported = |what| BlendError::Unsupported(held.edge, what);
            let all: Vec<&Rolled> = around.iter().map(|e| &rolled[e]).collect();
            let straight = (all.iter())
                .all(|r| matches!(r.shape, Shape::Straight { .. }) && !r.has_round_wall());
            if !straight || all.iter().any(|r| r.convex != held.convex) {
                return Err(unsupported(
                    "a corner where convex and concave or curved edges meet",
                ));
            }
            let position = body.position(vertex);
            let mut directions = [Vec3::ZERO; 3];
            let mut normals = [Vec3::ZERO; 3];
            for k in 0..3 {
                let Shape::Straight { ends } = all[k].shape else {
                    unreachable!("checked to be straight");
                };
                let far = if ends[0] == vertex { ends[1] } else { ends[0] };
                directions[k] = (body.position(far) - position)
                    .normalized()
                    .ok_or(unsupported("an edge of no length"))?;
                // The face opposite edge k holds the other two edges.
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                let shared = (all[i].faces.iter())
                    .position(|f| all[j].faces.contains(f))
                    .ok_or(unsupported("a corner whose edges do not share faces"))?;
                normals[k] = all[i].normals[shared];
            }
            let distance = if held.convex { -radius } else { radius };
            let to_centre = solve(normals, [distance; 3])
                .ok_or(unsupported("a corner whose faces are parallel"))?;
            corners.insert(
                vertex,
                Corner {
                    vertex: position,
                    to_centre,
                    edges: directions,
                    normals,
                    convex: held.convex,
                },
            );
        }
    }

    // Corners first, then the edges that arrive at them: each step
    // leaves a solid with whole faces.
    let mut tools: Vec<(bool, Body)> = swallows;
    for corner in corners.values() {
        tools.push((corner.convex, corner.tool(radius)?));
    }
    // Each run's tool is sewn from its faces, so that no boolean has to
    // meet the blend surfaces of two edges where they touch along their
    // shared section.
    // The sides of each run's tool, by the tool's place among the tools.
    let mut sides: BTreeMap<usize, (EdgeId, Vec<Surface>)> = BTreeMap::new();
    // The rest lines of every straight edge that is blended, a run's
    // among them, and the edge's two ends, by its tool's place.
    type Rest = (usize, EdgeId, [[Point3; 2]; 2], [Point3; 2]);
    let mut kept: Vec<Rest> = Vec::new();
    for chain in &chains {
        let first = chain.links[0].0;
        let (mut tool, beside) = chain_tool(body, &rolled, &corners, &swings, chain, radius)?;
        // A run that comes to a round wall ends flat at the vertex, and
        // where the wall leans over the run has cut into it by then.
        if let (Some(&(e, from, _)), Some(&(f, _, to))) = (chain.links.first(), chain.links.last())
        {
            for (edge, vertex) in [(e, from), (f, to)] {
                if chain.closed || corners.contains_key(&vertex) {
                    continue;
                }
                if let Some(end) = leaning_wall(body, &rolled, edge, vertex, radius) {
                    tool = end.cut(&tool)?;
                }
            }
        }
        sides.insert(tools.len(), (first, beside));
        for &(edge, from, to) in &chain.links {
            let held = &rolled[&edge];
            if matches!(held.shape, Shape::Straight { .. }) {
                let ends = [from, to].map(|vertex| body.position(vertex));
                let ball = held.to_centre(radius);
                let lines = [0, 1].map(|k| ends.map(|p| held.touch(k, p, p + ball)));
                kept.push((tools.len(), edge, lines, ends));
            }
        }
        tools.push((rolled[&first].convex, tool));
    }
    let bridges = bridges(body, &rolled, radius);
    // The two lines along which the ball of each straight edge's tool
    // rests on the faces, by the tool's place among the tools.
    let mut rests: BTreeMap<usize, (EdgeId, [[Point3; 2]; 2])> = BTreeMap::new();
    for held in rolled.values().filter(|h| !chained.contains(&h.edge)) {
        let tool = match held.shape {
            Shape::Round { centre, axis } => {
                let across = axis
                    .cross(held.point - centre)
                    .normalized()
                    .ok_or(BlendError::Unsupported(held.edge, "a circle of no radius"))?;
                let section = held.section(held.point, across, radius)?;
                revolve(&section, centre, axis).map_err(|_| BlendError::TooLarge(held.edge))?
            }
            Shape::Arc { ends, .. } => {
                if ends.iter().any(|v| corners.contains_key(v)) {
                    return Err(BlendError::Unsupported(
                        held.edge,
                        "an arc meeting a blend corner",
                    ));
                }
                arc_tool(
                    body,
                    held,
                    [held.reach(radius); 2],
                    |there, start, tangent| Ok(there.section(start, tangent, radius)?),
                )?
            }
            Shape::Straight { ends } => {
                // Edges that one wall has cut apart are rounded as one, by
                // the first of them.
                let Some(ends) = bridged(&bridges, &rolled, held, ends) else {
                    continue;
                };
                let [start, end] = ends.map(|v| body.position(v));
                let ball = held.to_centre(radius);
                let lines = [0, 1].map(|k| [start, end].map(|p| held.touch(k, p, p + ball)));
                rests.insert(tools.len(), (held.edge, lines));
                kept.push((tools.len(), held.edge, lines, [start, end]));
                let length = start.distance(end);
                let along = (end - start) / length;
                // How far the tool starts and stops short of each end
                // (positive) or runs on past it (negative).
                let mut trims = [0.0; 2];
                let mut mitres = Vec::new();
                for (k, vertex) in ends.into_iter().enumerate() {
                    let leaving = if k == 0 { -along } else { along };
                    if let Some(&(through, normal)) = stops.get(&(held.edge, vertex)) {
                        let rate = normal.dot(leaving);
                        if rate <= FLAT {
                            return Err(BlendError::Unsupported(
                                held.edge,
                                "an end that faces back along its edge",
                            ));
                        }
                        let end = mitre::Mitre::in_plane(
                            &held.contacts(radius),
                            body.position(vertex),
                            through,
                            normal,
                            rate,
                        );
                        trims[k] = -end.past;
                        mitres.push(end);
                        continue;
                    }
                    let (short, end) = straight_end(
                        body, &rolled, &corners, &swings, held, vertex, leaving, radius,
                    )?;
                    trims[k] = short;
                    mitres.extend(end);
                }
                if length - trims[0] - trims[1] <= 1e-9 * length.max(1.0) {
                    return Err(BlendError::TooLarge(held.edge));
                }
                let from = start + along * trims[0];
                let section = held.section(from, along, radius)?;
                let mut tool = extrude(&section, along * (length - trims[0] - trims[1]))?;
                for mitre in &mitres {
                    tool = mitre.cut(&tool)?;
                }
                tool
            }
        };
        tools.push((held.convex, tool));
    }
    // Rings first: rounding one leaves every other edge as it was.
    let mut result = body.clone();
    for edge in rings {
        result = roll_ring(&result, edge, radius)?;
    }
    for (n, (convex, tool)) in tools.iter().enumerate() {
        // The ball rolls on the two faces, so somewhere along the edge it
        // must rest on each, on the body as it stands. It need not all
        // the way: a round runs on across the mouth of a hole. But a ball
        // too large for a face rests on its surface out beyond it from
        // end to end, and one that reaches past another round rests
        // where that round has already been cut, and a tool made to
        // either leaves a shape that is no round between the two faces.
        // The line of rest is in the face's surface, so the body's other
        // faces cross it where the face begins and ends.
        if let Some((edge, lines)) = rests.get(&n) {
            if let Ok(probe) = Probe::new(&result) {
                let rests_on = |&[from, to]: &[Point3; 2]| {
                    let length = from.distance(to);
                    let mut cuts = vec![0.0, length];
                    match probe.ray(from, to - from) {
                        Ok(hits) => cuts.extend(hits.iter().map(|hit| hit.distance)),
                        Err(_) => cuts.extend((1..16).map(|k| length * f64::from(k) / 16.0)),
                    }
                    cuts.retain(|&d| d <= length);
                    cuts.sort_by(f64::total_cmp);
                    cuts.windows(2).any(|pair| {
                        let middle = from.lerp(to, 0.5 * (pair[0] + pair[1]) / length);
                        let found = probe.contains(middle);
                        !matches!(found, Ok(Enclosure::Inside | Enclosure::Outside))
                    })
                };
                if !lines.iter().all(rests_on) {
                    return Err(BlendError::TooLarge(*edge));
                }
            }
        }
        result = if *convex {
            subtract(&result, tool)?
        } else {
            unite(&result, tool)?
        };
        // A run's tool meets the body where the ball touches it and
        // nowhere else: off the faces it lies clear of the body if it is
        // to be cut away, and within it if it is to be joined on. A side
        // of the tool that shows in the result has cut what stood beside
        // the edge, or come out through the far side of what lay behind it.
        if let Some((edge, beside)) = sides.get(&n) {
            let shows = |face| surface_of(&result, face).is_some_and(|s| beside.contains(s));
            if result.faces().any(shows) {
                return Err(BlendError::Unsupported(
                    *edge,
                    "a blend with too little room beside its edge",
                ));
            }
        }
    }
    // Tools cut from a solid or joined to it leave a solid. Anything else,
    // sheets left standing or regions that meet only at points, is a
    // Boolean gone wrong and not a blend to hand back.
    if result.kind() != BodyKind::Solid {
        return Err(BlendError::Boolean(BooleanError::Unsupported(
            "a blend that would not leave a solid",
        )));
    }
    // Where the ball of a straight edge rested on the body as it was
    // given, along as much of the edge as its tool was made for, it rests
    // there still when every tool has been applied. A rest that another
    // tool of the same blend has cut away or covered was no rest for the
    // two together: two rounds reach into each other across the face
    // between them, or a fill stands on what a round takes, and what each
    // leaves of the other is no round between its two faces. A mouth that
    // the body had beforehand is not such a cut. Nor is what a neighbour
    // takes, a tool that holds an end of the edge: the two were made to
    // meet there, and where walls lean differently one runs on into the
    // other's place.
    if let (false, Ok(before), Ok(after)) = (kept.is_empty(), Probe::new(body), Probe::new(&result))
    {
        let on = |probe: &Probe<'_>, place| matches!(probe.contains(place), Ok(Enclosure::On(_)));
        let off = |probe: &Probe<'_>, place| {
            matches!(
                probe.contains(place),
                Ok(Enclosure::Inside | Enclosure::Outside)
            )
        };
        // In a tool or on it.
        let holds = |probe: &Probe<'_>, place| {
            matches!(
                probe.contains(place),
                Ok(Enclosure::Inside | Enclosure::On(_))
            )
        };
        for (n, edge, lines, ends) in &kept {
            let mut own: Option<Probe<'_>> = None;
            let mut neighbours: Option<Vec<Probe<'_>>> = None;
            for &[from, to] in lines {
                let length = from.distance(to);
                let mut cuts = vec![0.0, length];
                for probe in [&before, &after] {
                    if let Ok(hits) = probe.ray(from, to - from) {
                        cuts.extend(hits.iter().map(|hit| hit.distance));
                    }
                }
                let lost = |cuts: &[f64]| -> Vec<Point3> {
                    let mut cuts: Vec<f64> =
                        cuts.iter().copied().filter(|&d| d <= length).collect();
                    cuts.sort_by(f64::total_cmp);
                    (cuts.windows(2))
                        .filter(|pair| pair[1] - pair[0] > 16.0 * body.res_linear())
                        .map(|pair| from.lerp(to, 0.5 * (pair[0] + pair[1]) / length))
                        .filter(|&middle| on(&before, middle) && off(&after, middle))
                        .collect()
                };
                if lost(&cuts).is_empty() {
                    continue;
                }
                if own.is_none() {
                    own = Probe::new(&tools[*n].1).ok();
                }
                let Some(own) = &own else {
                    break;
                };
                if let Ok(hits) = own.ray(from, to - from) {
                    cuts.extend(hits.iter().map(|hit| hit.distance));
                }
                for middle in lost(&cuts) {
                    if !on(own, middle) {
                        continue;
                    }
                    // The tools that hold an end of this edge.
                    let beside = neighbours.get_or_insert_with(|| {
                        (tools.iter().enumerate())
                            .filter(|(m, _)| m != n)
                            .filter_map(|(_, (_, tool))| Probe::new(tool).ok())
                            .filter(|probe| ends.iter().any(|&end| holds(probe, end)))
                            .collect()
                    });
                    if !beside.iter().any(|probe| holds(probe, middle)) {
                        return Err(BlendError::TooLarge(*edge));
                    }
                }
            }
        }
    }
    swing::join(&mut result, &swings, radius)?;
    Ok(result)
}

/// Whether the tool of a straight edge ends at a vertex on the surface of a
/// round wall, or clears one that it comes out through.
fn ends_on_wall(body: &Body, held: &Rolled, vertex: VertexId, radius: f64) -> bool {
    let (Some(ahead), Some([first, _])) = (ahead_at(body, held, vertex), ends_of(held)) else {
        return false;
    };
    let leaving = if first == vertex { -ahead } else { ahead };
    let own = held.contacts(radius);
    mitre::at_face(body, vertex, &own, [], leaving).is_some()
        || mitre::on_round(body, vertex, &own, [], leaving).is_some_and(|(_, past)| {
            run_on(body, held, vertex, leaving, radius).is_ok_and(|run| run >= past)
        })
}

/// The end on a round wall of a tool for an edge that stops at a vertex, if
/// all of the tool's section has come to the wall by there.
fn leaning_wall(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    edge: EdgeId,
    vertex: VertexId,
    radius: f64,
) -> Option<mitre::Mitre> {
    let held = &rolled[&edge];
    let there = held.at(body, body.position(vertex))?;
    let ahead = ahead_at(body, held, vertex)?;
    let leaving = if ends_of(held)?[0] == vertex {
        -ahead
    } else {
        ahead
    };
    let own = there.contacts(radius);
    let (end, past) = mitre::on_round(body, vertex, &own, rolled.values(), leaving)?;
    let size = own.steps[0].norm().max(own.steps[1].norm());
    (past <= 1e-9 * size).then_some(end)
}

/// Whether two straight edges lie on one line, between the same two planes.
fn in_line(body: &Body, a: &Rolled, b: &Rolled) -> bool {
    let (Shape::Straight { ends }, Shape::Straight { ends: others }) = (a.shape, b.shape) else {
        return false;
    };
    let [start, end] = ends.map(|v| body.position(v));
    let Some(along) = (end - start).normalized() else {
        return false;
    };
    let near = body.res_linear();
    let same = |m: Vec3, n: Vec3| m.dot(n) > 0.0 && m.cross(n).norm() <= FLAT;
    !a.has_round_wall()
        && !b.has_round_wall()
        && a.convex == b.convex
        && (others.iter()).all(|&v| (body.position(v) - start).cross(along).norm() <= near)
        && (same(a.normals[0], b.normals[0]) && same(a.normals[1], b.normals[1])
            || same(a.normals[0], b.normals[1]) && same(a.normals[1], b.normals[0]))
}

/// Pairs of vertices between which the ball rolls on from one chosen edge
/// to the next. A hole drilled across an edge cuts it in two, and where the
/// hole is narrower than the blend the round on one side runs into the
/// round on the other. That is so where a single wall is met at both ends
/// of the gap, the line between is clear of the body, no edge comes into
/// the space the ball clears there, which would be the edge of something
/// else that stands in the gap, and no other chosen edge ends at either
/// end of the gap: the round of one that does is joined to the round that
/// stops there, as it is where nothing lies across the gap.
fn bridges(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    radius: f64,
) -> BTreeMap<VertexId, VertexId> {
    let mut found = BTreeMap::new();
    let straight: Vec<(&Rolled, [VertexId; 2])> = (rolled.values())
        .filter_map(|h| match h.shape {
            Shape::Straight { ends } if h.convex && !h.has_round_wall() => Some((h, ends)),
            _ => None,
        })
        .collect();
    let walls = |held: &Rolled, vertex: VertexId| -> BTreeSet<FaceId> {
        (body.edges_at(vertex).into_iter())
            .flat_map(|e| body.faces_of_edge(e))
            .filter(|f| !held.faces.contains(f))
            .collect()
    };
    let near = body.res_linear();
    for (i, &(a, ends)) in straight.iter().enumerate() {
        for &(b, others) in &straight[i + 1..] {
            if !in_line(body, a, b) {
                continue;
            }
            // The ends that face each other.
            let pair = (ends.iter())
                .flat_map(|&v| others.iter().map(move |&w| (v, w)))
                .min_by(|p, q| {
                    let gap =
                        |p: &(VertexId, VertexId)| body.position(p.0).distance(body.position(p.1));
                    gap(p).total_cmp(&gap(q))
                });
            let Some((v, w)) = pair.filter(|(v, w)| v != w) else {
                continue;
            };
            let (from, to) = (body.position(v), body.position(w));
            let Some(across) = (to - from).normalized() else {
                continue;
            };
            // Another chosen edge at either end of the gap has a round of
            // its own to be joined to the one that stops there.
            let joined = |own: &Rolled, vertex: VertexId| {
                (body.edges_at(vertex).iter()).any(|e| *e != own.edge && rolled.contains_key(e))
            };
            if joined(a, v) || joined(b, w) {
                continue;
            }
            let (first, second) = (walls(a, v), walls(b, w));
            let one = first.len() == 1 && first == second;
            let faces_in = |face: &FaceId| {
                outward(body, *face, from).is_some_and(|n| n.dot(across) > FLAT)
                    && outward(body, *face, to).is_some_and(|n| n.dot(across) < -FLAT)
            };
            if !one || !first.iter().all(faces_in) {
                continue;
            }
            let centre = from + a.to_centre(radius);
            let clear = body.edges().all(|e| {
                let (Some((curve, _)), Some(span)) = (body.edge_curve(e), body.edge_interval(e))
                else {
                    return true;
                };
                (0..=16).all(|k| {
                    let p = curve.point(span.at(f64::from(k) / 16.0));
                    let along = (p - from).dot(across);
                    let beyond = p - centre;
                    let within = along > near
                        && along < from.distance(to) - near
                        && a.normals.iter().all(|&n| (p - from).dot(n) < -near)
                        && (a.normals.iter()).all(|&n| beyond.dot(n) > near)
                        && (beyond - across * beyond.dot(across)).norm() > radius + near;
                    let on_line = along > near
                        && along < from.distance(to) - near
                        && (p - from).cross(across).norm() <= near;
                    !within && !on_line
                })
            });
            if clear {
                found.insert(v, w);
                found.insert(w, v);
            }
        }
    }
    found
}

/// The ends of the whole run of bridged edges that `held` is in, if it is
/// the first of them.
fn bridged(
    bridges: &BTreeMap<VertexId, VertexId>,
    rolled: &BTreeMap<EdgeId, Rolled>,
    held: &Rolled,
    ends: [VertexId; 2],
) -> Option<[VertexId; 2]> {
    let mut run = ends;
    for (k, slot) in run.iter_mut().enumerate() {
        let mut vertex = ends[k];
        while let Some(&over) = bridges.get(&vertex) {
            let (edge, far) = rolled.values().find_map(|h| match h.shape {
                Shape::Straight { ends: [a, b] } if a == over => Some((h.edge, b)),
                Shape::Straight { ends: [a, b] } if b == over => Some((h.edge, a)),
                _ => None,
            })?;
            if edge <= held.edge {
                return None;
            }
            vertex = far;
        }
        *slot = vertex;
    }
    Some(run)
}

/// How far past the vertex at one end of a straight edge its tool runs
/// on. Where every other face at the vertex faces along the edge, the
/// blend runs out through them, and the tool reaches far enough to clear
/// them. Where one faces back, the blend stops at the vertex.
fn run_on(
    body: &Body,
    held: &Rolled,
    vertex: VertexId,
    leaving: Vec3,
    radius: f64,
) -> Result<f64, BlendError> {
    let position = body.position(vertex);
    let mut steepest: f64 = 0.0;
    let mut others = 0;
    let mut curved = false;
    for edge in body.edges_at(vertex) {
        for face in body.faces_of_edge(edge) {
            if held.faces.contains(&face) {
                continue;
            }
            others += 1;
            let Some(normal) = outward(body, face, position) else {
                return Ok(0.0);
            };
            let cosine = normal.dot(leaving);
            if cosine <= FLAT {
                return Ok(0.0);
            }
            curved |= !matches!(surface_of(body, face), Some(Surface::Plane(_)));
            steepest = steepest.max((1.0 - cosine * cosine).max(0.0).sqrt() / cosine);
        }
    }
    if others == 0 {
        return Ok(0.0);
    }
    if steepest <= FLAT && !curved {
        // Square to the edge: the tool ends flush with the face.
        return Ok(0.0);
    }
    if steepest > FLAT {
        return Ok(1.25 * held.reach(radius) * steepest + 0.25 * radius);
    }
    // A curved face square to the edge at the vertex leaves the plane of
    // the tool's end further out, one way or the other.
    let Ok(probe) = crate::query::Probe::new(body) else {
        return Ok(0.0);
    };
    let to_centre = held.to_centre(radius);
    let touch = [0, 1].map(|k| held.touch(k, position, position + to_centre));
    // The end of the tool, sampled: from the edge out to the ball, the
    // ball's arc itself and the two lines of rest among it. A wall that
    // falls away from the edge is last cleared where the ball rests.
    let section: Vec<Vec3> = (0..=8)
        .flat_map(|i| {
            let on = touch[0].lerp(touch[1], f64::from(i) / 8.0) - position;
            [0.1, 0.5, 0.95, 1.0].map(|share| {
                let ball = to_centre + (on - to_centre).normalized().unwrap_or(on) * radius;
                ball * share
            })
        })
        .collect();
    let clear = |past: f64| {
        section.iter().all(|&d| {
            let p = position + d + leaving * (past + 1e-3 * radius);
            matches!(probe.contains(p), Ok(crate::query::Enclosure::Outside))
        })
    };
    if clear(0.0) {
        return Ok(0.0);
    }
    // The samples are not all of the section, and each is taken a little
    // beyond the end it is asked about. A tool that ended a hair short of
    // the wall would leave a step there, so it runs one step past the
    // first at which the samples are clear, where they must be clear too.
    let step = 0.05 * radius;
    (1..=40)
        .map(|k| step * f64::from(k))
        .find(|&past| clear(past) && clear(past + step))
        .map(|past| past + step)
        .ok_or(BlendError::Unsupported(
            held.edge,
            "an edge that ends on a wall narrower than the blend",
        ))
}

/// Sweep a bevel or fillet along a circular edge. The triangle between
/// the edge and the two contact points bounds either cutting section.
pub(crate) fn arc_tool(
    body: &Body,
    held: &Rolled,
    distances: [f64; 2],
    section: impl FnOnce(Rolled, Point3, Vec3) -> Result<Profile, BlendError>,
) -> Result<Body, BlendError> {
    let Shape::Arc {
        centre,
        axis,
        ends,
        angle,
    } = held.shape
    else {
        unreachable!()
    };
    let unsupported = |what| BlendError::Unsupported(held.edge, what);
    let ahead = |v| {
        axis.cross(body.position(v) - centre)
            .normalized()
            .ok_or(unsupported("a circle of no radius"))
    };
    let mut stops = BTreeMap::new();
    let before = arc_extension(body, held, distances, ends[0], -ahead(ends[0])?, &mut stops)?;
    let after = arc_extension(body, held, distances, ends[1], ahead(ends[1])?, &mut stops)?;
    let radial = body.position(ends[0]) - centre;
    let (sin, cos) = before.sin_cos();
    let start = centre + radial * cos - axis.cross(radial) * sin;
    let tangent = axis
        .cross(start - centre)
        .normalized()
        .ok_or(unsupported("a circle of no radius"))?;
    let there = held
        .at(body, start)
        .ok_or(unsupported("a face with no normal"))?;
    let section = section(there, start, tangent)?;
    let mut tool = revolve_through(&section, centre, axis, angle + before + after)
        .map_err(|_| BlendError::TooLarge(held.edge))?;
    // A cutting tool may overhang its end planes. An additive tool
    // must be trimmed there before it becomes part of the solid.
    for (point, normal) in stops.into_values() {
        let excess = crate::split::above_plane(&tool, point, normal)?;
        tool = subtract(&tool, &excess)?;
    }
    Ok(tool)
}

/// Turn the entire triangular section past the exit plane. A point at
/// radius r and height h projects onto the plane normal as
/// r * (a cos(t) + b sin(t)) + h * c. Stop on the increasing branch,
/// before the tool can enter the body again on the far side.
fn arc_extension(
    body: &Body,
    held: &Rolled,
    distances: [f64; 2],
    vertex: VertexId,
    leaving: Vec3,
    stops: &mut BTreeMap<FaceId, (Point3, Vec3)>,
) -> Result<f64, BlendError> {
    let unsupported = BlendError::Unsupported(held.edge, "an arc without a planar exit");
    let Shape::Arc { centre, axis, .. } = held.shape else {
        unreachable!()
    };
    if let Some(turn) = turned_out(body, held, distances, vertex, leaving) {
        return Ok(turn);
    }
    let point = body.position(vertex);
    let mut exits = BTreeMap::new();
    for edge in body.edges_at(vertex) {
        for face in body.faces_of_edge(edge) {
            if held.faces.contains(&face) || exits.contains_key(&face) {
                continue;
            }
            let n = outward(body, face, point).ok_or_else(|| unsupported.clone())?;
            // A smooth continuation or a face that turns back needs a
            // radial stop, as does an end already square to the tangent.
            if n.dot(leaving) <= FLAT {
                return Ok(0.);
            }
            exits.insert(face, n);
        }
    }
    if exits.values().all(|n| n.cross(leaving).norm() <= FLAT) {
        return Ok(0.);
    }
    let radius = point.distance(centre);
    let radial = (point - centre) / radius;
    let across = held
        .at(body, point)
        .and_then(|end| end.across_faces())
        .ok_or_else(|| unsupported.clone())?;
    let mut turn: f64 = 0.;
    let mut limit = std::f64::consts::PI;
    for (face, n) in exits {
        if !matches!(
            body.face(face)
                .surface
                .and_then(|s| body.surface(s).def.as_basic()),
            Some(Surface::Plane(_))
        ) {
            return Err(unsupported);
        }

        if !held.convex {
            stops.insert(face, (point, n));
        }
        let (a, b) = (n.dot(radial), n.dot(leaving));
        let peak = b.atan2(a);
        limit = limit.min(peak);
        for delta in [
            Vec3::ZERO,
            across[0] * distances[0],
            across[1] * distances[1],
        ] {
            let r = radius + delta.dot(radial);
            let target = radius * a - delta.dot(axis) * n.dot(axis) + 8. * body.res_linear();
            let max = r * a.hypot(b);
            if r <= body.res_linear() || target >= max {
                return Err(BlendError::TooLarge(held.edge));
            }
            turn = turn.max(peak - (target / max).max(-1.).acos());
        }
    }
    if turn >= limit {
        return Err(BlendError::TooLarge(held.edge));
    }
    Ok(turn)
}

/// How near to square to an arc, as a cosine, the plane it runs into smoothly
/// may stand to it at its end.
const SMOOTH: f64 = 1e-7;

/// How far the blend of an arc turns on past one of its ends, where the arc
/// runs smoothly into the plane of the one other face there and bends
/// towards it: the rim of a wall round a corner that is filled, where the
/// straight rim beyond is left sharp. The ball does not stop at the end of
/// the arc. It turns on about the arc's axis, less and less of it within
/// the wall, until the wall has cut all of it off: a round comes out
/// through the wall, and a fill sinks into it. The angle is that at which
/// the whole of the tool's section has passed the plane.
///
/// `None` where the arc bends away from the wall, so that the ball turned on
/// would leave it: the blend stops at the end of the arc then, flat. `None`
/// too for an arc that no corner's odd edge left: an arc of the body as it
/// was given, rounded where the rim beyond it is left sharp, stops flat.
fn turned_out(
    body: &Body,
    held: &Rolled,
    distances: [f64; 2],
    vertex: VertexId,
    leaving: Vec3,
) -> Option<f64> {
    if !held.runs_out {
        return None;
    }
    let Shape::Arc { centre, axis, .. } = held.shape else {
        return None;
    };
    let point = body.position(vertex);
    let others: BTreeSet<FaceId> = (body.edges_at(vertex).into_iter())
        .flat_map(|e| body.faces_of_edge(e))
        .filter(|f| !held.faces.contains(f))
        .collect();
    let mut others = others.into_iter();
    let (Some(wall), None) = (others.next(), others.next()) else {
        return None;
    };
    if !matches!(surface_of(body, wall), Some(Surface::Plane(_))) {
        return None;
    }
    let out = outward(body, wall, point)?;
    if out.dot(leaving).abs() > SMOOTH {
        return None;
    }
    // A round has to come out in front of the wall and a fill to go in
    // behind it.
    let n = if held.convex { out } else { -out };
    let radius = point.distance(centre);
    let radial = (point - centre) / radius;
    let a = n.dot(radial);
    if a >= -FLAT {
        return None;
    }
    let across = held.at(body, point)?.across_faces()?;
    let near = 8.0 * body.res_linear();
    let mut turn: f64 = 0.0;
    for delta in [
        Vec3::ZERO,
        across[0] * distances[0],
        across[1] * distances[1],
    ] {
        // A point of the section at the distance r from the axis is past
        // the plane by r a cos t, less what its height along the axis and
        // the vertex's own distance give, when the tool has turned by t.
        let r = radius + delta.dot(radial);
        let target = radius * a - delta.dot(axis) * n.dot(axis) + near;
        let most = -r * a;
        if r <= body.res_linear() || target >= most {
            return None;
        }
        turn = turn.max(std::f64::consts::PI - (target / most).max(-1.0).acos());
    }
    (turn > 0.0 && turn < std::f64::consts::PI).then_some(turn)
}

/// Edges blended together because each carries on smoothly into the next.
pub(crate) struct Chain {
    /// Each edge with the vertex it is entered from and left by, in order.
    pub(crate) links: Vec<(EdgeId, VertexId, VertexId)>,
    /// Whether the last edge leads back into the first.
    closed: bool,
}

/// The vertices of a straight edge or an arc, first to last.
fn ends_of(held: &Rolled) -> Option<[VertexId; 2]> {
    match held.shape {
        Shape::Straight { ends } | Shape::Arc { ends, .. } => Some(ends),
        Shape::Round { .. } => None,
    }
}

/// The direction an edge runs from its first vertex to its last, at one of
/// them.
fn ahead_at(body: &Body, held: &Rolled, vertex: VertexId) -> Option<Vec3> {
    ahead_from(body, held, body.position(vertex))
}

/// As [`ahead_at`], at any point of the edge.
fn ahead_from(body: &Body, held: &Rolled, position: Point3) -> Option<Vec3> {
    match held.shape {
        Shape::Straight { ends } => (body.position(ends[1]) - body.position(ends[0])).normalized(),
        Shape::Arc { centre, axis, .. } => axis.cross(position - centre).normalized(),
        Shape::Round { .. } => None,
    }
}

/// Runs of two or more blended edges, at least one of them an arc, that
/// meet in pairs at vertices where they carry on smoothly, share a face
/// and are both convex or both concave.
pub(crate) fn chains(body: &Body, rolled: &BTreeMap<EdgeId, Rolled>) -> Vec<Chain> {
    runs(body, rolled, false)
}

/// As [`chains`], and with `lone` every other edge that could be in a run
/// as a run of its own, and the runs that have no arc in them.
fn runs(body: &Body, rolled: &BTreeMap<EdgeId, Rolled>, lone: bool) -> Vec<Chain> {
    let eligible = |held: &Rolled| match held.shape {
        Shape::Arc { .. } => true,
        Shape::Straight { .. } => !held.has_round_wall(),
        Shape::Round { .. } => false,
    };
    // The vertices with exactly two eligible edges that carry on.
    let mut at: BTreeMap<VertexId, Vec<EdgeId>> = BTreeMap::new();
    for held in rolled.values().filter(|h| eligible(h)) {
        for vertex in ends_of(held).into_iter().flatten() {
            at.entry(vertex).or_default().push(held.edge);
        }
    }
    let mut next: BTreeMap<(EdgeId, VertexId), EdgeId> = BTreeMap::new();
    for (&vertex, edges) in &at {
        let &[a, b] = &edges[..] else { continue };
        let (ha, hb) = (&rolled[&a], &rolled[&b]);
        let shared = ha.faces.iter().any(|f| hb.faces.contains(f));
        let (Some(ta), Some(tb)) = (ahead_at(body, ha, vertex), ahead_at(body, hb, vertex)) else {
            continue;
        };
        if a == b || !shared || ha.convex != hb.convex || ta.cross(tb).norm() > 1e-7 {
            continue;
        }
        next.insert((a, vertex), b);
        next.insert((b, vertex), a);
    }
    let mut seen: BTreeSet<EdgeId> = BTreeSet::new();
    let mut found = Vec::new();
    for held in rolled.values().filter(|h| eligible(h)) {
        if seen.contains(&held.edge) {
            continue;
        }
        let Some([first, _]) = ends_of(held) else {
            continue;
        };
        // Walk back to the start of the run, or once round it.
        let (mut edge, mut from) = (held.edge, first);
        while let Some(&before) = next.get(&(edge, from)) {
            let ends = ends_of(&rolled[&before]).unwrap_or([from; 2]);
            let other = if ends[0] == from { ends[1] } else { ends[0] };
            (edge, from) = (before, other);
            if edge == held.edge {
                break;
            }
        }
        // Then forwards along it.
        let (start, entry) = (edge, from);
        let mut links = Vec::new();
        let mut closed = false;
        let (mut edge, mut from) = (start, entry);
        loop {
            let ends = ends_of(&rolled[&edge]).unwrap_or([from; 2]);
            let to = if ends[0] == from { ends[1] } else { ends[0] };
            links.push((edge, from, to));
            seen.insert(edge);
            match next.get(&(edge, to)) {
                Some(&after) if after == start => {
                    closed = true;
                    break;
                }
                Some(&after) if !seen.contains(&after) => (edge, from) = (after, to),
                _ => break,
            }
        }
        let has_arc = (links.iter()).any(|l| matches!(rolled[&l.0].shape, Shape::Arc { .. }));
        if lone || (links.len() >= 2 && has_arc) {
            found.push(Chain { links, closed });
        }
    }
    found
}

/// The tool for a chain. Its section at each junction is the ball's arc
/// between the two points of touch, closed outside the material for a
/// convex chain (inside it for a concave one, where a union changes
/// nothing): from each point of touch straight off its face, and across
/// beyond the edge. So no face of the tool lies on a face of the body,
/// and each side the tool sweeps crosses the body's face along the curve
/// where the ball touches it. For each edge the sides are swept along it
/// (planes along a straight edge, planes and cylinders round an arc); an
/// open chain is closed by flat ends.
fn chain_tool(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    corners: &BTreeMap<VertexId, Corner>,
    swings: &[swing::Swing],
    chain: &Chain,
    radius: f64,
) -> Result<(Body, Vec<Surface>), BlendError> {
    let mut spans: Vec<Span> = (chain.links.iter())
        .map(|&(edge, from, to)| Span {
            edge,
            points: [from, to].map(|vertex| body.position(vertex)),
            radii: [radius; 2],
            forwards: ends_of(&rolled[&edge]).map_or(true, |ends| ends[0] == from),
        })
        .collect();
    // A chain that comes straight to a corner where three blends meet in
    // a ball stops where a lone edge does: in the plane through the
    // ball's centre square to the edge, and the corner has the rest. One
    // that comes straight to a vertex where it swings about a sharp edge
    // with another round stops as short of it as a lone edge does, flat,
    // and the two are joined up there afterwards. Its other straight ends
    // among flat faces are a lone edge's too: mitred where another blend
    // meets it round a sharp edge, cut off in the plane of a wall that
    // leans, and run on through the faces it comes out of. Each of those
    // is a piece of a lone edge's tool, joined on to the run's.
    let mut pieces = Vec::new();
    if !chain.closed {
        let last = spans.len() - 1;
        for (index, end_of) in [(0, 0), (last, 1)] {
            let (edge, from, to) = chain.links[index];
            let vertex = if end_of == 0 { from } else { to };
            if let Shape::Arc {
                centre, axis, ends, ..
            } = rolled[&edge].shape
            {
                // An arc that runs smoothly into a wall turns on until the
                // wall has cut its blend off.
                let held = &rolled[&edge];
                let here = spans[index].points[end_of];
                let Some(natural) = ahead_from(body, held, here) else {
                    continue;
                };
                let leaving = if ends[0] == vertex { -natural } else { natural };
                let reach = [held.reach(radius); 2];
                if let Some(turn) = turned_out(body, held, reach, vertex, leaving) {
                    let hub = centre + axis * (here - centre).dot(axis);
                    let (sin, cos) = turn.sin_cos();
                    let radial = here - hub;
                    spans[index].points[end_of] =
                        hub + radial * cos + leaving * (radial.norm() * sin);
                }
                continue;
            }
            if !matches!(rolled[&edge].shape, Shape::Straight { .. }) {
                continue;
            }
            let [here, there] = [spans[index].points[end_of], spans[index].points[1 - end_of]];
            let length = here.distance(there);
            let Some(inward) = (there - here).normalized() else {
                continue;
            };
            let held = &rolled[&edge];
            // At a round wall it ends flat at the vertex, and where the wall
            // leans over is cut off by it afterwards.
            let flat = body
                .edges_at(vertex)
                .into_iter()
                .flat_map(|e| body.faces_of_edge(e))
                .filter(|f| !held.faces.contains(f))
                .all(|f| matches!(surface_of(body, f), Some(Surface::Plane(_))));
            if !flat {
                continue;
            }
            let (short, end) =
                straight_end(body, rolled, corners, swings, held, vertex, -inward, radius)?;
            // Short of a ball corner or a swing, or flat at the vertex, the
            // run's own tool is all there is. Any other end is made as a lone
            // edge's is, from a little short of the vertex: of the section
            // between the two faces, where the run's reaches off them, and
            // cut off there by itself, where the run's tool may come back
            // past the same plane further along.
            let lone = end.is_some() || (short < 0.0 && !corners.contains_key(&vertex));
            let stop = match &end {
                Some(end) => end.back,
                None if lone => 0.25 * held.reach(radius),
                None => short.max(0.0),
            };
            if stop >= length * (1.0 - 1e-9) {
                return Err(BlendError::TooLarge(edge));
            }
            let from = here + inward * stop;
            spans[index].points[end_of] = from;
            if lone {
                let to = here + inward * short;
                let (start, along) = if spans[index].forwards == (end_of == 1) {
                    (from, -inward)
                } else {
                    (to, inward)
                };
                let section = held.section(start, along, radius)?;
                let mut piece = extrude(&section, along * (stop - short))?;
                if let Some(end) = &end {
                    piece = end.cut(&piece)?;
                }
                pieces.push(piece);
            }
        }
    }
    let (mut tool, sides) = run_tool(body, rolled, corners, chain, &spans)?;
    for piece in &pieces {
        tool = unite(&tool, piece)?;
    }
    Ok((tool, sides))
}

/// How the tool of a straight edge ends at a vertex it has not been given a
/// place to stop at: how far short of the vertex, or past it where that is
/// negative, and what cuts it off there if it does not end square. The last
/// straight edge of a run ends as a lone edge does, or the two would not
/// meet where a run comes to the corner a lone edge is mitred at.
#[allow(clippy::too_many_arguments)]
fn straight_end(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    corners: &BTreeMap<VertexId, Corner>,
    swings: &[swing::Swing],
    held: &Rolled,
    vertex: VertexId,
    leaving: Vec3,
    radius: f64,
) -> Result<(f64, Option<mitre::Mitre>), BlendError> {
    if let Some(short) = swing::stop(swings, held.edge, vertex, radius) {
        return Ok((short, None));
    }
    if let Some(end) = mitre::mitre(
        body,
        vertex,
        &held.contacts(radius),
        rolled.values().map(|h| h.contacts(radius)),
    ) {
        return Ok((-end.past, Some(end)));
    }
    if let Some(corner) = corners.get(&vertex) {
        return Ok((corner.to_centre.dot(-leaving), None));
    }
    // The vertex may be the end of another edge of a bridged run.
    let there = (rolled.values())
        .find(|h| {
            matches!(h.shape, Shape::Straight { ends } if ends.contains(&vertex))
                && in_line(body, held, h)
        })
        .unwrap_or(held);
    let own = there.contacts(radius);
    Ok(
        match mitre::at_face(body, vertex, &own, rolled.values(), leaving) {
            Some(end) => (-end.past, Some(end)),
            None => (-run_on(body, there, vertex, leaving, radius)?, None),
        },
    )
}

/// A stretch of a chain between two places where its section is taken: a
/// whole edge, or a part of a straight one along which the radius of the
/// ball changes evenly.
struct Span {
    edge: EdgeId,
    /// Where it begins and where it ends.
    points: [Point3; 2],
    /// The radius of the ball at each.
    radii: [f64; 2],
    /// Whether it goes the way its edge does.
    forwards: bool,
}

/// The tool for a chain taken a span at a time, as [`chain_tool`] makes
/// it. Along a straight span whose radius changes the sections square to
/// the edge are still the ball's: the round is the cone over one of them
/// from the point of the edge's line where the radius would come to
/// nothing, and touches each face along a straight line that is not
/// parallel to the edge. The side off each face holds that line.
fn run_tool(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    corners: &BTreeMap<VertexId, Corner>,
    chain: &Chain,
    spans: &[Span],
) -> Result<(Body, Vec<Surface>), BlendError> {
    let first = chain.links[0].0;
    let unsupported = |edge, what| BlendError::Unsupported(edge, what);
    let widest = spans.iter().flat_map(|s| s.radii).fold(0.0, f64::max);
    // Beyond the edge from a point of it. Where the radius changes the
    // sides off the two faces must each lie in one plane from end to end
    // of a span, so they keep as far off the faces as the points off them
    // are, and meet in a line along the edge.
    let eased = spans.iter().any(|s| s.radii[0] != s.radii[1]);
    let past = |n0: Vec3, n1: Vec3| {
        if eased {
            (n0 + n1) / (1.0 + n0.dot(n1))
        } else {
            n0 + n1
        }
    };
    struct Section {
        point: Point3,
        /// The points of touch, in the order of the faces of the edge the
        /// section was made from.
        touches: [Point3; 2],
        /// Off each face from its point of touch, and beyond the edge.
        off: [Point3; 2],
        beyond: Point3,
        centre: Point3,
        ahead: Vec3,
    }
    // How far the sides reach off the faces. Round an arc whose faces
    // lead towards its axis (a rim that bends round a concave blend, say)
    // the points off them must stay well short of the axis, or the sides
    // swept round it would fold over.
    let mut reach = 2.0 * widest;
    for span in spans {
        let edge = span.edge;
        let held = &rolled[&edge];
        let Shape::Arc { centre, axis, .. } = held.shape else {
            continue;
        };
        for (point, radius) in span.points.into_iter().zip(span.radii) {
            let there = held
                .at(body, point)
                .ok_or(unsupported(edge, "a face with no normal"))?;
            let ball = point + there.to_centre(radius);
            let way = if held.convex { 1.0 } else { -1.0 };
            let [n0, n1] = there.normals;
            let starts = [0, 1].map(|k| there.touch(k, point, ball));
            for (from, step) in [(starts[0], n0), (starts[1], n1), (point, past(n0, n1))] {
                let out = (from - centre) - axis * (from - centre).dot(axis);
                let rho = out.norm();
                let Some(unit) = out.normalized() else {
                    continue;
                };
                let inwards = -(step * way).dot(unit);
                if inwards > FLAT {
                    reach = reach.min(0.5 * rho / inwards);
                }
            }
        }
    }
    // Nor may they come out through the far side of what they pass
    // through: the material behind the faces of a concave run, where the
    // tool is to add nothing, and the room in front of the faces of a
    // convex one, where it is to take nothing. Where they would, they go
    // half way.
    if let Ok(probe) = Probe::new(body) {
        for span in spans {
            let held = &rolled[&span.edge];
            let way = if held.convex { 1.0 } else { -1.0 };
            let ends = [0, 1].map(|end| Some((held.at(body, span.points[end])?, span.radii[end])));
            let between = (held.clone(), 0.5 * (span.radii[0] + span.radii[1]));
            for (there, radius) in ends.iter().flatten().chain([&between]) {
                let ball = there.point + there.to_centre(*radius);
                let [n0, n1] = there.normals;
                let starts = [0, 1].map(|k| there.touch(k, there.point, ball));
                let beyond = (there.point, past(n0, n1));
                for (from, step) in [(starts[0], n0), (starts[1], n1), beyond] {
                    let length = step.norm();
                    let Ok(hits) = probe.ray(from, step * way) else {
                        continue;
                    };
                    let clear = (hits.iter().map(|hit| hit.distance)).find(|&d| d > 1e-6 * radius);
                    if let Some(clear) = clear {
                        if clear <= reach * length * (1.0 + 1e-9) {
                            reach = reach.min(0.5 * clear / length);
                        }
                    }
                }
            }
        }
    }
    let section = |index: usize, end: usize| -> Result<Section, BlendError> {
        let span = &spans[index];
        let edge = span.edge;
        let held = &rolled[&edge];
        let (point, radius) = (span.points[end], span.radii[end]);
        let there = held
            .at(body, point)
            .ok_or(unsupported(edge, "a face with no normal"))?;
        let centre = point + there.to_centre(radius);
        let touches = [0, 1].map(|k| there.touch(k, point, centre));
        let way = if held.convex { reach } else { -reach };
        let off = [0, 1].map(|k| touches[k] + there.normals[k] * way);
        let beyond = point + past(there.normals[0], there.normals[1]) * way;
        ends_of(held).ok_or(unsupported(edge, "an edge with no ends"))?;
        let natural = ahead_from(body, held, point).ok_or(unsupported(edge, "no direction"))?;
        let ahead = if span.forwards { natural } else { -natural };
        Ok(Section {
            point,
            touches,
            off,
            beyond,
            centre,
            ahead,
        })
    };
    let count = spans.len();
    let junctions = if chain.closed { count } else { count + 1 };
    let mut sections = Vec::with_capacity(junctions);
    for i in 0..count {
        sections.push(section(i, 0)?);
    }
    // Open ends must not need to run on.
    if !chain.closed {
        sections.push(section(count - 1, 1)?);
        let last = chain.links[chain.links.len() - 1];
        for (j, link) in [(0, chain.links[0]), (count, last)] {
            let vertex = if j == 0 { link.1 } else { link.2 };
            let radius = if j == 0 {
                spans[0].radii[0]
            } else {
                spans[count - 1].radii[1]
            };
            let leaving = if j == 0 {
                -sections[j].ahead
            } else {
                sections[j].ahead
            };
            // An end that stops short of its vertex, at a corner's ball or
            // where it swings about a sharp edge, has no need to.
            if sections[j].point.distance(body.position(vertex)) > 1e-9 * radius {
                continue;
            }
            if corners.contains_key(&vertex)
                || run_on(body, &rolled[&link.0], vertex, leaving, radius)? != 0.0
            {
                return Err(unsupported(
                    link.0,
                    "a chain of blends that would run on past its end",
                ));
            }
        }
    }
    let scale = sections
        .iter()
        .map(|s| s.point.distance(s.centre))
        .fold(widest, f64::max);
    let close = |a: Point3, b: Point3| a.distance(b) <= 1e-7 * scale.max(1.0);

    // Points of junction j: 0, 1 the points of touch; 2, 3 off the faces;
    // 4 beyond the edge.
    let mut points = Vec::new();
    for s in &sections {
        points.extend(s.touches);
        points.extend(s.off);
        points.push(s.beyond);
    }
    // Where the ball's centre comes to the axis of an arc it stays there
    // while the ball turns: a round as tight as the corner it runs through.
    // Whatever of the section lies on the axis is then one point at both
    // ends of that link, and the tool comes to an edge along the axis.
    let mut same: Vec<usize> = (0..points.len()).collect();
    let root = |same: &[usize], mut i: usize| {
        while same[i] != i {
            i = same[i];
        }
        i
    };
    for (i, span) in spans.iter().enumerate() {
        let (j, k) = (i, (i + 1) % junctions);
        if j == k || !matches!(rolled[&span.edge].shape, Shape::Arc { .. }) {
            continue;
        }
        for kinds in [&[0usize, 1][..], &[2, 3], &[4]] {
            for &c in kinds {
                for &d in kinds {
                    let (near, far) = (5 * j + c, 5 * k + d);
                    if close(points[near], points[far]) {
                        let (a, b) = (root(&same, near), root(&same, far));
                        same[a.max(b)] = a.min(b);
                    }
                }
            }
        }
    }
    let mut slot = vec![usize::MAX; points.len()];
    let mut kept = Vec::new();
    for i in 0..points.len() {
        let first = root(&same, i);
        if slot[first] == usize::MAX {
            slot[first] = kept.len();
            kept.push(points[first]);
        }
        slot[i] = slot[first];
    }
    let index = |j: usize, k: usize| slot[5 * (j % junctions) + k];
    // A ring of corners less the sides that have come to a point.
    let ring_of = |ring: [(usize, Option<Bend>); 4]| -> Vec<(usize, Option<Bend>)> {
        (0..4)
            .filter(|&i| ring[i].0 != ring[(i + 1) % 4].0)
            .map(|i| ring[i])
            .collect()
    };
    let mut sewing = Sewing::new(kept);
    // The surfaces of the sides swept along the run. The flat ends of an
    // open run are not among them: where the rim carries on sharp past an
    // end, the round stops there in a step, which is part of that end.
    let mut beside: Vec<Surface> = Vec::new();
    for (i, span) in spans.iter().enumerate() {
        let edge = span.edge;
        let held = &rolled[&edge];
        let (j, k) = (i, (i + 1) % junctions);
        // The radius half way along, which is the radius all along unless
        // it changes.
        let radius = 0.5 * (span.radii[0] + span.radii[1]);
        let tapers = span.radii[0] != span.radii[1];
        if tapers && !matches!(held.shape, Shape::Straight { .. }) {
            return Err(unsupported(
                edge,
                "a round whose radius changes round an arc of a run",
            ));
        }
        // Match this edge's faces to the order of the points at each end.
        let matched = |s: &Section, junction: usize| -> Result<[usize; 2], BlendError> {
            let mut order = [0usize; 2];
            for (slot, touch) in order.iter_mut().zip(s.touches) {
                *slot = (0..2)
                    .find(|&n| close(touch, sections[junction].touches[n]))
                    .ok_or(unsupported(edge, "blends that do not meet smoothly"))?;
            }
            if order[0] == order[1] || !close(s.centre, sections[junction].centre) {
                return Err(unsupported(edge, "blends that do not meet smoothly"));
            }
            Ok(order)
        };
        let near = matched(&sections[j], j)?;
        let far = matched(&section(i, 1)?, k)?;
        // The point of section corner `c` (0..5 as above, in this edge's
        // order of faces) at either end.
        let at = |junction: usize, order: [usize; 2], c: usize| match c {
            0 | 1 => index(junction, order[c]),
            2 | 3 => index(junction, 2 + order[c - 2]),
            _ => index(junction, 4),
        };
        let arc = match held.shape {
            Shape::Arc { centre, axis, .. } => Some((centre, axis)),
            _ => None,
        };
        // The circle along the edge through a point, if the edge is an arc:
        // the way the edge goes from this end to the far one, however far
        // round that is, or back again.
        let turning = match held.shape {
            Shape::Arc { .. } if !span.forwards => -1.0,
            _ => 1.0,
        };
        let along = |p: Point3, back: bool| {
            arc.map(|(c, a)| Bend {
                centre: c + a * (p - c).dot(a),
                about: Some(a * if back { -turning } else { turning }),
                mark: i + 1,
            })
        };
        // The surface a side of the section sweeps along the edge.
        let ahead = sections[j].ahead;
        let swept = |x: Point3, y: Point3, far: Point3| -> Result<Surface, BlendError> {
            let no = || unsupported(edge, "a blend whose tool would need a cone");
            match arc {
                // The side goes from one end's points to the other's, which
                // are not straight along the edge from them.
                None if tapers => {
                    let side = (y - x).normalized().ok_or(no())?;
                    let run = (far - x).normalized().ok_or(no())?;
                    let normal = side.cross(run).normalized().ok_or(no())?;
                    Ok(Plane::new(x, normal, run).map_err(|_| no())?.into())
                }
                None => {
                    let side = (y - x).normalized().ok_or(no())?;
                    let normal = side.cross(ahead).normalized().ok_or(no())?;
                    Ok(Plane::new(x, normal, ahead).map_err(|_| no())?.into())
                }
                Some((c, a)) => {
                    let (hx, hy) = ((x - c).dot(a), (y - c).dot(a));
                    let radial = |p: Point3| (p - c) - a * (p - c).dot(a);
                    let (rx, ry) = (radial(x).norm(), radial(y).norm());
                    let size = x.distance(y);
                    if (hx - hy).abs() <= 1e-9 * size {
                        // Either end may lie on the axis itself.
                        let out = if rx >= ry { radial(x) } else { radial(y) };
                        let x_axis = out.normalized().ok_or(no())?;
                        Ok(Plane::new(x, a, x_axis).map_err(|_| no())?.into())
                    } else if (rx - ry).abs() <= 1e-9 * size {
                        let x_axis = (-radial(held.point)).normalized().ok_or(no())?;
                        Ok(Cylinder::new(c, a, rx, x_axis).map_err(|_| no())?.into())
                    } else {
                        // A cone about the edge's axis, which widens the way
                        // its own axis points, from the narrower end.
                        let (low, narrow) = if rx <= ry { (hx, rx) } else { (hy, ry) };
                        let rising = if (hy - hx) * (ry - rx) > 0.0 { a } else { -a };
                        let half_angle = (rx - ry).abs().atan2((hx - hy).abs());
                        let x_axis = (-radial(held.point)).normalized().ok_or(no())?;
                        Ok(Cone::new(c + a * low, rising, narrow, half_angle, x_axis)
                            .map_err(|_| no())?
                            .into())
                    }
                }
            }
        };
        // The way out of the tool through a side, at the middle of the edge.
        let middle = if tapers {
            span.points[0].lerp(span.points[1], 0.5)
        } else {
            held.point
        };
        let centre_mid = middle + held.to_centre(radius);
        let touch_mid = [0, 1].map(|m| held.touch(m, middle, centre_mid));
        let way = if held.convex { 1.0 } else { -1.0 };
        let across = |m: usize| {
            let d = touch_mid[m] - middle;
            d - held.normals[m] * d.dot(held.normals[m])
        };
        // Sides in order round the section: (corner, corner, way out).
        let sides = [
            (0, 2, across(0)),
            (2, 4, held.normals[0] * way),
            (4, 3, held.normals[1] * way),
            (3, 1, across(1)),
        ];
        // The section at the middle of the edge, where a point of each
        // side is to be had however far round the edge goes.
        let mid = [
            touch_mid[0],
            touch_mid[1],
            touch_mid[0] + held.normals[0] * (way * reach),
            touch_mid[1] + held.normals[1] * (way * reach),
            middle + past(held.normals[0], held.normals[1]) * (way * reach),
        ];
        for (a, b, outward) in sides {
            let (na, nb) = (at(j, near, a), at(j, near, b));
            let (fa, fb) = (at(k, far, a), at(k, far, b));
            let ring = ring_of([
                (na, along(sewing.points[na], false)),
                (fa, None),
                (fb, along(sewing.points[nb], true)),
                (nb, None),
            ]);
            // A side that lies along the axis sweeps nothing.
            if ring.len() < 3 {
                continue;
            }
            let surface = swept(sewing.points[na], sewing.points[nb], sewing.points[fa])?;
            if tapers && surface.signed_distance(sewing.points[fb]).abs() > 1e-9 * scale.max(1.0) {
                return Err(unsupported(
                    edge,
                    "a round whose radius changes beside a side that would twist",
                ));
            }
            let inside = arc.map(|_| (mid[a] + mid[b]) / 2.0);
            beside.push(surface.clone());
            sewing.face_round(surface, outward, &ring, inside)?;
        }
        // The face the ball sweeps.
        let towards = centre_mid - (touch_mid[0] + touch_mid[1]) / 2.0;
        let (a_near, a_far) = (at(j, near, 0), at(k, far, 0));
        let (b_near, b_far) = (at(j, near, 1), at(k, far, 1));
        let ring = ring_of([
            (a_near, along(sewing.points[a_near], false)),
            (a_far, Some(Bend::short(sections[k].centre))),
            (b_far, along(sewing.points[b_near], true)),
            (b_near, Some(Bend::short(sections[j].centre))),
        ]);
        let surface: Surface = match arc {
            Some((c, axis)) if ring.len() == 3 => {
                // The ball turning in place: part of the ball itself, its
                // poles and seam kept away from the patch.
                let hub = c + axis * (centre_mid - c).dot(axis);
                let bad = || unsupported(edge, "a blend of no size");
                let middle = (ring.iter().map(|&(n, _)| sewing.points[n] - hub))
                    .fold(Vec3::ZERO, |sum, v| sum + v)
                    .normalized()
                    .ok_or(bad())?;
                let pole = (sewing.points[ring[0].0] - sewing.points[ring[1].0])
                    .normalized()
                    .ok_or(bad())?;
                let pole = (pole - middle * pole.dot(middle))
                    .normalized()
                    .ok_or(bad())?;
                Sphere::new(hub, radius, pole, -middle)
                    .map_err(|_| bad())?
                    .into()
            }
            Some((c, axis)) => {
                let hub = c + axis * (centre_mid - c).dot(axis);
                let major = centre_mid.distance(hub);
                let outwards = (middle - c) - axis * (middle - c).dot(axis);
                let x_axis = (-outwards)
                    .normalized()
                    .ok_or(unsupported(edge, "a circle of no radius"))?;
                Torus::new(hub, axis, major, radius, x_axis)
                    .map_err(|_| unsupported(edge, "a blend round its own axis"))?
                    .into()
            }
            // The cone over the ball's arc: ruled between the arcs at the
            // two ends, which turn through one angle.
            None if tapers => {
                let bad = || unsupported(edge, "a blend of no size");
                let turn = |centre: Point3, a: usize, b: usize| {
                    let (start, end) = (sewing.points[a] - centre, sewing.points[b] - centre);
                    let normal = start.cross(end).normalized()?;
                    let circle = Circle::new(centre, normal, start.normalized()?, start.norm());
                    Some((circle.ok()?, start.cross(end).norm().atan2(start.dot(end))))
                };
                let (near, angle) = turn(sections[j].centre, a_near, b_near).ok_or(bad())?;
                let (far, _) = turn(sections[k].centre, a_far, b_far).ok_or(bad())?;
                let arcs = [near, far].map(|circle| NurbsCurve::arc(&circle, 0.0, angle));
                let [Ok(near), Ok(far)] = arcs else {
                    return Err(bad());
                };
                NurbsSurface::skin(&[near, far], None, 1)
                    .map_err(|_| bad())?
                    .into()
            }
            None => {
                let x_axis = (-towards - ahead * (-towards).dot(ahead))
                    .normalized()
                    .ok_or(unsupported(edge, "a blend of no size"))?;
                Cylinder::new(centre_mid, ahead, radius, x_axis)
                    .map_err(|_| unsupported(edge, "a blend of no size"))?
                    .into()
            }
        };
        // A point of the round at the middle of the edge.
        let inside = (arc.zip((-towards).normalized())).map(|(_, out)| centre_mid + out * radius);
        sewing.face_round(surface, towards, &ring, inside)?;
    }
    if !chain.closed {
        for j in [0, count] {
            let s = &sections[j];
            let outward = if j == 0 { -s.ahead } else { s.ahead };
            let x_axis = (s.touches[0] - s.centre)
                .normalized()
                .ok_or(unsupported(first, "a blend of no size"))?;
            let plane = Plane::new(s.centre, s.ahead, x_axis)
                .map_err(|_| unsupported(first, "a blend of no size"))?;
            sewing.face(
                plane.into(),
                outward,
                &[
                    (index(j, 0), None),
                    (index(j, 2), None),
                    (index(j, 4), None),
                    (index(j, 3), None),
                    (index(j, 1), Some(s.centre)),
                ],
            )?;
        }
    }
    let extremes = sewing.points.clone();
    Ok((sewing.solid.finish(&extremes)?, beside))
}

/// Rounds a run of edges with a radius that changes along it, each section
/// square to an edge an arc of a circle that touches both of its faces.
///
/// The edges are straight ones between planes and arcs of circles between
/// faces turned about their axes, each carrying on smoothly into the next:
/// the rim of a pocket's floor, say, or one straight edge by itself. Each
/// comes with the radius at places along it, as shares of the way from its
/// first vertex to its second: the first place is 0 and the last 1, and
/// between two places the radius changes evenly. Round an arc the radius
/// must be one all the way, and where two edges meet they must be given the
/// same radius.
///
/// Along a straight stretch whose radius changes the round's face is part
/// of a cone that is not a round one, as [`crate::blend_tapered`] makes for
/// one edge: it touches each face along a straight line. Where the radius
/// stops growing and starts to fall, and where such a stretch meets one of
/// constant radius, the round has a crease across it. A radius that
/// matches an arc's own leaves a part of a ball there, as [`blend_edges`]
/// does. A run that is not closed has to end where its edge meets faces
/// square to it.
///
/// A radius or a place that is not finite, a radius that is not positive
/// and places that are not in order from 0 to 1 are
/// `BlendError::BadRadius`. An edge that is in no such run, radii that
/// differ where two edges meet and a radius that changes round an arc are
/// `BlendError::Unsupported`. A radius too wide for what the run goes
/// round, so that the round of one stretch reaches into that of another,
/// is `BlendError::TooLarge`.
pub fn blend_tapered_chain(
    body: &Body,
    edges: &[(EdgeId, Vec<(f64, f64)>)],
) -> Result<Body, BlendError> {
    let mut laws: BTreeMap<EdgeId, &[(f64, f64)]> = BTreeMap::new();
    let mut rolled = BTreeMap::new();
    let mut widest: f64 = 0.0;
    for (edge, places) in edges {
        let sound = places.len() >= 2
            && places[0].0 == 0.0
            && places[places.len() - 1].0 == 1.0
            && places.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && (places.iter()).all(|&(_, radius)| radius.is_finite() && radius > 0.0);
        if !sound {
            return Err(BlendError::BadRadius);
        }
        if laws.insert(*edge, places).is_some() {
            return Err(BlendError::Unsupported(*edge, "an edge given twice"));
        }
        rolled.insert(*edge, analyse(body, *edge)?);
        widest = places.iter().fold(widest, |most, place| most.max(place.1));
    }
    let chains = runs(body, &rolled, true);
    let chained: BTreeSet<EdgeId> = (chains.iter())
        .flat_map(|c| c.links.iter().map(|l| l.0))
        .collect();
    if let Some(&edge) = rolled.keys().find(|edge| !chained.contains(edge)) {
        return Err(BlendError::Unsupported(
            edge,
            "a round that changes along an edge that is neither straight between planes nor an \
             arc that carries on from one",
        ));
    }
    let corners = BTreeMap::new();
    let mut result = body.clone();
    // Each run's stretches, and whether the run is closed.
    let mut made: Vec<(bool, Vec<Span>)> = Vec::new();
    for chain in &chains {
        let mut spans = Vec::new();
        for &(edge, from, to) in &chain.links {
            let held = &rolled[&edge];
            let unsupported = |what| BlendError::Unsupported(edge, what);
            let ends = body
                .edge_ends(edge)
                .ok_or(unsupported("an edge with no ends"))?;
            // The places in the order the run goes along the edge.
            let places: Vec<(f64, f64)> = if ends[0] == from {
                laws[&edge].to_vec()
            } else {
                (laws[&edge].iter().rev())
                    .map(|&(at, radius)| (1.0 - at, radius))
                    .collect()
            };
            let (start, end) = (body.position(from), body.position(to));
            let forwards = ends_of(held).map_or(true, |ends| ends[0] == from);
            if !matches!(held.shape, Shape::Straight { .. }) {
                if places.iter().any(|place| place.1 != places[0].1) {
                    return Err(unsupported(
                        "a round whose radius changes round an arc of a run",
                    ));
                }
                spans.push(Span {
                    edge,
                    points: [start, end],
                    radii: [places[0].1; 2],
                    forwards,
                });
                continue;
            }
            let place = |at: f64| {
                if at == 0.0 {
                    start
                } else if at == 1.0 {
                    end
                } else {
                    start.lerp(end, at)
                }
            };
            for pair in places.windows(2) {
                spans.push(Span {
                    edge,
                    points: [place(pair[0].0), place(pair[1].0)],
                    radii: [pair[0].1, pair[1].1],
                    forwards,
                });
            }
        }
        for (i, span) in spans.iter().enumerate() {
            let next = match spans.get(i + 1) {
                Some(next) => next,
                None if chain.closed => &spans[0],
                None => continue,
            };
            if (span.radii[1] - next.radii[0]).abs() > 1e-12 * widest {
                return Err(BlendError::Unsupported(
                    next.edge,
                    "rounds of different radii where their edges meet",
                ));
            }
        }
        let first = chain.links[0].0;
        let (tool, beside) = run_tool(body, &rolled, &corners, chain, &spans)?;
        result = if rolled[&first].convex {
            subtract(&result, &tool)?
        } else {
            unite(&result, &tool)?
        };
        // As for a run of one radius: a side of the tool that shows has cut
        // what stood beside the edge.
        let shows = |face| surface_of(&result, face).is_some_and(|s| beside.contains(s));
        if result.faces().any(shows) {
            return Err(BlendError::Unsupported(
                first,
                "a blend with too little room beside its edge",
            ));
        }
        made.push((chain.closed, spans));
    }
    // A radius may be given too wide for what the run goes round: the
    // rounds of two sides of a pocket then reach into each other, or the
    // round of one edge into that of another across the face between
    // them. The sections of the rounds show it. Where the ball touched the
    // body as it was given, what is left still has the point of touch on
    // its outside, and the crown of the round between two such points
    // too, unless a hole or a boss had the crown's place beforehand. And
    // somewhere along each edge the ball has to have rested on each of its
    // faces, as it has for a round of one radius: it need not all the way,
    // for a round runs on across the mouth of a hole.
    if let Some(first) = made.first().and_then(|run| run.1.first()) {
        let large = BlendError::TooLarge;
        let before = Probe::new(body).map_err(|_| large(first.edge))?;
        let after = Probe::new(&result).map_err(|_| large(first.edge))?;
        let on = |probe: &Probe<'_>, place| matches!(probe.contains(place), Ok(Enclosure::On(_)));
        let mut rested: BTreeMap<EdgeId, [bool; 2]> = BTreeMap::new();
        for (closed, spans) in &made {
            for (i, span) in spans.iter().enumerate() {
                let held = &rolled[&span.edge];
                // An open run ends on the faces at its ends, where the
                // section is no part of the round.
                let shares: &[f64] = if i + 1 == spans.len() && !closed {
                    &[0.25, 0.5, 0.75]
                } else {
                    &[0.25, 0.5, 0.75, 1.0]
                };
                for &share in shares {
                    let (point, radius) = match held.shape {
                        Shape::Arc { centre, axis, .. } => {
                            // Round the arc from its first point by a share
                            // of the angle to its last.
                            let (start, end) = (span.points[0] - centre, span.points[1] - centre);
                            let turn = axis.dot(start.cross(end)).atan2(start.dot(end));
                            let turn = match (span.forwards, turn > 0.0) {
                                (true, false) => turn + std::f64::consts::TAU,
                                (false, true) => turn - std::f64::consts::TAU,
                                _ => turn,
                            };
                            let (sin, cos) = (turn * share).sin_cos();
                            let flat = start - axis * start.dot(axis);
                            let up = start - flat;
                            (
                                centre + up + flat * cos + axis.cross(flat) * sin,
                                span.radii[0],
                            )
                        }
                        _ => (
                            span.points[0].lerp(span.points[1], share),
                            span.radii[0] + (span.radii[1] - span.radii[0]) * share,
                        ),
                    };
                    let there = held.at(body, point).ok_or(large(span.edge))?;
                    let centre = point + there.to_centre(radius);
                    let touches = [0, 1].map(|k| there.touch(k, point, centre));
                    let was = touches.map(|place| on(&before, place));
                    let rested = rested.entry(span.edge).or_insert([false; 2]);
                    for k in 0..2 {
                        rested[k] |= was[k];
                        if was[k] && !on(&after, touches[k]) {
                            return Err(large(span.edge));
                        }
                    }
                    let middle = (touches[0] + touches[1]) * 0.5 - centre;
                    let crown = centre + middle.normalized().ok_or(large(span.edge))? * radius;
                    let bare = match before.contains(crown) {
                        Ok(Enclosure::Inside) => held.convex,
                        Ok(Enclosure::Outside) => !held.convex,
                        _ => false,
                    };
                    if was == [true; 2] && bare && !on(&after, crown) {
                        return Err(large(span.edge));
                    }
                }
            }
        }
        if let Some((&edge, _)) = rested.iter().find(|(_, rested)| **rested != [true; 2]) {
            return Err(large(edge));
        }
    }
    if result.kind() != BodyKind::Solid {
        return Err(BlendError::Boolean(BooleanError::Unsupported(
            "a blend that would not leave a solid",
        )));
    }
    Ok(result)
}

#[cfg(test)]
mod descendant_tests {
    use super::*;
    use openkernel_geom::{Circle, Line};
    use openkernel_topo::BodyKind;

    fn segment(curve: &Curve, a: f64, b: f64, reverse: bool) -> (Body, EdgeId) {
        let mut body = Body::new(BodyKind::Wire);
        let vertices = [a, b].map(|t| {
            let p = body.add_point(curve.point(t));
            body.add_vertex(p)
        });
        let c = body.add_curve(
            curve.clone(),
            if reverse {
                Sense::Negative
            } else {
                Sense::Positive
            },
        );
        let edge = body.add_edge(Some(vertices), Some(c));
        let shell = body.add_shell(body.exterior());
        body.add_wire_edge(shell, edge);
        (body, edge)
    }

    #[test]
    fn descendants_require_resolvable_overlap_and_allow_extended_rails() {
        for scale in [0.01, 1., 100.] {
            let curves = [
                Curve::Line(Line::through(Vec3::ZERO, Vec3::X).unwrap()),
                Curve::Circle(
                    Circle::new(Vec3::new(2., 3., 4.) * scale, Vec3::Z, Vec3::X, scale).unwrap(),
                ),
            ];
            for curve in curves {
                // The circular interval crosses its principal-parameter seam.
                for reverse in [false, true] {
                    let (a, b) = if reverse { (4., 3.) } else { (3., 4.) };
                    let (before, edge) = segment(&curve, a, b, reverse);
                    for (lo, hi, expected) in [
                        (2.9, 4.1, true),
                        (3.2, 3.8, true),
                        (3.9, 4.2, true),
                        (4., 4.2, false),
                        (4.1, 4.2, false),
                    ] {
                        let (a, b) = if reverse { (hi, lo) } else { (lo, hi) };
                        let (after, candidate) = segment(&curve, a, b, reverse);
                        assert_eq!(
                            descendants(&before, edge, &after),
                            if expected { vec![candidate] } else { vec![] }
                        );
                    }
                }
            }
        }
    }
}
