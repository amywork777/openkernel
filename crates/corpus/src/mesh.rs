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
