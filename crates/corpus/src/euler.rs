//! Reversible edits on straight-edged, single-shell solids. Returned bodies
//! have fresh IDs. Handles passed in must belong to the input body.
use crate::{planar::Shell, Error, Result};
use openkernel_topo::{Body, EdgeId, FaceId, VertexId};
use std::collections::BTreeSet;

pub fn split_edge(b: &Body, e: EdgeId, fraction: f64) -> Result<Body> {
    let mut s = Shell::read(b)?;
    if !(b.contains(e) && 0. < fraction && fraction < 1.) {
        return Err(Error::Invalid("edge or fraction"));
    }
    let [a, z] = b
        .edge_ends(e)
        .ok_or(Error::Unsupported("ring edge"))?
        .map(|v| v.index());
    let new = s.points.len();
    s.points.push(s.points[a].lerp(s.points[z], fraction));
    for face in &mut s.faces {
        for i in 0..face.len() {
            let p = (face[i], face[(i + 1) % face.len()]);
            if p == (a, z) || p == (z, a) {
                face.insert(i + 1, new);
                break;
            }
        }
    }
    s.build()
}

pub fn merge_edges(b: &Body, v: VertexId) -> Result<Body> {
    let mut s = Shell::read(b)?;
    if !b.contains(v) {
        return Err(Error::Invalid("vertex"));
    }
    let mut neighbours = BTreeSet::new();
    for face in &mut s.faces {
        if let Some(i) = face.iter().position(|&k| k == v.index()) {
            neighbours.extend([
                face[(i + 1) % face.len()],
                face[(i + face.len() - 1) % face.len()],
            ]);
            face.remove(i);
        }
    }
    let ids: Vec<_> = neighbours.into_iter().collect();
    if ids.len() != 2 {
        return Err(Error::Invalid("vertex valence"));
    }
    let (a, z, p) = (s.points[ids[0]], s.points[ids[1]], b.position(v));
    let d = (z - a)
        .normalized()
        .ok_or(Error::Invalid("collapsed chord"))?;
    if (p - a).cross(d).norm() > s.linear || (p - a).dot(p - z) >= 0. {
        return Err(Error::Invalid("noncollinear edges"));
    }
    s.build()
}

/// Split a convex face with a diagonal between two non-adjacent vertices.
pub fn split_face(b: &Body, f: FaceId, a: VertexId, z: VertexId) -> Result<Body> {
    let mut s = Shell::read(b)?;
    let index = b
        .faces()
        .position(|id| id == f)
        .ok_or(Error::Invalid("face"))?;
    let face = &s.faces[index];
    let locate = |v: VertexId| {
        face.iter()
            .position(|&k| k == v.index())
            .ok_or(Error::Invalid("corner"))
    };
    let (i, j) = (locate(a)?, locate(z)?);
    let (i, j) = (i.min(j), i.max(j));
    let n = b
        .face_normal(f, 0., 0.)
        .ok_or(Error::Invalid("face normal"))?;
    for k in 0..face.len() {
        let p = |off| s.points[face[(k + off) % face.len()]];
        if (p(1) - p(0)).cross(p(2) - p(1)).dot(n) < 0. {
            return Err(Error::Unsupported("concave face"));
        }
    }
    if j - i < 2 || j - i + 1 == face.len() {
        return Err(Error::Invalid("diagonal"));
    }
    let second = face[j..].iter().chain(&face[..=i]).copied().collect();
    s.faces[index] = face[i..=j].to_vec();
    s.faces.push(second);
    s.build()
}

pub fn merge_faces(b: &Body, e: EdgeId) -> Result<Body> {
    let mut s = Shell::read(b)?;
    if !b.contains(e) {
        return Err(Error::Invalid("edge"));
    }
    let [a, z] = b
        .edge_ends(e)
        .ok_or(Error::Unsupported("ring"))?
        .map(|v| v.index());
    let mut merged = Vec::new();
    for (i, j) in [(a, z), (z, a)] {
        let (k, start) = s
            .faces
            .iter()
            .enumerate()
            .find_map(|(k, f)| {
                (0..f.len())
                    .find(|&t| f[t] == i && f[(t + 1) % f.len()] == j)
                    .map(|t| (k, t))
            })
            .ok_or(Error::Invalid("missing face"))?;
        let face = s.faces.remove(k);
        merged.extend(
            face.iter()
                .cycle()
                .skip(start + 1)
                .take(face.len() - 1)
                .copied(),
        );
    }
    s.faces.push(merged);
    s.build()
}
