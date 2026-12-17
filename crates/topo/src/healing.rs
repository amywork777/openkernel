//! Structural repair operations. Geometric acceptance belongs to the caller.
use crate::{
    Body, BodyKind, EdgeId, EntityRef, EulerError, FaceId, LoopBoundary, ShellId, VertexId,
};
use std::collections::{BTreeMap, BTreeSet};

impl Body {
    /// Separate overused solid edges only when the face fans at both endpoints
    /// independently identify the same opposing fin pairs. Closed edges and
    /// ambiguous or open fans are rejected without changing the body.
    /// The caller must split endpoint fans and validate the whole transaction.
    pub fn split_edge_fans(&mut self, edge: EdgeId) -> Result<usize, EulerError> {
        if self.kind() != BodyKind::Solid || !self.contains(edge) {
            return Err(EulerError::NotMergeable);
        }
        let held = self.edge(edge).clone();
        let Some([a, b]) = held.ends else {
            return Err(EulerError::NotMergeable);
        };
        if a == b || held.fins.len() < 4 || held.fins.len() % 2 != 0 {
            return Err(EulerError::NotMergeable);
        }
        let at_vertex = |vertex| {
            let mut graph = BTreeMap::<(EntityRef, usize), BTreeSet<(EntityRef, usize)>>::new();
            for lp in self.loops() {
                let fins = self.loop_(lp).fins();
                for (i, &arriving) in fins.iter().enumerate() {
                    let leaving = fins[(i + 1) % fins.len()];
                    if self.fin_vertex(arriving) != Some(vertex)
                        || self.fin_start_vertex(leaving) != Some(vertex)
                    {
                        continue;
                    }
                    let key = |fin, arrival| {
                        let f = self.fin(fin);
                        if f.edge == edge {
                            (EntityRef::Fin(fin), 0)
                        } else {
                            (
                                EntityRef::Edge(f.edge),
                                usize::from(f.sense.is_positive() == arrival),
                            )
                        }
                    };
                    let (a, b) = (key(arriving, true), key(leaving, false));
                    graph.entry(a).or_default().insert(b);
                    graph.entry(b).or_default().insert(a);
                }
            }
            let mut remaining = graph.keys().copied().collect::<BTreeSet<_>>();
            let mut groups = Vec::new();
            while let Some(&seed) = remaining.first() {
                let mut pending = vec![seed];
                let mut group = Vec::new();
                let mut unambiguous = true;
                while let Some(node) = pending.pop() {
                    if remaining.remove(&node) {
                        match node.0 {
                            EntityRef::Fin(f) => group.push(f),
                            EntityRef::Edge(e) => {
                                let fins = &self.edge(e).fins;
                                unambiguous &= fins.len() == 2
                                    && self.fin(fins[0]).sense != self.fin(fins[1]).sense;
                            }
                            _ => unreachable!("fan graph contains only edges and fins"),
                        }
                        pending.extend(&graph[&node]);
                    }
                }
                if group.is_empty() {
                    continue;
                }
                if !unambiguous
                    || group.len() != 2
                    || self.fin(group[0]).sense == self.fin(group[1]).sense
                {
                    return None;
                }
                group.sort();
                groups.push(group);
            }
            groups.sort();
            let used = groups.iter().flatten().copied().collect::<BTreeSet<_>>();
            (used == held.fins.iter().copied().collect() && used.len() == held.fins.len())
                .then_some(groups)
        };
        let (Some(groups), Some(other)) = (at_vertex(a), at_vertex(b)) else {
            return Err(EulerError::NotMergeable);
        };
        if groups != other {
            return Err(EulerError::NotMergeable);
        }
        for group in groups.iter().skip(1) {
            let new = self.add_edge(held.ends, held.curve);
            self.edge_mut(new).tolerance = held.tolerance;
            self.edge_mut(new).fins = held
                .fins
                .iter()
                .filter(|f| group.contains(f))
                .copied()
                .collect();
            self.edge_mut(edge).fins.retain(|f| !group.contains(f));
            for &fin in group {
                self.fin_mut(fin).edge = new;
            }
            self.split_notes(edge.into(), new.into());
        }
        Ok(groups.len().saturating_sub(1))
    }

    /// Split a sheet shell into components joined by shared edges or vertices.
    /// Both sides of every face must belong to this void shell. Geometry,
    /// face identities and region membership stay fixed; split notes propagate.
    /// Solid shells, wireframe and malformed face uses are rejected unchanged.
    pub fn split_sheet_shell(&mut self, shell: ShellId) -> Result<usize, EulerError> {
        if self.kind() != BodyKind::Sheet || !self.contains(shell) {
            return Err(EulerError::NotMergeable);
        }
        let held = self.shell(shell).clone();
        if self.region(held.region).solid || !held.wire_edges.is_empty() || held.vertex.is_some() {
            return Err(EulerError::NotMergeable);
        }
        let faces = held.faces.iter().map(|u| u.face).collect::<BTreeSet<_>>();
        let uses = held.faces.iter().copied().collect::<BTreeSet<_>>();
        if uses.len() != held.faces.len()
            || uses.len() != 2 * faces.len()
            || faces.iter().any(|&f| {
                !self.contains(f)
                    || self.face(f).front_shell != shell
                    || self.face(f).back_shell != shell
            })
        {
            return Err(EulerError::NotMergeable);
        }
        let mut graph = faces
            .iter()
            .map(|&f| (f, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        let mut owners = BTreeMap::<EntityRef, FaceId>::new();
        for &face in &faces {
            let mut members = BTreeSet::new();
            for &lp in &self.face(face).loops {
                if let Some(v) = self.loop_(lp).isolated_vertex() {
                    members.insert(v.into());
                }
                for &fin in self.loop_(lp).fins() {
                    let edge = self.fin(fin).edge;
                    members.insert(edge.into());
                    for &v in self.edge(edge).ends.iter().flatten() {
                        members.insert(v.into());
                    }
                }
            }
            for member in members {
                if let Some(&other) = owners.get(&member) {
                    graph.get_mut(&face).expect("shell face").insert(other);
                    graph.get_mut(&other).expect("shell face").insert(face);
                } else {
                    owners.insert(member, face);
                }
            }
        }
        let mut remaining = faces;
        let mut groups = Vec::new();
        while let Some(&seed) = remaining.first() {
            let mut pending = vec![seed];
            let mut group = BTreeSet::new();
            while let Some(face) = pending.pop() {
                if remaining.remove(&face) {
                    group.insert(face);
                    pending.extend(&graph[&face]);
                }
            }
            groups.push(group);
        }
        for group in groups.iter().skip(1) {
            let new = self.add_shell(held.region);
            self.split_notes(shell.into(), new.into());
            self.shell_mut(new).faces = held
                .faces
                .iter()
                .filter(|u| group.contains(&u.face))
                .copied()
                .collect();
            self.shell_mut(shell)
                .faces
                .retain(|u| !group.contains(&u.face));
            for &face in group {
                let face = self.face_mut(face);
                face.front_shell = new;
                face.back_shell = new;
            }
        }
        Ok(groups.len().saturating_sub(1))
    }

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
