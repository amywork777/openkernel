use super::{bad, Body, Curve, ModelError};
use openkernel_geom::TrimmedCurve;

/// Split coincident edges at foreign endpoints, retaining each fin interval.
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
                    let pair_tolerance = other.edges_at(vertex).iter().find_map(|&e| {
                        let tolerance = body
                            .res_linear()
                            .max(body.edge_tolerance(edge))
                            .max(other.edge_tolerance(e));
                        other
                            .edge_curve(e)
                            .filter(|(c, _)| super::sewing::same_support(curve, c, tolerance))
                            .map(|_| tolerance)
                    });
                    let Some(pair_tolerance) = pair_tolerance else {
                        continue;
                    };
                    // A foreign endpoint already inside the weld budget belongs
                    // to this corner; splitting there creates a spurious sliver.
                    if body.edge(edge).ends.is_some_and(|ends| {
                        ends.iter()
                            .any(|&v| body.position(v).distance(point) <= pair_tolerance)
                    }) {
                        continue;
                    }

                    let mut basis = curve;
                    while let Curve::Trimmed(t) = basis {
                        basis = t.basis();
                    }
                    let mut t = basis.parameter_of(point);
                    if basis.point(t).distance(point) > pair_tolerance {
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
                    let fin_data = body
                        .edge(edge)
                        .fins
                        .iter()
                        .map(|&f| {
                            body.fin_curve(f).map(|(c, s)| {
                                (
                                    c.clone(),
                                    s,
                                    body.fin_interval(f).unwrap(),
                                    body.fin(f).sense,
                                )
                            })
                        })
                        .collect::<Vec<_>>();
                    let basis = basis.clone();
                    let accurate = basis.point(t);
                    let (vertex, second) = body.split_edge(edge, accurate);
                    if let Some(tolerance) = body.edge(edge).tolerance {
                        body.set_vertex_tolerance(vertex, Some(tolerance))
                            .map_err(|_| bad("invalid split tolerance"))?;
                    }
                    if second.is_none() && body.edge(edge).tolerance.is_some() {
                        let fins = body.edge(edge).fins.clone();
                        for (fin, data) in fins.into_iter().zip(&fin_data) {
                            let (c, s, _, _) = data.as_ref().ok_or(bad("missing ring fin"))?;
                            let mut basis = c;
                            while let Curve::Trimmed(c) = basis {
                                basis = c.basis();
                            }
                            if basis.range().period().is_none() {
                                return Err(bad("ring fin is not periodic"));
                            }
                            let id = body.add_curve(basis.clone(), *s);
                            body.set_fin_curve(fin, Some(id));
                        }
                    }
                    if let Some(second) = second {
                        if body.edge(edge).tolerance.is_none() {
                            for (e, a, b) in [(edge, span.start, t), (second, t, span.end)] {
                                let c = trim_interval(&basis, a, b)?;
                                let c = body.add_curve(c, sense);
                                body.set_edge_curve(e, Some(c));
                            }
                        } else {
                            let first_fins = body.edge(edge).fins.clone();
                            let second_fins = body.edge(second).fins.clone();
                            for ((first, second), data) in
                                first_fins.into_iter().zip(second_fins).zip(&fin_data)
                            {
                                let (c, s, span, fin_sense) =
                                    data.as_ref().ok_or(bad("missing tolerant fin curve"))?;
                                let mut basis = c;
                                while let Curve::Trimmed(c) = basis {
                                    basis = c.basis();
                                }
                                let mut middle = basis.parameter_of(accurate);
                                if let Some(period) = basis.range().period() {
                                    let turns = (span.start - middle) / period;
                                    middle += period
                                        * if span.end > span.start {
                                            turns.ceil()
                                        } else {
                                            turns.floor()
                                        };
                                }
                                if basis.point(middle).distance(accurate)
                                    > body.vertex_tolerance(vertex) + body.res_linear()
                                {
                                    return Err(bad("split exceeds fin tolerance"));
                                }
                                if !((middle - span.start) / (span.end - span.start) > 0.
                                    && (middle - span.start) / (span.end - span.start) < 1.)
                                {
                                    return Err(bad("ambiguous tolerant split"));
                                }
                                let (first, second) =
                                    if *fin_sense == openkernel_topo::Sense::Positive {
                                        (first, second)
                                    } else {
                                        (second, first)
                                    };
                                for (f, a, b) in
                                    [(first, span.start, middle), (second, middle, span.end)]
                                {
                                    let curve = trim_interval(basis, a, b)?;
                                    let id = body.add_curve(curve, *s);
                                    body.set_fin_curve(f, Some(id));
                                }
                            }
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

// Store periodic intervals in the principal turn, matching exchange encodings.
fn trim_interval(basis: &Curve, a: f64, b: f64) -> Result<TrimmedCurve, ModelError> {
    let (mut low, mut high) = (a.min(b), a.max(b));
    if let Some(period) = basis.range().period() {
        let shift = ((low - basis.range().interval.low) / period).floor() * period;
        low -= shift;
        high -= shift;
    }
    Ok(TrimmedCurve::new(basis.clone(), low, high)?)
}
