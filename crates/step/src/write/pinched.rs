//! Solids that are pinched at a vertex.
//!
//! Two parts of the boundary of one solid can touch at a point, as where a
//! groove closes to nothing. The kernel holds the point as one vertex with
//! more than one fan of faces round it, in a general body. A STEP manifold
//! solid has one fan at each vertex, and the same shape is such a solid when
//! each fan has a vertex of its own at the point.

use openkernel_geom::{Curve, TrimmedCurve};
use openkernel_topo::{Body, BodyKind, EdgeId, VertexId};
use std::collections::{BTreeMap, HashMap};

/// One end of an edge: 0 for its start and 1 for its end.
type Corner = (EdgeId, usize);

/// Whether a general body is one or more solids that would be manifold with
/// a vertex for every fan of faces: two faces at each edge, nothing without
/// thickness, and no shell that hangs together only by a vertex.
pub(super) fn only_at_vertices(b: &Body) -> bool {
    let plain = b.kind() == BodyKind::General
        && b.faces().next().is_some()
        && b.shells()
            .all(|s| b.shell(s).wire_edges.is_empty() && b.shell(s).vertex.is_none())
        && b.loops().all(|l| b.loop_(l).isolated_vertex().is_none())
        && b.faces().all(|f| {
            let face = b.face(f);
            b.region(b.shell(face.back_shell).region).solid
                && !b.region(b.shell(face.front_shell).region).solid
        })
        && b.edges().all(|e| match b.edge(e).fins.as_slice() {
            &[f, g] => b.fin(f).sense != b.fin(g).sense,
            _ => false,
        });
    plain && 2 * pieces(b) == b.shells().count()
}

/// How many sets of faces there are that hang together by edges.
fn pieces(b: &Body) -> usize {
    let mut left: std::collections::HashSet<_> = b.faces().collect();
    let mut count = 0;
    while let Some(&first) = left.iter().next() {
        count += 1;
        left.remove(&first);
        let mut stack = vec![first];
        while let Some(face) = stack.pop() {
            let fins = (b.face(face).loops.iter()).flat_map(|&l| b.loop_(l).fins());
            for next in fins.flat_map(|&fin| b.faces_of_edge(b.fin(fin).edge)) {
                if left.remove(&next) {
                    stack.push(next);
                }
            }
        }
    }
    count
}

/// The body with a vertex half way along every edge that leaves a pinch in
/// one fan of faces and comes back to it in another. Between two vertices at
/// one place such an edge could as well be no edge at all, and which is meant
/// is not for the reader to guess. Nor is which half of a curve that ends
/// where it starts an edge covers, so each half has a curve of its own.
pub(super) fn without_returns(b: &Body) -> Body {
    let mut parted = b.clone();
    for (_, fan) in other_fans(b) {
        for &(edge, end) in &fan {
            let returns = b.edge_ends(edge).is_some_and(|[a, z]| a == z);
            if !returns || fan.contains(&(edge, 1 - end)) {
                continue;
            }
            let whole = parted.edge_ends(edge).is_some_and(|[a, z]| a == z);
            let held = b.edge_curve(edge).zip(b.edge_interval(edge));
            let Some(((curve, sense), span)) = held.filter(|_| whole) else {
                continue;
            };
            let middle = span.at(0.5);
            let (_, second) = parted.split_edge(edge, curve.point(middle));
            if curve.range().periodic {
                continue;
            }
            let halves = [(Some(edge), span.start), (second, span.end)];
            for (half, far) in halves {
                let part =
                    TrimmedCurve::new(basis(curve).clone(), far.min(middle), far.max(middle));
                if let Some((half, part)) = half.zip(part.ok()) {
                    let own = parted.add_curve(Curve::Trimmed(part), sense);
                    parted.set_edge_curve(half, Some(own));
                }
            }
        }
    }
    parted
}

/// The curve that a trimmed curve is a part of, or the curve itself.
fn basis(curve: &Curve) -> &Curve {
    match curve {
        Curve::Trimmed(part) => part.basis(),
        whole => whole,
    }
}

/// The edge ends of every fan of faces but the first at each vertex.
pub(super) fn other_fans(b: &Body) -> Vec<(VertexId, Vec<Corner>)> {
    // A corner of a face joins the end of one edge to the start of the next.
    let mut joined: HashMap<Corner, Vec<Corner>> = HashMap::new();
    for l in b.loops() {
        let fins = b.loop_(l).fins();
        for (i, &fin) in fins.iter().enumerate() {
            let (arriving, leaving) = (b.fin(fin), b.fin(fins[(i + 1) % fins.len()]));
            let from = (arriving.edge, usize::from(arriving.sense.is_positive()));
            let to = (leaving.edge, usize::from(!leaving.sense.is_positive()));
            joined.entry(from).or_default().push(to);
            joined.entry(to).or_default().push(from);
        }
    }
    let mut at: BTreeMap<VertexId, Vec<Corner>> = BTreeMap::new();
    for e in b.edges() {
        for (end, v) in b.edge_ends(e).into_iter().flatten().enumerate() {
            at.entry(v).or_default().push((e, end));
        }
    }
    let mut found = Vec::new();
    for (v, mut corners) in at {
        let mut first = true;
        while let Some(&start) = corners.first() {
            let mut fan = vec![start];
            let mut seen = 0;
            while seen < fan.len() {
                for &next in joined.get(&fan[seen]).into_iter().flatten() {
                    if !fan.contains(&next) {
                        fan.push(next);
                    }
                }
                seen += 1;
            }
            corners.retain(|corner| !fan.contains(corner));
            if !std::mem::take(&mut first) {
                found.push((v, fan));
            }
        }
    }
    found
}
