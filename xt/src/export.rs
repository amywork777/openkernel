use crate::{links::Chains, Error, Index, Logical, Material, Node, Part, Result};
use openkernel_geom::{Curve, Surface};
use openkernel_topo::{self as topo, Body, BodyKind, EntityRef, Side};
use std::collections::HashMap;

/// Write a schema 12006 body or array of independent bodies.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct WriteOptions {}

pub fn write_text(bodies: &[&Body], _options: &WriteOptions) -> Result<String> {
    if bodies.is_empty() {
        return Err(Error::Unsupported("empty part array"));
    }
    if let [body] = bodies {
        return checked_part(body)?.write();
    }
    crate::multipart::write(bodies.iter().copied().map(checked_part))
}
pub(crate) fn checked_part(body: &Body) -> Result<Part> {
    with_reserved_ids(body, 0)
}

pub(crate) fn with_reserved_ids(body: &Body, reserved: u32) -> Result<Part> {
    crate::check_body(body)?;
    encode(body, reserved.max(body.highest_node_id()), &[])
}

/// Write one body and the auxiliary fin attributes returned by
/// [crate::read_with_vertex_loop_attributes]. Reject stale owners or IDs.
pub fn write_with_vertex_loop_attributes(
    body: &Body,
    extra: &[crate::VertexLoopAttribute],
    _options: &WriteOptions,
) -> Result<String> {
    crate::check_body(body)?;
    let highest = extra.iter().map(|a| a.node_id.get()).max().unwrap_or(0);
    encode(body, highest.max(body.highest_node_id()), extra)?.write()
}

// Only internal arena slots index these tables. File indices and user
// node IDs can be sparse and must never drive their allocation.
#[derive(Default)]
struct FileIndices([Vec<Index>; 10]);

impl FileIndices {
    fn slot(id: EntityRef) -> (usize, usize) {
        match id {
            EntityRef::Region(i) => (0, i.index()),
            EntityRef::Shell(i) => (1, i.index()),
            EntityRef::Face(i) => (2, i.index()),
            EntityRef::Loop(i) => (3, i.index()),
            EntityRef::Fin(i) => (4, i.index()),
            EntityRef::Edge(i) => (5, i.index()),
            EntityRef::Vertex(i) => (6, i.index()),
            EntityRef::Point(i) => (7, i.index()),
            EntityRef::Curve(i) => (8, i.index()),
            EntityRef::Surface(i) => (9, i.index()),
        }
    }

    fn get(&self, id: EntityRef) -> Option<Index> {
        let (kind, i) = Self::slot(id);
        self.0[kind].get(i).copied().filter(|&n| n != 0)
    }
}

fn encode(b: &Body, mut highest_id: u32, extra: &[crate::VertexLoopAttribute]) -> Result<Part> {
    // Reserve indices 1..=3 for the body and its empty attribute list.
    let mut map = FileIndices::default();
    let mut last = 3_u32;
    for id in b
        .node_ids()
        .into_iter()
        .map(|(id, _)| id)
        .chain(b.fins().map(EntityRef::Fin))
    {
        last = last
            .checked_add(1)
            .ok_or(Error::Unsupported("too many nodes"))?;
        let (kind, i) = FileIndices::slot(id);
        let slots = &mut map.0[kind];
        if i >= slots.len() {
            slots.resize(i + 1, 0);
        }
        slots[i] = last;
    }
    let mut nodes = crate::nodes::Nodes::reserved(last as usize);
    let mut nets = crate::spline::Builder::new(last as usize - 3);
    let index = |id| map.get(id).expect("registered entity");
    let mut body_chains = Chains::default();
    let mut shells = Chains::default();
    let mut front = Chains::default();
    let mut back = Chains::default();
    let mut loops = Chains::default();
    let mut around_loop = Chains::default();
    let mut around_edge = Chains::default();
    let mut at_vertex = Chains::default();
    let mut deps = crate::intersection::Dependencies::default();
    let mut owners = Chains::default();
    let mut incident = HashMap::<_, Vec<_>>::new();
    let mut wires = Chains::default();
    let mut wire_owner = HashMap::new();
    let mut acorns = HashMap::new();
    let mut solid_shell = 0;
    const REGIONS: u32 = 19;
    const EDGES: u32 = 16;
    const VERTICES: u32 = 18;
    const POINTS: u32 = 29;
    const CURVES: u32 = 30;
    const SURFACES: u32 = 50;
    for r in b.regions() {
        let i = index(r.into());
        body_chains.push(REGIONS, i);
        for &s in &b.region(r).shells {
            let j = index(s.into());
            if b.kind() != BodyKind::General
                && (b.kind() != BodyKind::Solid || b.region(r).solid)
                && solid_shell == 0
            {
                solid_shell = j;
            }
            shells.push(i, j);
            if let Some(v) = b.shell(s).vertex {
                acorns.insert(index(v.into()), j);
            }
            for &edge in &b.shell(s).wire_edges {
                let k = index(edge.into());
                wires.push(j, k);
                wire_owner.insert(k, j);
            }
            for usage in &b.shell(s).faces {
                let face = index(usage.face.into());
                match usage.side {
                    Side::Front => {
                        front.push(j, face);
                    }
                    Side::Back => {
                        back.push(j, face);
                    }
                }
            }
        }
    }
    for f in b.faces() {
        let i = index(f.into());
        let s = b
            .face(f)
            .surface
            .ok_or(Error::Unsupported("face without surface"))?;
        owners.push(index(s.into()), i);
        for &l in &b.face(f).loops {
            let j = index(l.into());
            loops.push(i, j);
            if let Some(v) = b.loop_(l).isolated_vertex() {
                let k = nets.index()?;
                let vertex = index(v.into());
                around_loop.push(j, k);
                at_vertex.push(vertex, k);
                nodes.insert(
                    k,
                    Node::Fin {
                        attributes: 0,
                        parent_loop: j,
                        next: k,
                        previous: k,
                        vertex,
                        other: 0,
                        edge: 0,
                        curve: 0,
                        next_at_vertex: 0,
                        sense: topo::Sense::Positive,
                    },
                );
            }
            for &fin in b.loop_(l).fins() {
                let k = index(fin.into());
                around_loop.push(j, k);
                let usage = b.fin(fin);
                if let Some(c) = usage.curve.or(b.edge(usage.edge).curve) {
                    if usage.curve.is_some() {
                        let owner = index(c.into());
                        if owners.first(owner) != 0 {
                            return Err(Error::Unsupported("trim shared by fins"));
                        }
                        owners.push(owner, k);
                    }
                    if matches!(
                        b.curve(c).def.as_basic(),
                        Some(Curve::Intersection(_) | Curve::Trimmed(_) | Curve::Sp(_))
                    ) {
                        incident.entry(c).or_default().push(s);
                    }
                }
                if let Some(v) = b.fin_vertex(fin) {
                    at_vertex.push(index(v.into()), k);
                }
            }
        }
    }
    around_loop.close_rings();
    let mut trims = HashMap::new();
    for e in b.edges() {
        let i = index(e.into());
        if !wire_owner.contains_key(&i) {
            body_chains.push(EDGES, i);
        }
        if let Some(c) = b.edge(e).curve {
            let basis = index(c.into());
            // A tolerant vertex can lie off its accurate incident curves.
            // Store each actual interval on its own trim, keeping the original
            // curve as a (possibly shared) basis. See XT pp. 80–81 and 99.
            if !matches!(b.curve(c).def.as_basic(), Some(Curve::Trimmed(_)))
                && b.edge_ends(e)
                    .is_some_and(|ends| ends.iter().any(|&v| b.vertex(v).tolerance.is_some()))
            {
                let trim = nets.index()?;
                highest_id = highest_id
                    .checked_add(1)
                    .ok_or(Error::Unsupported("trim ID overflow"))?;
                trims.insert(e, (trim, highest_id));
                body_chains.push(CURVES, trim);
                deps.add(&mut nets, trim, basis)?;
            } else {
                owners.push(basis, i);
            }
        } else if b.edge(e).tolerance.is_none() {
            return Err(Error::Unsupported("edge without curve"));
        }
        // Rotate the cyclic order to a positive-to-negative transition.
        // If all uses agree, insert one dummy of the missing sense.
        let fins = &b.edge(e).fins;
        let offset = (0..fins.len())
            .find(|&j| {
                b.fin(fins[j]).sense.is_positive()
                    && !b.fin(fins[(j + 1) % fins.len()]).sense.is_positive()
            })
            .unwrap_or(0);
        let mut radial = fins[offset..]
            .iter()
            .chain(&fins[..offset])
            .copied()
            .peekable();
        for sense in [topo::Sense::Positive, topo::Sense::Negative] {
            let k = if let Some(f) = radial.next_if(|&f| b.fin(f).sense == sense) {
                index(f.into())
            } else {
                let dummy = nets.index()?;
                let vertex = b
                    .edge_ends(e)
                    .map_or(0, |v| index(v[usize::from(sense.is_positive())].into()));
                nodes.insert(
                    dummy,
                    Node::Fin {
                        attributes: 0,
                        parent_loop: 0,
                        next: 0,
                        previous: 0,
                        vertex,
                        other: 0,
                        edge: i,
                        curve: 0,
                        next_at_vertex: 0,
                        sense,
                    },
                );
                dummy
            };
            around_edge.push(i, k);
        }
        for f in radial {
            around_edge.push(i, index(f.into()))
        }
    }
    around_edge.close_rings();
    for (&k, node) in nodes.iter_mut() {
        if let Node::Fin {
            parent_loop,
            other,
            next_at_vertex,
            ..
        } = node
        {
            if *parent_loop == 0 {
                *other = around_edge.pair(k).1;
            } else {
                *next_at_vertex = at_vertex.pair(k).1;
            }
        }
    }
    for v in b.vertices() {
        let i = index(v.into());
        body_chains.push(VERTICES, i);
        owners.push(index(b.vertex(v).point.into()), i);
    }
    // Explicit trims own their basis by value in the kernel. Allocate
    // the additional file records and back-links before emitting curves.
    // An SP basis can itself be a member of a group or carry an
    // attribute. Such curves have independent handles even though the
    // trim stores the basis by value. Reuse a unique match.
    let stored_sp = b
        .curves()
        .filter(|&c| matches!(b.curve(c).def.as_basic(), Some(Curve::Sp(_))))
        .collect::<Vec<_>>();
    let mut explicit = HashMap::new();
    let mut records = Vec::new();
    for c in b.curves() {
        let i = index(c.into());
        let entity = b.curve(c);
        let def = entity
            .def
            .as_basic()
            .ok_or(Error::Unsupported("curve type"))?;
        records.push((c, i, entity.node_id.get(), entity.sense, def));
        if let Curve::Trimmed(trim) = def {
            if matches!(trim.basis(), Curve::Sp(_)) {
                let mut candidates = stored_sp
                    .iter()
                    .copied()
                    .filter(|&k| b.curve(k).def.as_basic() == Some(trim.basis()));
                if let Some(key) = candidates.next() {
                    if candidates.next().is_some() {
                        return Err(Error::Unsupported("ambiguous SP basis"));
                    }
                    let basis = index(key.into());
                    if let Some(supports) = incident.remove(&c) {
                        incident.entry(key).or_default().extend(supports);
                    }
                    deps.add(&mut nets, i, basis)?;
                    explicit.insert(c, (basis, b.curve(key).sense));
                    continue;
                }
            }
            let basis = nets.index()?;
            highest_id = highest_id
                .checked_add(1)
                .ok_or(Error::Unsupported("basis ID overflow"))?;
            records.push((c, basis, highest_id, entity.sense, trim.basis()));
            body_chains.push(CURVES, basis);
            deps.add(&mut nets, i, basis)?;
            explicit.insert(c, (basis, entity.sense));
        }
    }
    // Unattached geometry belongs to the part and has its own chains.
    const CONSTRUCTION: u32 = 1000;
    let chain = |kind, i| {
        if owners.first(i) == 0 && deps.first(i) == 0 {
            CONSTRUCTION + kind
        } else {
            kind
        }
    };
    for p in b.points() {
        let i = index(p.into());
        body_chains.push(chain(POINTS, i), i);
    }
    for c in b.curves() {
        let i = index(c.into());
        body_chains.push(chain(CURVES, i), i);
    }
    for s in b.surfaces() {
        let i = index(s.into());
        body_chains.push(chain(SURFACES, i), i);
    }

    nodes.insert(
        1,
        Node::Body {
            highest_id,
            attributes: 0,
            lists: 2,
            construction_surfaces: body_chains.first(CONSTRUCTION + SURFACES),
            construction_curves: body_chains.first(CONSTRUCTION + CURVES),
            construction_points: body_chains.first(CONSTRUCTION + POINTS),
            key: 0,
            size: b.res_size(),
            resolution: b.res_linear(),
            instance: 0,
            next: 0,
            previous: 0,
            state: 1,
            owner: 0,
            kind: match b.kind() {
                BodyKind::Solid => 1,
                BodyKind::Wire => 2,
                BodyKind::Sheet => 3,
                BodyKind::General => 6,
            },
            nominal: 1,
            shell: solid_shell,
            surfaces: body_chains.first(SURFACES),
            curves: body_chains.first(CURVES),
            points: body_chains.first(POINTS),
            regions: body_chains.first(REGIONS),
            edges: body_chains.first(EDGES),
            vertices: body_chains.first(VERTICES),
        },
    );
    nodes.insert(
        2,
        Node::List {
            id: 0,
            owner: 1,
            next: 0,
            previous: 0,
            kind: 4,
            length: 0,
            capacity: 20,
            stride: 8,
            block: 3,
            finger: 3,
            position: 1,
            transient: Logical::True,
        },
    );
    nodes.insert(
        3,
        Node::PointerBlock {
            used: 0,
            next: 0,
            entries: [0; 20],
        },
    );
    for r in b.regions() {
        let i = index(r.into());
        let (previous, next) = body_chains.pair(i);
        let region = b.region(r);
        nodes.insert(
            i,
            Node::Region {
                id: region.node_id.get(),
                attributes: 0,
                body: 1,
                next,
                previous,
                shell: shells.first(i),
                material: if region.solid {
                    Material::Solid
                } else {
                    Material::Void
                },
            },
        );
    }
    for s in b.shells() {
        let i = index(s.into());
        let shell = b.shell(s);
        nodes.insert(
            i,
            Node::Shell {
                id: shell.node_id.get(),
                attributes: 0,
                body: u32::from(
                    b.kind() != BodyKind::General
                        && (b.kind() != BodyKind::Solid || b.region(shell.region).solid),
                ),
                next: shells.pair(i).1,
                back: back.first(i),
                wires: wires.first(i),
                vertex: shell.vertex.map_or(0, |v| index(v.into())),
                region: index(shell.region.into()),
                front: front.first(i),
            },
        );
    }
    for f in b.faces() {
        let i = index(f.into());
        let face = b.face(f);
        let (previous, next) = back.pair(i);
        let (previous_front, next_front) = front.pair(i);
        let (previous_on_surface, next_on_surface) = owners.pair(i);
        nodes.insert(
            i,
            Node::Face {
                id: face.node_id.get(),
                attributes: 0,
                tolerance: None,
                next,
                previous,
                loops: loops.first(i),
                back: index(face.back_shell.into()),
                surface: index(face.surface.unwrap().into()),
                sense: face.sense,
                next_on_surface,
                previous_on_surface,
                next_front,
                previous_front,
                front: index(face.front_shell.into()),
            },
        );
    }
    for l in b.loops() {
        let i = index(l.into());
        let boundary = b.loop_(l);
        if around_loop.first(i) == 0 {
            return Err(Error::Unsupported("isolated loop"));
        }
        nodes.insert(
            i,
            Node::Loop {
                id: boundary.node_id.get(),
                attributes: 0,
                fin: around_loop.first(i),
                face: index(boundary.face.into()),
                next: loops.pair(i).1,
            },
        );
    }
    for f in b.fins() {
        let i = index(f.into());
        let fin = b.fin(f);
        let (previous, next) = around_loop.pair(i);
        nodes.insert(
            i,
            Node::Fin {
                attributes: 0,
                parent_loop: index(fin.loop_id.into()),
                next,
                previous,
                vertex: b.fin_vertex(f).map_or(0, |v| index(v.into())),
                other: around_edge.pair(i).1,
                edge: index(fin.edge.into()),
                curve: fin.curve.map_or(0, |c| index(c.into())),
                next_at_vertex: at_vertex.pair(i).1,
                sense: fin.sense,
            },
        );
    }
    for e in b.edges() {
        let i = index(e.into());
        let edge = b.edge(e);
        let (previous, next) = if wire_owner.contains_key(&i) {
            wires.pair(i)
        } else {
            body_chains.pair(i)
        };
        let (previous_on_curve, next_on_curve) = owners.pair(i);
        let basis = edge.curve.map_or(0, |c| index(c.into()));
        let curve = if let Some(&(trim, id)) = trims.get(&e) {
            let (previous, next) = body_chains.pair(trim);
            let interval = b
                .edge_interval(e)
                .ok_or(Error::Unsupported("trim interval"))?;
            let (geometry, _) = b.edge_curve(e).ok_or(Error::Unsupported("trim basis"))?;
            let point = |t: f64| {
                let range = geometry.range();
                let t = match range.period() {
                    Some(period) if t < range.interval.low || t > range.interval.high => {
                        range.interval.low + (t - range.interval.low).rem_euclid(period)
                    }
                    _ => t,
                };
                geometry.point(t).into()
            };
            nodes.insert(
                trim,
                Node::Trim {
                    id,
                    attributes: 0,
                    owner: i,
                    previous,
                    next,
                    dependent: 0,
                    sense: topo::Sense::Positive,
                    basis,
                    start: point(interval.start),
                    end: point(interval.end),
                    t0: interval.start,
                    t1: interval.end,
                },
            );
            trim
        } else {
            basis
        };
        nodes.insert(
            i,
            Node::Edge {
                id: edge.node_id.get(),
                attributes: 0,
                tolerance: edge.tolerance,
                fin: around_edge.first(i),
                previous,
                next,
                curve,
                next_on_curve,
                previous_on_curve,
                body: wire_owner.get(&i).copied().unwrap_or(1),
            },
        );
    }
    for v in b.vertices() {
        let i = index(v.into());
        let vertex = b.vertex(v);
        let (previous, next) = body_chains.pair(i);
        nodes.insert(
            i,
            Node::Vertex {
                id: vertex.node_id.get(),
                attributes: 0,
                fin: at_vertex.first(i),
                previous,
                next,
                point: index(vertex.point.into()),
                tolerance: vertex.tolerance,
                body: acorns.get(&i).copied().unwrap_or(1),
            },
        );
    }
    for p in b.points() {
        let i = index(p.into());
        let point = b.point(p);
        let (previous, next) = body_chains.pair(i);
        nodes.insert(
            i,
            Node::Point {
                id: point.node_id.get(),
                attributes: 0,
                owner: owners.first(i).max(1),
                next,
                previous,
                position: point.position.into(),
            },
        );
    }
    for (curve_id, i, id, sense, def) in records {
        let (previous, next) = body_chains.pair(i);
        let owner = owners.first(i).max(1);
        let find = |support: &Surface| {
            // A boolean may split one surface into separate patches.
            // The kernel stores supports by value, so recover the owner
            // from incident faces before searching construction geometry.
            let mut local = incident
                .get(&curve_id)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&s| b.surface(s).def.as_basic() == Some(support));
            let s = if let Some(s) = local.next() {
                if local.any(|other| other != s) {
                    return Err(Error::Unsupported("ambiguous curve support"));
                }
                s
            } else {
                let mut matches = b
                    .surfaces()
                    .filter(|&s| b.surface(s).def.as_basic() == Some(support));
                let s = matches
                    .next()
                    .ok_or(Error::Unsupported("missing curve support"))?;
                if matches.next().is_some() {
                    return Err(Error::Unsupported("ambiguous curve support"));
                }
                s
            };
            Ok((index(s.into()), b.surface(s).sense))
        };
        let record = match def {
            Curve::Line(l) => Node::Line {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                origin: l.point.into(),
                direction: l.direction.into(),
            },
            Curve::Circle(c) => Node::Circle {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                center: c.centre.into(),
                normal: c.normal.into(),
                x_axis: c.x_axis.into(),
                radius: c.radius,
            },
            Curve::Ellipse(g) => Node::Ellipse {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                center: g.centre.into(),
                normal: g.normal.into(),
                x_axis: g.x_axis.into(),
                major_radius: g.major_radius,
                minor_radius: g.minor_radius,
            },
            Curve::Nurbs(c) => Node::BCurve {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                nurbs: nets.curve(c, false)?,
                data: 0,
            },
            Curve::Intersection(c) => {
                let [a, basis] = c.surfaces();
                let (mut first, sa) = find(a)?;
                let (mut second, sb) = find(basis)?;
                if sa != sb {
                    std::mem::swap(&mut first, &mut second)
                }
                deps.add(&mut nets, i, first)?;
                deps.add(&mut nets, i, second)?;
                let [chart, start, end] = deps.chart(&mut nets, c)?;
                Node::Intersection {
                    id,
                    attributes: 0,
                    owner,
                    next,
                    previous,
                    dependent: deps.first(i),
                    sense,
                    first,
                    second,
                    chart,
                    start,
                    end,
                }
            }
            Curve::Trimmed(c) => {
                let (basis, sense) = explicit[&curve_id];
                let d = c.interval();
                let (t0, t1) = if sense.is_positive() {
                    (d.low, d.high)
                } else {
                    (d.high, d.low)
                };
                // A reflected interval can start outside the base
                // period. Shift both ends together (XT p. 49).
                let r = c.basis().range();
                let (t0, t1) = match r.period() {
                    Some(period) if t0 < r.interval.low || t0 > r.interval.high => {
                        let start = r.interval.low + (t0 - r.interval.low).rem_euclid(period);
                        (start, start + (t1 - t0))
                    }
                    _ => (t0, t1),
                };
                Node::Trim {
                    id,
                    attributes: 0,
                    owner,
                    next,
                    previous,
                    dependent: deps.first(i),
                    sense: topo::Sense::Positive,
                    basis,
                    start: def.point(t0).into(),
                    end: def.point(t1).into(),
                    t0,
                    t1,
                }
            }
            Curve::Sp(c) => {
                let (surface, _) = find(c.surface())?;
                deps.add(&mut nets, i, surface)?;
                let uv = nets.index()?;
                highest_id = highest_id
                    .checked_add(1)
                    .ok_or(Error::Unsupported("UV curve ID overflow"))?;
                nodes.insert(
                    uv,
                    Node::BCurve {
                        id: highest_id,
                        attributes: 0,
                        owner: 0,
                        next: 0,
                        previous: 0,
                        dependent: 0,
                        sense: topo::Sense::Positive,
                        nurbs: nets.curve(c.uv_curve(), true)?,
                        data: 0,
                    },
                );
                Node::SurfaceCurve {
                    id,
                    attributes: 0,
                    owner,
                    next,
                    previous,
                    dependent: deps.first(i),
                    sense,
                    surface,
                    uv,
                    original: 0,
                    tolerance: None,
                }
            }
            _ => return Err(Error::Unsupported("curve type")),
        };
        nodes.insert(i, record);
    }
    deps.finish(&mut nodes);
    for s in b.surfaces() {
        let i = index(s.into());
        let surface = b.surface(s);
        let (previous, next) = body_chains.pair(i);
        let owner = owners.first(i).max(1);
        let id = surface.node_id.get();
        let sense = surface.sense;
        let record = match &surface.def {
            topo::SurfaceDef::Basic(Surface::Plane(p)) => Node::Plane {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                origin: p.point.into(),
                normal: p.normal.into(),
                x_axis: p.x_axis.into(),
            },
            topo::SurfaceDef::Basic(Surface::Cylinder(c)) => Node::Cylinder {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                origin: c.point.into(),
                axis: c.axis.into(),
                radius: c.radius,
                x_axis: c.x_axis.into(),
            },
            topo::SurfaceDef::Basic(Surface::Sphere(s)) => Node::Sphere {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                center: s.centre.into(),
                radius: s.radius,
                axis: s.axis.into(),
                x_axis: s.x_axis.into(),
            },
            topo::SurfaceDef::Basic(Surface::Cone(g)) => Node::Cone {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                origin: g.point.into(),
                axis: g.axis.into(),
                radius: g.radius,
                sin_half_angle: g.sin_half_angle,
                cos_half_angle: g.cos_half_angle,
                x_axis: g.x_axis.into(),
            },
            topo::SurfaceDef::Basic(Surface::Torus(g)) => Node::Torus {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                center: g.centre.into(),
                axis: g.axis.into(),
                major_radius: g.major_radius,
                minor_radius: g.minor_radius,
                x_axis: g.x_axis.into(),
            },
            topo::SurfaceDef::Basic(Surface::Nurbs(s)) => Node::BSurface {
                id,
                attributes: 0,
                owner,
                next,
                previous,
                dependent: deps.first(i),
                sense,
                nurbs: nets.surface(s)?,
                data: 0,
            },
            _ => return Err(Error::Unsupported("surface type")),
        };
        nodes.insert(i, record);
    }
    if let Some(Node::Body {
        highest_id: high, ..
    }) = nodes.get_mut(&1)
    {
        *high = highest_id;
    }
    for (i, n) in nets.nodes {
        nodes.insert(i, n);
    }
    let mut part = Part {
        tails: deps.tails,
        nodes,
        arrays: nets.arrays,
    };
    part.write_annotations(b, |id| map.get(id), extra)?;
    Ok(part)
}
