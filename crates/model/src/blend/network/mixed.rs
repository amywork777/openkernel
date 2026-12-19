//! Resolve mixed corners by rolling their smaller convexity group first. The
//! remaining network crosses the new G1 support seams without merging walls.
use super::{inspect, round as network_round, BlendError, Radii};
use openkernel_topo::{Body, EdgeId};
use std::collections::BTreeSet;
pub(super) fn round(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Result<Body, BlendError> {
    let first = ordered(body, chosen, radius, true, false);
    if first.is_ok() {
        return first;
    }
    let balanced = body.vertices().any(|v| {
        let around = body.edges_at(v);
        if around.len() < 4 || !around.iter().all(|e| chosen.contains(e)) {
            return false;
        }
        let Ok(sides) = around
            .iter()
            .map(|&e| inspect(body, e).map(|e| e.side))
            .collect::<super::Result<Vec<_>>>()
        else {
            return false;
        };
        sides.iter().filter(|&&s| s > 0.).count() * 2 == around.len()
    });
    // Primary strips can meet the same stopping fan. Their order changes
    // which seam continues across that fan, so try the reverse traversal too.
    // Keep this search bounded, independent of valence, and transactional.
    for (positive_tie, reverse) in [(false, false), (true, true), (false, true)] {
        if !positive_tie && !balanced {
            continue;
        }
        if let Ok(result) = ordered(body, chosen, radius, positive_tie, reverse) {
            return Ok(result);
        }
    }
    first
}

fn ordered(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
    positive_tie: bool,
    reverse: bool,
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
        // Resolve the smaller convexity group first. A tied saddle starts
        // with its positive group; each roll splits the stopping face fan.
        // The opposite tied order is also tried with the same geometric guards.
        let positive = count < around.len() - count || count * 2 == around.len() && positive_tie;
        for (e, side) in around.into_iter().zip(sides) {
            if (side > 0.) == positive {
                primary.insert(e);
            } else {
                later.insert(e);
            }
        }
    }
    if primary.iter().any(|e| later.contains(e)) {
        return Err(BlendError::Unsupported(
            first,
            "conflicting mixed-corner precedence",
        ));
    }

    let mut out = body.clone();
    let mut sequence: Vec<_> = primary.iter().copied().collect();
    if reverse {
        sequence.reverse();
    }
    let mut generated = BTreeSet::new();
    for e in sequence {
        let found = super::super::descendants(body, e, &out);
        if found.len() != 1 {
            return Err(BlendError::Unsupported(e, "interrupted primary mixed rail"));
        }

        if let Some(result) =
            super::super::variable::fitted_edge_with_lineage(&out, found[0], [radius; 2])
        {
            let outcome = result?;
            generated = outcome.remap_generated(&generated);
            out = outcome.body;
        } else {
            out = super::super::blend_edges(&out, &found, radius)?;
            generated.clear();
        }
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

    // Only explicit producer certificates survive into the continuation.
    // Uncertified constructors conservatively discard inherited provenance.
    network_round(&out, &Radii::constant(&out, &rest, radius))
        .or_else(|original| {
            super::split::round(&out, &rest, radius, &generated).map_err(|_| original)
        })
        .map_err(|e| match e {
            super::Failure::Overflow => BlendError::TooLarge(first),
            super::Failure::Unsupported(s) => BlendError::Unsupported(first, s),
        })
}
