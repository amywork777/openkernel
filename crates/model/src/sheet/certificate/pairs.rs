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
    let (Some(pa), Some(pb)) = (hull(body, a, sa), hull(other, b, sb)) else {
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
    axes.into_iter().any(|axis| {
        let Some(axis) = axis.normalized() else {
            return false;
        };
        let a = I::hull(pa.iter().map(|&p| project(p, pa[0], axis)));
        let b = I::hull(pb.iter().map(|&p| project(p, pa[0], axis)));
        a.finite() && b.finite() && (a.hi < b.lo || b.hi < a.lo)
    })
}
fn hull(body: &Body, f: FaceId, s: &Surface) -> Option<Vec<Vec3>> {
    match s {
        Surface::Nurbs(n) => Some(n.points().to_vec()),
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
                        points.push(body.position(v));
                    }
                }
            }
            (!points.is_empty()).then_some(points)
        }
        _ => None,
    }
}
// Only exact straight UV traces are accepted here. The endpoint test ties
// the entire trace to the actual topological edge, rather than its untrimmed
// carrier. No inversion or tolerance establishes ownership.
fn uv_edge(body: &Body, e: EdgeId, s: &Surface) -> Option<[Vec3; 2]> {
    if body.edge(e).tolerance.is_some() {
        return None;
    }
    let (c, _) = body.edge_curve(e)?;
    let Curve::Sp(sp) = c else {
        return None;
    };
    let uv = sp.uv_curve();
    if sp.surface() != s || uv.degree() != 1 || uv.points().len() != 2 || uv.is_periodic() {
        return None;
    }
    let p = [uv.points()[0], uv.points()[1]];
    // Nonperiodic evaluation clamps outside its natural domain. Such a chart
    // cannot use UV separation as an injectivity argument.
    if p.iter().any(|p| {
        p.x < s.u_range().interval.low
            || p.x > s.u_range().interval.high
            || p.y < s.v_range().interval.low
            || p.y > s.v_range().interval.high
    }) {
        return None;
    }
    if p.iter().any(|q| q.z != 0.) {
        return None;
    }
    let ends = body.edge(e).ends?.map(|v| body.position(v));
    let q = p.map(|p| s.point(p.x, p.y));
    ((q == ends || q == [ends[1], ends[0]]) && (p[0].x == p[1].x || p[0].y == p[1].y)).then_some(p)
}
type Chart = ([f64; 4], Vec<(EdgeId, [Vec3; 2])>);
fn chart(body: &Body, f: FaceId, s: &Surface) -> Option<Chart> {
    if body.face(f).loops.len() != 1 {
        return None;
    }
    let fins = body.loop_(body.face(f).loops[0]).fins();
    if fins.len() != 4 {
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
    // Require each of the four complete rectangle sides exactly once.
    let corners = [
        Vec3::new(box_[0], box_[2], 0.),
        Vec3::new(box_[1], box_[2], 0.),
        Vec3::new(box_[1], box_[3], 0.),
        Vec3::new(box_[0], box_[3], 0.),
    ];
    for i in 0..4 {
        let pair = [corners[i], corners[(i + 1) % 4]];
        if sides
            .iter()
            .filter(|(_, p)| *p == pair || *p == [pair[1], pair[0]])
            .count()
            != 1
        {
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
    // Any permitted geometric contact must be contained in the same edge
    // entity on both faces. Mere coincident boundaries remain unresolved.
    ea.iter().any(|(e, p)| {
        eb.iter().any(|(f, _)| e == f)
            && [Vec3::new(hit[0], hit[2], 0.), Vec3::new(hit[1], hit[3], 0.)]
                .iter()
                .all(|q| {
                    q.x >= p[0].x.min(p[1].x)
                        && q.x <= p[0].x.max(p[1].x)
                        && q.y >= p[0].y.min(p[1].y)
                        && q.y <= p[0].y.max(p[1].y)
                })
    })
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
