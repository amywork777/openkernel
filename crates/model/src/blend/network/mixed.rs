//! Resolve a mixed corner by rolling its odd-convexity edge first. The
//! remaining network crosses the new G1 support seams without merging walls.
use super::{inspect, round as network_round, BlendError, Radii};
use openkernel_topo::{Body, EdgeId};
use std::collections::BTreeSet;
pub(super) fn round(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Result<Body, BlendError> {
    let first = *chosen.first().unwrap();
    let mut primary = BTreeSet::new();
    let mut later = BTreeSet::new();
    let vertices: BTreeSet<_> = chosen
        .iter()
        .flat_map(|&e| body.edge_ends(e).unwrap())
        .collect();
    for v in vertices {
        let around = body.edges_at(v);
        let sides: Vec<_> = around
            .iter()
            .map(|&e| inspect(body, e).map(|e| e.side))
            .collect::<super::Result<_>>()
            .map_err(|_| BlendError::Unsupported(first, "mixed corner supports"))?;
        let count = sides.iter().filter(|&&s| s > 0.).count();
        if count == 0 || count == around.len() {
            later.extend(around);
            continue;
        }
        if around.len() != 3 {
            return Err(BlendError::Unsupported(
                first,
                "mixed vertices above valence three",
            ));
        }
        let odd = sides
            .iter()
            .position(|&s| (s > 0.) == (count == 1))
            .unwrap();
        primary.insert(around[odd]);
        later.extend(
            around
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != odd)
                .map(|(_, e)| *e),
        );
    }
    if primary.iter().any(|e| later.contains(e)) {
        return Err(BlendError::Unsupported(
            first,
            "conflicting mixed-corner precedence",
        ));
    }
    let mut out = body.clone();
    for &e in &primary {
        let found = super::super::descendants(body, e, &out);
        if found.len() != 1 {
            return Err(BlendError::Unsupported(e, "interrupted primary mixed rail"));
        }
        out = super::super::blend_edges(&out, &found, radius)?;
    }
    let mut rest = BTreeSet::new();
    let mut inherited = BTreeSet::<EdgeId>::new();
    for e in body.edges() {
        let found = super::super::descendants(body, e, &out);
        inherited.extend(&found);
        if chosen.contains(&e) && !primary.contains(&e) {
            if found.is_empty() {
                return Err(BlendError::TooLarge(e));
            }
            rest.extend(found);
        }
    }
    for e in out.edges() {
        if !inherited.contains(&e) && !super::is_smooth_seam(&out, e) && inspect(&out, e).is_ok() {
            rest.insert(e);
        }
    }
    network_round(&out, &Radii::constant(&out, &rest, radius)).map_err(|e| match e {
        super::Failure::Overflow => BlendError::TooLarge(first),
        super::Failure::Unsupported(s) => BlendError::Unsupported(first, s),
    })
}
