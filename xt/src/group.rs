//! Groups have two independent lists, one for the members of a group
//! and one for the attachments of each entity (XT reference pp. 113–115).
use crate::{
    Error, Index,
    Node::{self, *},
    Part, Result, Seen,
};
use std::collections::HashSet;

impl Node {
    /// Membership class and head of the entity's attribute/group chain.
    pub(crate) fn member_links(&self) -> Option<(u32, Index)> {
        let (kind, head) = match self {
            Face { attributes, .. } => (2, attributes),
            Loop { attributes, .. } => (3, attributes),
            Edge { attributes, .. } => (4, attributes),
            Vertex { attributes, .. } => (5, attributes),
            Plane { attributes, .. }
            | Sphere { attributes, .. }
            | Cylinder { attributes, .. }
            | Cone { attributes, .. }
            | Torus { attributes, .. }
            | Blend { attributes, .. }
            | BlendBoundary { attributes, .. }
            | Offset { attributes, .. }
            | Sweep { attributes, .. }
            | Spin { attributes, .. }
            | BSurface { attributes, .. } => (6, attributes),
            Line { attributes, .. }
            | Ellipse { attributes, .. }
            | Circle { attributes, .. }
            | Intersection { attributes, .. }
            | BCurve { attributes, .. }
            | Trim { attributes, .. }
            | SurfaceCurve { attributes, .. } => (7, attributes),
            Point { attributes, .. } => (8, attributes),
            Region { attributes, .. } => (10, attributes),
            _ => return None,
        };
        Some((kind, *head))
    }
}
impl Part {
    pub(crate) fn check_groups(
        &self,
        mut i: Index,
        linked: &mut Seen,
        attachments: &mut HashSet<Index>,
    ) -> Result<()> {
        let mut prev = 0;
        while i != 0 {
            if let Attribute {
                owner: 1,
                next,
                previous,
                ..
            } = self.node(i)?
            {
                if previous != prev || !attachments.insert(i) {
                    return Err(Error::InvalidNode(i, "body attributes"));
                }
                prev = i;
                i = next;
                continue;
            }
            let Group {
                owner: 1,
                attributes: _,
                next,
                previous,
                kind: kind @ 2..=10,
                mut first,
                ..
            } = self.node(i)?
            else {
                return Err(Error::InvalidNode(i, "group definition"));
            };
            if previous != prev || !linked.insert(i) {
                return Err(Error::InvalidNode(i, "group chain"));
            }
            let mut last = 0;
            let mut members = HashSet::new();
            while first != 0 {
                let Member {
                    group,
                    owner,
                    next_member,
                    previous_member,
                    ..
                } = self.node(first)?
                else {
                    return Err(Error::InvalidNode(first, "expected group member"));
                };
                let class = self
                    .node(owner)?
                    .member_links()
                    .ok_or(Error::InvalidNode(owner, "group member class"))?
                    .0;
                if group != i
                    || previous_member != last
                    || (kind != 9 && class != kind)
                    || !linked.insert(first)
                    || !members.insert(owner)
                {
                    return Err(Error::InvalidNode(first, "group membership"));
                }
                last = first;
                first = next_member;
            }
            prev = i;
            i = next;
        }
        Ok(())
    }

    pub(crate) fn check_attachments(
        &self,
        entity: Index,
        mut i: Index,
        visited: &mut HashSet<Index>,
    ) -> Result<()> {
        let mut prev = 0;
        while i != 0 {
            let (n, p, owner) = match self.node(i)? {
                Member {
                    next,
                    previous,
                    owner,
                    ..
                }
                | Attribute {
                    next,
                    previous,
                    owner,
                    ..
                } => (next, previous, owner),
                _ => return Err(Error::InvalidNode(i, "attribute or membership expected")),
            };
            if owner != entity || p != prev || !visited.insert(i) {
                return Err(Error::InvalidNode(i, "entity attachments"));
            }
            prev = i;
            i = n;
        }
        Ok(())
    }
}
