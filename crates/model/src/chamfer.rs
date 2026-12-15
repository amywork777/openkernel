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

use crate::blend::{analyse, outward, BlendError, Rolled, Shape, Wall};
use crate::boolean::{subtract, unite};
use crate::sweep::{extrude, revolve, revolve_through, Profile, ProfileSide};
use openkernel_geom::{intersect_curve_surface, Curve, Line, Surface};
use openkernel_math::{Interval, Point3, Vec3};
use openkernel_topo::{Body, EdgeId, FaceId, VertexId};
use std::collections::BTreeMap;

/// Sines of angles below this are zero.
const FLAT: f64 = 1e-9;

/// An edge to chamfer and how far the flat reaches across each face.
struct Cut {
    held: Rolled,
    /// Across the faces in the order of `held.faces`.
    distances: [f64; 2],
}

impl Cut {
    /// From the edge into each face, square to the edge.
    fn across_faces(&self) -> Option<[Vec3; 2]> {
        // Project the other face normal into each tangent plane. A ball
        // of arbitrary radius may not fit beside a cylindrical wall.
        let [a, b] = self.held.normals;
        let sign = if self.held.convex { -1.0 } else { 1.0 };
        let across = |n: Vec3, other: Vec3| ((other - n * other.dot(n)) * sign).normalized();
        Some([across(a, b)?, across(b, a)?])
    }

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
        let across = self.across_faces().ok_or(BlendError::Unsupported(
            self.held.edge,
            "an edge with no direction across it",
        ))?;
        let end = |k: usize| self.setback(point, k, across[k]).map(|pair| pair.0);
        let (first, second) = (end(0)?, end(1)?);
        Ok(self
            .held
            .tool_profile(point, along, first, ProfileSide::Line { to: second })?)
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
    1.25 * cut.reach() * steepest + 0.25 * cut.reach()
}

/// Turn the entire triangular section past the exit plane. A point at
/// radius r and height h projects onto the plane normal as
/// r * (a cos(t) + b sin(t)) + h * c. Stop on the increasing branch,
/// before the tool can enter the body again on the far side.
fn arc_extension(
    body: &Body,
    cut: &Cut,
    vertex: VertexId,
    leaving: Vec3,
) -> Result<f64, BlendError> {
    if run_on(body, cut, vertex, leaving) == 0. {
        return Ok(0.);
    }
    let held = &cut.held;
    let unsupported = BlendError::Unsupported(held.edge, "an arc without a planar exit");
    let Shape::Arc { centre, axis, .. } = held.shape else {
        unreachable!()
    };
    if !held.convex {
        return Err(unsupported);
    }
    let point = body.position(vertex);
    let radius = point.distance(centre);
    let radial = (point - centre) / radius;
    let end = Cut {
        held: held.at(body, point).ok_or_else(|| unsupported.clone())?,
        distances: cut.distances,
    };
    let across = end.across_faces().ok_or_else(|| unsupported.clone())?;
    let mut turn: f64 = 0.;
    let mut limit = std::f64::consts::PI;
    for edge in body.edges_at(vertex) {
        for face in body.faces_of_edge(edge) {
            if held.faces.contains(&face) {
                continue;
            }
            if !matches!(
                body.face(face)
                    .surface
                    .and_then(|s| body.surface(s).def.as_basic()),
                Some(Surface::Plane(_))
            ) {
                return Err(unsupported);
            }
            let n = outward(body, face, point).ok_or_else(|| unsupported.clone())?;
            let (a, b) = (n.dot(radial), n.dot(leaving));
            let peak = b.atan2(a);
            limit = limit.min(peak);
            for delta in [
                Vec3::ZERO,
                across[0] * cut.distances[0],
                across[1] * cut.distances[1],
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
    }
    if turn >= limit {
        return Err(BlendError::TooLarge(held.edge));
    }
    Ok(turn)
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
            Shape::Arc {
                centre,
                axis,
                ends,
                angle,
            } => {
                // The section is radial at the first vertex. Its normals
                // at the midpoint would rotate the cutting plane.
                let unsupported = |what| BlendError::Unsupported(held.edge, what);
                let ahead = |v| {
                    axis.cross(body.position(v) - centre)
                        .normalized()
                        .ok_or(unsupported("a circle of no radius"))
                };
                let before = arc_extension(body, cut, ends[0], -ahead(ends[0])?)?;
                let after = arc_extension(body, cut, ends[1], ahead(ends[1])?)?;
                let radial = body.position(ends[0]) - centre;
                let (sin, cos) = before.sin_cos();
                let start = centre + radial * cos - axis.cross(radial) * sin;
                let tangent = axis
                    .cross(start - centre)
                    .normalized()
                    .ok_or(unsupported("a circle of no radius"))?;
                let there = Cut {
                    held: held
                        .at(body, start)
                        .ok_or(unsupported("a face with no normal"))?,
                    distances: cut.distances,
                };
                let section = there.section(start, tangent)?;
                revolve_through(&section, centre, axis, angle + before + after)
                    .map_err(|_| BlendError::TooLarge(held.edge))?
            }
            Shape::Straight { ends } => {
                let [start, end] = ends.map(|v| body.position(v));
                let length = start.distance(end);
                let along = (end - start) / length;
                let before = run_on(body, cut, ends[0], -along);
                let after = run_on(body, cut, ends[1], along);
                let section = cut.section(start - along * before, along)?;
                extrude(&section, along * (length + before + after))?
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
    let mut result = body.clone();
    for (convex, tool) in tools.values() {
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

/// Cuts edges of a solid off with flats that reach the same distance
/// across both faces of each edge.
///
/// Straight edges can join two planes or a plane and a cylinder parallel
/// to the edge. Distances on a cylinder are chord lengths (less than the
/// diameter). A circle or arc can join planes, cylinders or cones about
/// its axis. Convex arcs can run out through planar end faces. A convex edge is
/// cut off and a concave one filled in. Chamfers that meet at a corner
/// cut each other, so three on a corner of a block come to a point.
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
        cuts.insert(edge, Cut { held, distances });
    }
    apply(body, &cuts)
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
        };
        let [first, second] = cut.across_faces().ok_or(BlendError::Unsupported(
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
