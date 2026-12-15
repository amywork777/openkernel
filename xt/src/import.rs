//! Convert validated file links into the core's typed handles.
use crate::geometry::{curve, surface};
use crate::{Error, Index, Material, Node, Part, Result};
use openkernel_geom::{Curve, TrimmedCurve};
use openkernel_topo::{self as topo, Body, BodyKind, NodeId};
use std::collections::HashMap;

fn node_id(id: u32) -> Result<NodeId> {
    NodeId::new(id).ok_or(Error::InvalidNode(id, "invalid entity ID"))
}

impl Part {
    fn basis(&self, index: Index) -> Result<Option<(u32, Curve, topo::Sense)>> {
        Ok(match self.contact_or_curve(index)? {
            Node::Intersection { id, sense, .. } => {
                Some((id, self.intersection(index)?.into(), sense))
            }
            Node::BCurve { owner: 0, .. } => None,
            Node::BCurve {
                id, nurbs, sense, ..
            } => Some((id, Curve::Nurbs(self.nurbs_curve(nurbs)?), sense)),
            Node::SurfaceCurve {
                id,
                surface,
                uv,
                sense,
                ..
            } => {
                let Node::BCurve {
                    attributes: 0,
                    sense: topo::Sense::Positive,
                    ..
                } = self.node(uv)?
                else {
                    return Err(Error::Unsupported("attributed or reversed UV geometry"));
                };
                // The distance to an original curve is unused (p. 53).
                // Only the edge record defines the tolerance.
                Some((id, Curve::Sp(self.sp_curve(surface, uv)?), sense))
            }
            node => curve(node),
        })
    }

    // A trim holds a value in the core. Its otherwise unused private
    // basis and UV net do not get additional construction handles.
    fn inline_basis(&self, node: Node) -> Result<bool> {
        use Node::*;
        let (id, link) = match node {
            Line {
                id,
                attributes: 0,
                owner: 1,
                dependent,
                ..
            }
            | Circle {
                id,
                attributes: 0,
                owner: 1,
                dependent,
                ..
            }
            | Ellipse {
                id,
                attributes: 0,
                owner: 1,
                dependent,
                ..
            }
            | Intersection {
                id,
                attributes: 0,
                owner: 1,
                dependent,
                ..
            }
            | BCurve {
                id,
                attributes: 0,
                owner: 1,
                dependent,
                ..
            } => (id, dependent),
            SurfaceCurve {
                attributes: 0,
                owner: 1,
                dependent,
                ..
            } => return Ok(dependent != 0),
            _ => return Ok(false),
        };
        if link == 0 {
            return Ok(false);
        }
        let GeometricOwner { owner, next, .. } = self.node(link)? else {
            return Err(Error::InvalidNode(link, "missing dependent"));
        };
        // The encoder allocates private basis IDs after the stored trim.
        // An older basis with a generated trim is handled on the edge.
        Ok(link == next && matches!(self.node(owner)?,Trim{id:t,..} if t<id))
    }
}

/// Read schema 12006 bodies. All links are checked before any entity is
/// created. Part arrays retain root order and body-local entity IDs.
pub fn read_text(input: &str) -> Result<Vec<Body>> {
    let parts = Part::read_all(input)?;
    #[cfg(feature = "rayon")]
    if parts.len() > 1 && input.len() >= 128 * 1024 && rayon::current_num_threads() > 1 {
        use rayon::prelude::*;
        // Preserve file order and the serial first error. Collecting
        // directly into a parallel Result could return any failure.
        let decoded: Vec<_> = parts.par_iter().map(plain).collect();
        return decoded.into_iter().collect();
    }
    parts.iter().map(plain).collect()
}
/// A vertex loop is represented directly in the core, without a fin.
/// Return attributes of that file-only fin separately, keyed by loop ID.
pub fn read_with_vertex_loop_attributes(
    input: &str,
) -> Result<Vec<(Body, Vec<crate::VertexLoopAttribute>)>> {
    Part::read_all(input)?
        .iter()
        .map(|part| {
            let mut extra = Vec::new();
            let body = decode_part(part, true, Some(&mut extra))?;
            Ok((body, extra))
        })
        .collect()
}

pub(crate) fn plain(p: &Part) -> Result<Body> {
    decode(p, true)
}
pub(crate) fn decode(part: &Part, annotations: bool) -> Result<Body> {
    decode_part(part, annotations, None)
}

fn decode_part(
    part: &Part,
    annotations: bool,
    extra: Option<&mut Vec<crate::VertexLoopAttribute>>,
) -> Result<Body> {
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
    for (&index, &node) in nodes.iter() {
        if let Node::BlendBoundary {
            attributes,
            dependent,
            ..
        } = node
        {
            if attributes == 0
                && matches!(part.node(dependent), Ok(Node::GeometricOwner { owner,next,.. })
                if next==dependent && matches!(part.node(owner),Ok(Node::Intersection {dependent:0,..})))
            {
                continue;
            }
            return Err(Error::Unsupported(
                "dependent surface requires rewrite_text",
            ));
        }
        if part.inline_basis(node)? {
            continue;
        }
        if let Node::Point { id, position, .. } = node {
            let p = body.add_point(position.into());
            ids.push((index, p.into(), node_id(id)?));
            points.insert(index, p);
        }
        if let Some((id, def, sense)) = part.basis(index)? {
            let c = body.add_curve(def, sense);
            ids.push((index, c.into(), node_id(id)?));
            curves.insert(index, (c, id));
        }
        if let Some((id, def, sense)) = match node {
            Node::Blend { .. } => Some(part.rolling_surface(index, resolution)?),
            Node::Sweep { .. } | Node::Spin { .. } => Some(part.swept(index)?),
            Node::Offset { id, .. } => {
                let (s, sense) = part.parallel(index)?;
                Some((id, s, sense))
            }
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
    for (&index, &node) in nodes.iter() {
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

    let mut pending = HashMap::<Index, Vec<topo::EdgeId>>::new();
    let mut implicit = std::collections::HashSet::new();
    let mut edges = HashMap::new();
    for (&index, &node) in nodes.iter() {
        if let Node::Edge {
            id,
            curve,
            tolerance,
            next_on_curve,
            previous_on_curve,
            ..
        } = node
        {
            let [start, end] = part.endpoints(index)?;
            let ends = (end != 0).then(|| [vertices[&start], vertices[&end]]);
            let e = body.add_edge(ends, curves.get(&curve).map(|&(c, _)| c));
            if let Some(t) = tolerance {
                body.set_edge_tolerance(e, Some(t))
                    .map_err(|_| Error::InvalidNode(index, "edge tolerance"))?;
            } else if let Node::Trim {
                id: wrapper,
                basis,
                t0,
                t1,
                attributes,
                ..
            } = part.node(curve)?
            {
                // A generated trim on a tolerant vertex is implicit only
                // if projection exactly reproduces the stored interval.
                if attributes == 0
                    && next_on_curve == 0
                    && previous_on_curve == 0
                    && ends.is_some_and(|v| v.iter().any(|&v| body.vertex(v).tolerance.is_some()))
                {
                    if let Some(&(c, basis_id)) = curves.get(&basis) {
                        body.set_edge_curve(e, Some(c));
                        if wrapper > basis_id
                            && body
                                .edge_interval(e)
                                .is_some_and(|t| t.start == t0 && t.end == t1)
                        {
                            implicit.insert(curve);
                        }
                    }
                }
                if !implicit.contains(&curve) {
                    pending.entry(curve).or_default().push(e);
                }
            } else if body.edge(e).curve.is_none() {
                return Err(Error::InvalidNode(index, "edge curve"));
            }
            ids.push((index, e.into(), node_id(id)?));
            edges.insert(index, e);
        }
    }

    for (&index, &node) in nodes.iter() {
        let Node::Trim {
            id,
            basis,
            t0,
            t1,
            owner,
            ..
        } = node
        else {
            continue;
        };
        if implicit.contains(&index) {
            continue;
        }
        let (_, def, mut sense) = part
            .basis(basis)?
            .ok_or(Error::InvalidNode(basis, "trim basis"))?;
        if matches!(part.node(owner)?, Node::Fin { .. })
            && part.check_fin_curve(owner, resolution)?
        {
            sense = sense.flipped();
        }
        let trim = TrimmedCurve::new(def, t0.min(t1), t0.max(t1))
            .map_err(|_| Error::InvalidNode(index, "invalid trim"))?;
        let c = body.add_curve(Curve::Trimmed(trim), sense);
        ids.push((index, c.into(), node_id(id)?));
        curves.insert(index, (c, id));
        if let Some(handles) = pending.remove(&index) {
            for e in handles {
                body.set_edge_curve(e, Some(c));
            }
        }
    }
    for (&i, &node) in nodes.iter() {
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
    for (&index, &node) in nodes.iter() {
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
            let mut cursor = fin;
            for pos in 0..ring.len() {
                let handle = body.loop_(l).fins()[pos];
                if kind == 6
                    || matches!(
                        nodes[&cursor],
                        Node::Fin {
                            attributes: 1..,
                            ..
                        }
                    )
                {
                    fin_map.insert(cursor, handle);
                }
                let Node::Fin { next, curve, .. } = part.node(cursor)? else {
                    return Err(Error::InvalidNode(cursor, "missing loop fin"));
                };
                if curve != 0 {
                    let &(c, _) = curves
                        .get(&curve)
                        .ok_or(Error::InvalidNode(cursor, "missing fin trim"))?;
                    body.set_fin_curve(handle, Some(c));
                }
                cursor = next;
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
        part.restore_annotations(&mut body, &ids, &fin_map, extra)?;
    }
    for (_, entity, id) in ids {
        body.set_node_id(entity, id);
    }

    crate::check_body(&body)?;
    Ok(body)
}
