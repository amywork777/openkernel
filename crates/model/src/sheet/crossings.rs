//! Single-chart translation crossings, partitioned in parameter space.
use super::{bad, finish, support, Body, Curve, ModelError, NurbsCurve, Sense, Surface};
use openkernel_geom::{projected_spline_contacts, Plane, SpCurve, TrimmedCurve};
use openkernel_math::{Interval, Vec3};

/// Partition a single translated NURBS sheet at transverse self-crossings.
/// Curved trim wires and holes are retained through a planar UV arrangement.
/// Entire generators are cut, so the partition may extend beyond the contact
/// interval. Every region remains; no material side or removal is selected.
/// Each profile piece must have a continuous injectivity certificate. Numerical
/// contact tracing is separate from global certification. Other surface classes,
/// nontrivial tangential contacts and unresolved charts fail explicitly.
pub fn arrange_sheet_self_intersections(sheet: &Body) -> Result<Body, ModelError> {
    if sheet.kind() != super::BodyKind::Sheet || !openkernel_topo::check(sheet).is_empty() {
        return Err(bad("self arrangement needs a valid sheet"));
    }
    if super::certify_sheet_injective(sheet)? == super::SheetInjectivity::Certified {
        return Ok(sheet.clone());
    }
    if sheet.faces().count() != 1 {
        return Err(bad("self arrangement needs a single chart"));
    }
    let face = sheet.faces().next().unwrap();
    let orientation = sheet
        .face_orientation(face)
        .ok_or(bad("missing sheet orientation"))?;
    let mut normalized = sheet.clone();
    let sid = sheet
        .face(face)
        .surface
        .ok_or(bad("missing sheet surface"))?;
    if sheet.surface(sid).sense != Sense::Positive {
        let surface = normalized.add_surface(sheet.surface(sid).def.clone(), Sense::Positive);
        normalized.set_face_surface(face, Some(surface), orientation);
        normalized.discard_if_unused(sid);
    }
    if orientation == Sense::Negative {
        normalized.reverse_orientation();
    }
    let mut result = arrange_positive(&normalized)?;
    if orientation == Sense::Negative {
        result.reverse_orientation();
    }
    finish(result)
}
fn arrange_positive(sheet: &Body) -> Result<Body, ModelError> {
    let surface = support(sheet)?;
    let Surface::Nurbs(n) = surface else {
        return Err(ModelError::Unsupported("self arrangement support"));
    };
    if sheet.edges().any(|e| sheet.edge(e).tolerance.is_some())
        || sheet
            .vertices()
            .any(|v| sheet.vertex(v).tolerance.is_some())
    {
        return Err(ModelError::Unsupported("tolerant self arrangement"));
    }
    let scale = n.points().iter().map(|p| p.norm()).fold(1., f64::max);
    let (rail, ruling, along_u) = n
        .translation_profile((64. * f64::EPSILON * scale).min(sheet.res_linear() * 0.01))
        .ok_or(ModelError::Unsupported(
            "self arrangement needs a tensor translation",
        ))?;
    let axis = ruling.normalized().ok_or(bad("collapsed ruling"))?;
    let domain = rail.domain();
    let mid = domain.at(0.5);
    let mut pending = vec![
        (Interval::new(mid, domain.high), 1),
        (Interval::new(domain.low, mid), 1),
    ];
    let mut pieces = Vec::new();
    while let Some((span, depth)) = pending.pop() {
        let domain = if along_u {
            [span, n.v_domain()]
        } else {
            [n.u_domain(), span]
        };
        if super::certificate::injective_chart(n, domain) {
            pieces.push(rail.restricted(span.low, span.high)?);
        } else {
            if depth == 8 {
                return Err(ModelError::Unsupported("unresolved self arrangement chart"));
            }
            let mid = span.at(0.5);
            pending.push((Interval::new(mid, span.high), depth + 1));
            pending.push((Interval::new(span.low, mid), depth + 1));
        }
    }
    let mut cuts = Vec::new();
    for i in 0..pieces.len() {
        for j in i + 1..pieces.len() {
            let contacts =
                projected_spline_contacts(&pieces[i], &pieces[j], axis, sheet.res_linear())
                    .map_err(|_| ModelError::Unsupported("unresolved projected profile contact"))?;
            for (a, b) in contacts {
                if a == b {
                    continue;
                }
                let separation = (rail.point(b) - rail.point(a)).dot(axis);
                if separation.abs() >= ruling.norm() - sheet.res_linear() {
                    continue;
                }
                let na = rail
                    .derivative(a)
                    .cross(axis)
                    .normalized()
                    .ok_or(bad("singular self contact"))?;
                let nb = rail
                    .derivative(b)
                    .cross(axis)
                    .normalized()
                    .ok_or(bad("singular self contact"))?;
                if na.cross(nb).norm() <= 1e-7 {
                    return Err(ModelError::Unsupported("tangential self contact"));
                }
                cuts.extend([a, b]);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|b, a| (*b - *a).abs() <= 64. * f64::EPSILON * rail.domain().length());
    if cuts.is_empty() {
        return Ok(sheet.clone());
    }
    let plane: Surface = Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X)?.into();
    let mut flat = flatten(sheet, &plane)?;
    for cut in cuts {
        if cut <= rail.domain().low || cut >= rail.domain().high {
            continue;
        }
        let (at, normal, x, run) = if along_u {
            (Vec3::X * cut, Vec3::X, Vec3::Y, n.v_domain())
        } else {
            (Vec3::Y * cut, Vec3::Y, Vec3::X, n.u_domain())
        };
        let margin = run.length();
        let tool = super::surface_sheet(
            &Plane::new(at, normal, x)?.into(),
            Interval::new(run.low - margin, run.high + margin),
            Interval::new(-1., 1.),
        )?;
        flat = super::imprint_sheet(&flat, &tool)?;
    }
    lift(flat, surface, sheet)
}
fn flatten(sheet: &Body, plane: &Surface) -> Result<Body, ModelError> {
    let wires = super::curved::wires(sheet)?;
    let face = sheet.face(sheet.faces().next().ok_or(bad("empty sheet"))?);
    let mut flat = sheet.clone();
    for (&lp, wire) in face.loops.iter().zip(wires) {
        for (&fin, uv) in sheet.loop_(lp).fins().iter().zip(wire) {
            if sheet.fin(fin).curve.is_some() {
                return Err(ModelError::Unsupported(
                    "fin-specific self arrangement trim",
                ));
            }
            let e = sheet.fin(fin).edge;
            if let Some(mut ends) = sheet.edge(e).ends {
                if sheet.fin(fin).sense == Sense::Negative {
                    ends.reverse();
                }
                for (v, t) in ends.into_iter().zip([uv.domain().low, uv.domain().high]) {
                    flat.set_point_position(sheet.vertex(v).point, uv.point(t));
                }
            }
            let old = flat.edge(e).curve;
            let new = flat.add_curve(uv, sheet.fin(fin).sense);
            flat.set_edge_curve(e, Some(new));
            if let Some(old) = old {
                flat.discard_if_unused(old);
            }
        }
    }
    let sid = face.surface.ok_or(bad("missing sheet support"))?;
    flat.set_surface_geometry(sid, plane.clone());
    let spare: Vec<_> = flat.surfaces().filter(|&s| s != sid).collect();
    for s in spare {
        flat.discard_if_unused(s);
    }
    flat.set_resolution(sheet.res_size().max(1e3), sheet.res_linear().min(1e-10))
        .map_err(|_| bad("UV resolution"))?;
    finish(flat)
}
fn lift(mut body: Body, surface: &Surface, source: &Body) -> Result<Body, ModelError> {
    let edges: Vec<_> = body.edges().collect();
    for e in edges {
        let span = body.edge_interval(e).ok_or(bad("missing UV interval"))?;
        let (mut c, sense) = body.edge_curve(e).ok_or(bad("missing UV curve"))?;
        while let Curve::Trimmed(t) = c {
            c = t.basis();
        }
        let (low, high) = (span.start.min(span.end), span.start.max(span.end));
        let uv = match c {
            Curve::Line(_) => NurbsCurve::segment(c.point(low), c.point(high))?.over(low, high)?,
            Curve::Nurbs(n)
                if n.is_periodic() || (low == n.domain().low && high == n.domain().high) =>
            {
                n.clone()
            }
            Curve::Nurbs(n) => n.restricted(low, high)?,
            _ => return Err(ModelError::Unsupported("self arrangement UV curve")),
        };
        let c: Curve = SpCurve::new(surface.clone(), uv)?.into();
        let c = if body.edge(e).ends.is_some() {
            TrimmedCurve::new(c, low, high)?.into()
        } else {
            c
        };
        let old = body.edge(e).curve;
        let new = body.add_curve(c, sense);
        body.set_edge_curve(e, Some(new));
        if let Some(old) = old {
            body.discard_if_unused(old);
        }
    }
    let points: Vec<_> = body
        .points()
        .map(|id| (id, body.point(id).position))
        .collect();
    for (id, p) in points {
        body.set_point_position(id, surface.point(p.x, p.y));
    }
    let surfaces: Vec<_> = body.surfaces().collect();
    for id in surfaces {
        if body.faces().any(|f| body.face(f).surface == Some(id)) {
            body.set_surface_geometry(id, surface.clone());
        } else {
            body.discard_if_unused(id);
        }
    }
    body.set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| bad("sheet resolution"))?;
    finish(body)
}
