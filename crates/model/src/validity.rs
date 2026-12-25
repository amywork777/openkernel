//! Whether a body is what a design is meant to end as: one closed manifold
//! solid whose edges have all their geometry.
//!
//! [`check`] asks whether a body is well formed, and a body of several
//! lumps, or one pinched to nothing along an edge, can be. Not every use of a
//! body, or every file format, takes those.

use openkernel_geom::{Curve, Surface};
use openkernel_topo::{check, Body, BodyKind, EdgeId, FaultCode};

/// Every reason why a body is not a single manifold solid with complete
/// edge geometry, in sentences for people. Empty for one that is.
///
/// Beside the faults [`check`] finds these are: a body that is not a solid,
/// edges with other than two faces and vertices where faces meet in more
/// than one fan, any number of separate lumps but one, and edges without a
/// curve and an interval of it, or on a curve held by surfaces that the body
/// does not have.
pub fn solid_faults(body: &Body) -> Vec<String> {
    let mut faults: Vec<String> = check(body).iter().map(|f| f.to_string()).collect();
    if !faults.is_empty() {
        // Nothing further can be trusted.
        return faults;
    }
    match body.kind() {
        BodyKind::Solid => (),
        BodyKind::General if body.faces().next().is_some() => {
            // A general body is well formed whatever meets at its edges. Ask
            // as a solid is asked.
            let mut solid = body.clone();
            solid.set_kind(BodyKind::Solid);
            let found = check(&solid);
            let shape = |code| {
                matches!(
                    code,
                    FaultCode::EdgeNotManifold | FaultCode::VertexNotManifold
                )
            };
            // Counts that do not add up follow from those.
            let pinched = found.iter().any(|f| shape(f.code));
            faults.extend(
                (found.iter())
                    .filter(|f| !pinched || shape(f.code))
                    .map(|f| f.to_string()),
            );
            if faults.is_empty() {
                faults.push("the body is held as a general body, not as a solid".into());
            }
        }
        kind => faults.push(format!("the body is not a solid but of kind {kind:?}")),
    }
    let lumps = body.regions().filter(|&r| body.region(r).solid).count();
    if lumps != 1 {
        faults.push(format!("the body has {lumps} separate solids, not one"));
    }
    faults.extend(body.edges().filter_map(|e| {
        let fault = edge_fault(body, e)?;
        Some(format!("{e:?} {fault}"))
    }));
    faults
}

/// What an edge lacks of the geometry that says where it runs.
fn edge_fault(body: &Body, edge: EdgeId) -> Option<&'static str> {
    let held = body.edge(edge);
    let fins = held.fins.iter().copied();
    let curves: Vec<_> = match (held.curve, held.tolerance) {
        (Some(_), _) => vec![body.edge_curve(edge).zip(body.edge_interval(edge))],
        (None, Some(_)) => fins
            .map(|fin| body.fin_curve(fin).zip(body.fin_interval(fin)))
            .collect(),
        (None, None) => Vec::new(),
    };
    if curves.is_empty() || curves.iter().any(Option::is_none) {
        return Some("has no curve, or no interval of its curve");
    }
    for ((curve, _), span) in curves.into_iter().flatten() {
        let ends = [span.start, span.end];
        if !ends
            .iter()
            .all(|&t| t.is_finite() && curve.point(t).is_finite())
        {
            return Some("has an end that is not finite");
        }
        if span.start == span.end {
            return Some("has no length");
        }
        if !missing_supports(body, curve).is_empty() {
            return Some("is on a curve of a surface that is not in the body");
        }
    }
    None
}

/// The surfaces that a curve is held by and a body does not have.
pub(crate) fn missing_supports<'a>(body: &Body, curve: &'a Curve) -> Vec<&'a Surface> {
    let mut held: Vec<&Surface> = match curve {
        Curve::Trimmed(t) => return missing_supports(body, t.basis()),
        Curve::Sp(s) => vec![s.surface()],
        Curve::Intersection(i) => i.surfaces().to_vec(),
        _ => return Vec::new(),
    };
    held.retain(|&support| {
        !body
            .surfaces()
            .any(|id| body.surface(id).def.as_basic() == Some(support))
    });
    held
}
