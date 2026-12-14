//! Independent triangulation oracle for convex planar faces.
use crate::{planar::Shell, Error, Result};
use openkernel_math::Vec3;
use openkernel_topo::Body;
pub struct Mesh {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[usize; 3]>,
}

pub fn triangulate(body: &Body) -> Result<Mesh> {
    let shell = Shell::read(body)?;
    let mut triangles = vec![];
    for face in shell.faces {
        let point = |i: usize| shell.points[face[i % face.len()]];
        let normal = (point(1) - point(0)).cross(point(2) - point(0));
        for i in 0..face.len() {
            if (point(i + 1) - point(i))
                .cross(point(i + 2) - point(i + 1))
                .dot(normal)
                <= 0.
            {
                return Err(Error::Unsupported("strictly convex polygons required"));
            }
        }
        triangles.extend(face[1..].windows(2).map(|w| [face[0], w[0], w[1]]));
    }
    Ok(Mesh {
        points: shell.points,
        triangles,
    })
}
impl Mesh {
    pub fn area(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&[i, j, k]| {
                (self.points[j] - self.points[i])
                    .cross(self.points[k] - self.points[i])
                    .norm()
                    * 0.5
            })
            .sum()
    }
}

/// Geometric totals and V−E+F for a closed triangle complex.
#[derive(Clone, Copy, Debug)]
pub struct Measurements {
    pub area: f64,
    pub signed_volume: f64,
    pub euler: i64,
}

/// Independent acceptance check for indexed tessellations. Require one
/// directed use of each edge in each direction and a single fan per vertex.
/// A consistently inverted shell has negative volume. This test does not
/// detect geometric self-intersections.
pub fn measure_closed(points: &[Vec3], triangles: &[[usize; 3]]) -> Result<Measurements> {
    use std::collections::{HashMap, HashSet};
    if triangles.is_empty() {
        return Err(Error::Invalid("empty mesh"));
    }
    let mut links = HashMap::new();
    let mut faces = HashSet::new();
    let mut fans = HashMap::new();
    let mut area = 0.;
    let mut volume = 0.;
    let mut origin = None;
    for &[i, j, k] in triangles {
        let mut key = [i, j, k];
        key.sort_unstable();
        if key[2] >= points.len() || !faces.insert(key) {
            return Err(Error::Invalid("invalid or repeated triangle"));
        }
        let [a, b, c] = [i, j, k].map(|index| points[index]);
        let cross = (b - a).cross(c - a);
        let norm = cross.norm();
        if !norm.is_finite() || norm == 0. {
            return Err(Error::Invalid("degenerate triangle"));
        }
        area += norm;
        volume += (a - *origin.get_or_insert(a)).dot(cross);
        for (v, w, next) in [(i, j, k), (j, k, i), (k, i, j)] {
            if links.insert((v, w), next).is_some() {
                return Err(Error::Invalid("duplicate directed edge"));
            }
            fans.entry(v).or_insert((w, 0usize)).1 += 1;
        }
    }
    for (&v, &(start, count)) in &fans {
        let mut w = start;
        for step in 1..=count {
            w = *links.get(&(v, w)).ok_or(Error::Invalid("mesh boundary"))?;
            if (w == start) != (step == count) {
                return Err(Error::Invalid("disconnected vertex fan"));
            }
        }
    }
    if !area.is_finite() || !volume.is_finite() {
        return Err(Error::Invalid("non-finite mesh measure"));
    }
    Ok(Measurements {
        area: area / 2.,
        signed_volume: volume / 6.,
        euler: fans.len() as i64 - (links.len() / 2) as i64 + triangles.len() as i64,
    })
}
