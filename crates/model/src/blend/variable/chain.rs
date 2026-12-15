//! Collapse smooth subdivisions along a pair of walls for one roll.
mod walls;
use super::{blend_variable, spline, BlendError, ModelError};
use openkernel_geom::{Curve, KnotVector, NurbsCurve};
use openkernel_topo::{Body, EdgeId, Sense};
use std::collections::BTreeSet;

/// Roll once along an ordered chain of spline edges on two common
/// supports. Adjacent aligned spline patches and coplanar faces are
/// joined across their common edge. The radius changes with total arc length, starting at the
/// free end of the first edge. Internal degree-two vertices disappear.
/// Closed chains use the periodic law of [blend_variable].
pub fn blend_variable_chain(
    body: &Body,
    edges: &[EdgeId],
    radii: [f64; 2],
) -> Result<Body, BlendError> {
    let Some(&first) = edges.first() else {
        return Err(ModelError::BadProfile("empty blend chain").into());
    };
    if edges.len() == 1 {
        return blend_variable(body, first, radii);
    }
    if !radii.iter().all(|r| r.is_finite() && *r > 0.) {
        return Err(BlendError::BadRadius);
    }
    let bad = || {
        BlendError::Unsupported(
            first,
            "expected an ordered smooth spline chain on two walls",
        )
    };
    let mut seen = BTreeSet::new();
    for &e in edges {
        if !body.contains(e) {
            return Err(BlendError::NotAnEdge(e));
        }
        if body.edge(e).curve.is_none()
            || !seen.insert(e)
            || !body
                .edge_curve(e)
                .is_some_and(|(c, _)| spline::is_spline(c))
            || !body.edge_ends(e).is_some_and(|[a, b]| a != b)
        {
            return Err(bad());
        }
    }
    let mut out = body.clone();
    let [a, b] = out.edge_ends(first).ok_or_else(bad)?;
    let second = out.edge_ends(edges[1]).ok_or_else(bad)?;
    let start = if second.contains(&b) { a } else { b };
    let mut v = start;
    let mut joins = vec![];
    let mut changes_wall = false;
    for (i, &e) in edges.iter().enumerate() {
        let pair = out.edge_ends(e).ok_or_else(bad)?;
        if !pair.contains(&v) {
            return Err(bad());
        }
        if pair[1] == v {
            out.reverse_edge(e);
        }
        if i > 0 {
            if v == start {
                return Err(bad());
            }
            changes_wall |= out.edges_at(v).len() > 2;
            walls::cross(&mut out, v, edges[i - 1], e).ok_or_else(bad)?;
            joins.push(v);
        }
        v = out.edge_ends(e).ok_or_else(bad)?[1];
    }
    let ring = v == start;
    if ring {
        walls::cross(&mut out, start, *edges.last().unwrap(), first).ok_or_else(bad)?;
    }
    let same = edges
        .iter()
        .all(|&e| out.edge_curve(e) == out.edge_curve(first));
    // Retain a knot at a wall change even when the rail is shared.
    // The two patches can have different higher derivatives.
    if !same || changes_wall && matches!(out.edge_curve(first), Some((Curve::Nurbs(_), _))) {
        let mut parts = vec![];
        for &e in edges {
            let (Curve::Nurbs(c), _) = out.edge_curve(e).ok_or_else(bad)? else {
                return Err(bad());
            };
            let span = out.edge_interval(e).ok_or_else(bad)?;
            parts.push(restrict(c, span.start, span.end).ok_or_else(bad)?);
        }
        let curve = concatenate(parts, ring, body.res_linear()).ok_or_else(bad)?;
        let old = out.edge(first).curve.ok_or_else(bad)?;
        let id = out.add_curve(Curve::Nurbs(curve), Sense::Positive);
        out.set_edge_curve(first, Some(id));
        out.discard_if_unused(old);
    }
    for vertex in joins {
        out.join_edges(vertex).map_err(|_| bad())?;
    }
    if ring {
        out.join_edges(start).map_err(|_| bad())?;
    }
    blend_variable(&out, first, radii)
}

// Insert both limits to full multiplicity, then keep the controls
// between them. A reversed topological edge reverses the whole span.
fn restrict(c: &NurbsCurve, a: f64, b: f64) -> Option<NurbsCurve> {
    let (lo, hi) = (a.min(b), a.max(b));
    let p = c.degree();
    let mut c = c.clamped().ok()?.with_periodic(false).ok()?;
    for t in [lo, hi] {
        let count = c.knots().as_slice().iter().filter(|&&k| k == t).count();
        for _ in count..p {
            c = c.insert_knot(t).ok()?;
        }
    }
    let knots = c.knots().as_slice();
    let start = knots.partition_point(|&k| k <= lo).checked_sub(1)?;
    let end = knots.partition_point(|&k| k < hi);
    if start >= end || start < p {
        return None;
    }
    let mut kept = vec![lo; p + 1];
    kept.extend_from_slice(&knots[start + 1..end]);
    kept.extend(vec![hi; p + 1]);
    let points = c.points()[start - p..end].to_vec();
    let weights = c.weights().map(|w| w[start - p..end].to_vec());
    let part = NurbsCurve::new(p, KnotVector::new(kept).ok()?, points, weights).ok()?;
    Some(if a < b { part } else { part.reversed() })
}

// Match parameter speed at the join. Scale all homogeneous controls
// on the next span by one factor to share the endpoint weight exactly.
fn concatenate(parts: Vec<NurbsCurve>, ring: bool, tol: f64) -> Option<NurbsCurve> {
    let degree = parts.iter().map(NurbsCurve::degree).max()?;
    let mut knots = vec![0.; degree + 1];
    let mut points = vec![];
    let mut weights = vec![];
    let mut end = 0.;
    let mut previous: Option<openkernel_geom::CurveDerivs> = None;
    for part in parts {
        let part = part.elevated(degree).ok()?;
        let a = part.derivs(part.domain().low);
        let width = if let Some(b) = previous {
            if a.point.distance(b.point) > tol
                || a.d1.normalized()?.distance(b.d1.normalized()?) > 1e-6
            {
                return None;
            }
            a.d1.norm() * part.domain().length() / b.d1.norm()
        } else {
            1.
        };
        let part = part.over(end, end + width).ok()?;
        end += width;
        previous = Some(part.derivs(end));
        let k = part.knots().as_slice();
        knots.extend_from_slice(&k[degree + 1..k.len() - 1]);
        let scale = weights.last().copied().unwrap_or(1.) / part.weights().map_or(1., |w| w[0]);
        for i in usize::from(!points.is_empty())..part.points().len() {
            points.push(part.points()[i]);
            weights.push(scale * part.weights().map_or(1., |w| w[i]));
        }
    }
    knots.push(end);
    let c = NurbsCurve::new(degree, KnotVector::new(knots).ok()?, points, Some(weights)).ok()?;
    if ring
        && c.derivs(0.)
            .d1
            .normalized()?
            .distance(c.derivs(end).d1.normalized()?)
            > 1e-6
    {
        return None;
    }
    c.with_periodic(ring).ok()
}

// Constant-radius selections are unordered. Start at a free end, or
// at the least vertex on a cycle, and follow the selected neighbours.
pub(in crate::blend) fn ordered(body: &Body, chosen: &BTreeSet<EdgeId>) -> Option<Vec<EdgeId>> {
    let mut at = std::collections::BTreeMap::new();
    for &e in chosen {
        if !spline::is_spline(body.edge_curve(e)?.0) {
            return None;
        }
        for v in body.edge_ends(e)? {
            at.entry(v).or_insert_with(Vec::new).push(e);
        }
    }
    let mut v = *at
        .iter()
        .find(|(_, es)| es.len() == 1)
        .map(|(v, _)| v)
        .or_else(|| at.keys().next())?;
    let mut remaining = chosen.clone();
    let mut ordered = vec![];
    while !remaining.is_empty() {
        let &e = at[&v].iter().find(|e| remaining.remove(e))?;
        ordered.push(e);
        v = body.edge_ends(e)?.into_iter().find(|&w| w != v)?;
    }
    Some(ordered)
}
