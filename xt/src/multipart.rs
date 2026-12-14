//! A part array has a variable-width pointer block at file index 1.
//! Entity IDs are body-local. Only file indices are remapped.
use crate::{text, Error, Index, Part, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
                tails: BTreeMap::new(),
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
                let mut resolve = |p: &mut Index| {
                    if *p == root {
                        *p = 1
                    } else if *p != 0 {
                        stack.push(*p)
                    }
                };
                node.resolve_pointers(&mut resolve);
                let target = if i == root { 1 } else { i };
                if let Some(mut tail) = self.tails.remove(&i) {
                    tail.resolve(resolve);
                    part.tails.insert(target, tail);
                }
                part.nodes.insert(target, node);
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
        let first = base
            .checked_add(1)
            .ok_or(Error::Unsupported("too many parts"))?;
        base = append(part?, base, 0, &mut records)?;
        roots.push(first);
    }
    let count = roots.len();
    let mut payload = format!("74 {count} 1 {count} 0 ");
    for root in roots {
        write!(payload, "{root} ").unwrap();
    }
    payload.push_str(&records);
    text::wrap(&payload)
}

/// Append one validated body, assigning indices immediately above base.
/// The optional instance back-pointer belongs to the destination index space.
pub(super) fn append(
    mut part: Part,
    base: Index,
    instance: Index,
    records: &mut String,
) -> Result<Index> {
    part.validate()?;
    let overflow = Error::Unsupported("too many part records");
    let count =
        Index::try_from(part.nodes.len() + part.arrays.len()).map_err(|_| overflow.clone())?;
    let end = base.checked_add(count).ok_or(overflow)?;
    // Extraction resets the root to 1 but leaves other file indices
    // intact. Compact sparse inputs before assigning global offsets,
    // otherwise repeated rewrites grow the indices on every pass.
    let keys = part.nodes.keys().chain(part.arrays.keys());
    let sparse = keys.clone().any(|&i| i > count);
    let local = sparse.then(|| keys.copied().zip(1..=count).collect::<HashMap<_, _>>());
    let global = |i: Index| match &local {
        Some(map) => map.get(&i).map_or(0, |&n| base + n),
        None => base + i,
    };

    for (i, mut node) in part.nodes {
        let resolve = |p: &mut Index| {
            if *p != 0 {
                *p = global(*p)
            }
        };
        node.resolve_pointers(resolve);
        let tail = part.tails.get_mut(&i);
        if let Some(data) = tail {
            data.resolve(resolve);
        }
        if let crate::Node::Body {
            instance: ref mut first,
            ..
        } = node
        {
            *first = instance;
        }
        node.emit(global(i), part.tails.get(&i), records)?;
    }
    for (i, a) in part.arrays {
        a.emit(global(i), records)?;
    }
    Ok(end)
}
