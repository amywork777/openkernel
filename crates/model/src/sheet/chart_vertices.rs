//! Canonical coordinates for vertices defined by exact linear UV traces.
use super::{bad, finish, Body, BodyKind, Curve, ModelError, Surface};
use openkernel_math::Vec3;
use openkernel_topo::EdgeId;
use std::collections::BTreeMap;

pub(super) fn linear_trace(body: &Body, e: EdgeId, s: &Surface) -> Option<[Vec3; 2]> {
    if body.edge(e).tolerance.is_some() {
        return None;
    }
    let (curve, _) = body.edge_curve(e)?;
    let span = curve.range().interval;
    let mut basis = curve;
    while let Curve::Trimmed(t) = basis {
        basis = t.basis();
    }
    let Curve::Sp(sp) = basis else {
        return None;
    };
    let uv = sp.uv_curve();
    if sp.surface() != s
        || uv.degree() != 1
        || uv.points().len() != 2
        || uv.is_periodic()
        || span.low < uv.domain().low
        || span.high > uv.domain().high
        || span.low >= span.high
    {
        return None;
    }
    let p = if span == uv.domain() {
        [uv.points()[0], uv.points()[1]]
    } else {
        [uv.point(span.low), uv.point(span.high)]
    };
    if p.iter().any(|p| {
        p.z != 0.
            || p.x < s.u_range().interval.low
            || p.x > s.u_range().interval.high
            || p.y < s.v_range().interval.low
            || p.y > s.v_range().interval.high
    }) || (p[0].x != p[1].x && p[0].y != p[1].y)
    {
        return None;
    }
    Some(p)
}
pub(super) fn on_trace(p: Vec3, ends: [Vec3; 2]) -> bool {
    p.x >= ends[0].x.min(ends[1].x)
        && p.x <= ends[0].x.max(ends[1].x)
        && p.y >= ends[0].y.min(ends[1].y)
        && p.y <= ends[0].y.max(ends[1].y)
}
/// Canonicalize redundant vertex coordinates from a unique UV endpoint shared
/// by every incident accurate linear trace on the same carrier. Coordinates
/// move by at most the existing resolution; ambiguous/tolerant vertices stay.
/// Curves, surfaces, topology and tolerances are unchanged. This is explicit
/// coordinate canonicalization, not a collision certificate.
pub fn canonicalize_sheet_charts(sheet: &Body) -> Result<Body, ModelError> {
    if sheet.kind() != BodyKind::Sheet || !openkernel_topo::check(sheet).is_empty() {
        return Err(bad("chart canonicalization needs a valid sheet"));
    }
    let mut proposals = BTreeMap::new();
    for v in sheet.vertices() {
        if sheet.vertex(v).tolerance.is_some() {
            continue;
        }
        let edges = sheet.edges_at(v);
        let Some(&edge) = edges.first() else {
            continue;
        };
        let Some(face) = sheet.faces_of_edge(edge).first().copied() else {
            continue;
        };
        let Some(s) = sheet
            .face(face)
            .surface
            .and_then(|id| sheet.surface(id).def.as_basic())
        else {
            continue;
        };
        let mut traces = Vec::new();
        for &e in &edges {
            if sheet.faces_of_edge(e).iter().any(|&f| {
                sheet
                    .face(f)
                    .surface
                    .and_then(|id| sheet.surface(id).def.as_basic())
                    != Some(s)
            }) {
                break;
            }
            let Some(p) = linear_trace(sheet, e, s) else {
                break;
            };
            traces.push(p);
        }
        if traces.len() != edges.len() {
            continue;
        }
        let mut candidates = Vec::new();
        for uv in traces.iter().flatten().copied() {
            let point = s.point(uv.x, uv.y);
            if point.is_finite()
                && point.distance(sheet.position(v)) <= sheet.res_linear()
                && traces.iter().all(|&p| on_trace(uv, p))
                && !candidates.contains(&uv)
            {
                candidates.push(uv);
            }
        }
        if let [uv] = candidates.as_slice() {
            proposals.insert(v, s.point(uv.x, uv.y));
        }
    }
    let mut out = sheet.clone();
    for (&v, &p) in &proposals {
        let id = sheet.vertex(v).point;
        if sheet
            .vertices()
            .filter(|&w| sheet.vertex(w).point == id)
            .all(|w| proposals.get(&w) == Some(&p))
        {
            out.set_point_position(id, p);
        }
    }
    finish(out)
}
