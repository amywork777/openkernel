//! Structural repair operations. Geometric acceptance belongs to the caller.
use crate::{Body, EdgeId, EulerError, LoopBoundary, VertexId};
use std::collections::{BTreeMap, BTreeSet};

impl Body {
    /// Separate disconnected face fans at a shared vertex without moving geometry.
    /// Edge ends, rather than edges, distinguish the two ends of a closed edge.
    /// Isolated vertex loops and wire vertices are outside this operation's scope.
    pub fn split_vertex_fans(&mut self, vertex: VertexId) -> Result<usize, EulerError> {
        if !self.contains(vertex)
            || self
                .loops()
                .any(|l| self.loop_(l).isolated_vertex() == Some(vertex))
            || self.shells().any(|s| self.shell(s).vertex == Some(vertex))
        {
            return Err(EulerError::NotMergeable);
        }
        let mut graph = BTreeMap::<(EdgeId, usize), BTreeSet<(EdgeId, usize)>>::new();
        for lp in self.loops() {
            let fins = self.loop_(lp).fins();
            for (i, &arriving) in fins.iter().enumerate() {
                let leaving = fins[(i + 1) % fins.len()];
                if self.fin_vertex(arriving) != Some(vertex)
                    || self.fin_start_vertex(leaving) != Some(vertex)
                {
                    continue;
                }
                let a = self.fin(arriving);
                let b = self.fin(leaving);
                let a = (a.edge, usize::from(a.sense.is_positive()));
                let b = (b.edge, usize::from(!b.sense.is_positive()));
                graph.entry(a).or_default().insert(b);
                graph.entry(b).or_default().insert(a);
            }
        }
        if self
            .edges_at(vertex)
            .iter()
            .any(|&e| self.edge(e).fins.is_empty())
        {
            return Err(EulerError::NotMergeable);
        }
        let mut remaining: BTreeSet<_> = graph.keys().copied().collect();
        let mut groups = Vec::new();
        while let Some(&seed) = remaining.first() {
            let mut pending = vec![seed];
            let mut group = Vec::new();
            while let Some(end) = pending.pop() {
                if remaining.remove(&end) {
                    group.push(end);
                    pending.extend(&graph[&end]);
                }
            }
            groups.push(group);
        }
        let held = self.vertex(vertex).clone();
        for group in groups.iter().skip(1) {
            let new = self.add_vertex(held.point);
            self.vertex_mut(new).tolerance = held.tolerance;
            self.split_notes(vertex.into(), new.into());
            for &(edge, end) in group {
                self.edge_mut(edge).ends.as_mut().expect("incident edge")[end] = new;
            }
        }
        Ok(groups.len().saturating_sub(1))
    }

    /// Identify two vertices, retaining `keep` and its point geometry.
    /// The caller must bound the displacement and validate the transaction.
    /// Refuses edge collapse, wire vertices and isolated vertex loops.
    pub fn weld_vertices(&mut self, keep: VertexId, remove: VertexId) -> Result<(), EulerError> {
        if keep == remove || !self.contains(keep) || !self.contains(remove) {
            return Err(EulerError::NotMergeable);
        }
        let vertices = [keep, remove];
        if self.loops().any(|l| {
            self.loop_(l)
                .isolated_vertex()
                .is_some_and(|v| vertices.contains(&v))
        }) || self
            .shells()
            .any(|s| self.shell(s).vertex.is_some_and(|v| vertices.contains(&v)))
            || self.edges().any(|e| {
                self.edge(e).ends.is_some_and(|ends| {
                    (ends.contains(&keep) && ends.contains(&remove))
                        || (ends.iter().any(|v| vertices.contains(v))
                            && self.edge(e).fins.is_empty())
                })
            })
        {
            return Err(EulerError::NotMergeable);
        }
        for edge in self.edges().collect::<Vec<_>>() {
            if let Some(ends) = self.edge(edge).ends {
                self.edge_mut(edge).ends = Some(ends.map(|v| if v == remove { keep } else { v }));
            }
        }
        self.merge_notes(keep.into(), remove.into());
        self.delete_vertex(remove);
        Ok(())
    }

    /// Identify two singly used edges, retaining `keep` and its geometry.
    /// `reversed` pairs the removed edge's start with the retained edge's end.
    /// The caller must establish geometric coincidence and validate the result.
    /// No change is made when the structural preconditions fail.
    pub fn weld_boundary_edges(
        &mut self,
        keep: EdgeId,
        remove: EdgeId,
        reversed: bool,
    ) -> Result<(), EulerError> {
        if keep == remove || !self.contains(keep) || !self.contains(remove) {
            return Err(EulerError::NotMergeable);
        }
        let (a, b) = (self.edge(keep).clone(), self.edge(remove).clone());
        let (Some(target), Some(source), [f], [g]) =
            (a.ends, b.ends, a.fins.as_slice(), b.fins.as_slice())
        else {
            return Err(EulerError::NotMergeable);
        };
        if target[0] == target[1]
            || source[0] == source[1]
            || self.fin_face(*f) == self.fin_face(*g)
        {
            return Err(EulerError::NotMergeable);
        }
        let target = if reversed {
            [target[1], target[0]]
        } else {
            target
        };
        if source
            .iter()
            .zip(target)
            .any(|(&s, t)| s != t && target.contains(&s))
        {
            return Err(EulerError::NotMergeable);
        }
        let (ff, gg) = (self.face(self.fin_face(*f)), self.face(self.fin_face(*g)));
        if (ff.front_shell, ff.back_shell) != (gg.front_shell, gg.back_shell) {
            return Err(EulerError::DifferentShells);
        }
        if source.iter().any(|&v| {
            self.loops()
                .any(|l| self.loop_(l).isolated_vertex() == Some(v))
                || self.shells().any(|s| self.shell(s).vertex == Some(v))
        }) {
            return Err(EulerError::NotMergeable);
        }
        for (s, t) in source.into_iter().zip(target) {
            if s == t {
                continue;
            }
            for e in self.edges().collect::<Vec<_>>() {
                if let Some(ends) = self.edge(e).ends {
                    self.edge_mut(e).ends = Some(ends.map(|v| if v == s { t } else { v }));
                }
            }
            self.merge_notes(t.into(), s.into());
            self.delete_vertex(s);
        }
        let fin = self.fin_mut(*g);
        fin.edge = keep;
        if reversed {
            fin.sense = fin.sense.flipped();
        }
        self.edge_mut(keep).fins.push(*g);
        self.edge_mut(remove).fins.clear();
        self.merge_notes(keep.into(), remove.into());
        self.delete_edge(remove);
        Ok(())
    }

    /// Reverse every oriented face boundary and its supporting-surface sense.
    /// Geometry and region membership stay fixed; a closed volume changes sign.
    pub fn reverse_orientation(&mut self) {
        let faces = self.faces().collect::<Vec<_>>();
        for face in faces {
            self.reverse_face_orientation(face);
        }
    }

    /// Reverse one face and its boundary without changing region membership.
    /// Callers must reverse adjacent faces together to retain a closed shell.
    pub fn reverse_face_orientation(&mut self, face: crate::FaceId) {
        self.face_mut(face).sense = self.face(face).sense.flipped();
        for lp in self.face(face).loops.clone() {
            let mut fins = self.loop_(lp).fins().to_vec();
            if fins.is_empty() {
                continue;
            }
            fins.reverse();
            for &f in &fins {
                self.fin_mut(f).sense = self.fin(f).sense.flipped();
                if let Some(c) = self.fin(f).curve {
                    let held = self.curve(c).clone();
                    let new = self.add_curve(held.def, held.sense.flipped());
                    self.set_fin_curve(f, Some(new));
                    self.discard_if_unused(c);
                }
            }
            self.loop_mut(lp).boundary = LoopBoundary::Fins(fins);
        }
    }
}
