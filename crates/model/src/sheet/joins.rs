//! Mitered caps reuse the solid offset intersection solver, then add rim walls.
use super::{bad, finish, Body, BodyKind, ModelError, NurbsSurface, Sense};
use openkernel_geom::{KnotVector, Line};
use openkernel_topo::{EdgeId, VertexId};
use std::collections::{BTreeMap, HashMap};

pub(super) fn thicken(input: &Body, distance: f64) -> Result<Body, ModelError> {
    let mut sheet = input.clone();
    // Split boundary rings before reconstructing supports. The exact circles
    // remain the edge bases; the new vertices delimit four bounded walls.
    let rings: Vec<_> = sheet
        .edges()
        .filter(|&e| sheet.edge(e).ends.is_none() && sheet.edge(e).fins.len() == 1)
        .collect();
    for edge in rings {
        let (c, _) = sheet.edge_curve(edge).ok_or(bad("missing rim curve"))?;
        let c = c.clone();
        let span = sheet.edge_interval(edge).ok_or(bad("unbounded rim"))?;
        let mut current = edge;
        for i in 0..4 {
            let (_, next) = sheet.split_edge(current, c.point(span.at(i as f64 / 4.)));
            if let Some(next) = next {
                current = next;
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
    let shifted = crate::offset::rebuild_surfaces(&sheet, surfaces, sheet.res_linear())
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
            vertices[k].insert(v, body.add_vertex(p));
        }
        for e in source.edges() {
            if source.edge(e).tolerance.is_some() {
                return Err(ModelError::Unsupported("miter caps with tolerant edges"));
            }
            let (c, sense) = source.edge_curve(e).ok_or(bad("missing edge"))?;
            let c = body.add_curve(c.clone(), sense);
            let ends = source
                .edge(e)
                .ends
                .map(|ends| ends.map(|v| vertices[k][&v]));
            edges[k].insert(e, body.add_edge(ends, Some(c)));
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
                body.add_loop(face, &uses)
                    .map_err(|_| bad("invalid miter cap"))?;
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
                entry.insert(body.add_edge(Some([vertices[0][&v], vertices[1][&v]]), Some(c)));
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
        body.add_loop(face, &uses)
            .map_err(|_| bad("invalid miter wall"))?;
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
