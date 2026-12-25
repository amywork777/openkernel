//! Push a thin wall that follows an S-curve up from its sketch, and round
//! some of its long edges.
use crate::plan::{Case, Result};
use crate::s_curve::{flat_at, nearest};
use openkernel_math::Vec3;
use openkernel_model::{blend_edges, extrude};
use openkernel_topo::Body;

pub fn build(case: &Case) -> Result<Body> {
    let body = extrude(&case.outline.profile()?, Vec3::Z * case.height)?;
    let mut edges = Vec::new();
    for (top, sides) in &case.picks {
        let z = if *top { case.height } else { 0.0 };
        let level = flat_at(&body, z);
        for &side in sides {
            let at = case.outline.middle(side) + Vec3::Z * z;
            edges.push(nearest(&body, &level, at)?);
        }
    }
    Ok(blend_edges(&body, &edges, case.rim_radius)?)
}
