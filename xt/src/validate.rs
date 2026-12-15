//! Validate file-specific links before handing any index to the core.
use crate::geometry;
use crate::Seen;
use crate::{
    Error, Index, Material,
    Node::{self, *},
    Part, Result, Sense,
};

fn require(ok: bool, i: Index, detail: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidNode(i, detail))
    }
}

impl Part {
    pub(crate) fn node(&self, index: Index) -> Result<Node> {
        self.nodes
            .get(&index)
            .copied()
            .ok_or(Error::InvalidNode(index, "missing reference"))
    }

    // Each ownership chain is walked once. Reverse links are checked during
    // traversal. A repeated index is either a cycle or conflicting ownership.
    fn chain(
        &self,
        seen: &mut Seen,
        mut i: Index,
        step: impl Fn(Node, Index) -> Option<Index>,
    ) -> Result<()> {
        let mut prev = 0;
        while i != 0 {
            require(seen.insert(i), i, "cycle or repeated ownership")?;
            let next =
                step(self.node(i)?, prev).ok_or(Error::InvalidNode(i, "inconsistent chain"))?;
            prev = i;
            i = next;
        }
        Ok(())
    }

    fn ring(&self, seen: &mut Seen, parent: Index, start: Index, general: bool) -> Result<()> {
        let mut i = start;
        loop {
            require(seen.insert(i), i, "overlapping fin rings")?;
            let Fin {
                parent_loop,
                next,
                vertex,
                ..
            } = self.node(i)?
            else {
                return Err(Error::InvalidNode(i, "expected loop fin"));
            };
            let Fin {
                previous,
                other,
                edge,
                sense,
                ..
            } = self.node(next)?
            else {
                return Err(Error::InvalidNode(next, "expected next fin"));
            };
            require(
                parent_loop == parent && previous == i,
                i,
                "broken loop links",
            )?;
            require(
                if general {
                    self.endpoints(edge)?[usize::from(!sense.is_positive())] == vertex
                } else {
                    matches!(self.node(other)?,Fin{vertex:v,..} if v==vertex)
                },
                i,
                "disconnected loop",
            )?;
            if next == start {
                return Ok(());
            }
            require(vertex != 0, i, "ring edge has more than one fin in loop")?;
            i = next;
        }
    }

    // The front of a material island looks into an enclosed void, just
    // like the front of a cavity wall. Only the order in which regions
    // are reached from the exterior distinguishes these two cases.
    fn region_depths(&self, exterior: Index) -> Result<std::collections::HashMap<Index, usize>> {
        use std::collections::{HashMap, VecDeque};
        let mut neighbors = HashMap::<_, Vec<_>>::new();
        for (&i, node) in self.nodes.iter() {
            if let Shell {
                region,
                front,
                back,
                ..
            } = *node
            {
                let Face { front, back, .. } = self.node(front.max(back))? else {
                    return Err(Error::InvalidNode(i, "missing shell face"));
                };
                let Shell { region: other, .. } =
                    self.node(if i == front { back } else { front })?
                else {
                    return Err(Error::InvalidNode(i, "missing opposite shell"));
                };
                neighbors.entry(region).or_default().push(other);
            }
        }
        let mut depth = HashMap::from([(exterior, 0)]);
        let mut queue = VecDeque::from([exterior]);
        while let Some(region) = queue.pop_front() {
            let next_depth = depth[&region] + 1;
            for &next in neighbors.get(&region).into_iter().flatten() {
                depth.entry(next).or_insert_with(|| {
                    queue.push_back(next);
                    next_depth
                });
            }
        }
        Ok(depth)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        let Body {
            highest_id,
            attributes,
            lists,
            construction_surfaces,
            construction_curves,
            construction_points,
            key: 0,
            size,
            resolution,
            instance: 0,
            next: 0,
            previous: 0,
            state: 1,
            owner: 0,
            kind: kind @ (1..=3 | 6),
            nominal: 1 | 2,
            shell: _,
            surfaces,
            curves,
            points,
            regions,
            edges,
            vertices,
        } = self.node(1)?
        else {
            return Err(Error::Unsupported("unsupported body layout"));
        };
        require(
            size > 0. && resolution > 0. && resolution < size,
            1,
            "invalid precision",
        )?;
        require(
            matches!(
                self.node(regions)?,
                Region {
                    material: Material::Void,
                    ..
                }
            ),
            1,
            "missing exterior",
        )?;
        let mut linked = Seen::new(self.nodes.len());
        linked.insert(1);
        let radial = (kind == 6).then(|| self.radial_fins()).transpose()?;
        self.check_attributes(lists, &mut linked)?;
        let mut attachments = std::collections::HashSet::new();
        self.check_groups(attributes, &mut linked, &mut attachments)?;

        self.chain(&mut linked, regions, |n, p| match n {
            Region {
                previous,
                next,
                body: 1,
                ..
            } if previous == p => Some(next),
            _ => None,
        })?;
        self.chain(&mut linked, edges, |n, p| match n {
            Edge {
                previous,
                next,
                body: 1,
                ..
            } if previous == p => Some(next),
            _ => None,
        })?;
        self.chain(&mut linked, vertices, |n, p| match n {
            Vertex { previous, next, .. } if previous == p => Some(next),
            _ => None,
        })?;
        for (points, curves, surfaces, construction) in [
            (points, curves, surfaces, false),
            (
                construction_points,
                construction_curves,
                construction_surfaces,
                true,
            ),
        ] {
            self.chain(&mut linked, points, |n, p| match n {
                Point {
                    previous,
                    next,
                    owner,
                    ..
                } if previous == p && (owner == 1) == construction => Some(next),
                _ => None,
            })?;
            self.chain(&mut linked, curves, |n, p| match n {
                Intersection {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | SurfaceCurve {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Trim {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | BCurve {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Circle {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Ellipse {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Line {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                } if previous == p
                    && (if construction {
                        owner == 1
                    } else {
                        owner != 1 || dependent != 0
                    }) =>
                {
                    Some(next)
                }
                _ => None,
            })?;
            self.chain(&mut linked, surfaces, |n, p| match n {
                Blend {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | BlendBoundary {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Offset {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Sweep {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Spin {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | BSurface {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Plane {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Sphere {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Cylinder {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Cone {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                }
                | Torus {
                    previous,
                    next,
                    owner,
                    dependent,
                    ..
                } if previous == p
                    && (if construction {
                        owner == 1
                    } else {
                        owner != 1 || dependent != 0
                    }) =>
                {
                    Some(next)
                }
                _ => None,
            })?;
        }
        self.check_nets(&mut linked)?;
        let mut ids = Seen::new(self.nodes.len());
        let mut fronts = Seen::new(self.nodes.len());
        let mut uses = Seen::new(self.nodes.len());
        let mut at_vertex = Seen::new(self.nodes.len());
        let mut solid = false;
        let mut depths = None;
        let mut boundaries = std::collections::HashSet::new();
        let mut offsets = std::collections::HashSet::new();
        let mut references = std::collections::HashSet::new();
        for (&i, &node) in self.nodes.iter() {
            let head = match node {
                Shell { attributes, .. } | Group { attributes, .. } | Fin { attributes, .. } => {
                    attributes
                }
                _ => node.member_links().map_or(0, |(_, head)| head),
            };
            if head != 0 {
                self.check_attachments(i, head, &mut attachments)?;
            }
            let id = match node {
                HelixCurve { .. }
                | HelixSurface { .. }
                | CurveNet { .. }
                | SurfaceNet { .. }
                | CurveData { .. }
                | SurfaceData { .. } => continue,
                Body { .. }
                | List { id: 0, .. }
                | PointerBlock { .. }
                | Name { .. }
                | Definition { .. }
                | Integers {}
                | Reals {}
                | Characters {}
                | Positions {}
                | Vectors {}
                | Axes {}
                | Directions {}
                | Tags {}
                | Unicode {}
                | FieldNames {} => continue,
                Group { id, .. } | Attribute { id, .. } | List { id, .. } => id,
                Member { .. } => continue,
                Chart { .. } | Limit { .. } | GeometricOwner { .. } => continue,
                Region {
                    id,
                    shell,
                    material,
                    ..
                } => {
                    solid |= material == Material::Solid;
                    require(shell != 0, i, "empty region")?;
                    self.chain(&mut linked, shell, |n, _| match n {
                        Shell { region, next, .. } if region == i => Some(next),
                        _ => None,
                    })?;
                    id
                }
                Shell {
                    id,
                    region,
                    front,
                    back,
                    wires,
                    vertex,
                    ..
                } => {
                    let material = matches!(
                        self.node(region)?,
                        Region {
                            material: Material::Solid,
                            ..
                        }
                    );
                    require(
                        match kind {
                            1 => {
                                (back != 0) == material
                                    && (front != 0) != material
                                    && vertex == 0
                                    && wires == 0
                            }
                            6 => {
                                if vertex != 0 {
                                    wires == 0 && front == 0 && back == 0
                                } else {
                                    front != 0 || back != 0 || wires != 0
                                }
                            }
                            2 => {
                                !material
                                    && back == 0
                                    && front == 0
                                    && ((vertex != 0) ^ (wires != 0))
                            }
                            _ => {
                                !material && (front != 0 || back != 0) && vertex == 0 && wires == 0
                            }
                        },
                        i,
                        "invalid shell sides",
                    )?;
                    if vertex != 0 {
                        require(
                            matches!(self.node(vertex)?,Vertex{body,..} if body==i),
                            i,
                            "acorn owner",
                        )?;
                    }
                    self.chain(&mut linked, wires, |n, p| match n {
                        Edge {
                            previous,
                            next,
                            body,
                            ..
                        } if previous == p && body == i => Some(next),
                        _ => None,
                    })?;
                    self.chain(&mut linked, back, |n, p| match n {
                        Face {
                            back,
                            previous,
                            next,
                            ..
                        } if back == i && previous == p => Some(next),
                        _ => None,
                    })?;
                    self.chain(&mut fronts, front, |n, p| match n {
                        Face {
                            front,
                            previous_front,
                            next_front,
                            ..
                        } if front == i && previous_front == p => Some(next_front),
                        _ => None,
                    })?;
                    id
                }
                Face {
                    id,
                    tolerance: None,
                    loops,
                    surface,
                    sense,
                    front,
                    back,
                    ..
                } => {
                    if loops == 0 {
                        let outside = if kind == 1 {
                            if depths.is_none() {
                                depths = Some(self.region_depths(regions)?);
                            }
                            let depth = |shell| match self.node(shell)? {
                                Shell { region, .. } => depths
                                    .as_ref()
                                    .and_then(|d| d.get(&region))
                                    .copied()
                                    .ok_or(Error::InvalidNode(shell, "disconnected region")),
                                _ => Err(Error::InvalidNode(shell, "missing shell")),
                            };
                            depth(front)? < depth(back)?
                        } else {
                            true
                        };
                        let allowed = |s: Sense| kind == 3 || kind == 6 || (s == sense) == outside;
                        let closed = match self.node(surface)? {
                            Offset {
                                basis, sense: s, ..
                            } => match self.node(basis)? {
                                Sphere { .. } | Torus { .. } => allowed(s),
                                Spin { .. } => {
                                    let (shape, converted) = self.parallel(surface)?;
                                    matches!(
                                        shape,
                                        openkernel_geom::Surface::Sphere(_)
                                            | openkernel_geom::Surface::Torus(_)
                                    ) && allowed(converted)
                                }
                                _ => false,
                            },
                            Sphere { sense: s, .. } | Torus { sense: s, .. } => allowed(s),
                            BSurface { nurbs, .. } => matches!(
                                self.node(nurbs)?,
                                SurfaceNet {
                                    cu: crate::Logical::True,
                                    ..
                                } | SurfaceNet {
                                    cv: crate::Logical::True,
                                    ..
                                }
                            ),
                            Spin {
                                profile,
                                axis,
                                x_axis,
                                sense: s,
                                ..
                            } => match self.node(profile)? {
                                Circle { .. } => allowed(self.swept(surface)?.2),
                                Ellipse { normal, .. } => {
                                    // The core surface uses spin first, but the XT
                                    // orientation follows the meridian first.
                                    let x = x_axis.ok_or(Error::InvalidNode(
                                        surface,
                                        "missing spin direction",
                                    ))?;
                                    let y = openkernel_math::Vec3::from(axis).cross(x.into());
                                    allowed(if y.dot(normal.into()) < 0. {
                                        s.flipped()
                                    } else {
                                        s
                                    })
                                }
                                _ => false,
                            },
                            _ => false,
                        };
                        require(closed, i, "invalid untrimmed face orientation")?;
                    }
                    self.chain(&mut linked, loops, |n, _| match n {
                        Loop { face, next, .. } if face == i => Some(next),
                        _ => None,
                    })?;
                    id
                }
                Loop { id, fin, .. } => {
                    if matches!(self.node(fin)?,Fin{edge:0,parent_loop,..} if parent_loop==i) {
                        require(linked.insert(fin), i, "repeated isolated vertex")?;
                    } else {
                        self.ring(&mut linked, i, fin, kind == 6)?;
                    }
                    id
                }
                Fin {
                    attributes: _,
                    other,
                    edge,
                    vertex,
                    sense,
                    curve,
                    next_at_vertex,
                    parent_loop,
                    next,
                    previous,
                } => {
                    if curve != 0 {
                        self.check_fin_curve(i, resolution)?;
                    }
                    if vertex != 0 {
                        let Vertex { tolerance, .. } = self.node(vertex)? else {
                            return Err(Error::InvalidNode(i, "invalid fin vertex"));
                        };
                        // An accurate edge needs a trim at any tolerant endpoint (p. 99).
                        if tolerance.is_some()
                            && edge != 0
                            && !matches!(
                                self.node(edge)?,
                                Edge {
                                    tolerance: Some(_),
                                    ..
                                }
                            )
                            && !matches!(self.node(edge)?,Edge{curve,..} if matches!(self.node(curve)?,Trim{..}))
                        {
                            return Err(Error::Unsupported(
                                "tolerant endpoint requires a trimmed curve",
                            ));
                        }
                    }
                    if edge == 0 {
                        require(
                            other == 0
                                && vertex != 0
                                && parent_loop != 0
                                && previous == i
                                && next == i,
                            i,
                            "isolated fin",
                        )?;
                        continue;
                    }
                    if parent_loop == 0 {
                        require(
                            kind != 1
                                && next == 0
                                && previous == 0
                                && next_at_vertex == 0
                                && linked.insert(i),
                            i,
                            "invalid dummy fin",
                        )?;
                    }
                    if let Some(seen) = &radial {
                        require(seen.contains(i), i, "missing radial use")?;
                    } else {
                        require(
                            matches!(self.node(other)?,Fin{other:f,edge:e,sense:s,vertex:v,..}
                        if f==i && e==edge && s!=sense && (v==0)==(vertex==0)),
                            i,
                            "unpaired fin",
                        )?;
                        require(
                            matches!(self.node(edge)?,Edge{fin,..} if fin==i || fin==other),
                            i,
                            "incorrect edge ring",
                        )?;
                    }
                    require(
                        vertex != 0 || next_at_vertex == 0,
                        i,
                        "vertex-free fin has vertex chain",
                    )?;
                    continue;
                }
                Edge {
                    id,
                    tolerance: Some(t),
                    fin,
                    curve: 0,
                    next_on_curve: 0,
                    previous_on_curve: 0,
                    ..
                } => {
                    require(t > 0. && kind != 2, i, "invalid tolerant edge")?;
                    self.endpoints(i)?;
                    self.check_traces(i, fin, t, kind == 6)?;
                    id
                }
                Edge {
                    id,
                    tolerance: None,
                    fin,
                    curve,
                    ..
                } => {
                    let Fin {
                        edge,
                        vertex,
                        other,
                        sense: Sense::Positive,
                        ..
                    } = self.node(fin)?
                    else {
                        return Err(Error::InvalidNode(i, "missing positive fin"));
                    };
                    if let Trim { start, end, .. } = self.node(curve)? {
                        if vertex == 0 {
                            require(
                                openkernel_math::Vec3::from(start).distance(end.into())
                                    <= resolution,
                                i,
                                "open trim on ring",
                            )?;
                        } else {
                            let Fin { vertex: from, .. } = self.node(other)? else {
                                return Err(Error::InvalidNode(other, "negative fin"));
                            };
                            self.trim_endpoint(from, start, resolution)?;
                            self.trim_endpoint(vertex, end, resolution)?;
                        }
                    }
                    require(
                        edge == i
                            && (vertex != 0
                                || matches!(
                                    self.node(curve)?,
                                    Circle { .. }
                                        | Ellipse { .. }
                                        | BCurve { .. }
                                        | Trim { .. }
                                        | SurfaceCurve { .. }
                                )
                                || matches!(self.node(curve)?,Intersection{start,..} if matches!(self.node(start)?,Limit{kind:crate::LimitKind::Help})
                                )),
                        i,
                        "invalid edge endpoints",
                    )?;
                    id
                }
                Vertex {
                    id,
                    fin,
                    point,
                    tolerance,
                    ..
                } => {
                    require(
                        !tolerance.is_some_and(|t| t <= 0.),
                        i,
                        "invalid vertex tolerance",
                    )?;
                    require(
                        (fin != 0 || matches!(kind, 2 | 6))
                            && matches!(self.node(point)?,Point{owner,..} if owner==i),
                        i,
                        "invalid vertex",
                    )?;
                    self.chain(&mut at_vertex, fin, |n, _| match n {
                        Fin {
                            vertex,
                            next_at_vertex,
                            ..
                        } if vertex == i => Some(next_at_vertex),
                        _ => None,
                    })?;
                    id
                }
                Point { id, owner, .. } => {
                    require(
                        owner == 1 || matches!(self.node(owner)?,Vertex{point,..} if point==i),
                        i,
                        "unowned point",
                    )?;
                    id
                }
                BCurve {
                    id,
                    owner: 0,
                    next: 0,
                    previous: 0,
                    dependent: 0,
                    ..
                } => id,
                SurfaceCurve {
                    id,
                    owner,
                    dependent,
                    original: 0,
                    ..
                }
                | Intersection {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Trim {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | BCurve {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Circle {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Ellipse {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Line {
                    id,
                    owner,
                    dependent,
                    ..
                } => {
                    if dependent != 0 {
                        self.owners(i, dependent, &mut linked, &mut references)?;
                    }
                    let mut open_sp = false;
                    if let SurfaceCurve { surface, uv, .. } = node {
                        require(
                            linked.insert(uv) && matches!(self.node(uv)?, BCurve { owner: 0, .. }),
                            i,
                            "shared or owned UV curve",
                        )?;
                        if owner != 1 || dependent == 0 {
                            // The UV net may be open even on a ring.
                            // Closure belongs to the embedded space curve.
                            open_sp = !self.check_sp_basis(surface, uv)?;
                        }
                    } else if matches!(node, Trim { .. }) {
                        self.check_trim(i, resolution)?;
                    } else if matches!(node, Intersection { .. }) {
                        self.check_intersection(i, resolution, &mut linked)?;
                    }
                    require(owner != 0, i, "unowned curve")?;
                    if owner != 1 && matches!(self.node(owner)?,Fin{curve,..} if curve==i) {
                        require(matches!(node, Trim { .. }), i, "fin requires trim")?;
                    } else if owner != 1 {
                        self.chain(&mut uses, owner, |n, p| match n {
                            Edge {
                                curve,
                                previous_on_curve,
                                next_on_curve,
                                fin,
                                ..
                            } if curve == i
                                && previous_on_curve == p
                                && (!open_sp
                                    || matches!(
                                        self.nodes.get(&fin),
                                        Some(Fin { vertex: 1.., .. })
                                    )) =>
                            {
                                Some(next_on_curve)
                            }
                            _ => None,
                        })?;
                    }
                    id
                }
                Blend {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | BlendBoundary {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Offset {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Spin {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | Sweep {
                    id,
                    owner,
                    dependent,
                    ..
                }
                | BSurface {
                    id,
                    dependent,
                    owner,
                    ..
                }
                | Cone {
                    id,
                    dependent,
                    owner,
                    ..
                }
                | Torus {
                    id,
                    dependent,
                    owner,
                    ..
                }
                | Sphere {
                    id,
                    dependent,
                    owner,
                    ..
                }
                | Cylinder {
                    id,
                    dependent,
                    owner,
                    ..
                }
                | Plane {
                    id,
                    dependent,
                    owner,
                    ..
                } => {
                    if dependent != 0 {
                        self.owners(i, dependent, &mut linked, &mut references)?;
                    }
                    match node {
                        Blend { .. } => self.check_blend(i, resolution, &mut linked)?,
                        BlendBoundary { side, blend, .. } => {
                            require(
                                owner == 1
                                    && side <= 1
                                    && matches!(self.node(blend)?, Blend { .. })
                                    && boundaries.insert((blend, side)),
                                i,
                                "blend boundary",
                            )?;
                        }
                        _ => (),
                    }
                    if matches!(node, Offset { .. } | Spin { .. } | Sweep { .. }) {
                        self.check_dependent(i, resolution)?;
                        if let Offset { basis, .. } = node {
                            require(offsets.insert(basis), i, "shared offset basis")?;
                        }
                    }
                    require(owner != 0, i, "unowned surface")?;
                    if owner != 1 {
                        self.chain(&mut uses, owner, |n, p| match n {
                            Face {
                                surface,
                                previous_on_surface,
                                next_on_surface,
                                ..
                            } if surface == i && previous_on_surface == p => Some(next_on_surface),
                            _ => None,
                        })?;
                    }
                    id
                }
                _ => {
                    return Err(Error::Unsupported(
                        "attributes, tolerant or dependent geometry",
                    ))
                }
            };
            require(
                id > 0 && id <= highest_id && ids.insert(id),
                i,
                "invalid or duplicate node ID",
            )?;
            if let Some((_, curve, _)) = geometry::curve(node) {
                require(curve.validate().is_ok(), i, "invalid curve")?;
            }
            if let Some((_, surface, _)) = geometry::surface(node) {
                require(surface.validate().is_ok(), i, "invalid surface")?;
            }
        }
        require(
            kind == 6 || solid == (kind == 1),
            1,
            "material region mismatch",
        )?;
        for (&i, node) in self.nodes.iter() {
            require(linked.contains(i), i, "unreachable node")?;
            match node {
                Member { .. } | Attribute { .. } => {
                    require(attachments.contains(&i), i, "missing entity attachment")?
                }
                Face { .. } => require(
                    fronts.contains(i) && uses.contains(i),
                    i,
                    "missing face use",
                )?,
                Blend {
                    first,
                    second,
                    spine,
                    ..
                } => require(
                    [first, second, spine]
                        .iter()
                        .all(|&&j| references.contains(&(i, j))),
                    i,
                    "missing blend dependency",
                )?,
                BlendBoundary { blend: basis, .. }
                | Offset { basis, .. }
                | Sweep { profile: basis, .. }
                | Spin { profile: basis, .. }
                | SurfaceCurve { surface: basis, .. }
                | Trim { basis, .. } => require(
                    references.contains(&(i, *basis)),
                    i,
                    "missing geometry back-reference",
                )?,
                Intersection { first, second, .. } => require(
                    references.contains(&(i, *first)) && references.contains(&(i, *second)),
                    i,
                    "missing intersection back-reference",
                )?,
                Edge {
                    tolerance: None, ..
                } => require(uses.contains(i), i, "missing curve use")?,
                Fin {
                    vertex,
                    parent_loop,
                    ..
                } if *vertex != 0 && *parent_loop != 0 => {
                    require(at_vertex.contains(i), i, "missing vertex use")?
                }
                _ => {}
            }
        }
        Ok(())
    }
}
