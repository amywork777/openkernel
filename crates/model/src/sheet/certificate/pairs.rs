//! Continuous pair exclusion. Failure to prove separation is not a collision.
use super::{project, Body, Surface, I};
use openkernel_geom::Curve;
use openkernel_math::Vec3;
use openkernel_topo::{EdgeId, FaceId};

pub(super) fn separate(body: &Body, a: FaceId, other: &Body, b: FaceId) -> bool {
    let sa = body
        .face(a)
        .surface
        .and_then(|id| body.surface(id).def.as_basic());
    let sb = other
        .face(b)
        .surface
        .and_then(|id| other.surface(id).def.as_basic());
    let (Some(sa), Some(sb)) = (sa, sb) else {
        return false;
    };
    if std::ptr::eq(body, other) && sa == sb && shared_chart(body, a, b, sa) {
        return true;
    }
    if std::ptr::eq(body, other) && super::contact::separate(body, a, b, sa, sb) {
        return true;
    }
    let (Some((pa, ea)), Some((pb, eb))) = (hull(body, a, sa), hull(other, b, sb)) else {
        return false;
    };
    // Candidate directions are only a search heuristic. Every successful
    // separation is proved by outward-rounded projections of whole hulls.
    let centre = |p: &[Vec3]| p.iter().copied().fold(Vec3::ZERO, |a, b| a + b) / p.len() as f64;
    let mut axes = vec![Vec3::X, Vec3::Y, Vec3::Z, centre(&pb) - centre(&pa)];
    for s in [sa, sb] {
        match s {
            Surface::Plane(p) => axes.push(p.normal),
            Surface::Nurbs(n) => {
                let d = n.derivs(n.u_domain().at(0.5), n.v_domain().at(0.5));
                axes.extend([d.du, d.dv, d.du.cross(d.dv)]);
            }
            _ => (),
        }
    }
    let separated = axes.into_iter().any(|axis| {
        let Some(axis) = axis.normalized() else {
            return false;
        };
        let margin = |e: f64| {
            I::exact(e)
                .mul(
                    I::exact(axis.x.abs())
                        .add(I::exact(axis.y.abs()))
                        .add(I::exact(axis.z.abs())),
                )
                .hi
        };
        let a = I::hull(pa.iter().map(|&p| project(p, pa[0], axis))).add(I {
            lo: -margin(ea),
            hi: margin(ea),
        });
        let b = I::hull(pb.iter().map(|&p| project(p, pa[0], axis))).add(I {
            lo: -margin(eb),
            hi: margin(eb),
        });
        a.finite() && b.finite() && (a.hi < b.lo || b.hi < a.lo)
    });
    separated
        || match (sa, sb) {
            (Surface::Nurbs(a), Surface::Nurbs(b)) => super::global::separate(a, b),
            _ => false,
        }
}
fn hull(body: &Body, f: FaceId, s: &Surface) -> Option<(Vec<Vec3>, f64)> {
    match s {
        Surface::Nurbs(n) => Some((n.points().to_vec(), 0.)),
        Surface::Plane(_) => {
            let mut points = Vec::new();
            for &lp in &body.face(f).loops {
                for &fin in body.loop_(lp).fins() {
                    let e = body.fin(fin).edge;
                    if body.edge(e).tolerance.is_some() {
                        return None;
                    }
                    let (mut c, _) = body.edge_curve(e)?;
                    while let Curve::Trimmed(t) = c {
                        c = t.basis();
                    }
                    if !matches!(c, Curve::Line(_)) {
                        return None;
                    }
                    for v in body.edge(e).ends? {
                        if body.vertex(v).tolerance.is_some() {
                            return None;
                        }
                        points.push(body.position(v));
                    }
                }
            }
            // Accurate endpoint-to-line and line-to-plane discrepancies can
            // each consume one linear resolution. Enclose both budgets.
            (!points.is_empty())
                .then_some((points, I::exact(body.res_linear()).mul(I::exact(2.)).hi))
        }
        _ => None,
    }
}
// Only exact straight UV traces are accepted here. The endpoint test ties
// the entire trace to the actual topological edge, rather than its untrimmed
// carrier. No inversion or tolerance establishes ownership.
fn uv_edge(body: &Body, e: EdgeId, s: &Surface) -> Option<[Vec3; 2]> {
    use super::super::chart_vertices::{linear_trace, on_trace};
    let trace = linear_trace(body, e, s)?;
    let ends = body.edge(e).ends?;
    let mut result = Vec::new();
    for v in ends {
        let mut candidates = Vec::new();
        for incident in body.edges_at(v) {
            let Some(p) = linear_trace(body, incident, s) else {
                continue;
            };
            for uv in p {
                if on_trace(uv, trace)
                    && s.point(uv.x, uv.y) == body.position(v)
                    && !candidates.contains(&uv)
                {
                    candidates.push(uv);
                }
            }
        }
        let [uv] = candidates.as_slice() else {
            return None;
        };
        result.push(*uv);
    }
    (result[0] != result[1]).then_some([result[0], result[1]])
}
type Chart = ([f64; 4], Vec<(EdgeId, [Vec3; 2])>);
fn chart(body: &Body, f: FaceId, s: &Surface) -> Option<Chart> {
    if body.face(f).loops.len() != 1 {
        return None;
    }
    let fins = body.loop_(body.face(f).loops[0]).fins();
    if fins.len() < 4 {
        return None;
    }
    let mut sides = Vec::new();
    for &fin in fins {
        let e = body.fin(fin).edge;
        sides.push((e, uv_edge(body, e, s)?));
    }
    let mut box_ = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for (_, p) in &sides {
        for p in p {
            box_[0] = box_[0].min(p.x);
            box_[1] = box_[1].max(p.x);
            box_[2] = box_[2].min(p.y);
            box_[3] = box_[3].max(p.y);
        }
    }
    if box_[0] >= box_[1] || box_[2] >= box_[3] {
        return None;
    }
    // Every rectangle side must be covered exactly once. Collinear edge
    // splits are allowed, but gaps, overlaps and interior segments are not.
    let mut spans: [Vec<[f64; 2]>; 4] = std::array::from_fn(|_| Vec::new());
    for (_, p) in &sides {
        let (side, values) = if p[0].x == p[1].x {
            let side = if p[0].x == box_[0] {
                0
            } else if p[0].x == box_[1] {
                1
            } else {
                return None;
            };
            (side, [p[0].y, p[1].y])
        } else {
            let side = if p[0].y == box_[2] {
                2
            } else if p[0].y == box_[3] {
                3
            } else {
                return None;
            };
            (side, [p[0].x, p[1].x])
        };
        spans[side].push([values[0].min(values[1]), values[0].max(values[1])]);
    }
    for (i, spans) in spans.iter_mut().enumerate() {
        let [low, high] = if i < 2 {
            [box_[2], box_[3]]
        } else {
            [box_[0], box_[1]]
        };
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut at = low;
        for &[a, b] in spans.iter() {
            if a != at || b <= a {
                return None;
            }
            at = b;
        }
        if at != high {
            return None;
        }
    }
    Some((box_, sides))
}
fn shared_chart(body: &Body, a: FaceId, b: FaceId, s: &Surface) -> bool {
    let (Some((a, ea)), Some((b, eb))) = (chart(body, a, s), chart(body, b, s)) else {
        return false;
    };
    let hit = [
        a[0].max(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].min(b[3]),
    ];
    if hit[0] > hit[1] || hit[2] > hit[3] {
        return true;
    }
    if hit[0] < hit[1] && hit[2] < hit[3] {
        return false;
    }
    if hit[0] == hit[1] && hit[2] == hit[3] {
        let point = Vec3::new(hit[0], hit[2], 0.);
        let vertices = |edges: &[(EdgeId, [Vec3; 2])]| {
            edges
                .iter()
                .filter(|(_, p)| p.contains(&point))
                .flat_map(|(e, _)| body.edge(*e).ends.unwrap())
                .filter(|&v| body.position(v) == s.point(point.x, point.y))
                .collect::<std::collections::BTreeSet<_>>()
        };
        return !vertices(&ea).is_disjoint(&vertices(&eb));
    }
    // Cover the whole contact interval with genuinely shared edge entities.
    let axis = if hit[0] == hit[1] { 1 } else { 0 };
    let (low, high) = if axis == 1 {
        (hit[2], hit[3])
    } else {
        (hit[0], hit[1])
    };
    let mut spans = Vec::new();
    for (e, p) in &ea {
        if !eb.iter().any(|(f, _)| e == f) {
            continue;
        }
        let fixed = if axis == 1 { hit[0] } else { hit[2] };
        if p[0][1 - axis] != fixed || p[1][1 - axis] != fixed {
            continue;
        }
        spans.push([
            p[0][axis].min(p[1][axis]).max(low),
            p[0][axis].max(p[1][axis]).min(high),
        ]);
    }
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut at = low;
    for [a, b] in spans {
        if a > at {
            return false;
        }
        at = at.max(b);
    }
    at == high
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, SpCurve};
    use openkernel_math::Interval;
    use openkernel_topo::Sense;
    #[test]
    fn clamped_endpoints_do_not_establish_uv_ownership_outside_domain() {
        let d = NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        };
        let support: Surface = NurbsSurface::new(
            d.clone(),
            d,
            vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::X + Vec3::Y],
            None,
        )
        .unwrap()
        .into();
        let mut body =
            crate::surface_sheet(&support, Interval::new(0., 1.), Interval::new(0., 1.)).unwrap();
        let edge = body.edges().next().unwrap();
        let uv = NurbsCurve::segment(Vec3::new(-1., 0., 0.), Vec3::X).unwrap();
        let curve = SpCurve::new(support.clone(), uv).unwrap();
        assert_eq!(curve.point(0.), Vec3::ZERO);
        assert_eq!(curve.point(1.), Vec3::X);
        let curve = body.add_curve(curve, Sense::Positive);
        body.set_edge_curve(edge, Some(curve));
        assert!(uv_edge(&body, edge, &support).is_none());
    }
}
