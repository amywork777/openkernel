//! Euler operators: local changes to topology that keep a body consistent.
//!
//! Each operator adds or removes a small, fixed set of entities and leaves
//! every loop closed and every back-reference in step. They change topology
//! only. New edges and faces come without curves or surfaces of their own
//! (a face made by splitting keeps the surface of the face it came from),
//! and the caller attaches geometry afterwards.
//!
//! The operators follow the classical set described by Mäntylä, adapted to
//! the entities of the XT reference: ring edges without vertices, loops of a
//! single vertex, and faces without loops.

use crate::body::Body;
use crate::entity::*;
use openkernel_math::Point3;
use std::fmt;

/// Why an Euler operator was refused. The body is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EulerError {
    /// The two fins must be in the same loop.
    DifferentLoops,
    /// The two fins must be in different loops of the same face.
    NotTwoLoopsOfOneFace,
    /// The operation needs a fin on an edge with vertices, not a ring edge.
    RingEdge,
    /// The loop is not an isolated (single vertex) loop.
    NotAnIsolatedLoop,
    /// An isolated loop has no fin to start from: pass `None`.
    IsolatedLoopHasNoFins,
    /// The fin is not in the loop given.
    FinNotInLoop,
    /// The edge is not a spur: an edge whose two fins follow one another in
    /// one loop and whose far vertex nothing else uses.
    NotASpur,
    /// The edge does not separate two different faces with one fin on each.
    NotBetweenTwoFaces,
    /// The edge does not have exactly two fins in one loop.
    NotWithinOneLoop,
    /// The vertex does not join exactly two edge ends that can be merged:
    /// two edges meeting head to tail with matching fins, or the two ends of
    /// one closed edge.
    NotMergeable,
    /// The face must have the same shells on both operands.
    DifferentShells,
}

impl fmt::Display for EulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EulerError::DifferentLoops => "the two fins must be in the same loop",
            EulerError::NotTwoLoopsOfOneFace => {
                "the two fins must be in different loops of one face"
            }
            EulerError::RingEdge => "a ring edge has no vertex to work from",
            EulerError::NotAnIsolatedLoop => "the loop is not an isolated loop",
            EulerError::IsolatedLoopHasNoFins => "an isolated loop has no fins",
            EulerError::FinNotInLoop => "the fin is not in the loop",
            EulerError::NotASpur => "the edge is not a spur",
            EulerError::NotBetweenTwoFaces => "the edge does not separate two faces",
            EulerError::NotWithinOneLoop => "the edge does not have two fins in one loop",
            EulerError::NotMergeable => "the vertex does not join two mergeable edge ends",
            EulerError::DifferentShells => "the faces are not between the same shells",
        })
    }
}

impl std::error::Error for EulerError {}

type Result<T> = std::result::Result<T, EulerError>;

/// The ring `ring` rotated to start just after position `i`, so that the
/// item at `i` comes last.
fn rotated_after<T: Copy>(ring: &[T], i: usize) -> Vec<T> {
    ring[i + 1..].iter().chain(&ring[..=i]).copied().collect()
}

impl Body {
    fn ring(&self, loop_id: LoopId) -> Vec<FinId> {
        self.loop_(loop_id).fins().to_vec()
    }

    fn set_ring(&mut self, loop_id: LoopId, ring: Vec<FinId>) {
        for &fin in &ring {
            self.fin_mut(fin).loop_id = loop_id;
        }
        self.loop_mut(loop_id).boundary = LoopBoundary::Fins(ring);
    }

    fn position_in_ring(&self, fin: FinId) -> (LoopId, usize) {
        let loop_id = self.fin(fin).loop_id;
        let at = self
            .loop_(loop_id)
            .fins()
            .iter()
            .position(|&f| f == fin)
            .expect("a fin is in its loop's ring");
        (loop_id, at)
    }

    fn new_vertex_at(&mut self, position: Point3) -> VertexId {
        let point = self.add_point(position);
        self.add_vertex(point)
    }

    /// Adds an edge and both its fins for a loop: the positive fin first.
    fn new_edge_with_fins(
        &mut self,
        loop_id: LoopId,
        from: VertexId,
        to: VertexId,
    ) -> (EdgeId, FinId, FinId) {
        let edge = self.add_edge(Some([from, to]), None);
        let forward = self.new_fin(loop_id, edge, Sense::Positive);
        let backward = self.new_fin(loop_id, edge, Sense::Negative);
        self.edge_mut(edge).fins = vec![forward, backward];
        (edge, forward, backward)
    }

    /// Makes an edge and a vertex: grows a spur edge from a vertex of a loop
    /// to a new vertex at `position` (MEV).
    ///
    /// For a loop of fins, `after` is the fin that leads to the vertex the
    /// spur grows from. For an isolated loop pass `None`: the spur grows from
    /// its vertex and the loop becomes the two fins of the new edge.
    ///
    /// The new edge runs from the existing vertex to the new one.
    pub fn make_edge_vertex(
        &mut self,
        loop_id: LoopId,
        after: Option<FinId>,
        position: Point3,
    ) -> Result<(EdgeId, VertexId)> {
        match (self.loop_(loop_id).isolated_vertex(), after) {
            (Some(_), Some(_)) => Err(EulerError::IsolatedLoopHasNoFins),
            (None, None) => Err(EulerError::NotAnIsolatedLoop),
            (Some(from), None) => {
                let to = self.new_vertex_at(position);
                let (edge, forward, backward) = self.new_edge_with_fins(loop_id, from, to);
                self.set_ring(loop_id, vec![forward, backward]);
                Ok((edge, to))
            }
            (None, Some(after)) => {
                let (owner, at) = self.position_in_ring(after);
                if owner != loop_id {
                    return Err(EulerError::FinNotInLoop);
                }
                let from = self.fin_vertex(after).ok_or(EulerError::RingEdge)?;
                let to = self.new_vertex_at(position);
                let (edge, forward, backward) = self.new_edge_with_fins(loop_id, from, to);
                let mut ring = self.ring(loop_id);
                ring.splice(at + 1..at + 1, [forward, backward]);
                self.set_ring(loop_id, ring);
                Ok((edge, to))
            }
        }
    }

    /// Kills an edge and a vertex: removes a spur edge and the vertex at its
    /// tip (KEV), the inverse of [`Body::make_edge_vertex`].
    ///
    /// A loop left with no fins becomes an isolated loop at the spur's root.
    pub fn kill_edge_vertex(&mut self, edge: EdgeId) -> Result<()> {
        let (fins, ends) = (self.edge(edge).fins.clone(), self.edge(edge).ends);
        let (&[a, b], Some([start, end])) = (&fins[..], ends) else {
            return Err(EulerError::NotASpur);
        };
        let (loop_a, at_a) = self.position_in_ring(a);
        let (loop_b, at_b) = self.position_in_ring(b);
        let ring = self.ring(loop_a);
        if loop_a != loop_b || start == end {
            return Err(EulerError::NotASpur);
        }
        // The fin that runs out to the tip is followed at once by the one that runs back.
        let (out, back) = if (at_a + 1) % ring.len() == at_b {
            (a, b)
        } else {
            (b, a)
        };
        let (_, at_out) = self.position_in_ring(out);
        if ring[(at_out + 1) % ring.len()] != back {
            return Err(EulerError::NotASpur);
        }
        let tip = self.fin_vertex(out).expect("the edge has vertices");
        let root = if tip == end { start } else { end };
        let tip_in_use = self.edges_at(tip).iter().any(|&e| e != edge)
            || self
                .loops()
                .any(|l| self.loop_(l).isolated_vertex() == Some(tip))
            || self.shells().any(|s| self.shell(s).vertex == Some(tip));
        if tip_in_use {
            return Err(EulerError::NotASpur);
        }
        self.delete_fin(out);
        self.delete_fin(back);
        self.delete_edge(edge);
        self.delete_vertex(tip);
        if self.loop_(loop_a).fins().is_empty() {
            self.loop_mut(loop_a).boundary = LoopBoundary::Vertex(root);
        }
        Ok(())
    }

    /// Splits an edge with a new vertex at `position`.
    ///
    /// An edge with vertices becomes two: the original keeps its start and
    /// now ends at the new vertex, and a new edge runs from the new vertex
    /// to the old end, on the same curve and with matching fins. A ring edge
    /// gains the vertex as both its ends and no new edge is made.
    ///
    /// Returns the new vertex and the new edge, if one was made.
    pub fn split_edge(&mut self, edge: EdgeId, position: Point3) -> (VertexId, Option<EdgeId>) {
        let vertex = self.new_vertex_at(position);
        let old = self.edge(edge).clone();
        let Some([start, end]) = old.ends else {
            self.edge_mut(edge).ends = Some([vertex, vertex]);
            return (vertex, None);
        };
        self.edge_mut(edge).ends = Some([start, vertex]);
        let second = self.add_edge(Some([vertex, end]), old.curve);
        self.edge_mut(second).tolerance = old.tolerance;
        let mut second_fins = Vec::with_capacity(old.fins.len());
        for &fin in &old.fins {
            let sense = self.fin(fin).sense;
            let (loop_id, at) = self.position_in_ring(fin);
            let twin = self.new_fin(loop_id, second, sense);
            // A positive fin runs start → vertex → end, so the new half
            // follows it. A negative fin runs the other way, so it precedes.
            let mut ring = self.ring(loop_id);
            ring.insert(if sense.is_positive() { at + 1 } else { at }, twin);
            self.set_ring(loop_id, ring);
            self.split_notes(fin.into(), twin.into());
            second_fins.push(twin);
        }
        self.edge_mut(second).fins = second_fins;
        self.split_notes(edge.into(), second.into());
        let holders: Vec<ShellId> = self
            .shells()
            .filter(|&s| self.shell(s).wire_edges.contains(&edge))
            .collect();
        for shell in holders {
            self.add_wire_edge(shell, second);
        }
        (vertex, Some(second))
    }

    /// Removes a vertex that only joins two edge ends, merging them: the
    /// inverse of [`Body::split_edge`].
    ///
    /// The vertex must be the end of one edge and the start of another whose
    /// fins match pairwise, or both ends of one closed edge, which becomes a
    /// ring edge. The first edge survives and keeps its curve.
    pub fn join_edges(&mut self, vertex: VertexId) -> Result<()> {
        let isolated = self
            .loops()
            .any(|l| self.loop_(l).isolated_vertex() == Some(vertex));
        let at = self.edges_at(vertex);
        if isolated {
            return Err(EulerError::NotMergeable);
        }
        if let [closed] = at[..] {
            if self.edge(closed).ends != Some([vertex, vertex]) {
                return Err(EulerError::NotMergeable);
            }
            self.edge_mut(closed).ends = None;
            self.delete_vertex(vertex);
            return Ok(());
        }
        let [a, b] = at[..] else {
            return Err(EulerError::NotMergeable);
        };
        let (first, second) = match (self.edge(a).ends, self.edge(b).ends) {
            (Some([_, e]), Some([s, _])) if e == vertex && s == vertex => (a, b),
            (Some([s, _]), Some([_, e])) if e == vertex && s == vertex => (b, a),
            _ => return Err(EulerError::NotMergeable),
        };
        let [start, _] = self.edge(first).ends.expect("checked above");
        let [_, end] = self.edge(second).ends.expect("checked above");
        if start == vertex || end == vertex {
            return Err(EulerError::NotMergeable);
        }
        // Every fin of the first edge must be next to a fin of the second in its loop.
        let mut twins = Vec::new();
        for &fin in &self.edge(first).fins {
            let (loop_id, at) = self.position_in_ring(fin);
            let ring = self.loop_(loop_id).fins();
            let positive = self.fin(fin).sense.is_positive();
            let twin = ring[if positive {
                (at + 1) % ring.len()
            } else {
                (at + ring.len() - 1) % ring.len()
            }];
            if self.fin(twin).edge != second
                || self.fin(twin).sense != self.fin(fin).sense
                || twins.contains(&twin)
            {
                return Err(EulerError::NotMergeable);
            }
            twins.push(twin);
        }
        if twins.len() != self.edge(second).fins.len() {
            return Err(EulerError::NotMergeable);
        }
        for (fin, twin) in self.edge(first).fins.clone().into_iter().zip(twins) {
            self.merge_notes(fin.into(), twin.into());
            self.delete_fin(twin);
        }
        self.merge_notes(first.into(), second.into());
        self.delete_edge(second);
        self.edge_mut(first).ends = Some([start, end]);
        self.delete_vertex(vertex);
        Ok(())
    }

    /// Turns an edge round: its start becomes its end, and each fin runs
    /// against it where it ran with it. Nothing moves, and every loop runs
    /// as it did.
    pub fn reverse_edge(&mut self, edge: EdgeId) {
        let held = self.edge(edge).clone();
        for &fin in &held.fins {
            let sense = self.fin(fin).sense;
            self.fin_mut(fin).sense = sense.flipped();
        }
        if let Some(curve) = held.curve {
            // The curve may be shared, so the edge gets its own, reversed.
            let entity = self.curve(curve);
            let (def, sense) = (entity.def.clone(), entity.sense.flipped());
            let turned = self.add_curve(def, sense);
            self.edge_mut(edge).curve = Some(turned);
            self.discard_if_unused(curve);
        }
        let turned = self.edge_mut(edge);
        turned.ends = held.ends.map(|[start, end]| [end, start]);
        // Clockwise about the edge is anticlockwise about its reverse.
        turned.fins.reverse();
    }

    /// Makes an edge and a face: joins two vertices of one loop with a new
    /// edge, which splits the loop in two and its face in two (MEF).
    ///
    /// The new edge runs from the vertex `from` leads to, to the vertex `to`
    /// leads to. The fins after `from` up to and including `to` move to a
    /// loop on a new face, closed by the new edge's negative fin. The rest
    /// stay on the old face, closed by its positive fin. With `from == to`
    /// the new edge is a closed edge at that vertex, bounding an empty new
    /// face.
    ///
    /// The new face lies between the same shells as the old one and shares
    /// its surface and sense. Other loops of the old face stay on it; use
    /// [`Body::move_loop`] for any that belong to the new face.
    pub fn make_edge_face(&mut self, from: FinId, to: FinId) -> Result<(EdgeId, FaceId)> {
        let (loop_id, at_from) = self.position_in_ring(from);
        let (other, at_to) = self.position_in_ring(to);
        if loop_id != other {
            return Err(EulerError::DifferentLoops);
        }
        let start = self.fin_vertex(from).ok_or(EulerError::RingEdge)?;
        let end = self.fin_vertex(to).ok_or(EulerError::RingEdge)?;
        let ring = self.ring(loop_id);
        let n = ring.len();
        // Walk from just after `from` up to and including `to`.
        let moved_count = (at_to + n - at_from) % n;
        let after_from = rotated_after(&ring, at_from);
        let (moved, kept) = after_from.split_at(moved_count);

        let old_face = self.loop_(loop_id).face;
        let face = self.face(old_face).clone();
        let new_face = self.add_face(face.surface, face.sense, face.front_shell, face.back_shell);
        let (edge, forward, backward) = self.new_edge_with_fins(loop_id, start, end);
        let mut kept = kept.to_vec();
        kept.push(forward);
        self.set_ring(loop_id, kept);
        let mut moved = moved.to_vec();
        moved.push(backward);
        let new_loop = self.new_loop(new_face, LoopBoundary::Fins(Vec::new()));
        self.set_ring(new_loop, moved);
        self.split_notes(old_face.into(), new_face.into());
        self.split_notes(loop_id.into(), new_loop.into());
        Ok((edge, new_face))
    }

    /// Kills an edge and a face: removes an edge that separates two faces
    /// and merges them (KEF), the inverse of [`Body::make_edge_face`].
    ///
    /// The face of the edge's positive fin survives and takes over the other
    /// face's remaining loops. A ring edge between two faces is removed with
    /// both its loops. Returns the surviving face.
    pub fn kill_edge_face(&mut self, edge: EdgeId) -> Result<FaceId> {
        let &[a, b] = &self.edge(edge).fins[..] else {
            return Err(EulerError::NotBetweenTwoFaces);
        };
        let (keep, lose) = if self.fin(a).sense.is_positive() {
            (a, b)
        } else {
            (b, a)
        };
        let (keep_loop, at_keep) = self.position_in_ring(keep);
        let (lose_loop, at_lose) = self.position_in_ring(lose);
        let (survivor, dying) = (self.loop_(keep_loop).face, self.loop_(lose_loop).face);
        if survivor == dying || keep_loop == lose_loop {
            return Err(EulerError::NotBetweenTwoFaces);
        }
        let (f, g) = (self.face(survivor), self.face(dying));
        if (f.front_shell, f.back_shell) != (g.front_shell, g.back_shell) {
            return Err(EulerError::DifferentShells);
        }
        // The dying loop, opened at the dying fin, replaces the kept fin.
        let mut graft = rotated_after(&self.ring(lose_loop), at_lose);
        graft.pop();
        let mut ring = self.ring(keep_loop);
        ring.splice(at_keep..=at_keep, graft);
        self.delete_fin(keep);
        self.delete_fin(lose);
        self.loop_mut(lose_loop).boundary = LoopBoundary::Fins(Vec::new());
        self.merge_notes(keep_loop.into(), lose_loop.into());
        self.delete_loop(lose_loop);
        if ring.is_empty() {
            self.loop_mut(keep_loop).boundary = LoopBoundary::Fins(Vec::new());
            self.delete_loop(keep_loop);
        } else {
            self.set_ring(keep_loop, ring);
        }
        self.delete_edge(edge);
        for loop_id in self.face(dying).loops.clone() {
            self.move_loop(loop_id, survivor)?;
        }
        self.merge_notes(survivor.into(), dying.into());
        self.delete_face(dying);
        Ok(survivor)
    }

    /// Makes an edge and kills a loop: joins two loops of one face with a
    /// new edge, leaving one loop (MEKL, also called MEKR).
    ///
    /// The new edge runs from the vertex `from` leads to, to the vertex `to`
    /// leads to. The loop of `from` survives.
    pub fn make_edge_kill_loop(&mut self, from: FinId, to: FinId) -> Result<EdgeId> {
        let (keep_loop, at_from) = self.position_in_ring(from);
        let (lose_loop, at_to) = self.position_in_ring(to);
        if keep_loop == lose_loop || self.loop_(keep_loop).face != self.loop_(lose_loop).face {
            return Err(EulerError::NotTwoLoopsOfOneFace);
        }
        let start = self.fin_vertex(from).ok_or(EulerError::RingEdge)?;
        let end = self.fin_vertex(to).ok_or(EulerError::RingEdge)?;
        let (edge, forward, backward) = self.new_edge_with_fins(keep_loop, start, end);
        // Out along the new edge, all the way round the other loop, and back.
        let mut bridge = vec![forward];
        bridge.extend(rotated_after(&self.ring(lose_loop), at_to));
        bridge.push(backward);
        let mut ring = self.ring(keep_loop);
        ring.splice(at_from + 1..at_from + 1, bridge);
        self.loop_mut(lose_loop).boundary = LoopBoundary::Fins(Vec::new());
        self.merge_notes(keep_loop.into(), lose_loop.into());
        self.delete_loop(lose_loop);
        self.set_ring(keep_loop, ring);
        Ok(edge)
    }

    /// Joins an isolated loop of a face to another of its loops with a new
    /// edge from the vertex `from` leads to, to the isolated vertex. The
    /// isolated loop is removed.
    pub fn make_edge_kill_isolated_loop(
        &mut self,
        from: FinId,
        isolated: LoopId,
    ) -> Result<EdgeId> {
        let (keep_loop, at_from) = self.position_in_ring(from);
        let end = self
            .loop_(isolated)
            .isolated_vertex()
            .ok_or(EulerError::NotAnIsolatedLoop)?;
        if self.loop_(keep_loop).face != self.loop_(isolated).face {
            return Err(EulerError::NotTwoLoopsOfOneFace);
        }
        let start = self.fin_vertex(from).ok_or(EulerError::RingEdge)?;
        let (edge, forward, backward) = self.new_edge_with_fins(keep_loop, start, end);
        let mut ring = self.ring(keep_loop);
        ring.splice(at_from + 1..at_from + 1, [forward, backward]);
        self.merge_notes(keep_loop.into(), isolated.into());
        self.delete_loop(isolated);
        self.set_ring(keep_loop, ring);
        Ok(edge)
    }

    /// Kills an edge and makes a loop: removes an edge whose two fins are in
    /// one loop, which splits that loop in two (KEML), the inverse of
    /// [`Body::make_edge_kill_loop`].
    ///
    /// The fins after the edge's positive fin up to its negative fin form
    /// the new loop, which is returned. A part left with no fins becomes an
    /// isolated loop at the vertex where it was attached.
    pub fn kill_edge_make_loop(&mut self, edge: EdgeId) -> Result<LoopId> {
        let &[a, b] = &self.edge(edge).fins[..] else {
            return Err(EulerError::NotWithinOneLoop);
        };
        let (forward, backward) = if self.fin(a).sense.is_positive() {
            (a, b)
        } else {
            (b, a)
        };
        let (loop_id, at_forward) = self.position_in_ring(forward);
        let (other, at_backward) = self.position_in_ring(backward);
        if loop_id != other || self.fin(a).sense == self.fin(b).sense {
            return Err(EulerError::NotWithinOneLoop);
        }
        let [start, end] = self.edge(edge).ends.ok_or(EulerError::RingEdge)?;
        let face = self.loop_(loop_id).face;
        let ring = self.ring(loop_id);
        let n = ring.len();
        let after_forward = rotated_after(&ring, at_forward);
        let inner_count = (at_backward + n - at_forward) % n - 1;
        let inner = after_forward[..inner_count].to_vec();
        // Skip the inner part and the backward fin; drop the forward fin at the end.
        let outer = after_forward[inner_count + 1..n - 1].to_vec();
        self.delete_fin(forward);
        self.delete_fin(backward);
        self.delete_edge(edge);
        let boundary = |fins: Vec<FinId>, vertex: VertexId| {
            if fins.is_empty() {
                LoopBoundary::Vertex(vertex)
            } else {
                LoopBoundary::Fins(fins)
            }
        };
        // The inner part hung off the edge's end, the outer part off its start.
        let new_loop = self.new_loop(face, LoopBoundary::Fins(Vec::new()));
        match boundary(inner, end) {
            LoopBoundary::Fins(fins) => self.set_ring(new_loop, fins),
            isolated => self.loop_mut(new_loop).boundary = isolated,
        }
        match boundary(outer, start) {
            LoopBoundary::Fins(fins) => self.set_ring(loop_id, fins),
            isolated => self.loop_mut(loop_id).boundary = isolated,
        }
        self.split_notes(loop_id.into(), new_loop.into());
        Ok(new_loop)
    }

    /// Splits a face with a new ring edge, which has no vertices.
    ///
    /// The old face gains a loop that uses the edge forwards and a new face,
    /// between the same shells and on the same surface, gets a loop that
    /// uses it backwards. Existing loops stay on the old face; use
    /// [`Body::move_loop`] for any that belong to the new one.
    pub fn make_ring_edge_face(&mut self, face: FaceId) -> (EdgeId, FaceId) {
        let old = self.face(face).clone();
        let new_face = self.add_face(old.surface, old.sense, old.front_shell, old.back_shell);
        let edge = self.add_edge(None, None);
        self.add_loop(face, &[(edge, Sense::Positive)])
            .expect("one use is a loop");
        self.add_loop(new_face, &[(edge, Sense::Negative)])
            .expect("one use is a loop");
        self.split_notes(face.into(), new_face.into());
        (edge, new_face)
    }

    /// Moves a loop to another face between the same shells.
    pub fn move_loop(&mut self, loop_id: LoopId, to: FaceId) -> Result<()> {
        let from = self.loop_(loop_id).face;
        let (f, g) = (self.face(from), self.face(to));
        if (f.front_shell, f.back_shell) != (g.front_shell, g.back_shell) {
            return Err(EulerError::DifferentShells);
        }
        self.face_mut(from).loops.retain(|&l| l != loop_id);
        self.face_mut(to).loops.push(loop_id);
        self.loop_mut(loop_id).face = to;
        Ok(())
    }

    /// The smallest solid: one vertex at `position` and one face with no
    /// surface whose only loop is that vertex, between the exterior and a
    /// new solid region (MVFS). Everything else is built from it with the
    /// other operators.
    pub fn minimal_solid(position: Point3) -> (Body, VertexId, FaceId) {
        let mut body = Body::new(BodyKind::Solid);
        let void_shell = body.add_shell(body.exterior());
        let solid = body.add_region(true);
        let solid_shell = body.add_shell(solid);
        let vertex = body.new_vertex_at(position);
        let face = body.add_face(None, Sense::Positive, void_shell, solid_shell);
        body.add_vertex_loop(face, vertex);
        (body, vertex, face)
    }
}
