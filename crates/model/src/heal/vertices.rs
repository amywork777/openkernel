//! Stitch only explicitly disconnected consecutive loop ends, never a
//! general nearest-neighbour merge of otherwise distinct model vertices.
use super::{acceptable, HealOptions, HealReport};
use openkernel_topo::{check, Body, EntityRef, FaultCode, VertexId};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn stitch(body: &mut Body, options: &HealOptions, report: &mut HealReport) {
    let mut graph = BTreeMap::<VertexId, BTreeSet<VertexId>>::new();
    for fault in check(body) {
        let (FaultCode::LoopNotClosed, Some(EntityRef::Loop(lp))) = (fault.code, fault.entity)
        else {
            continue;
        };
        let fins = body.loop_(lp).fins();
        for (&arriving, &leaving) in fins.iter().zip(fins.iter().cycle().skip(1)) {
            let (Some(a), Some(b)) = (body.fin_vertex(arriving), body.fin_start_vertex(leaving))
            else {
                continue;
            };
            if a != b {
                graph.entry(a).or_default().insert(b);
                graph.entry(b).or_default().insert(a);
            }
        }
    }
    let budget = options.tolerance.min(body.res_linear());
    let mut remaining: BTreeSet<_> = graph.keys().copied().collect();
    while let Some(&keep) = remaining.first() {
        let mut pending = vec![keep];
        let mut component = BTreeSet::new();
        while let Some(v) = pending.pop() {
            if remaining.remove(&v) {
                component.insert(v);
                pending.extend(&graph[&v]);
            }
        }
        // Bound every original vertex against one fixed survivor. Pairwise
        // tolerance chains must not accumulate into an over-budget move.
        if !component
            .iter()
            .all(|&v| body.position(v).distance(body.position(keep)) <= budget)
        {
            continue;
        }
        let before = check(body);
        let mut candidate = body.clone();
        if !component
            .iter()
            .copied()
            .filter(|&v| v != keep)
            .all(|v| candidate.weld_vertices(keep, v).is_ok())
        {
            report.rejected_repairs += 1;
            continue;
        }
        // If a bad source vertex also pinches unrelated fans together,
        // separate those fans in the same transaction as the loop closure.
        let split = candidate.split_vertex_fans(keep).unwrap_or(0);
        if check(&candidate).len() < before.len() && acceptable(&before, &candidate) {
            *body = candidate;
            report.welded_vertices += component.len() - 1;
            report.split_vertices += split;
        } else {
            report.rejected_repairs += 1;
        }
    }
}
