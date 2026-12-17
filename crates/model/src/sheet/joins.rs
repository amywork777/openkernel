//! Mitered caps reuse the solid offset intersection solver, then add rim walls.
use super::{bad, finish, Body, BodyKind, ModelError, NurbsSurface, Sense};
use openkernel_geom::{Curve, KnotVector, Line, Surface};
use openkernel_topo::{EdgeId, VertexId};
use std::collections::{BTreeMap, HashMap};

pub(super) fn thicken(input: &Body, distance: f64) -> Result<Body, ModelError> {
    match super::prismatic::thicken(input, distance) {
        Ok(body) => return Ok(body),
        Err(ModelError::Unsupported(_)) => (),
        Err(error) => return Err(error),
    }
    match super::arc_prismatic::thicken(input, distance) {
        Ok(body) => return Ok(body),
        Err(ModelError::Unsupported(_)) => (),
        Err(error) => return Err(error),
    }
    regular(input, distance).or_else(|original| {
        super::polyhedral::thicken(input, distance)
            .or_else(|_| super::polyhedral::cylindrical_closure(input, distance))
            .map_err(|_| original)
    })
}
fn regular(input: &Body, distance: f64) -> Result<Body, ModelError> {
    let mut sheet = input.clone();
    // Split all rings before reconstructing supports. Exact circles remain
    // the bases; bounded fin intervals avoid ambiguous reversed full-ring
    // parameter curves on the inner cap during exchange.
    let rings: Vec<_> = sheet
        .edges()
        .filter(|&e| sheet.edge(e).ends.is_none())
        .collect();
    for edge in rings {
        let (c, _) = sheet.edge_curve(edge).ok_or(bad("missing rim curve"))?;
        let c = c.clone();
        let span = sheet.edge_interval(edge).ok_or(bad("unbounded rim"))?;
        if sheet.edge(edge).tolerance.is_some() {
            for fin in sheet.edge(edge).fins.clone() {
                let (c, sense) = sheet.fin_curve(fin).ok_or(bad("missing ring fin"))?;
                let mut c = c;
                while let Curve::Trimmed(t) = c {
                    c = t.basis();
                }
                let id = sheet.add_curve(c.clone(), sense);
                sheet.set_fin_curve(fin, Some(id));
            }
        }
        let mut current = edge;
        for i in 0..4 {
            let tolerance = sheet.edge(current).tolerance;
            let data: Vec<_> = sheet
                .edge(current)
                .fins
                .iter()
                .map(|&f| sheet.fin_curve(f).map(|(c, s)| (c.clone(), s)))
                .collect();
            let (v, next) = sheet.split_edge(current, c.point(span.at(i as f64 / 4.)));
            if tolerance.is_some() {
                for e in std::iter::once(current).chain(next) {
                    let fins = sheet.edge(e).fins.clone();
                    for (f, data) in fins.into_iter().zip(&data) {
                        let (curve, sense) = data.as_ref().ok_or(bad("missing split ring fin"))?;
                        let id = sheet.add_curve(curve.clone(), *sense);
                        sheet.set_fin_curve(f, Some(id));
                    }
                }
            }
            sheet
                .set_vertex_tolerance(v, tolerance)
                .map_err(|_| bad("invalid rim tolerance"))?;
            if let Some(next) = next {
                current = next;
            }
        }
    }
    for fin in sheet.fins().collect::<Vec<_>>() {
        if sheet.edge(sheet.fin(fin).edge).tolerance.is_none() {
            continue;
        }
        let (curve, sense) = sheet.fin_curve(fin).ok_or(bad("missing cap fin"))?;
        if !matches!(curve, Curve::Trimmed(_)) {
            if let Some(period) = curve.range().period() {
                let span = sheet
                    .fin_interval(fin)
                    .ok_or(bad("missing ring interval"))?;
                let low = span.start.min(span.end);
                let high = span.start.max(span.end);
                let shift = ((low - curve.range().interval.low) / period).floor() * period;
                let c =
                    openkernel_geom::TrimmedCurve::new(curve.clone(), low - shift, high - shift)?;
                let id = sheet.add_curve(c, sense);
                sheet.set_fin_curve(fin, Some(id));
            }
        }
    }
    let mut surfaces = BTreeMap::new();
    for f in sheet.faces() {
        let s = sheet
            .face(f)
            .surface
            .and_then(|s| sheet.surface(s).def.as_basic())
            .ok_or(bad("missing support"))?;
        let sign = sheet
            .face_orientation(f)
            .ok_or(bad("missing orientation"))?
            .sign();
        surfaces.insert(
            f,
            crate::offset::offset_surface(
                s,
                distance * sign,
                f,
                3. * distance.abs(),
                sheet.res_linear(),
            )
            .map_err(|_| ModelError::Unsupported("miter offset support"))?,
        );
    }
    let proxy = reconstruction_proxy(&sheet)?;
    let shifted = crate::offset::rebuild_surfaces(&proxy, surfaces, sheet.res_linear())
        .map_err(|_| ModelError::Unsupported("offset supports cannot form a regular miter"))?;
    let mut body = Body::new(BodyKind::Solid);
    body.set_resolution(sheet.res_size(), sheet.res_linear())
        .map_err(|_| bad("invalid resolution"))?;
    let front = body.add_shell(body.exterior());
    let region = body.add_region(true);
    let back = body.add_shell(region);
    let sign = if distance > 0. {
        Sense::Positive
    } else {
        Sense::Negative
    };
    let mut vertices: [HashMap<VertexId, VertexId>; 2] = [HashMap::new(), HashMap::new()];
    let mut edges: [HashMap<EdgeId, EdgeId>; 2] = [HashMap::new(), HashMap::new()];
    for (k, (source, orientation)) in [(&sheet, sign.flipped()), (&shifted, sign)]
        .into_iter()
        .enumerate()
    {
        for v in source.vertices() {
            let p = body.add_point(source.position(v));
            let vertex = body.add_vertex(p);
            body.set_vertex_tolerance(vertex, source.vertex(v).tolerance)
                .map_err(|_| bad("invalid cap vertex tolerance"))?;
            vertices[k].insert(v, vertex);
        }
        for e in source.edges() {
            let (c, sense) = source.edge_curve(e).ok_or(bad("missing edge"))?;
            let c = body.add_curve(c.clone(), sense);
            let ends = source
                .edge(e)
                .ends
                .map(|ends| ends.map(|v| vertices[k][&v]));
            let edge = body.add_edge(ends, Some(c));
            body.set_edge_tolerance(edge, source.edge(e).tolerance)
                .map_err(|_| bad("invalid cap tolerance"))?;
            edges[k].insert(e, edge);
        }
        for f in source.faces() {
            let held = source.face(f);
            let sid = held.surface.ok_or(bad("missing support"))?;
            let s = source.surface(sid);
            let sid = body.add_surface(s.def.clone(), s.sense);
            let face = body.add_face(Some(sid), held.sense * orientation, front, back);
            for &lp in &held.loops {
                let mut uses: Vec<_> = source
                    .loop_(lp)
                    .fins()
                    .iter()
                    .map(|&f| {
                        let fin = source.fin(f);
                        (edges[k][&fin.edge], fin.sense * orientation)
                    })
                    .collect();
                if orientation == Sense::Negative {
                    uses.reverse();
                }
                let new_loop = body
                    .add_loop(face, &uses)
                    .map_err(|_| bad("invalid miter cap"))?;
                let mut old_fins = source.loop_(lp).fins().to_vec();
                if orientation == Sense::Negative {
                    old_fins.reverse();
                }
                let new_fins = body.loop_(new_loop).fins().to_vec();
                for (old, new) in old_fins.into_iter().zip(new_fins) {
                    if let Some((curve, sense)) = source.fin_curve(old) {
                        let id = body.add_curve(curve.clone(), sense * orientation);
                        body.set_fin_curve(new, Some(id));
                    }
                }
            }
        }
    }
    let mut uprights = HashMap::new();
    for e in sheet.edges().filter(|&e| sheet.edge(e).fins.len() == 1) {
        let [a, b] = sheet.edge(e).ends.ok_or(bad("unbounded wall"))?;
        for v in [a, b] {
            if let std::collections::hash_map::Entry::Vacant(entry) = uprights.entry(v) {
                let p = sheet.position(v);
                let q = shifted.position(v);
                let c = body.add_curve(
                    Line::through(p, q).ok_or(bad("collapsed wall"))?,
                    Sense::Positive,
                );
                let edge = body.add_edge(Some([vertices[0][&v], vertices[1][&v]]), Some(c));
                let budget = sheet
                    .edges_at(v)
                    .iter()
                    .filter_map(|&e| sheet.edge(e).tolerance)
                    .chain(sheet.vertex(v).tolerance)
                    .reduce(f64::max);
                body.set_edge_tolerance(edge, budget)
                    .map_err(|_| bad("invalid rim budget"))?;
                entry.insert(edge);
            }
        }
        let (ca, _) = sheet.edge_curve(e).unwrap();
        let ra = sheet.edge_interval(e).unwrap();
        let (cb, _) = shifted.edge_curve(e).unwrap();
        let rb = shifted.edge_interval(e).unwrap();
        let wall = NurbsSurface::approximating(
            (5, KnotVector::bezier(5, 0., 1.)?),
            (1, KnotVector::bezier(1, 0., 1.)?),
            (false, false),
            (true, false),
            sheet.res_linear() * 0.125,
            &mut |u, v| Some((ca.point(ra.at(u)) * (1. - v) + cb.point(rb.at(u)) * v, 1.)),
        )?;
        let sid = body.add_surface(wall, Sense::Positive);
        let orientation = sheet.fin(sheet.edge(e).fins[0]).sense * sign;
        let face = body.add_face(Some(sid), orientation, front, back);
        let mut uses = vec![
            (edges[0][&e], Sense::Positive),
            (uprights[&b], Sense::Positive),
            (edges[1][&e], Sense::Negative),
            (uprights[&a], Sense::Negative),
        ];
        if orientation == Sense::Negative {
            uses.reverse();
            for (_, s) in &mut uses {
                *s = s.flipped();
            }
        }
        let lp = body
            .add_loop(face, &uses)
            .map_err(|_| bad("invalid miter wall"))?;
        for fin in body.loop_(lp).fins().to_vec() {
            let edge = body.fin(fin).edge;
            if body.edge(edge).tolerance.is_none() {
                continue;
            }
            use openkernel_math::Vec3;
            let (a, b) = if edge == edges[0][&e] {
                (Vec3::ZERO, Vec3::X)
            } else if edge == edges[1][&e] {
                (Vec3::Y, Vec3::X + Vec3::Y)
            } else if edge == uprights[&a] {
                (Vec3::ZERO, Vec3::Y)
            } else {
                (Vec3::X, Vec3::X + Vec3::Y)
            };
            let uv = super::NurbsCurve::segment(a, b)?;
            let support = body.surface(sid).def.as_basic().unwrap().clone();
            let sp = openkernel_geom::SpCurve::new(support, uv)?;
            let id = body.add_curve(
                openkernel_geom::TrimmedCurve::new(sp.into(), 0., 1.)?,
                body.fin(fin).sense,
            );
            body.set_fin_curve(fin, Some(id));
        }
    }
    let tolerant: Vec<_> = body
        .edges()
        .filter(|&e| body.edge(e).tolerance.is_some())
        .collect();
    for e in tolerant {
        super::tolerance::convert_edge(&mut body, e)?;
    }
    let body = finish(body)?;
    if crate::mass_properties(&body)
        .map_err(|_| bad("cannot measure miter"))?
        .volume
        <= 0.
    {
        return Err(bad("miter thickening collapsed"));
    }
    Ok(body)
}

// Only the reconstruction copy loses per-fin uncertainty. Original cap curves
// and budgets are copied to the returned solid above. Positive rational control
// hulls certify each linear reduction; cylinders use bounded isocurve reduction.
fn reconstruction_proxy(sheet: &Body) -> Result<Body, ModelError> {
    let mut proxy = sheet.clone();
    for e in sheet.edges() {
        if sheet.edge(e).tolerance.is_none() {
            continue;
        }
        let (c, sense) = sheet.edge_curve(e).ok_or(bad("missing tolerant curve"))?;
        let mut c = c;
        while let Curve::Trimmed(t) = c {
            c = t.basis();
        }
        let candidate = canonical(c, sheet.edge_tolerance(e))
            .or_else(|| {
                sheet.edge(e).fins.iter().find_map(|&f| {
                    sheet
                        .fin_curve(f)
                        .and_then(|(c, _)| canonical(c, sheet.edge_tolerance(e)))
                })
            })
            .ok_or(ModelError::Unsupported(
                "tolerant miter boundary needs a bounded line/circle reduction",
            ))?;
        let span = sheet
            .edge_interval(e)
            .ok_or(bad("unbounded tolerant edge"))?;
        let direction = c.derivative(span.at(0.5)) * sense.sign();
        let at = c.point(span.at(0.5));
        let sign = if candidate
            .derivative(candidate.parameter_of(at))
            .dot(direction)
            > 0.
        {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let id = proxy.add_curve(candidate, sign);
        proxy.set_edge_curve(e, Some(id));
        proxy
            .set_edge_tolerance(e, None)
            .map_err(|_| bad("invalid proxy tolerance"))?;
        for &fin in &sheet.edge(e).fins {
            proxy.set_fin_curve(fin, None);
        }
    }
    for v in sheet.vertices() {
        proxy
            .set_vertex_tolerance(v, None)
            .map_err(|_| bad("invalid proxy vertex"))?;
    }
    Ok(proxy)
}
fn linear(points: &[openkernel_math::Vec3], tolerance: f64) -> Option<Curve> {
    let first = *points.first()?;
    let last = *points
        .iter()
        .max_by(|a, b| a.distance(first).total_cmp(&b.distance(first)))?;
    let line = Line::through(first, last)?;
    points
        .iter()
        .all(|p| (*p - first).cross(line.direction).norm() <= tolerance)
        .then_some(line.into())
}

fn canonical(c: &Curve, budget: f64) -> Option<Curve> {
    let mut c = c;
    while let Curve::Trimmed(t) = c {
        c = t.basis();
    }
    match c {
        Curve::Line(_) | Curve::Circle(_) => Some(c.clone()),
        Curve::Sp(sp) => super::tolerance::support_curve(c, budget)
            .map(|(c, _)| c)
            .or_else(|| {
                let Surface::Plane(p) = sp.surface() else {
                    return None;
                };
                let points: Vec<_> = sp
                    .uv_curve()
                    .points()
                    .iter()
                    .map(|q| p.point + p.x_axis * q.x + p.y_axis() * q.y)
                    .collect();
                linear(&points, budget)
            }),
        Curve::Nurbs(n) => linear(n.points(), budget),
        _ => None,
    }
}
