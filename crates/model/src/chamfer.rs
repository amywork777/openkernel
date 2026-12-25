//! Edge chamfers: cutting edges off with a flat, or filling them in with
//! one.
//!
//! A chamfer joins a line on each of an edge's two faces, each a given
//! distance from the edge measured across it. Like a blend (`blend.rs`)
//! it is made with a tool, a small solid that is the material between the
//! edge and the new face: a triangle across the edge, pushed along a
//! straight edge or turned about the axis of a circular one. A convex
//! edge has its tool cut away and a concave one has it added, by the
//! ordinary booleans, so chamfers that meet at a corner cut each other
//! there and the corner comes to a point where their flats cross.

use crate::blend::mitre::{at_face, mitre, Mitre, Reach};
use crate::blend::section::{BlendSection, Ends};
use crate::blend::{analyse, outward, BlendError, Rolled, Shape, Wall};
use crate::boolean::{intersect, subtract, unite};
use crate::primitives::ModelError;
use crate::sweep::{extrude, revolve, revolve_through, taper, Profile, ProfileCurve, ProfileSide};
use openkernel_geom::{intersect_curve_surface, Curve, Line};
use openkernel_math::{Interval, Point3, Vec3};
use openkernel_topo::{Body, EdgeId, FaceId, VertexId};
use std::collections::{BTreeMap, BTreeSet};

/// Sines of angles below this are zero.
const FLAT: f64 = 1e-9;

const TURNING: &str =
    "blends with a section of their own that turn a corner whose third edge bends the other way";

const STRAIGHT: &str = "a tapering blend along an edge that is not a straight one between planes";

/// An edge to chamfer and how far the flat reaches across each face.
struct Cut {
    held: Rolled,
    /// Across the faces in the order of `held.faces`.
    distances: [f64; 2],
    /// What joins the two faces where it is not a flat: the section of a
    /// blend that has one of its own (`blend_edges_with_section`).
    join: Option<BlendSection>,
    /// The end of the edge at which the distances are as given, and what
    /// they are multiplied by at its other end, if they change along it.
    taper: Option<(VertexId, f64)>,
}

impl Cut {
    /// Point and forward tangent a distance along wall k, in section.
    fn setback(&self, point: Point3, k: usize, across: Vec3) -> Result<(Point3, Vec3), BlendError> {
        let d = self.distances[k];
        match self.held.walls[k] {
            Wall::Flat => Ok((point + across * d, across)),
            Wall::Round { axis, radius } => {
                if d >= 2.0 * radius {
                    return Err(BlendError::TooLarge(self.held.edge));
                }
                let angle = 2.0 * (0.5 * d / radius).asin();
                let centre = self.held.across(point, axis);
                let radial = (point - centre) / radius;
                let (sin, cos) = angle.sin_cos();
                Ok((
                    centre + (radial * cos + across * sin) * radius,
                    across * cos - radial * sin,
                ))
            }
        }
    }

    /// Leave the selected wall at the requested angle to its local
    /// tangent. Take the first hit only: the far side of a cylinder
    /// cannot bound the chamfer.
    fn angled(
        &mut self,
        body: &Body,
        face: FaceId,
        angle: f64,
        across: [Vec3; 2],
    ) -> Result<(), BlendError> {
        let fail = || BlendError::TooLarge(self.held.edge);
        let k = self
            .held
            .faces
            .iter()
            .position(|&f| f == face)
            .ok_or(BlendError::Unsupported(
                self.held.edge,
                "a face given for a chamfer that is not at its edge",
            ))?;
        let other = 1 - k;
        let p = self.held.point;
        let (start, tangent) = self.setback(p, k, across[k])?;
        let axis = across[k]
            .cross(across[other])
            .normalized()
            .ok_or_else(fail)?;
        let (sin, cos) = angle.sin_cos();
        if angle >= std::f64::consts::PI || sin <= FLAT {
            return Err(fail());
        }
        let direction = axis.cross(tangent) * sin - tangent * cos;
        let line = Curve::Line(Line::new(start, direction).map_err(|_| fail())?);
        let surface = body
            .face(self.held.faces[other])
            .surface
            .and_then(|id| body.surface(id).def.as_basic())
            .ok_or_else(fail)?;
        let tol = body.res_linear();
        let hits = intersect_curve_surface(&line, Interval::new(tol, f64::INFINITY), surface, tol);
        let end = line.point(*hits.parameters.first().ok_or_else(fail)?);
        let forward = (end - p).dot(across[other]);
        if forward <= tol {
            return Err(fail());
        }
        self.distances[other] = p.distance(end);
        Ok(())
    }

    fn section(&self, point: Point3, along: Vec3) -> Result<Profile, BlendError> {
        let across = self.held.across_faces().ok_or(BlendError::Unsupported(
            self.held.edge,
            "an edge with no direction across it",
        ))?;
        let end = |k: usize| self.setback(point, k, across[k]);
        let ((first, from_first), (second, from_second)) = (end(0)?, end(1)?);
        let join = match &self.join {
            None => ProfileSide::Line { to: second }.into(),
            Some(shape) => {
                let curvature = |k: usize, at: Point3| match self.held.walls[k] {
                    Wall::Flat => Vec3::ZERO,
                    Wall::Round { axis, radius } => {
                        (self.held.across(point, axis) - at) / (radius * radius)
                    }
                };
                let ends = Ends {
                    at: [first, second],
                    leaving: [from_first, from_second],
                    curvature: [curvature(0, first), curvature(1, second)],
                };
                // A section that cannot be placed has ends too far round
                // its walls for their tangents to cross behind them.
                let curve = (shape.curve(&ends)).ok_or(BlendError::TooLarge(self.held.edge))?;
                // A section leaves a round wall along it and has to keep to
                // the side of it that its far end is on. One flatter there
                // than the wall would cross it, and would not be a blend.
                for k in 0..2 {
                    let Wall::Round { axis, radius } = self.held.walls[k] else {
                        continue;
                    };
                    let centre = self.held.across(point, axis);
                    let off = |p: Point3| p.distance(centre) - radius;
                    let far = off(ends.at[1 - k]);
                    let domain = curve.domain();
                    let crosses = (1..64).any(|i| {
                        let p = curve.point(domain.at(i as f64 / 64.0));
                        off(p) * far.signum() < -1e-12 * radius
                    });
                    if far.abs() <= 1e-12 * radius || crosses {
                        return Err(BlendError::Tool(ModelError::BadProfile(
                            "a blend's section crosses the round face it leaves",
                        )));
                    }
                }
                ProfileCurve::Spline(curve)
            }
        };
        Ok(self
            .held
            .tool_outline(point, along, [first, second], join)?)
    }

    /// The steps from the edge to where the flat meets the faces.
    fn contacts(&self) -> Option<Reach<'_>> {
        let [a, b] = self.held.across_faces()?;
        let steps = [a * self.distances[0], b * self.distances[1]];
        Some(Reach {
            held: &self.held,
            steps,
            round: false,
        })
    }

    fn reach(&self) -> f64 {
        self.distances[0].max(self.distances[1])
    }
}

/// How far past the vertex at one end of a straight edge its tool runs
/// on. Where every other face at the vertex faces along the edge, the
/// chamfer runs out through them, and the tool reaches far enough to
/// clear them. Where one faces back, the chamfer stops at the vertex.
fn run_on(body: &Body, cut: &Cut, vertex: VertexId, leaving: Vec3) -> f64 {
    run_on_rate(body, cut, vertex, leaving) * cut.reach()
}

/// How far a tool runs on past a vertex (see [`run_on`]) for each unit that
/// it reaches across its faces.
fn run_on_rate(body: &Body, cut: &Cut, vertex: VertexId, leaving: Vec3) -> f64 {
    let position = body.position(vertex);
    let mut steepest: f64 = 0.0;
    for edge in body.edges_at(vertex) {
        for face in body.faces_of_edge(edge) {
            if cut.held.faces.contains(&face) {
                continue;
            }
            let Some(normal) = outward(body, face, position) else {
                return 0.0;
            };
            let cosine = normal.dot(leaving);
            if cosine <= FLAT {
                return 0.0;
            }
            steepest = steepest.max((1.0 - cosine * cosine).max(0.0).sqrt() / cosine);
        }
    }
    if steepest <= FLAT {
        // Square to the edge: the tool ends flush with the face.
        return 0.0;
    }
    1.25 * steepest + 0.25
}

/// The tool of a cut whose distances change evenly along its straight edge,
/// from those given at `from` to `ratio` times them at the other end: a
/// piece of the cone over its section from the point of the edge's line
/// where they would come to nothing.
fn tapering(
    body: &Body,
    cuts: &BTreeMap<EdgeId, Cut>,
    cut: &Cut,
    ends: [VertexId; 2],
    (from, ratio): (VertexId, f64),
) -> Result<Body, BlendError> {
    let held = &cut.held;
    let ends = if ends[0] == from {
        ends
    } else {
        [ends[1], ends[0]]
    };
    let [start, end] = ends.map(|v| body.position(v));
    let length = start.distance(end);
    let along = (end - start) / length;
    let across = held.across_faces().ok_or(BlendError::Unsupported(
        held.edge,
        "an edge with no direction across it",
    ))?;
    // The section a length along the edge from the start is the one given
    // made larger or smaller by 1 + slope × length.
    let slope = (ratio - 1.0) / length;
    let own = |size: f64| Reach {
        held,
        steps: [0, 1].map(|k| across[k] * (cut.distances[k] * size)),
        round: false,
    };
    // Where the tool ends, as lengths along the edge from its start, and how
    // large its section is there.
    let mut stations = [(0.0, 1.0), (length, ratio)];
    let mut mitres = [None, None];
    for (k, (v, sign)) in [(ends[0], -1.0), (ends[1], 1.0)].into_iter().enumerate() {
        let (at, size) = stations[k];
        if size <= 0.0 {
            // The blend comes to a point here, and so does its tool.
            continue;
        }
        let leaving = along * sign;
        let others = cuts.values().filter_map(Cut::contacts);
        if mitre(body, v, &own(size), others).is_some() {
            return Err(BlendError::Unsupported(held.edge, TURNING));
        }
        // How far the tool runs on past this end if its section is of a
        // size there, and the plane it ends in if it ends in a face's.
        let past = |size: f64| -> (f64, Option<Mitre>) {
            match at_face(body, v, &own(size), cuts.values().map(|c| &c.held), leaving) {
                Some(mitre) => (mitre.past, Some(mitre)),
                None => (
                    run_on_rate(body, cut, v, leaving) * cut.reach() * size,
                    None,
                ),
            }
        };
        // That is in proportion to the size, and the size goes on changing
        // past the end: run = first × (size + slope × sign × run) / size.
        let (first, _) = past(size);
        let rate = first / size * slope * sign;
        if rate >= 1.0 - FLAT {
            return Err(BlendError::TooLarge(held.edge));
        }
        let run = first / (1.0 - rate);
        if run > 0.0 {
            let size = size + slope * sign * run;
            let (run, met) = past(size);
            stations[k] = (at + sign * run, size);
            mitres[k] = met;
        }
    }
    // The cone over the larger end, as far as the smaller.
    let (large, small) = if stations[0].1 >= stations[1].1 {
        (stations[0], stations[1])
    } else {
        (stations[1], stations[0])
    };
    let shaped = Cut {
        held: held.clone(),
        distances: cut.distances.map(|d| d * large.1),
        join: cut.join.clone(),
        taper: None,
    };
    let section = shaped.section(start + along * large.0, along)?;
    // The far vertex itself where the blend comes to a point at it.
    let apex = if ratio == 0.0 {
        end
    } else {
        start + along * (length / (1.0 - ratio))
    };
    let mut tool = taper(&section, apex, small.1 / large.1)?;
    for mitre in mitres.iter().flatten() {
        tool = mitre.cut(&tool)?;
    }
    Ok(tool)
}

/// A cut carried on past one of its ends, along its line or round its arc.
struct Onward {
    cut: Cut,
    corner: Point3,
    ahead: Vec3,
    /// The centre of an arc and the axis it goes on anticlockwise about.
    about: Option<(Point3, Vec3)>,
    /// Across the face shared with the other cut, and across its own wall,
    /// to the edges of the flat.
    step: Vec3,
    down: Vec3,
}

impl Onward {
    fn new(body: &Body, cut: &Cut, vertex: VertexId, shared: FaceId) -> Option<Onward> {
        let corner = body.position(vertex);
        let held = cut.held.at(body, corner)?;
        let (ahead, about) = match held.shape {
            Shape::Straight { ends } => {
                let far = if ends[0] == vertex { ends[1] } else { ends[0] };
                ((corner - body.position(far)).normalized()?, None)
            }
            Shape::Arc {
                centre, axis, ends, ..
            } => {
                let axis = if ends[1] == vertex { axis } else { -axis };
                let ahead = axis.cross(corner - centre).normalized()?;
                (ahead, Some((centre, axis)))
            }
            Shape::Round { .. } => return None,
        };
        let k = held.faces.iter().position(|&f| f == shared)?;
        let steps = held.across_faces()?;
        let step = steps[k] * cut.distances[k];
        let down = steps[1 - k] * cut.distances[1 - k];
        Some(Onward {
            cut: Cut {
                held,
                distances: cut.distances,
                join: cut.join.clone(),
                taper: None,
            },
            corner,
            ahead,
            about,
            step,
            down,
        })
    }

    /// The point of the shared face a length past the corner and a share of
    /// the way across from the wall to the edge of the flat.
    fn place(&self, past: f64, share: f64) -> Point3 {
        let from = self.corner + self.step * share;
        match self.about {
            None => from + self.ahead * past,
            Some((centre, axis)) => {
                let (sin, cos) = (past / self.corner.distance(centre)).sin_cos();
                let radial = from - centre;
                centre + radial * cos + axis.cross(radial) * sin
            }
        }
    }

    /// How far a point of the shared face is across it from this edge.
    fn across(&self, p: Point3) -> f64 {
        match self.about {
            None => (p - self.corner).dot(self.step) / self.step.norm(),
            Some((centre, _)) => {
                let outwards = self.step.dot(self.corner - centre).signum();
                (p.distance(centre) - self.corner.distance(centre)) * outwards
            }
        }
    }

    /// How far behind the wall the tool reaches, as a share of the step.
    fn behind(&self) -> f64 {
        self.about.map_or(1.0, |(centre, _)| {
            (0.5 * self.corner.distance(centre) / self.step.norm()).min(1.0)
        })
    }

    /// All that is outside the flat, for a length past the corner. An arc
    /// turns away from its own end there, so this reaches back beyond the
    /// wall as well.
    fn tool(&self, past: f64) -> Result<Body, BlendError> {
        let back = self.step * -self.behind();
        let c = self.corner;
        let section = [c + self.step, c + self.down, c + self.down + back, c + back];
        let section = Profile::polygon(self.ahead, &section)?;
        Ok(match self.about {
            None => extrude(&section, self.ahead * past)?,
            Some((centre, axis)) => {
                let angle = past / self.corner.distance(centre);
                revolve_through(&section, centre, axis, angle)
                    .map_err(|_| BlendError::TooLarge(self.cut.held.edge))?
            }
        })
    }
}

/// What two chamfers share where they turn a corner of three edges and the
/// third edge bends the other way. Neither tool goes past the corner, and
/// between them is what both would take if they did. Two straight edges have
/// their tools carried on instead (see [`mitre`]).
fn corner_piece(
    body: &Body,
    cuts: &BTreeMap<EdgeId, Cut>,
    vertex: VertexId,
) -> Result<Option<(bool, Body)>, BlendError> {
    let around = body.edges_at(vertex);
    let met: Vec<&Cut> = around.iter().filter_map(|e| cuts.get(e)).collect();
    let (&[a, b], 3) = (&met[..], around.len()) else {
        return Ok(None);
    };
    if a.held.convex != b.held.convex || a.held.has_round_wall() || b.held.has_round_wall() {
        return Ok(None);
    }
    let shared = (a.held.faces.iter()).find(|f| b.held.faces.contains(f));
    let onward = |cut| Onward::new(body, cut, vertex, *shared?);
    let (Some(one), Some(two)) = (onward(a), onward(b)) else {
        return Ok(None);
    };
    // The other wall faces back along the edge.
    let side = if a.held.convex { 1.0 } else { -1.0 };
    let back = |from: &Onward, other: &Onward| {
        let held = &other.cut.held;
        (held.faces.iter().zip(held.normals))
            .find(|(f, _)| Some(*f) != shared)
            .is_some_and(|(_, n)| n.dot(from.ahead) * side < -FLAT)
    };
    if !back(&one, &two) || !back(&two, &one) {
        return Ok(None);
    }
    // How far each goes on before it is out of reach of the other flat, all
    // the way across.
    let crossing = |from: &Onward, other: &Onward, share: f64| -> Option<f64> {
        let wide = other.step.norm();
        let gap = |s: f64| other.across(from.place(s, share)) - wide;
        let size = |o: &Onward| o.about.map(|(centre, _)| o.corner.distance(centre));
        let round = size(from).or_else(|| size(other).map(|r| 2.0 * r))?;
        let most = round * std::f64::consts::PI;
        let parts = 512;
        let (mut low, mut high) = (0..parts)
            .map(|k| [k, k + 1].map(|k| most * f64::from(k) / f64::from(parts)))
            .find(|&[low, high]| gap(low) < 0.0 && gap(high) >= 0.0)
            .map(|[low, high]| (low, high))?;
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            if gap(middle) < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(high)
    };
    let past = |from: &Onward, other: &Onward| -> Option<f64> {
        let edge = crossing(from, other, 1.0)?;
        let most = [0.0, -from.behind()]
            .into_iter()
            .filter_map(|share| crossing(from, other, share))
            .fold(edge, f64::max);
        Some(most + 0.1 * other.step.norm())
    };
    let large = BlendError::TooLarge(a.held.edge);
    let first = one.tool(past(&one, &two).ok_or(large.clone())?)?;
    let second = two.tool(past(&two, &one).ok_or(large)?)?;
    Ok(Some((a.held.convex, intersect(&first, &second)?)))
}

fn apply(body: &Body, cuts: &BTreeMap<EdgeId, Cut>) -> Result<Body, BlendError> {
    let mut tools = BTreeMap::new();
    for cut in cuts.values() {
        let held = &cut.held;
        let tool = match held.shape {
            Shape::Round { centre, axis } => {
                let across = axis
                    .cross(held.point - centre)
                    .normalized()
                    .ok_or(BlendError::Unsupported(held.edge, "a circle of no radius"))?;
                let section = cut.section(held.point, across)?;
                revolve(&section, centre, axis).map_err(|_| BlendError::TooLarge(held.edge))?
            }
            Shape::Arc { .. } => {
                crate::blend::arc_tool(body, held, cut.distances, |held, start, tangent| {
                    Cut {
                        held,
                        distances: cut.distances,
                        join: cut.join.clone(),
                        taper: None,
                    }
                    .section(start, tangent)
                })?
            }
            Shape::Straight { ends } => {
                if let Some(taper) = cut.taper {
                    let tool = tapering(body, cuts, cut, ends, taper)?;
                    tools.insert(held.edge, (held.convex, tool));
                    continue;
                }
                let [start, end] = ends.map(|v| body.position(v));
                let length = start.distance(end);
                let along = (end - start) / length;
                let own = cut.contacts();
                let mut mitres = [None, None];
                for (k, (v, leaving)) in [(ends[0], -along), (ends[1], along)]
                    .into_iter()
                    .enumerate()
                {
                    let Some(own) = own.as_ref() else {
                        continue;
                    };
                    let others = cuts.values().filter_map(Cut::contacts);
                    let met = mitre(body, v, own, others);
                    if met.is_some() && cut.join.is_some() {
                        // Two flats meet in a plane; two curved sections
                        // do so only if they are alike.
                        return Err(BlendError::Unsupported(held.edge, TURNING));
                    }
                    mitres[k] = met
                        .or_else(|| at_face(body, v, own, cuts.values().map(|c| &c.held), leaving));
                }
                let past = |k: usize, leaving: Vec3| match &mitres[k] {
                    Some(mitre) => mitre.past,
                    None => run_on(body, cut, ends[k], leaving),
                };
                let (before, after) = (past(0, -along), past(1, along));
                let section = cut.section(start - along * before, along)?;
                let mut tool = extrude(&section, along * (length + before + after))?;
                for mitre in mitres.iter().flatten() {
                    tool = mitre.cut(&tool)?;
                }
                tool
            }
        };
        tools.insert(held.edge, (held.convex, tool));
    }
    // An isolated bevel ends in a radial cap. At smooth junctions
    // those caps are internal: join the tools before cutting the body,
    // or the next cut has coincident edges at the previous cap.
    if cuts
        .values()
        .any(|c| matches!(c.held.shape, Shape::Arc { .. }))
    {
        let rolled = cuts
            .iter()
            .map(|(&id, cut)| (id, cut.held.clone()))
            .collect();
        for chain in crate::blend::chains(body, &rolled) {
            let first = chain.links[0].0;
            let (convex, mut joined) = tools.remove(&first).unwrap();
            for &(edge, _, _) in &chain.links[1..] {
                let (_, tool) = tools.remove(&edge).unwrap();
                joined = unite(&joined, &tool)?;
            }
            tools.insert(first, (convex, joined));
        }
    }
    let corners = (cuts.values())
        .filter(|cut| matches!(cut.held.shape, Shape::Arc { .. }))
        .filter_map(|cut| body.edge_ends(cut.held.edge))
        .flatten()
        .collect::<BTreeSet<_>>();
    let mut pieces = Vec::new();
    for vertex in corners {
        let Some(piece) = corner_piece(body, cuts, vertex)? else {
            continue;
        };
        // The piece is what two flats would both take.
        if let Some(cut) = cuts.values().find(|cut| cut.join.is_some()) {
            return Err(BlendError::Unsupported(cut.held.edge, TURNING));
        }
        pieces.push(piece);
    }
    let mut result = body.clone();
    for (convex, tool) in tools.values().chain(&pieces) {
        result = if *convex {
            subtract(&result, tool)?
        } else {
            unite(&result, tool)?
        };
    }
    Ok(result)
}

fn sized(distance: f64) -> Result<f64, BlendError> {
    if distance.is_finite() && distance > 0.0 {
        Ok(distance)
    } else {
        Err(BlendError::BadRadius)
    }
}

fn analysed(body: &Body, edge: EdgeId) -> Result<Rolled, BlendError> {
    if !body.contains(edge) {
        return Err(BlendError::NotAnEdge(edge));
    }
    let held = analyse(body, edge)?;
    if matches!(held.walls, [Wall::Round { .. }, Wall::Round { .. }]) {
        return Err(BlendError::Unsupported(
            edge,
            "an edge between two cylinders",
        ));
    }
    Ok(held)
}

/// The distances in the order of the edge's faces, given the face the
/// first is measured across.
fn ordered(
    held: &Rolled,
    face: FaceId,
    on_face: f64,
    on_other: f64,
) -> Result<[f64; 2], BlendError> {
    match held.faces.iter().position(|&f| f == face) {
        Some(0) => Ok([on_face, on_other]),
        Some(_) => Ok([on_other, on_face]),
        None => Err(BlendError::Unsupported(
            held.edge,
            "a face given for a chamfer that is not at its edge",
        )),
    }
}

/// A section given from `face` to the edge's other face, as it runs from
/// the first of the edge's faces as they are held to the second.
fn named_from(held: &Rolled, face: FaceId, section: &BlendSection) -> BlendSection {
    if held.faces[0] == face {
        section.clone()
    } else {
        section.from_other_face()
    }
}

/// Cuts edges of a solid off with flats that reach the same distance
/// across both faces of each edge.
///
/// Straight edges can join two planes or a plane and a cylinder parallel
/// to the edge. Distances on a cylinder are chord lengths (less than the
/// diameter). A circle or arc can join planes, cylinders or cones about
/// its axis. Convex arcs can run out through planar end faces. A convex edge is
/// cut off and a concave one filled in. Chamfers that meet at a corner
/// cut each other, so three on a corner of a block come to a point. Two
/// that turn a corner whose third edge bends the other way, as at the foot
/// of a square boss, run on until they meet.
///
/// The body is not changed: the result is a new body. The errors are
/// those of a blend, and a distance that is not positive and finite is
/// `BlendError::BadRadius`.
pub fn chamfer_edges(body: &Body, edges: &[EdgeId], distance: f64) -> Result<Body, BlendError> {
    let distance = sized(distance)?;
    let mut cuts = BTreeMap::new();
    for &edge in edges {
        let held = analysed(body, edge)?;
        cuts.insert(
            edge,
            Cut {
                held,
                distances: [distance; 2],
                join: None,
                taper: None,
            },
        );
    }
    apply(body, &cuts)
}

/// Cuts edges of a solid off with flats that reach `on_face` across the
/// face given with each edge and `on_other` across its other face.
/// As in [`chamfer_edges`], cylinder setbacks are chord lengths.
pub fn chamfer_edges_by(
    body: &Body,
    edges: &[(EdgeId, FaceId)],
    on_face: f64,
    on_other: f64,
) -> Result<Body, BlendError> {
    let (on_face, on_other) = (sized(on_face)?, sized(on_other)?);
    let mut cuts = BTreeMap::new();
    for &(edge, face) in edges {
        let held = analysed(body, edge)?;
        let distances = ordered(&held, face, on_face, on_other)?;
        cuts.insert(
            edge,
            Cut {
                held,
                distances,
                join: None,
                taper: None,
            },
        );
    }
    apply(body, &cuts)
}

/// Blends edges of a solid with a section that need not be an arc of a
/// circle: a conic, a quarter of an ellipse, a curve that leaves each face
/// with no jump in curvature, or a Bézier curve of the caller's own (see
/// [`BlendSection`]).
///
/// The blend meets the face given with each edge along the line `on_face`
/// from the edge, measured across it, and the edge's other face along the
/// line `on_other` from it, and between the two has the section given. It
/// is made as a chamfer is (see [`chamfer_edges`]), with the section where
/// a chamfer has its flat, on the same edges: straight ones between planes
/// or a plane and a cylinder along the edge, and circles and arcs between
/// surfaces turned about their axis. A convex edge is cut away and a
/// concave one filled in, and blends that meet at a corner where all the
/// edges bend the same way cut each other. Two that turn a corner whose
/// third edge bends the other way would have to be joined by a face of
/// their own there, and are refused as `BlendError::Unsupported`.
///
/// The body is not changed: the result is a new body. The errors are those
/// of a chamfer; a section that is not sound (a `rho` outside nought to
/// one, control points outside the corner or not at its ends) is
/// `BlendError::Tool`, and one whose ends are so far round a cylinder that
/// the faces' tangents there do not cross is `BlendError::TooLarge`.
pub fn blend_edges_with_section(
    body: &Body,
    edges: &[(EdgeId, FaceId)],
    on_face: f64,
    on_other: f64,
    section: &BlendSection,
) -> Result<Body, BlendError> {
    let (on_face, on_other) = (sized(on_face)?, sized(on_other)?);
    if !section.sound() {
        return Err(BlendError::Tool(ModelError::BadProfile(
            "a blend's section is not sound",
        )));
    }
    let mut cuts = BTreeMap::new();
    for &(edge, face) in edges {
        let held = analysed(body, edge)?;
        let distances = ordered(&held, face, on_face, on_other)?;
        let join = Some(named_from(&held, face, section));
        cuts.insert(
            edge,
            Cut {
                held,
                distances,
                join,
                taper: None,
            },
        );
    }
    apply(body, &cuts)
}

/// Blends straight edges between flat faces as [`blend_edges_with_section`]
/// does, with a section that grows or shrinks evenly along each edge.
///
/// Each edge is given with one of its faces and one of its ends. At that
/// end the blend meets the face `on_face` from the edge and the other face
/// `on_other` from it, and at the edge's other end `ratio` times as far
/// from it on both, so that every section across the edge is the first
/// one made larger or smaller, and the blend's face is part of a cone
/// over that section from a point of the edge's line. A ratio of nought
/// brings the blend to a point at the far end, where the edge is left as
/// it was. A ratio of one is a blend of one section all along.
///
/// The errors are those of [`blend_edges_with_section`]. A ratio that is
/// negative or not finite is `BlendError::BadRadius`, and an edge that is
/// not straight, a face beside it that is not flat or a vertex that is
/// not one of its ends is `BlendError::Unsupported`. A blend whose tool
/// would have to run on past a slanted end faster than its section grows
/// there is `BlendError::TooLarge`.
pub fn blend_edges_with_tapered_section(
    body: &Body,
    edges: &[(EdgeId, FaceId, VertexId)],
    on_face: f64,
    on_other: f64,
    ratio: f64,
    section: &BlendSection,
) -> Result<Body, BlendError> {
    let (on_face, on_other) = (sized(on_face)?, sized(on_other)?);
    if !(ratio.is_finite() && ratio >= 0.0) {
        return Err(BlendError::BadRadius);
    }
    if !section.sound() {
        return Err(BlendError::Tool(ModelError::BadProfile(
            "a blend's section is not sound",
        )));
    }
    let mut cuts = BTreeMap::new();
    for &(edge, face, vertex) in edges {
        let held = analysed(body, edge)?;
        let distances = ordered(&held, face, on_face, on_other)?;
        let Shape::Straight { ends } = held.shape else {
            return Err(BlendError::Unsupported(edge, STRAIGHT));
        };
        if held.has_round_wall() {
            return Err(BlendError::Unsupported(edge, STRAIGHT));
        }
        if !ends.contains(&vertex) {
            return Err(BlendError::Unsupported(
                edge,
                "a vertex given for a tapering blend that is not an end of its edge",
            ));
        }
        let join = Some(named_from(&held, face, section));
        cuts.insert(
            edge,
            Cut {
                held,
                distances,
                join,
                // Sections that differ by less than this are one section.
                taper: ((ratio - 1.0).abs() > 1e-9).then_some((vertex, ratio)),
            },
        );
    }
    apply(body, &cuts)
}

/// Rounds a straight edge between flat faces with a radius that changes
/// evenly along it, from `radii[0]` at the edge's first end to `radii[1]`
/// at its second, so that every section square to the edge is an arc of a
/// circle that touches both faces.
///
/// The round's face is part of a cone that is not a round one: it touches
/// each face along a straight line, and its sections square to the edge
/// are circles. [`crate::blend_variable`] gives the other meaning of a
/// radius that changes, the faces touched by balls of those radii, whose
/// sections are not circles. One radius may be nought: the round comes to
/// a point at that end. Equal radii give [`crate::blend_edges`].
///
/// Part of a circular edge between planes, cylinders and cones about its
/// axis, ending at flat faces, is rounded with a radius that changes
/// evenly with the angle round the axis: every section in a plane through
/// the axis is an arc of a circle that touches both faces. That surface
/// is no spline, and is fitted to a tenth of the body's resolution.
pub fn blend_tapered(body: &Body, edge: EdgeId, radii: [f64; 2]) -> Result<Body, BlendError> {
    if !(radii.iter().all(|r| r.is_finite() && *r >= 0.0) && radii[0].max(radii[1]) > 0.0) {
        return Err(BlendError::BadRadius);
    }
    if radii[0] == radii[1] {
        return crate::blend_edges(body, &[edge], radii[0]);
    }
    let held = analysed(body, edge)?;
    if matches!(held.shape, Shape::Arc { .. }) {
        if radii[0].min(radii[1]) <= 0.0 {
            return Err(BlendError::Unsupported(
                edge,
                "a round of a circular edge that comes to a point",
            ));
        }
        return crate::blend::round_through_axis(body, &held, radii);
    }
    let (Shape::Straight { .. }, Some(ends)) = (&held.shape, body.edge_ends(edge)) else {
        return Err(BlendError::Unsupported(edge, STRAIGHT));
    };
    let [first, second] = held.across_faces().ok_or(BlendError::Unsupported(
        edge,
        "an edge with no direction across it",
    ))?;
    // A circle of radius r between two lines that cross at an angle
    // touches each r / tan(angle / 2) from where they cross.
    let cosine = first.dot(second).clamp(-1.0, 1.0);
    if 1.0 - cosine <= FLAT || 1.0 + cosine <= FLAT {
        return Err(BlendError::Smooth(edge));
    }
    let back = ((1.0 + cosine) / (1.0 - cosine)).sqrt();
    let (large, small) = if radii[0] > radii[1] { (0, 1) } else { (1, 0) };
    let distance = radii[large] * back;
    blend_edges_with_tapered_section(
        body,
        &[(edge, held.faces[0], ends[large])],
        distance,
        distance,
        radii[small] / radii[large],
        &BlendSection::Elliptic,
    )
}

/// Cuts edges of a solid off with flats that reach `distance` across the
/// face given with each edge and leave that face at `angle`, in radians:
/// the angle between the face carried on past the flat and the flat.
///
/// On a cylinder, distance is measured along the chord and the angle is measured
/// at the setback point against the tangent toward the original edge.
/// The flat must reach the other face or the edge is refused as
/// `BlendError::TooLarge`.
pub fn chamfer_edges_at_angle(
    body: &Body,
    edges: &[(EdgeId, FaceId)],
    distance: f64,
    angle: f64,
) -> Result<Body, BlendError> {
    let distance = sized(distance)?;
    if !(angle.is_finite() && angle > 0.0) {
        return Err(BlendError::BadRadius);
    }
    let mut cuts = BTreeMap::new();
    for &(edge, face) in edges {
        let held = analysed(body, edge)?;
        let mut cut = Cut {
            held,
            distances: [distance; 2],
            join: None,
            taper: None,
        };
        let [first, second] = cut.held.across_faces().ok_or(BlendError::Unsupported(
            edge,
            "an edge with no direction across it",
        ))?;
        if cut.held.has_round_wall() {
            cut.angled(body, face, angle, [first, second])?;
            cuts.insert(edge, cut);
            continue;
        }
        // The triangle across the edge has the angle between the faces at
        // the edge and `angle` where the flat leaves the given face. The
        // sines of a triangle's angles are as the sides opposite them.
        let between = first.dot(second).clamp(-1.0, 1.0).acos();
        let third = std::f64::consts::PI - between - angle;
        if third <= FLAT {
            return Err(BlendError::TooLarge(edge));
        }
        let on_other = distance * angle.sin() / third.sin();
        cut.distances = ordered(&cut.held, face, distance, on_other)?;
        cuts.insert(edge, cut);
    }
    apply(body, &cuts)
}
