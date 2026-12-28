//! Where two rounds, or two chamfers, turn a corner that no third one joins.
//!
//! At the foot of a square boss, or on the rim of an L at its inward corner,
//! two chosen edges meet with an upright edge that bends the other way. Each
//! one's tool would stop square at the corner and leave a notch between the
//! two. They run on instead until they meet, in a plane: two rounds of one
//! radius have their axes at one height over the face they share, and two
//! chamfers are flat. If the walls lean alike the plane holds the upright. If
//! not, it meets the wall of the lower one beside it, and the higher one goes
//! on along that wall as far as the plane.
//!
//! A tool that meets one flat face at its end, such as a drafted wall, ends
//! in the plane of that face as well, whether it runs into the wall or out
//! through it. One that meets a round face, such as the side of a boss, ends
//! on the surface of that face carried on under the edge.

use super::{outward, solve, surface_of, BlendError, Rolled, Shape, FLAT};
use crate::boolean::{intersect, subtract, unite};
use crate::sweep::{extrude, Profile};
use openkernel_geom::{intersect_curve_surface, Line, Surface};
use openkernel_math::{Frame, Interval, Point3, Vec3};
use openkernel_topo::{Body, FaceId, VertexId};
use std::collections::BTreeSet;

/// The end of a tool that meets another one at a corner, or a face.
pub(crate) struct Mitre {
    /// How far past the corner the tool has to run.
    pub(crate) past: f64,
    /// How far short of the corner the tool may be cut into: a run's tool
    /// has the section of a lone edge's from there on. Nothing for an end
    /// on a round surface, which no run is given.
    pub(crate) back: f64,
    /// A point of the plane the two meet in.
    point: Point3,
    /// Square to that plane, away from the tool.
    normal: Vec3,
    /// Out of the wall of the other one and up from the face they share, if
    /// the tool runs on along that wall. The point is then on it, where the
    /// other one ends and leaves it bare.
    wall: Option<[Vec3; 2]>,
    /// How far from the point the end of the tool can be.
    wide: f64,
    /// A solid bounded by the surface the tool ends on, where that is not a
    /// plane, and whether the tool keeps what is inside it.
    round: Option<(Body, bool)>,
}

impl Mitre {
    /// An end in the plane through a point given from the corner, which the
    /// edge comes nearer to by `rate` for every unit it runs on.
    fn new(
        own: &Reach,
        corner: Point3,
        point: Vec3,
        normal: Vec3,
        rate: f64,
        wall: Option<[Vec3; 2]>,
    ) -> Mitre {
        let past = [Vec3::ZERO, own.steps[0], own.steps[1]]
            .into_iter()
            .fold(0.0, |most: f64, p| most.max((point - p).dot(normal) / rate));
        let size = [point, own.steps[0], own.steps[1]]
            .into_iter()
            .fold(past, |most, p| most.max(p.norm()));
        Mitre {
            past: past + 0.25 * size,
            back: behind(own, point, normal, rate) + 0.25 * size,
            point: corner + point,
            normal,
            wall,
            wide: 8.0 * size,
            round: None,
        }
    }

    /// An end in the plane through `through`, which the edge comes nearer
    /// to by `rate` for every unit it runs on past `corner`.
    pub(crate) fn in_plane(
        own: &Reach,
        corner: Point3,
        through: Point3,
        normal: Vec3,
        rate: f64,
    ) -> Mitre {
        Mitre::new(own, corner, through - corner, normal, rate, None)
    }

    /// The tool without what lies beyond the plane, and beyond the wall.
    pub(crate) fn cut(&self, tool: &Body) -> Result<Body, BlendError> {
        if let Some((solid, inside)) = &self.round {
            return Ok(if *inside {
                intersect(tool, solid)?
            } else {
                subtract(tool, solid)?
            });
        }
        let (c, n) = (self.point, self.normal);
        let all = |n: Vec3| -> Result<Body, BlendError> {
            let x = (n.any_perpendicular()).expect("a unit vector has a perpendicular");
            let (x, y) = (x * self.wide, n.cross(x) * self.wide);
            let outline = Profile::polygon(n, &[c - x - y, c + x - y, c + x + y, c - x + y])?;
            Ok(extrude(&outline, n * self.wide)?)
        };
        let Some([wall, up]) = self.wall else {
            return Ok(subtract(tool, &all(n)?)?);
        };
        // What lies beyond both of two planes.
        let both = |a: Vec3, b: Vec3| -> Result<Body, BlendError> {
            let part = |v: Vec3, off: Vec3| (v - off * v.dot(off)).normalized();
            let (x, y) = (part(a, b).zip(part(b, a))).expect("the two planes cross");
            let along = x.cross(y).normalized().expect("they span a plane");
            let (x, y, z) = (x * self.wide, y * self.wide, along * self.wide);
            let c = c - z;
            let outline = Profile::polygon(along, &[c, c + x, c + x + y, c + y])?;
            Ok(extrude(&outline, z * 2.0)?)
        };
        // One edge along both heights would only graze the round where the
        // other one ends. The corner it gets here is a point of the round.
        let beside = subtract(&both(n, wall)?, &all(up)?)?;
        let beyond = unite(&beside, &both(up, wall)?)?;
        Ok(subtract(tool, &beyond)?)
    }
}

/// How far back from the corner a plane comes into the tool of an edge:
/// the plane through `point`, given from the corner, that the edge comes
/// nearer to by `rate` for every unit it runs on.
fn behind(own: &Reach, point: Vec3, normal: Vec3, rate: f64) -> f64 {
    [Vec3::ZERO, own.steps[0], own.steps[1]]
        .into_iter()
        .fold(0.0, |most: f64, p| most.max((p - point).dot(normal) / rate))
}

/// A chosen edge, and the steps from it to where its round or chamfer
/// touches its two faces, in their order.
pub(crate) struct Reach<'a> {
    pub(crate) held: &'a Rolled,
    pub(crate) steps: [Vec3; 2],
    pub(crate) round: bool,
}

/// The one face at a vertex that is not beside the edge, if there is one.
fn other_face(body: &Body, vertex: VertexId, held: &Rolled) -> Option<FaceId> {
    let faces: BTreeSet<_> = (body.edges_at(vertex).into_iter())
        .flat_map(|e| body.faces_of_edge(e))
        .filter(|f| !held.faces.contains(f))
        .collect();
    let mut faces = faces.into_iter();
    match (faces.next(), faces.next()) {
        (Some(face), None) => Some(face),
        _ => None,
    }
}

/// How a tool ends at a vertex with one other face that is neither square
/// to the edge nor along it: in the plane of that face, or on its surface if
/// it is round. A square end would stop short of a wall that leans away, cut
/// into one that leans over, and stick out of an open end that does. A cut
/// that comes out through a face may overhang it, and is left to.
pub(crate) fn at_face<'a>(
    body: &Body,
    vertex: VertexId,
    own: &Reach,
    others: impl IntoIterator<Item = &'a Rolled>,
    leaving: Vec3,
) -> Option<Mitre> {
    let face = other_face(body, vertex, own.held)?;
    let corner = body.position(vertex);
    let normal = outward(body, face, corner)?;
    let rate = normal.dot(leaving);
    if rate.abs() <= FLAT || (own.held.convex && rate > 0.0) {
        return None;
    }
    if !matches!(surface_of(body, face), Some(Surface::Plane(_))) {
        return Some(on_round(body, vertex, own, others, leaving)?.0);
    }
    if normal.cross(leaving).norm() <= FLAT {
        return None;
    }
    Some(Mitre::new(
        own,
        corner,
        Vec3::ZERO,
        normal * rate.signum(),
        rate.abs(),
        None,
    ))
}

/// Whether another of the edges to blend leaves a vertex beside a face.
fn blended_at<'a>(
    body: &Body,
    vertex: VertexId,
    face: FaceId,
    held: &Rolled,
    others: impl IntoIterator<Item = &'a Rolled>,
) -> bool {
    others.into_iter().any(|other| {
        other.edge != held.edge
            && other.faces.contains(&face)
            && body
                .edge_ends(other.edge)
                .is_some_and(|ends| ends.contains(&vertex))
    })
}

/// How a tool ends on the surface of the one other face at a vertex, where
/// that is a cylinder, a cone, a sphere or a torus, and how far past the
/// vertex the last of its section comes to the surface. `None` where part of
/// the section misses the surface or comes out of it again, and where the
/// face has a blend of its own at the vertex, one of `others`: what is between
/// the two is for their corner to say.
pub(crate) fn on_round<'a>(
    body: &Body,
    vertex: VertexId,
    own: &Reach,
    others: impl IntoIterator<Item = &'a Rolled>,
    leaving: Vec3,
) -> Option<(Mitre, f64)> {
    let face = other_face(body, vertex, own.held)?;
    if blended_at(body, vertex, face, own.held, others) {
        return None;
    }
    let surface = surface_of(body, face)?;
    let corner = body.position(vertex);
    let rate = outward(body, face, corner)?.dot(leaving);
    if rate.abs() <= FLAT {
        return None;
    }
    // What is cut away or filled in is within the triangle of the edge and
    // the two lines of touch.
    const SIDE: usize = 8;
    let [a, b] = own.steps;
    let section: Vec<Vec3> = (0..=SIDE)
        .flat_map(|i| (0..=SIDE - i).map(move |j| (i, j)))
        .map(|(i, j)| (a * i as f64 + b * j as f64) / SIDE as f64)
        .collect();
    let size = a.norm().max(b.norm());
    // Each point of the section comes to the surface where the line through
    // it does, nearest the vertex and going the same way through.
    let reach = 4.0 * size / rate.abs();
    let natural = surface.normal_near(corner)?.dot(leaving);
    let mut past = f64::NEG_INFINITY;
    for &step in &section {
        let line = Line::new(corner + step, leaving).ok()?;
        let from = line.parameter_of(corner + step);
        let met = intersect_curve_surface(
            &line.into(),
            Interval::new(from - reach, from + reach),
            surface,
            1e-3 * body.res_linear(),
        );
        let there = (met.parameters.iter())
            .map(|t| t - from)
            .filter(|t| {
                surface
                    .normal_near(corner + step + leaving * *t)
                    .is_some_and(|n| n.dot(leaving) * natural > 0.0)
            })
            .min_by(|s, t| s.abs().total_cmp(&t.abs()))?;
        past = past.max(there);
    }
    let run = past.max(0.0) + 0.25 * size;
    let beyond = |step: &Vec3| {
        surface.signed_distance(corner + *step + leaving * run) * natural.signum() > 0.0
    };
    if !section.iter().all(beyond) {
        return None;
    }
    let wide = 8.0 * (size + past.abs());
    let solid = solid_of(surface, corner, wide)?;
    // The natural normal of all of these points out of the solid.
    let mitre = Mitre {
        past: run,
        back: 0.0,
        point: corner,
        normal: leaving,
        wall: None,
        wide,
        round: Some((solid, natural > 0.0)),
    };
    Some((mitre, past))
}

/// A solid with a round surface for its side, whole or as far as `wide`
/// either way along the axis from a point.
fn solid_of(surface: &Surface, near: Point3, wide: f64) -> Option<Body> {
    match surface {
        Surface::Cylinder(c) => {
            let foot = c.point + c.axis * ((near - c.point).dot(c.axis) - wide);
            let frame = Frame::new(foot, c.axis, c.x_axis).ok()?;
            crate::cylinder(&frame, c.radius, 2.0 * wide).ok()
        }
        Surface::Cone(c) => {
            let grows = c.sin_half_angle / c.cos_half_angle;
            let at = (near - c.point).dot(c.axis);
            // No further back than the apex.
            let low = (at - wide).max(-c.radius / grows);
            let radius = |v: f64| (c.radius + v * grows).max(0.0);
            let frame = Frame::new(c.point + c.axis * low, c.axis, c.x_axis).ok()?;
            crate::cone(&frame, radius(low), radius(at + wide), at + wide - low).ok()
        }
        Surface::Sphere(s) => {
            let frame = Frame::new(s.centre, s.axis, s.x_axis).ok()?;
            crate::sphere(&frame, s.radius).ok()
        }
        Surface::Torus(t) if t.major_radius > t.minor_radius => {
            let frame = Frame::new(t.centre, t.axis, t.x_axis).ok()?;
            crate::torus(&frame, t.major_radius, t.minor_radius).ok()
        }
        _ => None,
    }
}

/// How the tool of one edge ends at a vertex where it has to meet the tool
/// of another. `None` where there is no such corner: three planes, two
/// chosen edges alike and a third that bends the other way.
pub(crate) fn mitre<'a>(
    body: &Body,
    vertex: VertexId,
    own: &Reach,
    others: impl Iterator<Item = Reach<'a>>,
) -> Option<Mitre> {
    let around = body.edges_at(vertex);
    if around.len() != 3 {
        return None;
    }
    let mut met = others.filter(|o| o.held.edge != own.held.edge && around.contains(&o.held.edge));
    let (other, None) = (met.next()?, met.next()) else {
        return None;
    };
    let corner = body.position(vertex);
    let leaving = |held: &Rolled| -> Option<Vec3> {
        let Shape::Straight { ends } = held.shape else {
            return None;
        };
        let far = if ends[0] == vertex { ends[1] } else { ends[0] };
        (corner - body.position(far)).normalized()
    };
    let (a, b) = (own.held, other.held);
    if a.convex != b.convex || a.has_round_wall() || b.has_round_wall() {
        return None;
    }
    let ahead = [leaving(a)?, leaving(b)?];
    let shared = a.faces.iter().position(|f| b.faces.contains(f))?;
    let theirs = b.faces.iter().position(|&f| f == a.faces[shared])?;
    let walls = [a.normals[1 - shared], b.normals[1 - theirs]];
    // The other wall faces back along the edge, so that the corner stands
    // out of a fill, or into what is cut away.
    let side = if a.convex { 1.0 } else { -1.0 };
    if walls[1].dot(ahead[0]) * side >= -FLAT || walls[0].dot(ahead[1]) * side >= -FLAT {
        return None;
    }
    let upright = around.iter().find(|&&e| e != a.edge && e != b.edge)?;
    let ends = body.edge_ends(*upright)?;
    let far = body.position(if ends[0] == vertex { ends[1] } else { ends[0] });
    let up = (far - corner).normalized()?;
    // How far along the upright each wall's contact line meets it. The step
    // across a wall is square to the edge.
    let along_upright = |step: Vec3| step.norm_squared() / step.dot(up);
    let heights = [
        along_upright(own.steps[1 - shared]),
        along_upright(other.steps[1 - theirs]),
    ];
    let near = body.res_linear();
    if !heights.iter().all(|h| h.is_finite() && *h > 0.0)
        || heights[0].max(heights[1]) >= far.distance(corner) - near
    {
        return None;
    }
    // Where the contact lines cross on the face the two edges share.
    let floor = outward(body, a.faces[shared], corner)?;
    let (s, t) = (own.steps[shared], other.steps[theirs]);
    let inner = solve(
        [s.normalized()?, t.normalized()?, floor],
        [s.norm(), t.norm(), 0.0],
    )?;
    let level = (heights[0] - heights[1]).abs() <= near;
    let normal = if level {
        up.cross(inner)
    } else if own.round {
        ahead[0] - ahead[1]
    } else {
        // It holds the line where the chamfers cross, and runs beside the
        // upright.
        let flat = |r: &Reach, along: Vec3| along.cross(r.steps[1] - r.steps[0]);
        flat(own, ahead[0]).cross(flat(&other, ahead[1])).cross(up)
    };
    let normal = normal.normalized()?;
    let normal = normal * normal.dot(ahead[0]).signum();
    let rate = normal.dot(ahead[0]);
    if rate <= FLAT {
        return None;
    }
    let (wall, point) = if !level && heights[0] > heights[1] {
        let rest = other.steps[1 - theirs];
        let wall = walls[1] * walls[1].dot(ahead[0]).signum();
        let up = floor * rest.dot(floor).signum();
        let point = solve([normal, wall, up], [normal.dot(inner), 0.0, rest.dot(up)])?;
        (Some([wall, up]), point)
    } else {
        (None, inner)
    };
    let mut end = Mitre::new(own, corner, point, normal, rate, wall);
    if let Some([wall, _]) = wall {
        // Beyond the plane it is cut off only beyond the wall as well, but
        // below where the other one rests on the wall, all of it is.
        let size = end.past.max(end.back);
        end.back = (end.back).max(behind(own, point, wall, wall.dot(ahead[0])) + 0.25 * size);
    }
    Some(end)
}
