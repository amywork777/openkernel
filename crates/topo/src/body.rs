//! The body: owner of all topology and geometry, and the only way to change them.

use crate::attribute::Annotations;
use crate::entity::*;
use crate::id::{Arena, NodeId};
use openkernel_geom::{Curve, ParamRange};
use openkernel_math::{tol, Point3, Transform, Vec3};
use std::fmt;

/// A body: faces, edges and vertices, the regions they divide space into,
/// and the geometry they lie on.
///
/// A body is a self-contained value. Ids taken from one body mean nothing in
/// another, and methods panic when given an id that is not live in the body,
/// in the way that indexing a slice out of range panics.
#[derive(Clone, Debug)]
pub struct Body {
    kind: BodyKind,
    res_size: f64,
    res_linear: f64,
    /// The regions in order. The first is the exterior region.
    region_order: Vec<RegionId>,
    regions: Arena<Region>,
    shells: Arena<Shell>,
    faces: Arena<Face>,
    loops: Arena<Loop>,
    fins: Arena<Fin>,
    edges: Arena<Edge>,
    vertices: Arena<Vertex>,
    points: Arena<PointEntity>,
    curves: Arena<CurveEntity>,
    surfaces: Arena<SurfaceEntity>,
    /// Attributes and groups.
    pub(crate) notes: Annotations,
    /// The highest node-id handed out or set so far.
    node_id_mark: u32,
}

/// How many entities of each type a body has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    pub regions: usize,
    pub shells: usize,
    pub faces: usize,
    pub loops: usize,
    pub fins: usize,
    pub edges: usize,
    pub vertices: usize,
    pub points: usize,
    pub curves: usize,
    pub surfaces: usize,
}

/// Why a change to a body was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// A loop needs at least one fin. Use a vertex loop for an isolated vertex.
    EmptyLoop,
    /// The fins given are not exactly the fins of the edge.
    NotThisEdgesFins,
    /// A tolerance must be positive and finite.
    BadTolerance,
    /// The resolution or size box must be positive and finite.
    BadResolution,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BuildError::EmptyLoop => "a loop needs at least one fin",
            BuildError::NotThisEdgesFins => "the fins given are not exactly the fins of the edge",
            BuildError::BadTolerance => "a tolerance must be positive and finite",
            BuildError::BadResolution => "the resolution and size box must be positive and finite",
        })
    }
}

impl std::error::Error for BuildError {}

/// The part of a curve an edge covers, as natural parameters of the curve.
///
/// `start` is the parameter at the edge's start vertex and `end` at its end
/// vertex. `end < start` when the curve's sense is negative, because the edge
/// then runs against the natural parametrisation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeInterval {
    pub start: f64,
    pub end: f64,
}

impl EdgeInterval {
    /// The parameter a fraction `s` of the way from the start to the end of the edge.
    pub fn at(self, s: f64) -> f64 {
        self.start + s * (self.end - self.start)
    }
}

macro_rules! accessors {
    ($($(#[$doc:meta])* $get:ident, $ids:ident, $field:ident: $ty:ty, $id:ty;)+) => {
        $(
            $(#[$doc])*
            pub fn $get(&self, id: $id) -> &$ty {
                self.$field.get(id).unwrap_or_else(|| panic!("{id:?} is not in this body"))
            }

            /// The ids of all live entities of this type, in creation order.
            pub fn $ids(&self) -> impl Iterator<Item = $id> + '_ {
                self.$field.ids()
            }
        )+
    };
}

impl Body {
    /// Whether the body consists only of outward-oriented volume boundaries.
    /// General bodies may have balanced non-manifold edges and vertex fans.
    /// This checks the dimensional profile, not geometric validity; use `check`
    /// to validate the complete body. Sheet, wire and mixed bodies return false.
    pub fn is_volume_boundary(&self) -> bool {
        matches!(self.kind(), BodyKind::Solid | BodyKind::General)
            && self.regions().any(|r| self.region(r).solid)
            && self.faces().next().is_some()
            && self
                .shells()
                .all(|s| self.shell(s).wire_edges.is_empty() && self.shell(s).vertex.is_none())
            && self.faces().all(|f| {
                let f = self.face(f);
                self.region(self.shell(f.back_shell).region).solid
                    && !self.region(self.shell(f.front_shell).region).solid
            })
            && self.edges().all(|e| {
                let fins = &self.edge(e).fins;
                !fins.is_empty()
                    && fins.len()
                        == 2 * fins
                            .iter()
                            .filter(|&&f| self.fin(f).sense.is_positive())
                            .count()
            })
    }

    /// An empty body of the given kind: one void exterior region and nothing else.
    pub fn new(kind: BodyKind) -> Body {
        let mut body = Body {
            kind,
            res_size: tol::SIZE_BOX,
            res_linear: tol::LINEAR,
            region_order: Vec::new(),
            regions: Arena::default(),
            shells: Arena::default(),
            faces: Arena::default(),
            loops: Arena::default(),
            fins: Arena::default(),
            edges: Arena::default(),
            vertices: Arena::default(),
            points: Arena::default(),
            curves: Arena::default(),
            surfaces: Arena::default(),
            notes: Annotations::default(),
            node_id_mark: 0,
        };
        body.add_region(false);
        body
    }

    // ---- Whole-body properties ----------------------------------------

    pub fn kind(&self) -> BodyKind {
        self.kind
    }

    pub fn set_kind(&mut self, kind: BodyKind) {
        self.kind = kind;
    }

    /// The size box the body was built for: the edge of the origin-centred
    /// cube it must fit in. XT field `res_size`.
    pub fn res_size(&self) -> f64 {
        self.res_size
    }

    /// The linear resolution the body was built for. XT field `res_linear`.
    pub fn res_linear(&self) -> f64 {
        self.res_linear
    }

    pub fn set_resolution(&mut self, res_size: f64, res_linear: f64) -> Result<(), BuildError> {
        let ok = |x: f64| x.is_finite() && x > 0.0;
        if !(ok(res_size) && ok(res_linear)) {
            return Err(BuildError::BadResolution);
        }
        self.res_size = res_size;
        self.res_linear = res_linear;
        Ok(())
    }

    /// The exterior region: infinite, void and first in [`Body::regions`].
    pub fn exterior(&self) -> RegionId {
        self.region_order[0]
    }

    /// The regions in order, the exterior region first.
    pub fn regions(&self) -> impl Iterator<Item = RegionId> + '_ {
        self.region_order.iter().copied()
    }

    accessors! {
        /// The region with this id.
        region, region_ids, regions: Region, RegionId;
        /// The shell with this id.
        shell, shells, shells: Shell, ShellId;
        /// The face with this id.
        face, faces, faces: Face, FaceId;
        /// The loop with this id.
        loop_, loops, loops: Loop, LoopId;
        /// The fin with this id.
        fin, fins, fins: Fin, FinId;
        /// The edge with this id.
        edge, edges, edges: Edge, EdgeId;
        /// The vertex with this id.
        vertex, vertices, vertices: Vertex, VertexId;
        /// The geometric point with this id.
        point, points, points: PointEntity, PointId;
        /// The curve entity with this id.
        curve, curves, curves: CurveEntity, CurveId;
        /// The surface entity with this id.
        surface, surfaces, surfaces: SurfaceEntity, SurfaceId;
    }

    /// True when the entity is live in this body.
    pub fn contains(&self, entity: impl Into<EntityRef>) -> bool {
        match entity.into() {
            EntityRef::Region(id) => self.regions.get(id).is_some(),
            EntityRef::Shell(id) => self.shells.get(id).is_some(),
            EntityRef::Face(id) => self.faces.get(id).is_some(),
            EntityRef::Loop(id) => self.loops.get(id).is_some(),
            EntityRef::Fin(id) => self.fins.get(id).is_some(),
            EntityRef::Edge(id) => self.edges.get(id).is_some(),
            EntityRef::Vertex(id) => self.vertices.get(id).is_some(),
            EntityRef::Point(id) => self.points.get(id).is_some(),
            EntityRef::Curve(id) => self.curves.get(id).is_some(),
            EntityRef::Surface(id) => self.surfaces.get(id).is_some(),
        }
    }

    pub fn census(&self) -> Census {
        Census {
            regions: self.regions.len(),
            shells: self.shells.len(),
            faces: self.faces.len(),
            loops: self.loops.len(),
            fins: self.fins.len(),
            edges: self.edges.len(),
            vertices: self.vertices.len(),
            points: self.points.len(),
            curves: self.curves.len(),
            surfaces: self.surfaces.len(),
        }
    }

    // ---- Node-ids -----------------------------------------------------

    pub(crate) fn fresh_node_id(&mut self) -> NodeId {
        self.node_id_mark = self
            .node_id_mark
            .checked_add(1)
            .expect("node-ids exhausted");
        NodeId::new(self.node_id_mark).expect("a positive count is non-zero")
    }

    /// Records that a node-id is in use, so that fresh ones come after it.
    pub(crate) fn note_node_id(&mut self, node_id: NodeId) {
        self.node_id_mark = self.node_id_mark.max(node_id.get());
    }

    fn node_id_slot(&mut self, entity: EntityRef) -> &mut NodeId {
        fn slot<T>(
            arena: &mut Arena<T>,
            id: crate::Id<T>,
            field: fn(&mut T) -> &mut NodeId,
        ) -> &mut NodeId {
            field(
                arena
                    .get_mut(id)
                    .unwrap_or_else(|| panic!("{id:?} is not in this body")),
            )
        }
        match entity {
            EntityRef::Region(id) => slot(&mut self.regions, id, |e| &mut e.node_id),
            EntityRef::Shell(id) => slot(&mut self.shells, id, |e| &mut e.node_id),
            EntityRef::Face(id) => slot(&mut self.faces, id, |e| &mut e.node_id),
            EntityRef::Loop(id) => slot(&mut self.loops, id, |e| &mut e.node_id),
            EntityRef::Edge(id) => slot(&mut self.edges, id, |e| &mut e.node_id),
            EntityRef::Vertex(id) => slot(&mut self.vertices, id, |e| &mut e.node_id),
            EntityRef::Point(id) => slot(&mut self.points, id, |e| &mut e.node_id),
            EntityRef::Curve(id) => slot(&mut self.curves, id, |e| &mut e.node_id),
            EntityRef::Surface(id) => slot(&mut self.surfaces, id, |e| &mut e.node_id),
            EntityRef::Fin(id) => panic!("{id:?} is a fin, and fins have no node-id"),
        }
    }

    /// The node-id of an entity, or `None` for a fin, which has none.
    pub fn node_id(&self, entity: impl Into<EntityRef>) -> Option<NodeId> {
        Some(match entity.into() {
            EntityRef::Region(id) => self.region(id).node_id,
            EntityRef::Shell(id) => self.shell(id).node_id,
            EntityRef::Face(id) => self.face(id).node_id,
            EntityRef::Loop(id) => self.loop_(id).node_id,
            EntityRef::Edge(id) => self.edge(id).node_id,
            EntityRef::Vertex(id) => self.vertex(id).node_id,
            EntityRef::Point(id) => self.point(id).node_id,
            EntityRef::Curve(id) => self.curve(id).node_id,
            EntityRef::Surface(id) => self.surface(id).node_id,
            EntityRef::Fin(_) => return None,
        })
    }

    /// Replaces the node-id the body gave an entity, for example with the one
    /// it had in a file. Later entities get ids above every id set so far.
    ///
    /// The caller keeps node-ids unique; [`check`](crate::check) reports duplicates.
    ///
    /// # Panics
    ///
    /// Panics for a fin, which has no node-id.
    pub fn set_node_id(&mut self, entity: impl Into<EntityRef>, node_id: NodeId) {
        *self.node_id_slot(entity.into()) = node_id;
        self.node_id_mark = self.node_id_mark.max(node_id.get());
    }

    /// The highest node-id of any entity, attribute or group in the body,
    /// or zero for none. XT field `highest_node_id`.
    pub fn highest_node_id(&self) -> u32 {
        let ids = (self.regions.iter().map(|(_, e)| e.node_id))
            .chain(self.shells.iter().map(|(_, e)| e.node_id))
            .chain(self.faces.iter().map(|(_, e)| e.node_id))
            .chain(self.loops.iter().map(|(_, e)| e.node_id))
            .chain(self.edges.iter().map(|(_, e)| e.node_id))
            .chain(self.vertices.iter().map(|(_, e)| e.node_id))
            .chain(self.points.iter().map(|(_, e)| e.node_id))
            .chain(self.curves.iter().map(|(_, e)| e.node_id))
            .chain(self.surfaces.iter().map(|(_, e)| e.node_id))
            .chain(self.notes.node_ids());
        ids.map(NodeId::get).max().unwrap_or(0)
    }

    /// Every entity that has a node-id, with it. Attributes and groups
    /// have node-ids too, which they carry themselves.
    pub fn node_ids(&self) -> Vec<(EntityRef, NodeId)> {
        let mut out: Vec<(EntityRef, NodeId)> = Vec::new();
        out.extend(self.regions.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.shells.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.faces.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.loops.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.edges.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.vertices.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.points.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.curves.iter().map(|(id, e)| (id.into(), e.node_id)));
        out.extend(self.surfaces.iter().map(|(id, e)| (id.into(), e.node_id)));
        out
    }

    // ---- Building: geometry -------------------------------------------

    pub fn add_point(&mut self, position: Point3) -> PointId {
        let node_id = self.fresh_node_id();
        self.points.insert(PointEntity { node_id, position })
    }

    pub fn add_curve(&mut self, def: impl Into<CurveDef>, sense: Sense) -> CurveId {
        let node_id = self.fresh_node_id();
        self.curves.insert(CurveEntity {
            node_id,
            sense,
            def: def.into(),
        })
    }

    /// Replaces a curve definition while retaining its identity and sense.
    /// Edge, fin, attribute and group references keep the same entity.
    /// As with other low-level edits, callers validate the resulting body.
    pub fn set_curve_geometry(&mut self, curve: CurveId, def: impl Into<CurveDef>) {
        self.curves.get_mut(curve).expect("unknown curve").def = def.into();
    }

    pub fn add_surface(&mut self, def: impl Into<SurfaceDef>, sense: Sense) -> SurfaceId {
        let node_id = self.fresh_node_id();
        self.surfaces.insert(SurfaceEntity {
            node_id,
            sense,
            def: def.into(),
        })
    }

    /// Replaces a surface definition while retaining its identity and sense.
    /// Face, attribute and group references keep pointing to the same entity.
    /// As with other low-level edits, callers validate the resulting body.
    pub fn set_surface_geometry(&mut self, surface: SurfaceId, def: impl Into<SurfaceDef>) {
        self.surfaces.get_mut(surface).expect("unknown surface").def = def.into();
    }

    // ---- Building: topology -------------------------------------------

    /// Adds a region after the existing ones.
    pub fn add_region(&mut self, solid: bool) -> RegionId {
        let node_id = self.fresh_node_id();
        let id = self.regions.insert(Region {
            node_id,
            solid,
            shells: Vec::new(),
        });
        self.region_order.push(id);
        id
    }

    /// Adds an empty shell to a region.
    pub fn add_shell(&mut self, region: RegionId) -> ShellId {
        let node_id = self.fresh_node_id();
        let id = self.shells.insert(Shell {
            node_id,
            region,
            faces: Vec::new(),
            wire_edges: Vec::new(),
            vertex: None,
        });
        self.region_mut(region).shells.push(id);
        id
    }

    /// Adds an accurate vertex at a point.
    pub fn add_vertex(&mut self, point: PointId) -> VertexId {
        self.point(point);
        let node_id = self.fresh_node_id();
        self.vertices.insert(Vertex {
            node_id,
            point,
            tolerance: None,
        })
    }

    /// Adds an accurate edge with no fins.
    ///
    /// `ends` are the start and end vertices in the direction of the oriented
    /// curve, or `None` for a ring edge.
    pub fn add_edge(&mut self, ends: Option<[VertexId; 2]>, curve: Option<CurveId>) -> EdgeId {
        for v in ends.iter().flatten() {
            self.vertex(*v);
        }
        if let Some(curve) = curve {
            self.curve(curve);
        }
        let node_id = self.fresh_node_id();
        self.edges.insert(Edge {
            node_id,
            ends,
            fins: Vec::new(),
            curve,
            tolerance: None,
        })
    }

    /// Adds a face with no loops between two shells.
    ///
    /// `front` is the shell of the region the face normal points into, and
    /// `back` the shell of the region behind the face. They may be the same
    /// shell, as on a sheet.
    pub fn add_face(
        &mut self,
        surface: Option<SurfaceId>,
        sense: Sense,
        front: ShellId,
        back: ShellId,
    ) -> FaceId {
        if let Some(surface) = surface {
            self.surface(surface);
        }
        let node_id = self.fresh_node_id();
        let id = self.faces.insert(Face {
            node_id,
            loops: Vec::new(),
            surface,
            sense,
            front_shell: front,
            back_shell: back,
        });
        self.shell_mut(front).faces.push(FaceUse {
            face: id,
            side: Side::Front,
        });
        self.shell_mut(back).faces.push(FaceUse {
            face: id,
            side: Side::Back,
        });
        id
    }

    /// Adds a loop to a face from the ring of edge uses given, creating one
    /// fin per use. Each new fin is appended to its edge's fin ring.
    pub fn add_loop(
        &mut self,
        face: FaceId,
        uses: &[(EdgeId, Sense)],
    ) -> Result<LoopId, BuildError> {
        if uses.is_empty() {
            return Err(BuildError::EmptyLoop);
        }
        self.face(face);
        let node_id = self.fresh_node_id();
        let loop_id = self.loops.insert(Loop {
            node_id,
            face,
            boundary: LoopBoundary::Fins(Vec::new()),
        });
        let mut ring = Vec::with_capacity(uses.len());
        for &(edge, sense) in uses {
            let fin = self.fins.insert(Fin {
                loop_id,
                edge,
                sense,
                curve: None,
            });
            self.edge_mut(edge).fins.push(fin);
            ring.push(fin);
        }
        self.loop_mut(loop_id).boundary = LoopBoundary::Fins(ring);
        self.face_mut(face).loops.push(loop_id);
        Ok(loop_id)
    }

    /// Adds an isolated loop, a single vertex, to a face.
    pub fn add_vertex_loop(&mut self, face: FaceId, vertex: VertexId) -> LoopId {
        self.vertex(vertex);
        let node_id = self.fresh_node_id();
        let loop_id = self.loops.insert(Loop {
            node_id,
            face,
            boundary: LoopBoundary::Vertex(vertex),
        });
        self.face_mut(face).loops.push(loop_id);
        loop_id
    }

    /// Puts an edge that bounds no face into a shell.
    pub fn add_wire_edge(&mut self, shell: ShellId, edge: EdgeId) {
        self.edge(edge);
        self.shell_mut(shell).wire_edges.push(edge);
    }

    /// Makes a shell an acorn shell consisting of one vertex, or clears it.
    pub fn set_acorn_vertex(&mut self, shell: ShellId, vertex: Option<VertexId>) {
        if let Some(vertex) = vertex {
            self.vertex(vertex);
        }
        self.shell_mut(shell).vertex = vertex;
    }

    /// Makes a region solid or void.
    pub fn set_region_solid(&mut self, region: RegionId, solid: bool) {
        self.region_mut(region).solid = solid;
    }

    /// Attaches a surface to a face, or detaches it, and sets the face sense.
    pub fn set_face_surface(&mut self, face: FaceId, surface: Option<SurfaceId>, sense: Sense) {
        if let Some(surface) = surface {
            self.surface(surface);
        }
        let face = self.face_mut(face);
        face.surface = surface;
        face.sense = sense;
    }

    /// Attaches a curve to an edge, or detaches it.
    pub fn set_edge_curve(&mut self, edge: EdgeId, curve: Option<CurveId>) {
        if let Some(curve) = curve {
            self.curve(curve);
        }
        self.edge_mut(edge).curve = curve;
    }

    /// Attaches a curve to a fin, as on a tolerant edge, or detaches it.
    pub fn set_fin_curve(&mut self, fin: FinId, curve: Option<CurveId>) {
        if let Some(curve) = curve {
            self.curve(curve);
        }
        self.fin_mut(fin).curve = curve;
    }

    /// Removes a curve or a surface that no edge, fin or face refers to
    /// any more, as one is left when its owner is given another. Returns
    /// whether it was removed. Anything else, and geometry still in use,
    /// is left alone.
    pub fn discard_if_unused(&mut self, geometry: impl Into<EntityRef>) -> bool {
        match geometry.into() {
            EntityRef::Curve(curve) if self.curves.get(curve).is_some() => {
                self.drop_curve_if_unused(curve);
                self.curves.get(curve).is_none()
            }
            EntityRef::Surface(surface) if self.surfaces.get(surface).is_some() => {
                let used = self.faces.iter().any(|(_, f)| f.surface == Some(surface));
                if !used {
                    self.surfaces.remove(surface);
                    self.forget(surface.into());
                }
                !used
            }
            _ => false,
        }
    }

    /// Like [`Body::discard_if_unused`] for a batch of replaced geometry.
    /// Only the candidates are considered: free construction geometry is
    /// left alone. A curve on a fin remains live even without an edge use.
    pub fn discard_unused_geometry(&mut self, curves: &[CurveId], surfaces: &[SurfaceId]) {
        use std::collections::BTreeSet;
        let mut old_curves: BTreeSet<_> = curves.iter().copied().collect();
        let mut old_surfaces: BTreeSet<_> = surfaces.iter().copied().collect();
        for c in self
            .edges
            .iter()
            .filter_map(|(_, e)| e.curve)
            .chain(self.fins.iter().filter_map(|(_, f)| f.curve))
        {
            old_curves.remove(&c);
        }
        for s in self.faces.iter().filter_map(|(_, f)| f.surface) {
            old_surfaces.remove(&s);
        }
        for s in old_surfaces {
            if self.surfaces.remove(s).is_some() {
                self.forget(s.into());
            }
        }
        for c in old_curves {
            if self.curves.remove(c).is_some() {
                self.forget(c.into());
            }
        }
    }

    /// Makes an edge tolerant with the given tolerance, or accurate with `None`.
    pub fn set_edge_tolerance(
        &mut self,
        edge: EdgeId,
        tolerance: Option<f64>,
    ) -> Result<(), BuildError> {
        check_tolerance(tolerance)?;
        self.edge_mut(edge).tolerance = tolerance;
        Ok(())
    }

    /// Makes a vertex tolerant with the given tolerance, or accurate with `None`.
    pub fn set_vertex_tolerance(
        &mut self,
        vertex: VertexId,
        tolerance: Option<f64>,
    ) -> Result<(), BuildError> {
        check_tolerance(tolerance)?;
        self.vertex_mut(vertex).tolerance = tolerance;
        Ok(())
    }

    /// Sets the order of an edge's fins: clockwise about the edge when
    /// looking along its direction. `ring` must hold exactly the edge's fins.
    pub fn set_edge_fin_order(&mut self, edge: EdgeId, ring: &[FinId]) -> Result<(), BuildError> {
        let mut current = self.edge(edge).fins.clone();
        let mut wanted = ring.to_vec();
        current.sort();
        wanted.sort();
        if current != wanted || wanted.windows(2).any(|w| w[0] == w[1]) {
            return Err(BuildError::NotThisEdgesFins);
        }
        self.edge_mut(edge).fins = ring.to_vec();
        Ok(())
    }

    /// Moves a point.
    pub fn set_point_position(&mut self, point: PointId, position: Point3) {
        self.points
            .get_mut(point)
            .unwrap_or_else(|| panic!("{point:?} is not in this body"))
            .position = position;
    }

    /// Applies a similarity transformation to the whole body: every point,
    /// curve and surface is replaced by its image and local tolerances are
    /// scaled.
    ///
    /// A reflection turns the body inside out as a set of oriented loops,
    /// so the topology is reoriented to match: every edge is reversed (its
    /// ends swap and its curve changes sense) and every loop lists its fins
    /// in the opposite order. Fin senses, face senses and node-ids are
    /// unchanged, and a valid body stays valid.
    pub fn transform(&mut self, t: &Transform) {
        for (_, point) in self.points.iter_mut() {
            point.position = t.point(point.position);
        }
        for (_, curve) in self.curves.iter_mut() {
            // Under a reflection every edge is reversed: its curve changes
            // sense, unless the image of the curve already runs backwards.
            match &mut curve.def {
                CurveDef::Basic(basic) => {
                    let (image, reversed) = basic.transformed_reversed(t);
                    *basic = image;
                    if t.is_reflection() != reversed {
                        curve.sense = curve.sense.flipped();
                    }
                }
            }
        }
        for (_, surface) in self.surfaces.iter_mut() {
            match &mut surface.def {
                SurfaceDef::Basic(basic) => {
                    if t.is_reflection() && basic.reflection_reverses_normal() {
                        surface.sense = surface.sense.flipped();
                    }
                    *basic = basic.transformed(t);
                }
            }
        }
        for (_, edge) in self.edges.iter_mut() {
            edge.tolerance = edge.tolerance.map(|tolerance| t.length(tolerance));
            if t.is_reflection() {
                if let Some(ends) = &mut edge.ends {
                    ends.reverse();
                }
            }
        }
        for (_, vertex) in self.vertices.iter_mut() {
            vertex.tolerance = vertex.tolerance.map(|tolerance| t.length(tolerance));
        }
        if t.is_reflection() {
            for (_, loop_) in self.loops.iter_mut() {
                if let LoopBoundary::Fins(fins) = &mut loop_.boundary {
                    fins.reverse();
                }
            }
        }
        self.transform_attributes(t);
    }

    // ---- Derived relations --------------------------------------------

    /// The start and end vertices of an edge, or `None` for a ring edge.
    pub fn edge_ends(&self, edge: EdgeId) -> Option<[VertexId; 2]> {
        self.edge(edge).ends
    }

    /// The vertex a fin leads to: the end of its edge for a positive fin and
    /// the start for a negative one. `None` on a ring edge.
    pub fn fin_vertex(&self, fin: FinId) -> Option<VertexId> {
        let fin = self.fin(fin);
        let [start, end] = self.edge(fin.edge).ends?;
        Some(if fin.sense.is_positive() { end } else { start })
    }

    /// The vertex a fin leads from. `None` on a ring edge.
    pub fn fin_start_vertex(&self, fin: FinId) -> Option<VertexId> {
        let fin = self.fin(fin);
        let [start, end] = self.edge(fin.edge).ends?;
        Some(if fin.sense.is_positive() { start } else { end })
    }

    /// The face a fin belongs to.
    pub fn fin_face(&self, fin: FinId) -> FaceId {
        self.loop_(self.fin(fin).loop_id).face
    }

    /// The position of a vertex.
    pub fn position(&self, vertex: VertexId) -> Point3 {
        self.point(self.vertex(vertex).point).position
    }

    /// The tolerance of a vertex: its own if it is tolerant, otherwise half
    /// the body's linear resolution.
    pub fn vertex_tolerance(&self, vertex: VertexId) -> f64 {
        self.vertex(vertex)
            .tolerance
            .unwrap_or_else(|| tol::accurate(self.res_linear))
    }

    /// The tolerance of an edge: its own if it is tolerant, otherwise half
    /// the body's linear resolution.
    pub fn edge_tolerance(&self, edge: EdgeId) -> f64 {
        self.edge(edge)
            .tolerance
            .unwrap_or_else(|| tol::accurate(self.res_linear))
    }

    /// The edges that start or end at a vertex.
    pub fn edges_at(&self, vertex: VertexId) -> Vec<EdgeId> {
        self.edges
            .iter()
            .filter(|(_, e)| e.ends.is_some_and(|ends| ends.contains(&vertex)))
            .map(|(id, _)| id)
            .collect()
    }

    /// The faces that use an edge, one per fin, in fin ring order.
    pub fn faces_of_edge(&self, edge: EdgeId) -> Vec<FaceId> {
        self.edge(edge)
            .fins
            .iter()
            .map(|&fin| self.fin_face(fin))
            .collect()
    }

    /// Whether the face normal is along (`Positive`) or against (`Negative`)
    /// the natural normal of its surface, `dR/du × dR/dv`.
    ///
    /// This combines the face sense with the sense of the surface entity:
    /// the face normal follows the natural normal exactly when they agree.
    /// `None` for a face with no surface.
    pub fn face_orientation(&self, face: FaceId) -> Option<Sense> {
        let face = self.face(face);
        Some(face.sense * self.surface(face.surface?).sense)
    }

    /// The unit normal of a face at surface parameters `(u, v)`, pointing to
    /// the front of the face. `None` if the face has no surface, the surface
    /// is not a basic one, or it has no normal there.
    pub fn face_normal(&self, face: FaceId, u: f64, v: f64) -> Option<Vec3> {
        let orientation = self.face_orientation(face)?;
        let surface = self.surface(self.face(face).surface?).def.as_basic()?;
        Some(surface.normal(u, v)? * orientation.sign())
    }

    /// The curve an edge runs along, and the sense in which it runs: the
    /// edge goes the way of the curve's parameter when the sense is
    /// positive.
    ///
    /// An accurate edge has a curve of its own. A tolerant edge has none,
    /// so this gives the curve of its first fin, which stands for the edge
    /// wherever one curve in space is needed, with the sense turned round
    /// if that fin runs against the edge. `None` for an edge with neither.
    pub fn edge_curve(&self, edge: EdgeId) -> Option<(&Curve, Sense)> {
        let held = self.edge(edge);
        if let Some(curve) = held.curve {
            let entity = self.curve(curve);
            return Some((entity.def.as_basic()?, entity.sense));
        }
        let fin = (held.fins.iter().copied()).find(|&fin| self.fin(fin).curve.is_some())?;
        let (curve, sense) = self.fin_curve(fin)?;
        Some((curve, sense * self.fin(fin).sense))
    }

    /// The curve of a fin of a tolerant edge, and the sense in which the
    /// fin runs along it. `None` for a fin of an accurate edge.
    ///
    /// A fin's curve lies in the surface of the fin's face and runs the way
    /// the fin does, which is against the edge for a fin of negative sense.
    pub fn fin_curve(&self, fin: FinId) -> Option<(&Curve, Sense)> {
        let entity = self.curve(self.fin(fin).curve?);
        Some((entity.def.as_basic()?, entity.sense))
    }

    /// The part of its curve that a fin of a tolerant edge covers, from
    /// the fin's start to its end. See [`Body::edge_interval`].
    pub fn fin_interval(&self, fin: FinId) -> Option<EdgeInterval> {
        let (curve, sense) = self.fin_curve(fin)?;
        let ends = self.edge(self.fin(fin).edge).ends.map(|[start, end]| {
            if self.fin(fin).sense.is_positive() {
                [start, end]
            } else {
                [end, start]
            }
        });
        self.interval_on(curve, sense, ends)
    }

    /// The part of its curve that an edge covers, on the curve
    /// [`Body::edge_curve`] gives.
    ///
    /// A trimmed curve says what it covers itself: the edge runs from one
    /// end of its interval to the other, low to high for positive sense.
    /// On any other curve the ends are found by projecting the edge's
    /// vertices onto the curve. On a periodic curve the end is moved by
    /// whole periods so that the edge runs the right way, and a closed edge
    /// (start and end at one vertex) or a ring edge covers one full period.
    /// A nonperiodic spline or intersection that closes uses its finite
    /// domain when the same topological vertex meets both domain endpoints,
    /// including a corner.
    /// `None` for an edge with no curve, and for a ring edge on a curve
    /// that is not periodic.
    pub fn edge_interval(&self, edge: EdgeId) -> Option<EdgeInterval> {
        let (curve, sense) = self.edge_curve(edge)?;
        self.interval_on(curve, sense, self.edge(edge).ends)
    }

    /// The interval of `curve` that runs between two vertices in the given
    /// sense, or all the way round for `None`.
    fn interval_on(
        &self,
        curve: &Curve,
        sense: Sense,
        ends: Option<[VertexId; 2]>,
    ) -> Option<EdgeInterval> {
        if let Curve::Trimmed(trimmed) = curve {
            let interval = trimmed.interval();
            return Some(if sense.is_positive() {
                EdgeInterval {
                    start: interval.low,
                    end: interval.high,
                }
            } else {
                EdgeInterval {
                    start: interval.high,
                    end: interval.low,
                }
            });
        }
        let range = curve.range();
        let direction = sense.sign();
        let Some([start_vertex, end_vertex]) = ends else {
            return ring_interval(range, sense);
        };
        // A curve can come back to where it set out without being periodic:
        // a clamped spline closes at a nonsmooth seam, and a branch of an
        // intersection leaves a point where the surfaces touch and returns
        // to it another way. Inverting the single vertex twice collapses
        // the entire loop to zero. The finite domain is the intended interval
        // only when both domain endpoints meet that one topological vertex.
        if start_vertex == end_vertex && !range.periodic {
            let domain = range.interval;
            let point = self.position(start_vertex);
            let tolerance = self.vertex_tolerance(start_vertex);
            let closes = match curve {
                Curve::Nurbs(spline) => spline.is_closed(),
                Curve::Intersection(_) => domain.low.is_finite() && domain.high.is_finite(),
                _ => false,
            };
            if closes
                && [domain.low, domain.high]
                    .iter()
                    .all(|&t| curve.point(t).distance(point) <= tolerance)
            {
                return Some(if sense.is_positive() {
                    EdgeInterval {
                        start: domain.low,
                        end: domain.high,
                    }
                } else {
                    EdgeInterval {
                        start: domain.high,
                        end: domain.low,
                    }
                });
            }
        }
        let mut start = curve.parameter_of(self.position(start_vertex));
        let mut end = curve.parameter_of(self.position(end_vertex));
        // Where a branch of an intersection closes both of its ends are at one
        // point, and which of them an edge to or from there reaches is told by
        // the way the edge runs. A spline comes with a seam that its file chose,
        // and import has its own repairs for edges that end there.
        let branch = matches!(curve, Curve::Intersection(_));
        if branch && !range.periodic && (end - start) * direction < 0.0 {
            let domain = range.interval;
            let both = |vertex: VertexId| {
                let (point, near) = (self.position(vertex), self.vertex_tolerance(vertex));
                (domain.low.is_finite() && domain.high.is_finite())
                    && [domain.low, domain.high]
                        .iter()
                        .all(|&t| curve.point(t).distance(point) <= near)
            };
            let (first, last) = if direction > 0.0 {
                (domain.low, domain.high)
            } else {
                (domain.high, domain.low)
            };
            if both(end_vertex) {
                end = last;
            } else if both(start_vertex) {
                start = first;
            }
        }
        if let Some(period) = range.period() {
            // Closure is topological. Distinct vertices may bound a real arc
            // shorter than model tolerance; expanding it to a full revolution
            // changes both the face winding and its mass properties.
            if start_vertex == end_vertex {
                end = start + direction * period;
            } else if (end - start) * direction < 0.0 {
                end += direction * period;
            }
        }
        Some(EdgeInterval { start, end })
    }

    // ---- Crate-internal mutable access --------------------------------

    pub(crate) fn region_mut(&mut self, id: RegionId) -> &mut Region {
        self.regions
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    pub(crate) fn shell_mut(&mut self, id: ShellId) -> &mut Shell {
        self.shells
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    pub(crate) fn face_mut(&mut self, id: FaceId) -> &mut Face {
        self.faces
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    pub(crate) fn loop_mut(&mut self, id: LoopId) -> &mut Loop {
        self.loops
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    pub(crate) fn fin_mut(&mut self, id: FinId) -> &mut Fin {
        self.fins
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    pub(crate) fn edge_mut(&mut self, id: EdgeId) -> &mut Edge {
        self.edges
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    pub(crate) fn vertex_mut(&mut self, id: VertexId) -> &mut Vertex {
        self.vertices
            .get_mut(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    // ---- Crate-internal deletion ---------------------------------------
    //
    // Each of these removes one entity and the references its owners hold
    // to it. The caller removes dependants first: fins before their loop or
    // edge, loops before their face.

    pub(crate) fn delete_fin(&mut self, id: FinId) {
        let fin = self
            .fins
            .remove(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"));
        self.forget(id.into());
        if let Some(Loop {
            boundary: LoopBoundary::Fins(ring),
            ..
        }) = self.loops.get_mut(fin.loop_id)
        {
            ring.retain(|&f| f != id);
        }
        if let Some(edge) = self.edges.get_mut(fin.edge) {
            edge.fins.retain(|&f| f != id);
        }
        if let Some(curve) = fin.curve {
            self.drop_curve_if_unused(curve);
        }
    }

    pub(crate) fn delete_loop(&mut self, id: LoopId) {
        let loop_ = self
            .loops
            .remove(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"));
        debug_assert!(loop_.fins().is_empty(), "delete a loop's fins first");
        self.forget(id.into());
        if let Some(face) = self.faces.get_mut(loop_.face) {
            face.loops.retain(|&l| l != id);
        }
    }

    pub(crate) fn delete_edge(&mut self, id: EdgeId) {
        let edge = self
            .edges
            .remove(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"));
        debug_assert!(edge.fins.is_empty(), "delete an edge's fins first");
        self.forget(id.into());
        for (_, shell) in self.shells.iter_mut() {
            shell.wire_edges.retain(|&e| e != id);
        }
        if let Some(curve) = edge.curve {
            self.drop_curve_if_unused(curve);
        }
    }

    pub(crate) fn delete_vertex(&mut self, id: VertexId) {
        let vertex = self
            .vertices
            .remove(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"));
        self.forget(id.into());
        if !self.vertices.iter().any(|(_, v)| v.point == vertex.point) {
            self.points.remove(vertex.point);
            self.forget(vertex.point.into());
        }
    }

    pub(crate) fn delete_face(&mut self, id: FaceId) {
        let face = self
            .faces
            .remove(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"));
        debug_assert!(face.loops.is_empty(), "delete or move a face's loops first");
        self.forget(id.into());
        for shell in [face.front_shell, face.back_shell] {
            if let Some(shell) = self.shells.get_mut(shell) {
                shell.faces.retain(|u| u.face != id);
            }
        }
        if let Some(surface) = face.surface {
            if !self.faces.iter().any(|(_, f)| f.surface == Some(surface)) {
                self.surfaces.remove(surface);
                self.forget(surface.into());
            }
        }
    }

    fn drop_curve_if_unused(&mut self, curve: CurveId) {
        let used = self.edges.iter().any(|(_, e)| e.curve == Some(curve))
            || self.fins.iter().any(|(_, f)| f.curve == Some(curve));
        if !used {
            self.curves.remove(curve);
            self.forget(curve.into());
        }
    }

    /// Creates a fin without touching any ring. The caller places it in its
    /// loop's ring and its edge's ring.
    pub(crate) fn new_fin(&mut self, loop_id: LoopId, edge: EdgeId, sense: Sense) -> FinId {
        self.fins.insert(Fin {
            loop_id,
            edge,
            sense,
            curve: None,
        })
    }

    /// Creates a loop with the given boundary and lists it on its face.
    pub(crate) fn new_loop(&mut self, face: FaceId, boundary: LoopBoundary) -> LoopId {
        let node_id = self.fresh_node_id();
        let id = self.loops.insert(Loop {
            node_id,
            face,
            boundary,
        });
        self.face_mut(face).loops.push(id);
        id
    }

    /// Non-panicking lookups for the checker, which must survive dangling ids.
    pub(crate) fn arenas(&self) -> Arenas<'_> {
        Arenas {
            regions: &self.regions,
            shells: &self.shells,
            faces: &self.faces,
            loops: &self.loops,
            fins: &self.fins,
            edges: &self.edges,
            vertices: &self.vertices,
            points: &self.points,
            curves: &self.curves,
            surfaces: &self.surfaces,
        }
    }
}

/// Borrowed views of a body's storage.
pub(crate) struct Arenas<'a> {
    pub(crate) regions: &'a Arena<Region>,
    pub(crate) shells: &'a Arena<Shell>,
    pub(crate) faces: &'a Arena<Face>,
    pub(crate) loops: &'a Arena<Loop>,
    pub(crate) fins: &'a Arena<Fin>,
    pub(crate) edges: &'a Arena<Edge>,
    pub(crate) vertices: &'a Arena<Vertex>,
    pub(crate) points: &'a Arena<PointEntity>,
    pub(crate) curves: &'a Arena<CurveEntity>,
    pub(crate) surfaces: &'a Arena<SurfaceEntity>,
}

fn check_tolerance(tolerance: Option<f64>) -> Result<(), BuildError> {
    match tolerance {
        Some(t) if !(t.is_finite() && t > 0.0) => Err(BuildError::BadTolerance),
        _ => Ok(()),
    }
}

/// The interval of a ring edge: one full period, run in the curve's oriented direction.
fn ring_interval(range: ParamRange, sense: Sense) -> Option<EdgeInterval> {
    range.period()?;
    let (low, high) = (range.interval.low, range.interval.high);
    Some(if sense.is_positive() {
        EdgeInterval {
            start: low,
            end: high,
        }
    } else {
        EdgeInterval {
            start: high,
            end: low,
        }
    })
}
