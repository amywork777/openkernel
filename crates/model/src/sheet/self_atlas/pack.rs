//! Independent cutter charts: preserve separate shells and spatial branches.
use super::{bad, Body, ModelError};
use std::collections::HashMap;

pub(super) fn tools(sources: &[&Body]) -> Result<Body, ModelError> {
    let mut body = Body::new(openkernel_topo::BodyKind::Sheet);
    let first = sources.first().ok_or(bad("empty atlas cutter"))?;
    body.set_resolution(first.res_size(), first.res_linear())
        .map_err(|_| bad("atlas cutter resolution"))?;
    for &source in sources {
        let shell = body.add_shell(body.exterior());
        let mut vertices = HashMap::new();
        for v in source.vertices() {
            let p = body.add_point(source.position(v));
            let new = body.add_vertex(p);
            body.set_vertex_tolerance(new, source.vertex(v).tolerance)
                .map_err(|_| bad("atlas vertex tolerance"))?;
            vertices.insert(v, new);
        }
        let mut curves = HashMap::new();
        for c in source.curves() {
            let held = source.curve(c);
            curves.insert(c, body.add_curve(held.def.clone(), held.sense));
        }
        let mut surfaces = HashMap::new();
        for s in source.surfaces() {
            let held = source.surface(s);
            surfaces.insert(s, body.add_surface(held.def.clone(), held.sense));
        }
        let mut edges = HashMap::new();
        for e in source.edges() {
            let held = source.edge(e);
            let new = body.add_edge(
                held.ends.map(|ends| ends.map(|v| vertices[&v])),
                held.curve.map(|c| curves[&c]),
            );
            body.set_edge_tolerance(new, held.tolerance)
                .map_err(|_| bad("atlas edge tolerance"))?;
            edges.insert(e, new);
        }
        for f in source.faces() {
            let held = source.face(f);
            let face = body.add_face(held.surface.map(|s| surfaces[&s]), held.sense, shell, shell);
            for &l in &held.loops {
                let held = source.loop_(l);
                if held.isolated_vertex().is_some() {
                    return Err(bad("isolated atlas trim"));
                }
                let uses: Vec<_> = held
                    .fins()
                    .iter()
                    .map(|&f| {
                        let fin = source.fin(f);
                        (edges[&fin.edge], fin.sense)
                    })
                    .collect();
                let lp = body
                    .add_loop(face, &uses)
                    .map_err(|_| bad("atlas cutter loop"))?;
                let new_fins = body.loop_(lp).fins().to_vec();
                for (&old, new) in held.fins().iter().zip(new_fins) {
                    if let Some(c) = source.fin(old).curve {
                        body.set_fin_curve(new, Some(curves[&c]));
                    }
                }
            }
        }
    }
    super::super::finish(body)
}
