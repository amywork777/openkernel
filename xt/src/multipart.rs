//! A part array has a variable-width pointer block at file index 1.
//! Entity IDs are body-local. Only file indices are remapped.
use crate::{text, Error, Index, Part, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) fn read_roots(r: &mut text::Reader<'_>, len: usize) -> Result<Vec<Index>> {
    let used = r.number::<usize>()?;
    let next = r.number::<Index>()?;
    if next != 0 {
        return Err(Error::Unsupported("chained root blocks"));
    }
    if used == 0 || used > len || len > r.0.len() / 2 {
        return Err(Error::Syntax("invalid part count"));
    }
    let mut roots = vec![];
    for i in 0..len {
        let index = r.number::<Index>()?;
        if i < used && index > 1 {
            roots.push(index)
        } else if i < used || index != 0 {
            return Err(Error::Syntax("invalid part pointer"));
        }
    }
    Ok(roots)
}

impl Part {
    pub(super) fn extract(mut self, roots: Vec<Index>) -> Result<Vec<Self>> {
        let mut parts = Vec::new();
        for root in roots {
            let mut part = Part {
                nodes: BTreeMap::new(),
                arrays: BTreeMap::new(),
            };
            let mut visited = BTreeSet::new();
            let mut stack = vec![root];
            while let Some(i) = stack.pop() {
                if !visited.insert(i) {
                    continue;
                }
                if let Some(array) = self.arrays.remove(&i) {
                    part.arrays.insert(i, array);
                    continue;
                }
                let mut node = self
                    .nodes
                    .remove(&i)
                    .ok_or(Error::InvalidNode(i, "shared or absent part reference"))?;
                node.resolve_pointers(|p| {
                    if *p == root {
                        *p = 1
                    } else if *p != 0 {
                        stack.push(*p)
                    }
                });
                part.nodes.insert(if i == root { 1 } else { i }, node);
            }
            part.validate()?;
            parts.push(part);
        }
        if !self.nodes.is_empty() || !self.arrays.is_empty() {
            return Err(Error::Syntax("records outside the part array"));
        }
        Ok(parts)
    }
}

pub(super) fn write(parts: impl Iterator<Item = Result<Part>>) -> Result<String> {
    let mut roots = Vec::new();
    let mut records = String::new();
    let mut base = 1u32;
    for part in parts {
        let part = part?;
        part.validate()?;
        let max = part
            .nodes
            .keys()
            .chain(part.arrays.keys())
            .max()
            .copied()
            .unwrap_or(0);
        let end = base
            .checked_add(max)
            .ok_or(Error::Unsupported("too many part records"))?;
        roots.push(base + 1);
        for (i, mut node) in part.nodes {
            node.resolve_pointers(|p| {
                if *p != 0 {
                    *p += base
                }
            });
            node.emit(i + base, &mut records)?;
        }
        for (i, a) in part.arrays {
            a.emit(i + base, &mut records)?;
        }
        base = end;
    }
    let count = roots.len();
    let mut payload = format!("74 {count} 1 {count} 0 ");
    for root in roots {
        write!(payload, "{root} ").unwrap();
    }
    payload.push_str(&records);
    Ok(text::wrap(&payload))
}
