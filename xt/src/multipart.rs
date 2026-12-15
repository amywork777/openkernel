//! A part array has a variable-width pointer block at file index 1.
//! Entity IDs are body-local. Only file indices are remapped.
use crate::{attribute::Payload, text, Error, Index, Node, Part, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

pub(super) fn read_roots(r: &mut text::Reader<'_>, len: usize) -> Result<(Vec<Index>, Index)> {
    let used = r.number::<usize>()?;
    let next = r.number::<Index>()?;
    if (used == 0 && next == 0) || used > len || len > r.0.len() / 2 {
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
    Ok((roots, next))
}

/// The first block has variable capacity. Continuations have 20 entries
/// and cannot be empty (XT pp. 101–102). Removing each one as we visit
/// it also rejects cycles without recursion or allocating by file index.
pub(super) fn complete_roots(
    (mut roots, mut i): (Vec<Index>, Index),
    nodes: &mut crate::nodes::Nodes,
) -> Result<Vec<Index>> {
    while i != 0 {
        let Some(Node::PointerBlock {
            used,
            next,
            entries,
        }) = nodes.remove(&i)
        else {
            return Err(Error::InvalidNode(
                i,
                "missing or repeated root continuation",
            ));
        };
        let count = used as usize;
        if count == 0
            || count > entries.len()
            || entries[..count].iter().any(|&j| j <= 1)
            || entries[count..].iter().any(|&j| j != 0)
        {
            return Err(Error::InvalidNode(i, "invalid root continuation entries"));
        }
        roots.extend_from_slice(&entries[..count]);
        i = next;
    }
    Ok(roots)
}

// Definitions are unique across a document (XT p. 25), while their
// attribute chains and entity IDs are local to each part.
#[derive(Default)]
pub(super) struct Definitions(HashMap<String, (openkernel_topo::AttributeDef, Index)>);

impl Part {
    fn definition_indices(&self) -> impl Iterator<Item = Index> + '_ {
        self.nodes
            .iter()
            .filter_map(|(&i, n)| matches!(n, Node::Definition { .. }).then_some(i))
    }
    fn definition_records(&self, i: Index) -> Result<Vec<Index>> {
        let Node::Definition { name, fields, .. } = self.node(i)? else {
            return Err(Error::InvalidNode(i, "definition"));
        };
        if !matches!(self.node(name)?, Node::Name {}) {
            return Err(Error::InvalidNode(name, "definition name"));
        }
        let mut records = vec![i, name];
        if fields != 0 {
            if !matches!(self.node(fields)?, Node::FieldNames {}) {
                return Err(Error::InvalidNode(fields, "field names"));
            }
            records.push(fields);
            for &j in self.links(fields)? {
                if !matches!(self.node(j)?, Node::Characters {} | Node::Unicode {}) {
                    return Err(Error::InvalidNode(j, "field name"));
                }
                records.push(j);
            }
        }
        Ok(records)
    }

    pub(super) fn extract(mut self, roots: Vec<Index>) -> Result<Vec<Self>> {
        let mut shared = BTreeSet::new();
        for i in self.definition_indices() {
            shared.extend(self.definition_records(i)?);
        }
        let mut used = BTreeSet::new();
        let mut parts = Vec::with_capacity(roots.len());
        // Reuse a bounded membership table across parts. Only clear
        // visited records so many small parts stay linear in file size.
        let mut seen = crate::Seen::new(self.nodes.len() + self.arrays.len() + 1);
        let mut visited = Vec::new();
        let mut pending = Vec::new();
        for root in roots {
            // Discover each body before copying it. Keep the source index
            // order for stable rewrites, with the root first. Global indices
            // can be sparse or very large, so only reserve the record count.
            visited.clear();
            pending.push(root);
            while let Some(i) = pending.pop() {
                if !seen.insert(i) {
                    continue;
                }
                visited.push(i);
                if self.arrays.contains_key(&i) {
                    continue;
                }
                let mut visit = |p: &mut Index| {
                    if *p != 0 {
                        pending.push(*p);
                    }
                };
                self.node(i)?.resolve_pointers(&mut visit);
                if let Some(Payload::Links(links)) = self.tails.get(&i) {
                    pending.extend(links.iter().copied().filter(|&p| p != 0));
                }
            }
            let count = visited.len();
            // Root is discovered first. Sort only the remaining labels.
            visited[1..].sort_unstable();
            let contiguous = visited
                .iter()
                .enumerate()
                .all(|(offset, &i)| root.checked_add(offset as u32) == Some(i));
            let order = visited.iter().copied();
            let local =
                (!contiguous).then(|| order.clone().zip(1..).collect::<HashMap<_, Index>>());
            let resolve = |p: &mut Index| {
                if *p != 0 {
                    *p = match &local {
                        Some(map) => map[p],
                        None => *p - root + 1,
                    };
                }
            };
            let mut part = Part {
                tails: BTreeMap::new(),
                nodes: crate::nodes::Nodes::reserved(count),
                arrays: BTreeMap::new(),
            };
            for (i, target) in order.zip(1..) {
                seen.remove(i);
                if let Some(array) = self.arrays.remove(&i) {
                    part.arrays.insert(target, array);
                    continue;
                }
                let (mut node, tail) = if shared.contains(&i) {
                    used.insert(i);
                    (self.node(i)?, Some(self.payload(i)?.clone()))
                } else {
                    let node = self
                        .nodes
                        .remove(&i)
                        .ok_or(Error::InvalidNode(i, "shared or absent part reference"))?;
                    (node, self.tails.remove(&i))
                };
                node.resolve_pointers(resolve);
                if let Some(mut data) = tail {
                    data.resolve(resolve);
                    part.tails.insert(target, data);
                }
                part.nodes.insert(target, node);
            }
            part.validate()?;
            parts.push(part);
        }
        if self.nodes.len() != used.len() || !self.arrays.is_empty() {
            return Err(Error::Syntax("records outside the part array"));
        }
        Ok(parts)
    }
}

pub(super) fn write(parts: impl Iterator<Item = Result<Part>>) -> Result<String> {
    let mut roots = Vec::new();
    let mut records = String::new();
    let mut base = 1u32;
    let mut defs = Definitions::default();
    for part in parts {
        let first = base
            .checked_add(1)
            .ok_or(Error::Unsupported("too many parts"))?;
        base = append(part?, base, 0, &mut records, &mut defs)?;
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
    defs: &mut Definitions,
) -> Result<Index> {
    part.validate()?;
    let mut aliases = HashMap::new();
    let mut new_defs = Vec::new();
    for i in part.definition_indices().collect::<Vec<_>>() {
        let def = part.definition(i)?;
        if let Some((stored, index)) = defs.0.get(&def.name) {
            if stored != &def {
                return Err(Error::InvalidNode(i, "conflicting attribute definitions"));
            }
            aliases.insert(i, *index);
            for record in part.definition_records(i)? {
                part.nodes.remove(&record);
                part.tails.remove(&record);
            }
        } else {
            new_defs.push((def, i));
        }
    }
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
        _ if !aliases.is_empty() && aliases.contains_key(&i) => aliases[&i],
        Some(map) => map.get(&i).map_or(0, |&n| base + n),
        None => base + i,
    };

    for (def, i) in new_defs {
        defs.0.insert(def.name.clone(), (def, global(i)));
    }
    for (&i, node) in part.nodes.iter_mut() {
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
            instance: first, ..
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
