//! The checker: everything about a body that the types cannot rule out.

use crate::body::{Arenas, Body};
use crate::entity::*;
use crate::id::{Arena, Id, NodeId};
use crate::outline::OutlineFault;
use openkernel_geom::{Curve, Surface};
use openkernel_math::Aabb;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The kind of problem a [`Fault`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaultCode {
    /// An entity refers to an id that is not live in the body.
    DanglingReference,
    /// Two entities disagree about their relationship, for example a loop
    /// that names a face which does not list it.
    BackReferenceMismatch,
    /// Two entities have the same node-id.
    DuplicateNodeId,
    /// The exterior region is solid. It must be void.
    ExteriorRegionSolid,
    /// A shell with no face, edge or vertex, or an acorn shell with more
    /// than its one vertex.
    MalformedShell,
    /// Consecutive fins of a loop do not meet at a vertex.
    LoopNotClosed,
    /// A loop uses the same edge twice in the same direction.
    LoopRepeatsEdge,
    /// A fin on a ring edge shares its loop with other fins.
    RingEdgeNotAlone,
    /// An edge with no fins is not a wireframe edge of exactly one shell, or
    /// an edge with fins is listed as a wireframe edge.
    WireEdgeMismatch,
    /// A vertex that no edge, isolated loop or acorn shell uses.
    UnusedVertex,
    /// The regions do not suit the body kind, for example a solid body with
    /// no solid region.
    WrongRegions,
    /// A solid or sheet body has a wireframe edge or an acorn vertex, or no
    /// face, or a wire body has a face.
    WrongDimension,
    /// An edge has the wrong number of fins for the body kind, or two fins
    /// of the same sense.
    EdgeNotManifold,
    /// Adjacent radial face uses disagree on the region between them.
    RadialRegionMismatch,
    /// A wire body's vertex is used by more than two edge ends.
    VertexNotManifold,
    /// A face of a solid body does not have solid behind it and void in
    /// front, or a face of a sheet body has a solid side.
    WrongFaceSides,
    /// The faces of a shell are not connected through edges and vertices.
    ShellNotConnected,
    /// The counts of a closed shell break the Euler–Poincaré formula.
    EulerPoincare,
    /// A face has no surface, or an edge has neither a curve nor a tolerance.
    MissingGeometry,
    /// A tolerant edge has a curve of its own or a fin without one, an
    /// accurate edge has a fin with a curve, or the curves on the fins of
    /// a tolerant edge are further apart than its tolerance.
    ToleranceMismatch,
    /// A curve or surface definition is not well formed.
    BadGeometry,
    /// A point is not finite or lies outside the size box.
    OutsideSizeBox,
    /// A vertex is further from its edge's curve than their tolerances allow.
    VertexOffCurve,
    /// An edge's curve leaves the surface of one of its faces.
    EdgeOffSurface,
    /// The loops of a planar face run the wrong way round: the face is not
    /// on their left.
    LoopOrientation,
}

/// One problem found by [`check`].
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub code: FaultCode,
    /// The entity at fault, when there is one.
    pub entity: Option<EntityRef>,
    /// A sentence for people.
    pub detail: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.entity {
            Some(entity) => write!(f, "{:?} at {entity:?}: {}", self.code, self.detail),
            None => write!(f, "{:?}: {}", self.code, self.detail),
        }
    }
}

/// Checks a body and returns every fault found. An empty result means the
/// body is valid as far as this checker can tell.
///
/// The check has stages. If references dangle or disagree, only those faults
/// are reported, because nothing further can be trusted.
pub fn check(body: &Body) -> Vec<Fault> {
    let mut checker = Checker {
        body,
        a: body.arenas(),
        faults: Vec::new(),
    };
    checker.references();
    if !checker.faults.is_empty() {
        return checker.faults;
    }
    checker.node_ids();
    checker.structure();
    checker.body_kind();
    checker.geometry();
    checker.faults
}

struct Checker<'a> {
    body: &'a Body,
    a: Arenas<'a>,
    faults: Vec<Fault>,
}

impl Checker<'_> {
    fn fault(&mut self, code: FaultCode, entity: impl Into<EntityRef>, detail: impl Into<String>) {
        self.faults.push(Fault {
            code,
            entity: Some(entity.into()),
            detail: detail.into(),
        });
    }

    fn body_fault(&mut self, code: FaultCode, detail: impl Into<String>) {
        self.faults.push(Fault {
            code,
            entity: None,
            detail: detail.into(),
        });
    }

    /// Reports a dangling reference from `from` unless `id` is live.
    fn live<T>(&mut self, arena: &Arena<T>, id: Id<T>, from: EntityRef) -> bool {
        let live = arena.get(id).is_some();
        if !live {
            self.fault(
                FaultCode::DanglingReference,
                from,
                format!("refers to {id:?}, which is not in the body"),
            );
        }
        live
    }

    fn mismatch(&mut self, entity: impl Into<EntityRef>, detail: impl Into<String>) {
        self.fault(FaultCode::BackReferenceMismatch, entity, detail);
    }

    /// Stage 1: every id is live and every relationship is recorded the same
    /// way at both ends.
    fn references(&mut self) {
        let a = self.body.arenas();
        let regions: Vec<RegionId> = self.body.regions().collect();
        for (i, &region) in regions.iter().enumerate() {
            if a.regions.get(region).is_none() || regions[..i].contains(&region) {
                self.body_fault(
                    FaultCode::DanglingReference,
                    format!("region order lists {region:?} wrongly"),
                );
            }
        }
        if regions.len() != a.regions.len() {
            self.body_fault(
                FaultCode::BackReferenceMismatch,
                "region order does not list every region",
            );
        }
        for (id, region) in a.regions.iter() {
            for &shell in &region.shells {
                if self.live(a.shells, shell, id.into())
                    && a.shells.get(shell).map(|s| s.region) != Some(id)
                {
                    self.mismatch(
                        shell,
                        format!("is listed by {id:?} but names another region"),
                    );
                }
            }
        }
        // How many times each shell lists each side of each face, counted
        // once so that large shells are not rescanned for every face.
        let mut uses: BTreeMap<(ShellId, FaceId, bool), usize> = BTreeMap::new();
        for (id, shell) in a.shells.iter() {
            for face_use in &shell.faces {
                *uses
                    .entry((id, face_use.face, face_use.side == Side::Front))
                    .or_default() += 1;
            }
        }
        for (id, shell) in a.shells.iter() {
            if self.live(a.regions, shell.region, id.into()) {
                let listed = a
                    .regions
                    .get(shell.region)
                    .map_or(0, |r| count(&r.shells, &id));
                if listed != 1 {
                    self.mismatch(id, format!("is listed {listed} times by its region"));
                }
            }
            let mut repeats_reported: BTreeSet<FaceUse> = BTreeSet::new();
            for &face_use in &shell.faces {
                if !self.live(a.faces, face_use.face, id.into()) {
                    continue;
                }
                if a.faces.get(face_use.face).map(|f| f.shell(face_use.side)) != Some(id) {
                    self.mismatch(
                        face_use.face,
                        format!("is used by {id:?} on a side it assigns to another shell"),
                    );
                }
                let listed = uses[&(id, face_use.face, face_use.side == Side::Front)];
                // Reported once for each use after the first, as before.
                if listed > 1 && !repeats_reported.insert(face_use) {
                    self.mismatch(
                        id,
                        format!("uses the same side of {:?} twice", face_use.face),
                    );
                }
            }
            for &edge in &shell.wire_edges {
                self.live(a.edges, edge, id.into());
            }
            if let Some(vertex) = shell.vertex {
                self.live(a.vertices, vertex, id.into());
            }
        }
        for (id, face) in a.faces.iter() {
            for side in [Side::Front, Side::Back] {
                let shell = face.shell(side);
                if self.live(a.shells, shell, id.into()) {
                    let listed = uses
                        .get(&(shell, id, side == Side::Front))
                        .copied()
                        .unwrap_or(0);
                    if listed != 1 {
                        self.mismatch(id, format!("names {shell:?} on its {side:?} side, which lists that use {listed} times"));
                    }
                }
            }
            for &loop_id in &face.loops {
                if self.live(a.loops, loop_id, id.into())
                    && a.loops.get(loop_id).map(|l| l.face) != Some(id)
                {
                    self.mismatch(
                        loop_id,
                        format!("is listed by {id:?} but names another face"),
                    );
                }
            }
            if let Some(surface) = face.surface {
                self.live(a.surfaces, surface, id.into());
            }
        }
        for (id, loop_) in a.loops.iter() {
            if self.live(a.faces, loop_.face, id.into()) {
                let listed = a.faces.get(loop_.face).map_or(0, |f| count(&f.loops, &id));
                if listed != 1 {
                    self.mismatch(id, format!("is listed {listed} times by its face"));
                }
            }
            match &loop_.boundary {
                LoopBoundary::Vertex(vertex) => {
                    self.live(a.vertices, *vertex, id.into());
                }
                LoopBoundary::Fins(fins) => {
                    if fins.is_empty() {
                        self.mismatch(id, "has an empty ring of fins");
                    }
                    for &fin in fins {
                        if self.live(a.fins, fin, id.into())
                            && a.fins.get(fin).map(|f| f.loop_id) != Some(id)
                        {
                            self.mismatch(
                                fin,
                                format!("is in the ring of {id:?} but names another loop"),
                            );
                        }
                    }
                }
            }
        }
        for (id, fin) in a.fins.iter() {
            if self.live(a.loops, fin.loop_id, id.into()) {
                let listed = a.loops.get(fin.loop_id).map_or(0, |l| count(l.fins(), &id));
                if listed != 1 {
                    self.mismatch(id, format!("is in its loop's ring {listed} times"));
                }
            }
            if self.live(a.edges, fin.edge, id.into()) {
                let listed = a.edges.get(fin.edge).map_or(0, |e| count(&e.fins, &id));
                if listed != 1 {
                    self.mismatch(id, format!("is in its edge's ring {listed} times"));
                }
            }
            if let Some(curve) = fin.curve {
                self.live(a.curves, curve, id.into());
            }
        }
        for (id, edge) in a.edges.iter() {
            for &vertex in edge.ends.iter().flatten() {
                self.live(a.vertices, vertex, id.into());
            }
            for &fin in &edge.fins {
                if self.live(a.fins, fin, id.into()) && a.fins.get(fin).map(|f| f.edge) != Some(id)
                {
                    self.mismatch(
                        fin,
                        format!("is in the ring of {id:?} but names another edge"),
                    );
                }
            }
            if let Some(curve) = edge.curve {
                self.live(a.curves, curve, id.into());
            }
        }
        for (id, vertex) in a.vertices.iter() {
            self.live(a.points, vertex.point, id.into());
        }
    }

    /// Stage 2: node-ids are unique.
    fn node_ids(&mut self) {
        let mut seen: BTreeMap<NodeId, EntityRef> = BTreeMap::new();
        for (entity, node_id) in self.body.node_ids() {
            if let Some(first) = seen.insert(node_id, entity) {
                self.fault(
                    FaultCode::DuplicateNodeId,
                    entity,
                    format!("shares node-id {node_id} with {first:?}"),
                );
            }
        }
        let mut noted: BTreeSet<NodeId> = BTreeSet::new();
        for node_id in self.body.notes().node_ids() {
            if seen.contains_key(&node_id) || !noted.insert(node_id) {
                self.body_fault(
                    FaultCode::DuplicateNodeId,
                    format!("an attribute or group shares node-id {node_id}"),
                );
            }
        }
    }

    /// Stage 3: rules that hold for every body kind.
    fn structure(&mut self) {
        let body = self.body;
        if body.region(body.exterior()).solid {
            self.fault(
                FaultCode::ExteriorRegionSolid,
                body.exterior(),
                "the exterior region must be void",
            );
        }
        for (id, shell) in self.a.shells.iter() {
            let filled = !shell.faces.is_empty() || !shell.wire_edges.is_empty();
            if shell.vertex.is_some() && filled {
                self.fault(
                    FaultCode::MalformedShell,
                    id,
                    "an acorn shell has only its one vertex",
                );
            } else if shell.vertex.is_none() && !filled {
                self.fault(FaultCode::MalformedShell, id, "has no face, edge or vertex");
            }
        }
        for (id, loop_) in self.a.loops.iter() {
            let fins = loop_.fins();
            if fins
                .iter()
                .any(|&fin| body.edge(body.fin(fin).edge).ends.is_none())
            {
                if fins.len() != 1 {
                    self.fault(
                        FaultCode::RingEdgeNotAlone,
                        id,
                        "a fin on a ring edge must be its loop's only fin",
                    );
                }
                continue;
            }
            for (i, &fin) in fins.iter().enumerate() {
                let next = fins[(i + 1) % fins.len()];
                if body.fin_vertex(fin) != body.fin_start_vertex(next) {
                    self.fault(
                        FaultCode::LoopNotClosed,
                        id,
                        format!("{fin:?} does not lead to the start of {next:?}"),
                    );
                }
            }
            let mut uses = BTreeSet::new();
            for &fin in fins {
                let fin = body.fin(fin);
                if !uses.insert((fin.edge, fin.sense.is_positive())) {
                    self.fault(
                        FaultCode::LoopRepeatsEdge,
                        id,
                        format!("uses {:?} twice in one direction", fin.edge),
                    );
                }
            }
        }
        let mut wire_uses: BTreeMap<EdgeId, usize> = BTreeMap::new();
        for (_, shell) in self.a.shells.iter() {
            for &edge in &shell.wire_edges {
                *wire_uses.entry(edge).or_default() += 1;
            }
        }
        let mut used_vertices: BTreeSet<VertexId> = BTreeSet::new();
        for (id, edge) in self.a.edges.iter() {
            used_vertices.extend(edge.ends.iter().flatten());
            let listed = wire_uses.get(&id).copied().unwrap_or(0);
            if edge.fins.is_empty() && listed != 1 {
                self.fault(
                    FaultCode::WireEdgeMismatch,
                    id,
                    format!("has no fins and is in {listed} shells"),
                );
            } else if !edge.fins.is_empty() && listed != 0 {
                self.fault(
                    FaultCode::WireEdgeMismatch,
                    id,
                    "has fins but is listed as a wireframe edge",
                );
            }
        }
        used_vertices.extend(self.a.loops.iter().filter_map(|(_, l)| l.isolated_vertex()));
        used_vertices.extend(self.a.shells.iter().filter_map(|(_, s)| s.vertex));
        for id in self.a.vertices.ids() {
            if !used_vertices.contains(&id) {
                self.fault(
                    FaultCode::UnusedVertex,
                    id,
                    "is not used by any edge, isolated loop or acorn shell",
                );
            }
        }
    }

    /// Stage 4: the restrictions on solid, sheet and wire bodies.
    fn body_kind(&mut self) {
        let body = self.body;
        let kind = body.kind();
        if kind == BodyKind::General {
            if body.is_volume_boundary() {
                for (id, edge) in self.a.edges.iter() {
                    for i in 0..edge.fins.len() {
                        let a = body.fin(edge.fins[i]);
                        let b = body.fin(edge.fins[(i + 1) % edge.fins.len()]);
                        let side = if a.sense.is_positive() {
                            Side::Front
                        } else {
                            Side::Back
                        };
                        let region = |fin: &Fin| {
                            body.shell(body.face(body.loop_(fin.loop_id).face).shell(side))
                                .region
                        };
                        if a.sense == b.sense || region(a) != region(b) {
                            self.fault(
                                FaultCode::RadialRegionMismatch,
                                id,
                                "adjacent uses do not bound one region",
                            );
                        }
                    }
                }
                for id in self.a.shells.ids() {
                    self.shell_shape(id);
                }
            }
            return;
        }
        let solid_regions = self.a.regions.iter().filter(|(_, r)| r.solid).count();
        let has_wireframe = self
            .a
            .shells
            .iter()
            .any(|(_, s)| !s.wire_edges.is_empty() || s.vertex.is_some());
        match kind {
            BodyKind::Solid => {
                if solid_regions == 0 {
                    self.body_fault(FaultCode::WrongRegions, "a solid body needs a solid region");
                }
            }
            BodyKind::Sheet | BodyKind::Wire => {
                if solid_regions != 0 {
                    self.body_fault(
                        FaultCode::WrongRegions,
                        "a sheet or wire body has only void regions",
                    );
                }
                if kind == BodyKind::Wire && self.a.regions.len() != 1 {
                    self.body_fault(FaultCode::WrongRegions, "a wire body has a single region");
                }
            }
            BodyKind::General => {}
        }
        if kind == BodyKind::Wire {
            if self.a.faces.len() != 0 {
                self.body_fault(FaultCode::WrongDimension, "a wire body has no faces");
            }
            let mut ends: BTreeMap<VertexId, usize> = BTreeMap::new();
            for (_, edge) in self.a.edges.iter() {
                for &vertex in edge.ends.iter().flatten() {
                    *ends.entry(vertex).or_default() += 1;
                }
            }
            for (vertex, uses) in ends {
                if uses > 2 {
                    self.fault(
                        FaultCode::VertexNotManifold,
                        vertex,
                        format!("is the end of {uses} edge ends"),
                    );
                }
            }
            return;
        }
        if self.a.faces.len() == 0 {
            self.body_fault(
                FaultCode::WrongDimension,
                "a solid or sheet body needs a face",
            );
        }
        if has_wireframe {
            self.body_fault(
                FaultCode::WrongDimension,
                "a solid or sheet body has no wireframe edges or acorn vertices",
            );
        }
        for (id, edge) in self.a.edges.iter() {
            let senses: Vec<Sense> = edge.fins.iter().map(|&fin| body.fin(fin).sense).collect();
            let opposed = senses.len() == 2 && senses[0] != senses[1];
            let ok = opposed || (kind == BodyKind::Sheet && senses.len() == 1);
            if !ok && !senses.is_empty() {
                let wanted = if kind == BodyKind::Solid {
                    "two fins of opposite sense"
                } else {
                    "one fin, or two of opposite sense"
                };
                self.fault(
                    FaultCode::EdgeNotManifold,
                    id,
                    format!("has {} fins and needs {wanted}", senses.len()),
                );
            }
        }
        for (id, face) in self.a.faces.iter() {
            let solid = |side: Side| body.region(body.shell(face.shell(side)).region).solid;
            let ok = match kind {
                BodyKind::Solid => solid(Side::Back) && !solid(Side::Front),
                _ => !solid(Side::Back) && !solid(Side::Front),
            };
            if !ok {
                let wanted = if kind == BodyKind::Solid {
                    "solid behind it and void in front"
                } else {
                    "void on both sides"
                };
                self.fault(FaultCode::WrongFaceSides, id, format!("needs {wanted}"));
            }
        }
        for id in self.a.shells.ids() {
            self.shell_shape(id);
        }
        self.vertex_fans();
    }

    /// Connectivity of a shell and, in a solid body, the Euler–Poincaré formula.
    fn shell_shape(&mut self, shell_id: ShellId) {
        let body = self.body;
        let faces: BTreeSet<FaceId> = body.shell(shell_id).faces.iter().map(|u| u.face).collect();
        if faces.is_empty() {
            return;
        }
        // Group the faces that share an edge or a vertex.
        let mut groups: Groups = Groups::default();
        let (mut edges, mut vertices, mut loops) = (BTreeSet::new(), BTreeSet::new(), 0_i64);
        for &face in &faces {
            groups.add(Element::Face(face));
            for &loop_id in &body.face(face).loops {
                loops += 1;
                let loop_ = body.loop_(loop_id);
                if let Some(vertex) = loop_.isolated_vertex() {
                    vertices.insert(vertex);
                    groups.join(Element::Face(face), Element::Vertex(vertex));
                }
                for &fin in loop_.fins() {
                    let edge = body.fin(fin).edge;
                    edges.insert(edge);
                    groups.join(Element::Face(face), Element::Edge(edge));
                    for &vertex in body.edge(edge).ends.iter().flatten() {
                        vertices.insert(vertex);
                        groups.join(Element::Edge(edge), Element::Vertex(vertex));
                    }
                }
            }
        }
        let components = groups.count();
        if components != 1 {
            self.fault(
                FaultCode::ShellNotConnected,
                shell_id,
                format!("its faces fall into {components} separate groups"),
            );
            return;
        }
        if body.kind() != BodyKind::Solid {
            return;
        }
        // V − E + F − (L − F) = 2 − 2G for a closed surface of genus G whose
        // faces are discs with holes. A ring edge has no vertex, so each
        // counts as a vertex too. A face with handles of its own (a whole
        // torus, say) adds twice its genus to the left side, but G is at
        // least the sum of the faces' genera, so the value still cannot
        // exceed 2 and the test below cannot reject a valid shell.
        let rings = edges
            .iter()
            .filter(|&&edge| body.edge(edge).ends.is_none())
            .count() as i64;
        let (v, e, f) = (
            vertices.len() as i64,
            edges.len() as i64,
            faces.len() as i64,
        );
        let characteristic = v + rings - e + 2 * f - loops;
        if characteristic > 2 || characteristic % 2 != 0 {
            self.fault(
                FaultCode::EulerPoincare,
                shell_id,
                format!("V + rings − E + 2F − L = {characteristic} (V {v}, rings {rings}, E {e}, F {f}, L {loops}), which no closed surface has"),
            );
        }
    }

    /// Stage 5: geometry is well formed and lies where the topology says.
    fn geometry(&mut self) {
        let body = self.body;
        let size_box = Aabb::size_box(body.res_size());
        for (id, point) in self.a.points.iter() {
            if !(point.position.is_finite() && size_box.contains(point.position, body.res_linear()))
            {
                self.fault(
                    FaultCode::OutsideSizeBox,
                    id,
                    "is not finite or is outside the size box",
                );
            }
        }
        for (id, curve) in self.a.curves.iter() {
            if let Some(Err(e)) = curve.def.as_basic().map(|c| c.validate()) {
                self.fault(FaultCode::BadGeometry, id, e.to_string());
            }
        }
        for (id, surface) in self.a.surfaces.iter() {
            if let Some(Err(e)) = surface.def.as_basic().map(|s| s.validate()) {
                self.fault(FaultCode::BadGeometry, id, e.to_string());
            }
        }
        if self.faults.iter().any(|f| f.code == FaultCode::BadGeometry) {
            return;
        }
        let needs_geometry = body.kind() != BodyKind::General;
        for (id, face) in self.a.faces.iter() {
            if face.surface.is_none() && needs_geometry {
                self.fault(FaultCode::MissingGeometry, id, "has no surface");
            }
        }
        for (id, edge) in self.a.edges.iter() {
            let fin_curves = edge
                .fins
                .iter()
                .filter(|&&fin| body.fin(fin).curve.is_some())
                .count();
            match (edge.tolerance, edge.curve) {
                (Some(_), Some(_)) => self.fault(
                    FaultCode::ToleranceMismatch,
                    id,
                    "is tolerant but has a curve of its own",
                ),
                (Some(_), None) if fin_curves != edge.fins.len() => self.fault(
                    FaultCode::ToleranceMismatch,
                    id,
                    "is tolerant but has a fin with no curve",
                ),
                (None, _) if fin_curves != 0 => self.fault(
                    FaultCode::ToleranceMismatch,
                    id,
                    "is accurate but has a fin with a curve",
                ),
                (None, None) if needs_geometry => self.fault(
                    FaultCode::MissingGeometry,
                    id,
                    "has neither a curve nor a tolerance",
                ),
                _ => {}
            }
        }
        for id in self.a.edges.ids() {
            self.edge_geometry(id);
        }
        for id in self.a.faces.ids() {
            self.loop_orientation(id);
        }
    }

    /// The vertices of an edge lie on its curve, and the curve lies on the
    /// surfaces of the edge's faces. For a tolerant edge the curve is that
    /// of its first fin and the edge's tolerance is allowed for, and every
    /// fin's curve is checked against its own face, the other fins and the
    /// vertices.
    fn edge_geometry(&mut self, id: EdgeId) {
        let body = self.body;
        let Some((curve, _)) = body.edge_curve(id) else {
            return;
        };
        for &vertex in body.edge(id).ends.iter().flatten() {
            let distance = curve.distance_to(body.position(vertex));
            let allowed = body.vertex_tolerance(vertex) + body.edge_tolerance(id);
            if distance.is_nan() || distance > allowed {
                self.fault(
                    FaultCode::VertexOffCurve,
                    vertex,
                    format!("is {distance:e} from the curve of {id:?}, more than {allowed:e}"),
                );
            }
        }
        let Some(interval) = body.edge_interval(id) else {
            return;
        };
        if !(interval.start.is_finite() && interval.end.is_finite()) {
            return;
        }
        let samples = edge_samples(curve, interval.start, interval.end);
        for face in body.faces_of_edge(id) {
            let Some(surface) = body
                .face(face)
                .surface
                .and_then(|s| body.surface(s).def.as_basic())
            else {
                continue;
            };
            let distance = carrier_distance(curve, surface, body.res_linear());
            let worst = samples.iter().map(|&t| distance(t)).fold(0.0, f64::max);
            if worst.is_nan() || worst > body.res_linear().max(body.edge_tolerance(id)) {
                self.fault(
                    FaultCode::EdgeOffSurface,
                    id,
                    format!("is up to {worst:e} from the surface of {face:?}"),
                );
            }
        }
        if body.edge(id).tolerance.is_some() {
            self.fin_geometry(id, curve);
        }
    }

    /// The curve of each fin of a tolerant edge lies in the surface of the
    /// fin's face, stays within the edge's tolerance of the curve that
    /// stands for the edge, and ends within tolerance of the vertices.
    fn fin_geometry(&mut self, id: EdgeId, reference: &Curve) {
        let body = self.body;
        let tolerance = body.edge_tolerance(id);
        for &fin in &body.edge(id).fins {
            let (Some((curve, _)), Some(interval)) = (body.fin_curve(fin), body.fin_interval(fin))
            else {
                continue;
            };
            if !(interval.start.is_finite() && interval.end.is_finite()) {
                continue;
            }
            let held = body.fin(fin);
            let ends = body.edge(id).ends.map(|[start, end]| {
                if held.sense.is_positive() {
                    [(start, interval.start), (end, interval.end)]
                } else {
                    [(end, interval.start), (start, interval.end)]
                }
            });
            for (vertex, t) in ends.into_iter().flatten() {
                let distance = curve.point(t).distance(body.position(vertex));
                let allowed = body.vertex_tolerance(vertex) + body.res_linear();
                if distance.is_nan() || distance > allowed {
                    self.fault(
                        FaultCode::VertexOffCurve,
                        vertex,
                        format!(
                            "is {distance:e} from the end of the curve of {fin:?}, more than {allowed:e}"
                        ),
                    );
                }
            }
            let samples = edge_samples(curve, interval.start, interval.end);
            let face = body.loop_(held.loop_id).face;
            let surface = (body.face(face).surface).and_then(|s| body.surface(s).def.as_basic());
            if let Some(surface) = surface {
                let distance = carrier_distance(curve, surface, body.res_linear());
                let worst = (samples.iter()).map(|&t| distance(t)).fold(0.0, f64::max);
                if worst.is_nan() || worst > body.res_linear() {
                    self.fault(
                        FaultCode::EdgeOffSurface,
                        id,
                        format!(
                            "has a curve on {fin:?} up to {worst:e} from the surface of {face:?}"
                        ),
                    );
                }
            }
            let apart = (samples.iter())
                .map(|&t| reference.distance_to(curve.point(t)))
                .fold(0.0, f64::max);
            if apart.is_nan() || apart > tolerance + body.res_linear() {
                self.fault(
                    FaultCode::ToleranceMismatch,
                    id,
                    format!(
                        "has curves on its fins up to {apart:e} apart, more than its tolerance {tolerance:e}"
                    ),
                );
            }
        }
    }

    /// The loops of a face bound one region of its surface that lies on
    /// their left seen from the front: outer loops run anticlockwise, holes
    /// clockwise, and loops that run round a cylinder or cone come in pairs
    /// with the face between them.
    fn loop_orientation(&mut self, id: FaceId) {
        let Some((_, outline)) = self.body.face_chart(id, f64::INFINITY, OUTLINE_ANGLE) else {
            return;
        };
        match outline.validate() {
            Ok(()) => {}
            Err(OutlineFault::Unbounded) => self.fault(
                FaultCode::LoopOrientation,
                id,
                "its loops do not keep the face on their left",
            ),
            Err(OutlineFault::Inconsistent(loop_id)) => self.fault(
                FaultCode::LoopOrientation,
                id,
                format!("{loop_id:?} does not bound the region its other loops bound"),
            ),
        }
    }

    /// In a solid or sheet body the faces at a vertex form one fan: going
    /// round the vertex from face to face across edges visits all of them.
    fn vertex_fans(&mut self) {
        let body = self.body;
        // Each corner of a face at a vertex joins two edge ends there.
        let mut groups: BTreeMap<VertexId, Groups<Corner>> = BTreeMap::new();
        for (loop_id, loop_) in self.a.loops.iter() {
            if let Some(vertex) = loop_.isolated_vertex() {
                groups
                    .entry(vertex)
                    .or_default()
                    .add(Corner::Alone(loop_id));
            }
            let fins = loop_.fins();
            for (i, &arriving) in fins.iter().enumerate() {
                let leaving = fins[(i + 1) % fins.len()];
                let Some(vertex) = body.fin_vertex(arriving) else {
                    continue;
                };
                let end = |fin: FinId, arrives: bool| {
                    let fin = body.fin(fin);
                    // A fin along its edge arrives at the edge's end and leaves from its start.
                    Corner::EdgeEnd(fin.edge, fin.sense.is_positive() == arrives)
                };
                groups
                    .entry(vertex)
                    .or_default()
                    .join(end(arriving, true), end(leaving, false));
            }
        }
        for (vertex, mut fans) in groups {
            let count = fans.count();
            if count > 1 {
                self.fault(
                    FaultCode::VertexNotManifold,
                    vertex,
                    format!("its faces form {count} separate fans"),
                );
            }
        }
    }
}

/// An edge end at a vertex (`true` for the end of the edge, `false` for its
/// start), or a loop that is the vertex alone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Corner {
    EdgeEnd(EdgeId, bool),
    Alone(LoopId),
}

/// The greatest turn between neighbouring chords when a loop is sampled to
/// test its orientation.
const OUTLINE_ANGLE: f64 = std::f64::consts::PI / 12.0;
/// Points sampled along an edge to test that it lies on a surface.
const EDGE_SAMPLES: usize = 8;

fn count<T: PartialEq>(items: &[T], item: &T) -> usize {
    items.iter().filter(|&x| x == item).count()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Element {
    Face(FaceId),
    Edge(EdgeId),
    Vertex(VertexId),
}

/// Disjoint sets of things that touch one another.
struct Groups<T = Element> {
    index: BTreeMap<T, usize>,
    parent: Vec<usize>,
}

impl<T> Default for Groups<T> {
    fn default() -> Self {
        Groups {
            index: BTreeMap::new(),
            parent: Vec::new(),
        }
    }
}

impl<T: Ord> Groups<T> {
    fn add(&mut self, element: T) -> usize {
        let next = self.parent.len();
        let slot = *self.index.entry(element).or_insert(next);
        if slot == next {
            self.parent.push(next);
        }
        slot
    }

    fn root(&mut self, mut slot: usize) -> usize {
        while self.parent[slot] != slot {
            self.parent[slot] = self.parent[self.parent[slot]];
            slot = self.parent[slot];
        }
        slot
    }

    fn join(&mut self, a: T, b: T) {
        let (a, b) = (self.add(a), self.add(b));
        let (a, b) = (self.root(a), self.root(b));
        self.parent[a] = b;
    }

    fn count(&mut self) -> usize {
        (0..self.parent.len())
            .filter(|&slot| self.root(slot) == slot)
            .count()
    }
}

/// Parameters along an edge at which to test that it lies on its faces:
/// evenly spread, and for a B-curve also at every knot the edge reaches
/// and at points inside every knot span, however short the span, since
/// each span is a curve of its own.
fn edge_samples(curve: &Curve, start: f64, end: f64) -> Vec<f64> {
    let (low, high) = (start.min(end), start.max(end));
    let mut samples: Vec<f64> = (0..=EDGE_SAMPLES)
        .map(|i| low + (high - low) * i as f64 / EDGE_SAMPLES as f64)
        .collect();
    // The B-curve whose knots divide the curve's parameter, if there is one.
    if let Some(nurbs) = curve.spline() {
        // An edge on a periodic curve may run on past the seam.
        let mut breaks = vec![low];
        breaks.extend(curve.breaks_within(low, high));
        breaks.push(high);
        let inside = nurbs.degree() + 1;
        for pair in breaks.windows(2) {
            samples.push(pair[0]);
            samples.extend(
                (0..inside)
                    .map(|i| pair[0] + (pair[1] - pair[0]) * (i as f64 + 0.5) / inside as f64),
            );
        }
    }
    samples
}

// Recognise a native chart within roundoff, but measure its actual residual.
// Independent affine transforms of rational curve/surface nets can differ by
// rounding. Inverting the 3D point may instead choose a distant local branch.
fn carrier_distance<'a>(
    mut curve: &'a Curve,
    surface: &'a Surface,
    tolerance: f64,
) -> impl Fn(f64) -> f64 + 'a {
    while let Curve::Trimmed(trim) = curve {
        curve = trim.basis();
    }
    let exact = matches!(curve, Curve::Sp(sp) if sp.surface() == surface);
    let chart = match (curve, surface) {
        (Curve::Nurbs(c), Surface::Nurbs(s)) => s.boundary_isocurve(c, tolerance * 0.1),
        _ => None,
    };
    move |t| {
        if exact {
            0.
        } else if let Some((along, at)) = chart {
            let (u, v) = if along { (t, at) } else { (at, t) };
            curve.point(t).distance(surface.point(u, v))
        } else {
            surface.distance_to(curve.point(t))
        }
    }
}
