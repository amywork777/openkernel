use super::{bad, Body, Curve, ModelError};
use openkernel_geom::TrimmedCurve;

/// Split coincident accurate edges at foreign endpoints without moving them.
pub(super) fn split(sheets: &[&Body]) -> Result<Vec<Body>, ModelError> {
    let mut out = Vec::new();
    for (index, source) in sheets.iter().enumerate() {
        let mut body = (*source).clone();
        for (other_index, other) in sheets.iter().enumerate() {
            if index == other_index {
                continue;
            }
            for vertex in other.vertices() {
                let point = other.position(vertex);
                let edges: Vec<_> = body.edges().collect();
                for edge in edges {
                    if body.edge(edge).ends.is_some_and(|ends| {
                        ends.iter()
                            .any(|&v| body.position(v).distance(point) <= body.res_linear())
                    }) {
                        continue;
                    }
                    let Some((curve, sense)) = body.edge_curve(edge) else {
                        continue;
                    };
                    if !other.edges_at(vertex).iter().any(|&e| {
                        other.edge_curve(e).is_some_and(|(c, _)| {
                            super::sewing::same_support(curve, c, body.res_linear())
                        })
                    }) {
                        continue;
                    }
                    let mut basis = curve;
                    while let Curve::Trimmed(t) = basis {
                        basis = t.basis();
                    }
                    let mut t = basis.parameter_of(point);
                    if basis.point(t).distance(point) > body.res_linear() {
                        continue;
                    }
                    let Some(span) = body.edge_interval(edge) else {
                        continue;
                    };
                    if let Some(period) = basis.range().period() {
                        let turns = (span.start - t) / period;
                        t += period
                            * if span.end > span.start {
                                turns.ceil()
                            } else {
                                turns.floor()
                            };
                    }
                    let fraction = (t - span.start) / (span.end - span.start);
                    if !(0. ..1.).contains(&fraction) {
                        continue;
                    }
                    if body
                        .edge(edge)
                        .fins
                        .iter()
                        .any(|&f| body.fin(f).curve.is_some())
                    {
                        return Err(ModelError::Unsupported(
                            "partial sewing of per-fin tolerant curves",
                        ));
                    }
                    let basis = basis.clone();
                    let accurate = basis.point(t);
                    let (_, second) = body.split_edge(edge, accurate);
                    if let Some(second) = second {
                        for (e, a, b) in [(edge, span.start, t), (second, t, span.end)] {
                            let c = TrimmedCurve::new(basis.clone(), a.min(b), a.max(b))?;
                            let c = body.add_curve(c, sense);
                            body.set_edge_curve(e, Some(c));
                        }
                    }
                }
            }
        }
        if !openkernel_topo::check(&body).is_empty() {
            return Err(bad("partial-edge split produced invalid topology"));
        }
        out.push(body);
    }
    Ok(out)
}
