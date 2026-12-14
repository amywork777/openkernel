//! Convert validated file links into the core's typed handles.
use crate::geometry::{curve, surface};
use crate::{Error, Index, Material, Node, Part, Result};
use openkernel_topo::{self as topo, Body, BodyKind, NodeId};
use std::collections::HashMap;

fn node_id(id: u32) -> Result<NodeId> {
    NodeId::new(id).ok_or(Error::InvalidNode(id, "invalid entity ID"))
}

/// Read schema 12006 bodies. All links are checked before any entity is
/// created. Part arrays retain root order and body-local entity IDs.
pub fn read_text(input: &str) -> Result<Vec<Body>> {
    Part::read_all(input)?.iter().map(plain).collect()
}
pub(crate) fn plain(p: &Part) -> Result<Body> {
    decode(p, true)
}
pub(crate) fn decode(part: &Part, annotations: bool) -> Result<Body> {
    let nodes = &part.nodes;
    let Node::Body {
        kind,
        regions,
        size,
        resolution,
        ..
    } = nodes[&1]
    else {
        return Err(Error::Unsupported("root node"));
    };

    if !annotations && matches!(nodes[&1],Node::Body{attributes,..} if attributes!=0) {
        return Err(Error::Unsupported("groups require read_text"));
    }
    let mut body = Body::new(match kind {
        1 => BodyKind::Solid,
        2 => BodyKind::Wire,
        3 => BodyKind::Sheet,
        6 => BodyKind::General,
        _ => return Err(Error::Unsupported("body kind")),
    });
    body.set_resolution(size, resolution)
        .map_err(|_| Error::InvalidNode(1, "invalid resolution"))?;
    // Allocate all handles before restoring file IDs. Interleaving those
    // steps could advance the allocator into a range of sparse, high IDs.
    let mut ids: Vec<(Index, topo::EntityRef, NodeId)> = Vec::new();
    let mut shells = HashMap::new();
    let mut region = regions;
    while region != 0 {
        let Node::Region {
            id,
            material,
            mut shell,
            next,
            ..
        } = nodes[&region]
        else {
            return Err(Error::InvalidNode(region, "expected region"));
        };
        let r = if region == regions {
            body.exterior()
        } else {
            body.add_region(material == Material::Solid)
        };
        ids.push((region, r.into(), node_id(id)?));
        while shell != 0 {
            let Node::Shell { id, next, .. } = nodes[&shell] else {
                return Err(Error::InvalidNode(shell, "expected shell"));
            };
            let s = body.add_shell(r);
            ids.push((shell, s.into(), node_id(id)?));
            shells.insert(shell, s);
            shell = next;
        }
        region = next;
    }

    let mut points = HashMap::new();
    let mut curves = HashMap::new();
    let mut surfaces = HashMap::new();
    for (&index, &node) in nodes {
        if matches!(
            node,
            Node::Offset { .. } | Node::Sweep { .. } | Node::Spin { .. }
        ) {
            return Err(Error::Unsupported(
                "dependent surface requires rewrite_text",
            ));
        }
        if matches!(
            node,
            Node::Edge {
                tolerance: Some(_),
                ..
            } | Node::SurfaceCurve { .. }
                | Node::BCurve { owner: 0, .. }
        ) {
            return Err(Error::Unsupported("trimmed geometry requires rewrite_text"));
        }
        if let Node::Trim {
            attributes,
            dependent,
            owner,
            ..
        } = node
        {
            if attributes != 0
                || dependent != 0
                || !matches!(part.node(owner)?,Node::Edge{curve,..} if curve==index)
            {
                return Err(Error::Unsupported("dependent trim requires rewrite_text"));
            }
        }
        if matches!(node, Node::HelixCurve { .. } | Node::HelixSurface { .. }) {
            return Err(Error::Unsupported(
                "helical form metadata requires rewrite_text",
            ));
        }
        if let Node::Point { id, position, .. } = node {
            let p = body.add_point(position.into());
            ids.push((index, p.into(), node_id(id)?));
            points.insert(index, p);
        }
        if let Some((id, def, sense)) = match node {
            Node::Intersection { id, sense, .. } => {
                Some((id, part.intersection(index)?.into(), sense))
            }
            Node::BCurve {
                id, nurbs, sense, ..
            } => Some((
                id,
                openkernel_geom::Curve::Nurbs(part.nurbs_curve(nurbs)?),
                sense,
            )),
            _ => curve(node),
        } {
            let c = body.add_curve(def, sense);
            ids.push((index, c.into(), node_id(id)?));
            curves.insert(index, c);
        }
        if let Some((id, def, sense)) = match node {
            Node::BSurface {
                id,
                nurbs,
                sense,
                data,
                ..
            } => Some((
                id,
                openkernel_geom::Surface::Nurbs(part.nurbs_surface(nurbs, data)?),
                sense,
            )),
            _ => surface(node),
        } {
            let s = body.add_surface(def, sense);
            ids.push((index, s.into(), node_id(id)?));
            surfaces.insert(index, s);
        }
    }

    let mut vertices = HashMap::new();
    for (&index, &node) in nodes {
        if let Node::Vertex {
            id,
            point,
            tolerance,
            ..
        } = node
        {
            let v = body.add_vertex(points[&point]);
            body.set_vertex_tolerance(v, tolerance)
                .map_err(|_| Error::InvalidNode(index, "invalid vertex tolerance"))?;
            ids.push((index, v.into(), node_id(id)?));
            vertices.insert(index, v);
        }
    }

    let mut edges = HashMap::new();
    for (&index, &node) in nodes {
        if let Node::Edge { id, fin, curve, .. } = node {
            // The positive fin ends at the end vertex. The negative fin
            // ends at the start vertex. Ring edges have neither.
            let Node::Fin {
                vertex: end, other, ..
            } = nodes[&fin]
            else {
                return Err(Error::InvalidNode(fin, "expected positive fin"));
            };
            let Node::Fin { vertex: start, .. } = nodes[&other] else {
                return Err(Error::InvalidNode(other, "expected negative fin"));
            };
            let ends = (end != 0).then(|| [vertices[&start], vertices[&end]]);
            let e = if let Node::Trim { basis, t0, t1, .. } = part.node(curve)? {
                let basis = curves
                    .get(&basis)
                    .copied()
                    .ok_or(Error::Unsupported("trim basis"))?;
                let e = body.add_edge(ends, Some(basis));
                // The core uses the projections of the vertices. Only elide
                // a trim if that representation recovers its actual parameters.
                if !ends.is_some_and(|vs| vs.iter().any(|&v| body.vertex(v).tolerance.is_some()))
                    || !body
                        .edge_interval(e)
                        .is_some_and(|t| t.start == t0 && t.end == t1)
                {
                    return Err(Error::Unsupported(
                        "explicit trim interval requires rewrite_text",
                    ));
                }
                e
            } else {
                body.add_edge(ends, Some(curves[&curve]))
            };
            ids.push((index, e.into(), node_id(id)?));
            edges.insert(index, e);
        }
    }

    for (&i, &node) in nodes {
        if let Node::Shell {
            mut wires, vertex, ..
        } = node
        {
            if vertex != 0 {
                body.set_acorn_vertex(shells[&i], Some(vertices[&vertex]));
            }
            while wires != 0 {
                let Node::Edge { next, .. } = nodes[&wires] else {
                    return Err(Error::InvalidNode(wires, "wire edge"));
                };
                body.add_wire_edge(shells[&i], edges[&wires]);
                wires = next;
            }
        }
    }
    let mut fin_map = HashMap::new();
    for (&index, &node) in nodes {
        let Node::Face {
            id,
            surface,
            sense,
            front,
            back,
            mut loops,
            ..
        } = node
        else {
            continue;
        };
        let f = body.add_face(
            Some(surfaces[&surface]),
            sense,
            shells[&front],
            shells[&back],
        );
        ids.push((index, f.into(), node_id(id)?));
        while loops != 0 {
            let Node::Loop { id, fin, next, .. } = nodes[&loops] else {
                return Err(Error::InvalidNode(loops, "expected loop"));
            };
            if let Node::Fin {
                edge: 0, vertex, ..
            } = nodes[&fin]
            {
                let l = body.add_vertex_loop(f, vertices[&vertex]);
                ids.push((loops, l.into(), node_id(id)?));
                loops = next;
                continue;
            }
            let mut ring = Vec::new();
            let mut i: Index = fin;
            loop {
                let Node::Fin {
                    edge, sense, next, ..
                } = nodes[&i]
                else {
                    return Err(Error::InvalidNode(i, "expected fin"));
                };
                ring.push((edges[&edge], sense));
                i = next;
                if i == fin {
                    break;
                }
            }
            let l = body
                .add_loop(f, &ring)
                .map_err(|_| Error::InvalidNode(loops, "invalid fin ring"))?;
            if kind == 6 {
                let mut cursor = fin;
                for &handle in body.loop_(l).fins() {
                    fin_map.insert(cursor, handle);
                    let Node::Fin { next, .. } = part.node(cursor)? else {
                        return Err(Error::InvalidNode(cursor, "missing loop fin"));
                    };
                    cursor = next;
                }
            }
            ids.push((loops, l.into(), node_id(id)?));
            loops = next;
        }
    }
    if kind == 6 {
        for (&index, &edge) in &edges {
            let Node::Edge { fin, .. } = part.node(index)? else {
                unreachable!()
            };
            let mut cursor = fin;
            let mut order = vec![];
            loop {
                let Node::Fin {
                    other, parent_loop, ..
                } = part.node(cursor)?
                else {
                    return Err(Error::InvalidNode(cursor, "missing radial fin"));
                };
                if parent_loop != 0 {
                    order.push(
                        *fin_map
                            .get(&cursor)
                            .ok_or(Error::InvalidNode(cursor, "missing visible fin"))?,
                    )
                }
                cursor = other;
                if cursor == fin {
                    break;
                }
            }
            body.set_edge_fin_order(edge, &order)
                .map_err(|_| Error::InvalidNode(index, "inconsistent fin order"))?;
        }
    }
    if annotations
        && matches!(nodes[&1],Node::Body{attributes,lists,..}
        if attributes!=0 || matches!(nodes.get(&lists),Some(Node::List{length:1..,..})))
    {
        part.restore_annotations(&mut body, &ids)?;
    }
    for (_, entity, id) in ids {
        body.set_node_id(entity, id);
    }

    crate::check_body(&body)?;
    Ok(body)
}
