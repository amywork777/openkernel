use super::{bad, finish, Body, BodyKind, Curve, ModelError, Sense};
use openkernel_geom::{SpCurve, TrimmedCurve};
use openkernel_topo::EdgeId;
/// Give a sheet an explicit edge/vertex uncertainty budget, retaining a curve
/// on each incident support. This does not move the vertices or fit the faces.
/// Existing larger budgets cannot be silently reduced.
pub fn tolerant_sheet(sheet: &Body, tolerance: f64) -> Result<Body, ModelError> {
    if sheet.kind() != BodyKind::Sheet
        || !openkernel_topo::check(sheet).is_empty()
        || !tolerance.is_finite()
        || tolerance < sheet.res_linear()
    {
        return Err(bad("invalid sheet tolerance"));
    }
    if sheet.edges().any(|e| sheet.edge_tolerance(e) > tolerance)
        || sheet
            .vertices()
            .any(|v| sheet.vertex_tolerance(v) > tolerance)
    {
        return Err(bad("cannot reduce an existing tolerance budget"));
    }
    let mut body = sheet.clone();
    let vertices: Vec<_> = body.vertices().collect();
    for v in vertices {
        body.set_vertex_tolerance(v, Some(tolerance))
            .map_err(|_| bad("invalid vertex tolerance"))?;
    }
    let edges: Vec<_> = body.edges().collect();
    for e in edges {
        body.set_edge_tolerance(e, Some(tolerance))
            .map_err(|_| bad("invalid edge tolerance"))?;
        convert_edge(&mut body, e)?;
    }
    finish(body)
}
pub(super) fn convert_edge(body: &mut Body, edge: EdgeId) -> Result<(), ModelError> {
    let fins = body.edge(edge).fins.clone();
    let (reference, sense) = body
        .edge_curve(edge)
        .map(|(c, s)| (c.clone(), s))
        .ok_or(bad("missing weld curve"))?;
    let edge_span = body.edge_interval(edge).ok_or(bad("unbounded edge"))?;
    for fin in fins {
        let (c, direction) = body
            .fin_curve(fin)
            .map(|(c, s)| (c.clone(), s))
            .unwrap_or_else(|| (reference.clone(), sense * body.fin(fin).sense));
        let span = if body.fin(fin).curve.is_some() {
            body.fin_interval(fin).ok_or(bad("unbounded fin"))?
        } else if body.fin(fin).sense.is_positive() {
            edge_span
        } else {
            openkernel_topo::EdgeInterval {
                start: edge_span.end,
                end: edge_span.start,
            }
        };
        let mut basis = &c;
        while let Curve::Trimmed(t) = basis {
            basis = t.basis();
        }
        let surface = body
            .face(body.fin_face(fin))
            .surface
            .and_then(|s| body.surface(s).def.as_basic())
            .ok_or(bad("missing fin support"))?;
        let (curve, direction) = if matches!(basis,Curve::Sp(sp) if sp.surface()==surface) {
            // Preserve an exact trace, but always bind it to this fin's
            // interval before its vertices can move within their budgets.
            if matches!(c, Curve::Trimmed(_)) && body.fin(fin).curve.is_some() {
                continue;
            }
            let curve = if matches!(c, Curve::Trimmed(_)) {
                c
            } else {
                TrimmedCurve::new(c, span.start.min(span.end), span.start.max(span.end))?.into()
            };
            (curve, direction)
        } else {
            let sp =
                SpCurve::project(surface, &c, span.start, span.end, body.res_linear() * 0.125)?;
            (
                TrimmedCurve::new(sp.into(), 0., 1.)?.into(),
                Sense::Positive,
            )
        };
        let id = body.add_curve(curve, direction);
        body.set_fin_curve(fin, Some(id));
    }
    body.set_edge_curve(edge, None);
    Ok(())
}

// Exact isoparametric support reductions; no point-sample coincidence test.
pub(super) fn support_curve(curve: &Curve, budget: f64) -> Option<(Curve, f64)> {
    let Curve::Sp(sp) = curve else {
        return None;
    };
    let uv = sp.uv_curve();
    let p = uv.points()[0];
    let du = uv
        .points()
        .iter()
        .map(|q| (q.x - p.x).abs())
        .fold(0., f64::max);
    let dv = uv
        .points()
        .iter()
        .map(|q| (q.y - p.y).abs())
        .fold(0., f64::max);
    match sp.surface() {
        super::Surface::Nurbs(s) if dv == 0. => {
            s.iso_curve(true, p.y).ok().map(|c| (Curve::Nurbs(c), 0.))
        }
        super::Surface::Nurbs(s) if du == 0. => {
            s.iso_curve(false, p.x).ok().map(|c| (Curve::Nurbs(c), 0.))
        }
        // Positive UV weights keep the curve inside its control hull. Axial
        // error is dv; angular error is bounded by radius*du in model units.
        super::Surface::Cylinder(s) if dv <= budget * 0.25 => {
            openkernel_geom::Circle::new(s.point + s.axis * p.y, s.axis, s.x_axis, s.radius)
                .ok()
                .map(|c| (Curve::Circle(c), dv))
        }
        super::Surface::Cylinder(s) if du * s.radius <= budget * 0.25 => {
            openkernel_geom::Line::new(sp.surface().point(p.x, p.y), s.axis)
                .ok()
                .map(|c| (Curve::Line(c), du * s.radius))
        }
        _ => None,
    }
}
