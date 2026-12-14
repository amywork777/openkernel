//! Modeling operations built solely on the public topology API.
#![forbid(unsafe_code)]
pub mod euler;
mod planar;
use openkernel_topo::Fault;
pub use planar::signed_volume;

#[derive(Debug)]
pub enum Error {
    Unsupported(&'static str),
    Invalid(&'static str),
    Topology(Vec<Fault>),
    TooComplex,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

/// A cube with n×n quads per side. Share vertices by integer lattice
/// coordinates, so the six grids also agree at seams.
pub fn tiled_cube(n: usize) -> Result<openkernel_topo::Body> {
    use std::collections::BTreeMap;
    if !(1..=256).contains(&n) {
        return Err(Error::Invalid("subdivision count"));
    }
    let mut shell = planar::Shell::default();
    let mut ids = BTreeMap::new();
    for axis in 0..3 {
        for side in [0, n] {
            for u in 0..n {
                for v in 0..n {
                    let mut ring = Vec::new();
                    for (a, b) in [(u, v), (u + 1, v), (u + 1, v + 1), (u, v + 1)] {
                        let mut grid = [0; 3];
                        grid[axis] = side;
                        grid[(axis + 1) % 3] = a;
                        grid[(axis + 2) % 3] = b;
                        ring.push(*ids.entry(grid).or_insert_with(|| {
                            shell.points.push(grid.map(|x| x as f64 / n as f64).into());
                            shell.points.len() - 1
                        }));
                    }
                    if side == 0 {
                        ring.reverse()
                    }
                    shell.faces.push(ring);
                }
            }
        }
    }
    shell.build()
}

pub mod boxes;
pub mod mesh;
pub mod profiles;
pub mod rounded;
pub mod spherical;
pub mod turned;
