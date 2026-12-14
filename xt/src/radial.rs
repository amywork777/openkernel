//! General bodies can have more than two uses of an edge. The first
//! two records still determine both endpoints (XT reference pp. 96–97).
use crate::{Error, Index, Node::*, Part, Result, Seen, Sense};
impl Part {
    pub(crate) fn endpoints(&self, i: Index) -> Result<[Index; 2]> {
        let Edge { fin, .. } = self.node(i)? else {
            return Err(Error::InvalidNode(i, "expected edge"));
        };
        let Fin {
            edge,
            vertex: end,
            other,
            sense: Sense::Positive,
            ..
        } = self.node(fin)?
        else {
            return Err(Error::InvalidNode(fin, "positive fin required"));
        };
        let Fin {
            edge: second,
            vertex: start,
            sense: Sense::Negative,
            ..
        } = self.node(other)?
        else {
            return Err(Error::InvalidNode(other, "negative fin required"));
        };
        if edge != i || second != i || (start == 0) != (end == 0) {
            return Err(Error::InvalidNode(i, "invalid endpoint pair"));
        }
        Ok([start, end])
    }

    pub(crate) fn radial_fins(&self) -> Result<Seen> {
        let mut seen = Seen::new(self.nodes.len());
        for (&i, node) in &self.nodes {
            let &Edge {
                fin,
                body,
                tolerance,
                ..
            } = node
            else {
                continue;
            };
            let ends = self.endpoints(i)?;
            let mut f = fin;
            let mut dummy = [0; 2];
            let mut visible = [0; 2];
            loop {
                let Fin {
                    edge,
                    vertex,
                    parent_loop,
                    sense,
                    other,
                    ..
                } = self.node(f)?
                else {
                    return Err(Error::InvalidNode(f, "expected radial fin"));
                };
                let k = usize::from(sense.is_positive());
                if !seen.insert(f) || edge != i || vertex != ends[k] {
                    return Err(Error::InvalidNode(f, "broken radial ring or endpoint"));
                }
                if parent_loop == 0 {
                    dummy[k] += 1
                } else {
                    visible[k] += 1
                }
                f = other;
                if f == fin {
                    break;
                }
            }
            for j in 0..2 {
                if dummy[j] != usize::from(visible[j] == 0) {
                    return Err(Error::InvalidNode(fin, "unnecessary or missing dummy fin"));
                }
            }
            if (body == 1) == (visible == [0, 0]) {
                return Err(Error::InvalidNode(
                    i,
                    "radial uses disagree with wire ownership",
                ));
            }
            if tolerance.is_some() && visible.iter().any(|&n| n > 1) {
                return Err(Error::Unsupported("tolerant non-manifold edge"));
            }
        }
        Ok(seen)
    }
}
