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

use crate::blend::{analyse, outward, BlendError, Rolled, Shape};
use crate::boolean::{subtract, unite};
use crate::sweep::{extrude, revolve, Profile};
use openkernel_math::{Point3, Vec3};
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
        // The ball of a blend touches each face straight across from the
        // edge, whatever its radius.
        let offset = self.held.to_centre(1.0);
        let [a, b] = self.held.normals;
        let across = |n: Vec3| (offset - n * offset.dot(n)).normalized();
        Some([across(a)?, across(b)?])
    }

    /// The triangle of the tool in the plane across the edge at `point`.
    fn section(&self, point: Point3, along: Vec3) -> Result<Profile, BlendError> {
        let [first, second] = self.across_faces().ok_or(BlendError::Unsupported(
            self.held.edge,
            "an edge with no direction across it",
        ))?;
        let corners = [
            point,
            point + first * self.distances[0],
            point + second * self.distances[1],
        ];
        Ok(Profile::polygon(along, &corners)?)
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

fn apply(body: &Body, cuts: &BTreeMap<EdgeId, Cut>) -> Result<Body, BlendError> {
    let mut tools: Vec<(bool, Body)> = Vec::new();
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
                return Err(BlendError::Unsupported(held.edge, "part of a circle"));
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
        tools.push((held.convex, tool));
    }
    let mut result = body.clone();
    for (convex, tool) in &tools {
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
    if held.has_round_wall() {
        return Err(BlendError::Unsupported(
            edge,
            "a straight edge beside a cylinder",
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
/// Each edge must be a straight edge between two planar faces, or a
/// whole circle between faces that are planes, cylinders or cones about
/// its axis, as for [`blend_edges`](crate::blend_edges). A convex edge is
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
/// The angle must be more than nothing and less than the angle the two
/// faces turn through at the edge, or the flat would never reach the
/// other face, and the edge is then refused as `BlendError::TooLarge`.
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
