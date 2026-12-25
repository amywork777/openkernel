//! Takes rounds out of a body, so that the faces beside them meet again.
//!
//! A round moved in by its own radius has nothing left: the faces it joined
//! meet at a corner instead. That is a change of faces and edges and not only
//! of surfaces, and it is the same for every round: a strip closes up across
//! its width into one edge, the ends of strips close up into one point, and so
//! does a patch that lies between strips only.
//!
//! What comes back has the right faces, edges and vertices, on the surfaces
//! it had. Its edges and vertices lie only near where they belong, and are
//! for the caller to move.

use openkernel_geom::Surface;
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, EdgeId, FaceId, LoopBoundary, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};

/// Sines of angles below this are zero, for faces that join smoothly.
const SMOOTH: f64 = 1e-6;

/// The body without `gone`, and what its other faces are called there.
/// Nothing if they are not all rounds with faces to meet in their place.
pub(super) fn without(
    body: &Body,
    gone: &BTreeSet<FaceId>,
) -> Option<(Body, BTreeMap<FaceId, FaceId>)> {
    // An edge along a round, where it runs into the face beside it, stays.
    // One across it, to another round or to where it was cut off, closes up.
    let mut across: BTreeSet<EdgeId> = BTreeSet::new();
    let mut twins: BTreeMap<EdgeId, (EdgeId, Sense)> = BTreeMap::new();
    let mut along: Vec<Vec<EdgeId>> = Vec::new();
    for &face in gone {
        let mut kept = Vec::new();
        for &l in &body.face(face).loops {
            let LoopBoundary::Fins(fins) = &body.loop_(l).boundary else {
                return None;
            };
            for &fin in fins {
                let edge = body.fin(fin).edge;
                let faces = body.faces_of_edge(edge);
                let other = faces.iter().copied().find(|&f| f != face)?;
                if !gone.contains(&other) && smooth(body, edge)? {
                    kept.push(edge);
                } else {
                    across.insert(edge);
                }
            }
        }
        if body.face(face).loops.is_empty() {
            return None;
        }
        along.push(kept);
    }

    // The vertices that become one.
    let mut group: BTreeMap<VertexId, VertexId> = body.vertices().map(|v| (v, v)).collect();
    fn root(group: &BTreeMap<VertexId, VertexId>, mut v: VertexId) -> VertexId {
        while group[&v] != v {
            v = group[&v];
        }
        v
    }
    for &edge in &across {
        let [a, b] = body.edge_ends(edge)?;
        let (a, b) = (root(&group, a), root(&group, b));
        group.insert(b.max(a), a.min(b));
    }
    for kept in along {
        match kept[..] {
            [] => {}
            [a, b] => {
                let sense = same_way(body, a, b, &|v| root(&group, v))?;
                twins.insert(b, (a, sense));
            }
            _ => return None,
        }
    }

    let mut new = Body::new(body.kind());
    new.set_resolution(body.res_size(), body.res_linear())
        .ok()?;
    let mut shells = BTreeMap::new();
    for region in body.regions() {
        let made = if region == body.exterior() {
            new.exterior()
        } else {
            new.add_region(body.region(region).solid)
        };
        for &shell in &body.region(region).shells {
            if !body.shell(shell).wire_edges.is_empty() || body.shell(shell).vertex.is_some() {
                return None;
            }
            shells.insert(shell, new.add_shell(made));
        }
    }
    let mut members: BTreeMap<VertexId, Vec<Point3>> = BTreeMap::new();
    for v in body.vertices() {
        let held = members.entry(root(&group, v)).or_default();
        held.push(body.position(v));
    }
    let mut vertices = BTreeMap::new();
    for (&v, places) in &members {
        let middle = places.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / places.len() as f64;
        let point = new.add_point(if places.len() == 1 { places[0] } else { middle });
        vertices.insert(v, new.add_vertex(point));
    }
    let mut edges = BTreeMap::new();
    for edge in body.edges() {
        if across.contains(&edge) || twins.contains_key(&edge) {
            continue;
        }
        let held = body.edge(edge);
        let (curve, sense) = body.edge_curve(edge)?;
        let ends = held
            .ends
            .map(|ends| ends.map(|v| vertices[&root(&group, v)]));
        // An edge between two rounds' ends must not close up with them.
        let closes = |ends: Option<[VertexId; 2]>| ends.is_some_and(|[a, b]| a == b);
        if held.tolerance.is_some() || closes(ends) != closes(held.ends) {
            return None;
        }
        let curve = new.add_curve(curve.clone(), sense);
        edges.insert(edge, new.add_edge(ends, Some(curve)));
    }
    let mut faces = BTreeMap::new();
    for face in body.faces().filter(|f| !gone.contains(f)) {
        let held = body.face(face);
        let surface = body.surface(held.surface?);
        let surface = new.add_surface(surface.def.clone(), surface.sense);
        let (front, back) = (shells[&held.front_shell], shells[&held.back_shell]);
        let made = new.add_face(Some(surface), held.sense, front, back);
        faces.insert(face, made);
        for &l in &held.loops {
            match &body.loop_(l).boundary {
                LoopBoundary::Vertex(v) => {
                    new.add_vertex_loop(made, vertices[&root(&group, *v)]);
                }
                LoopBoundary::Fins(fins) => {
                    let uses: Vec<(EdgeId, Sense)> = (fins.iter())
                        .map(|&fin| (body.fin(fin).edge, body.fin(fin).sense))
                        .filter(|(edge, _)| !across.contains(edge))
                        .map(|(edge, sense)| match twins.get(&edge) {
                            Some(&(twin, turned)) => (edges[&twin], sense * turned),
                            None => (edges[&edge], sense),
                        })
                        .collect();
                    // With no edge left the face has closed up as well.
                    new.add_loop(made, &uses).ok()?;
                }
            }
        }
    }
    let paired = new.edges().all(|e| new.edge(e).fins.len() == 2);
    paired.then_some((new, faces))
}

/// Whether the two faces of an edge join smoothly half way along it.
pub(super) fn smooth(body: &Body, edge: EdgeId) -> Option<bool> {
    let (curve, _) = body.edge_curve(edge)?;
    let p = curve.point(body.edge_interval(edge)?.at(0.5));
    let mut normals = Vec::with_capacity(2);
    for face in body.faces_of_edge(edge) {
        let surface: &Surface = body.surface(body.face(face).surface?).def.as_basic()?;
        normals.push(surface.normal_near(p)? * body.face_orientation(face)?.sign());
    }
    let &[a, b] = &normals[..] else {
        return None;
    };
    Some(a.dot(b) > 0.0 && a.cross(b).norm() <= SMOOTH)
}

/// Whether the two edges along a strip run the same way, their ends having
/// closed up in pairs.
fn same_way(
    body: &Body,
    a: EdgeId,
    b: EdgeId,
    root: &dyn Fn(VertexId) -> VertexId,
) -> Option<Sense> {
    match (body.edge_ends(a), body.edge_ends(b)) {
        (Some(a), Some(b)) => {
            let ([a0, a1], [b0, b1]) = (a.map(root), b.map(root));
            if a0 == a1 {
                None
            } else if (a0, a1) == (b0, b1) {
                Some(Sense::Positive)
            } else if (a0, a1) == (b1, b0) {
                Some(Sense::Negative)
            } else {
                None
            }
        }
        (None, None) => {
            // Two rings: compare them where they pass each other.
            let ((c, s), (d, t)) = (body.edge_curve(a)?, body.edge_curve(b)?);
            let from = c.point(body.edge_interval(a)?.start);
            let (u, v) = (c.parameter_of(from), d.parameter_of(from));
            let turn = c.tangent(u)?.dot(d.tangent(v)?) * s.sign() * t.sign();
            if turn.abs() < 0.5 {
                None
            } else if turn > 0.0 {
                Some(Sense::Positive)
            } else {
                Some(Sense::Negative)
            }
        }
        _ => None,
    }
}
