//! Opaque application words. XT pp. 4, 11, 116–118. Visibility and
//! presence of an entity ID are different columns in the node table.
use crate::{text, Index, Part, Result};
use openkernel_topo::Body;
use std::{collections::BTreeMap, fmt::Write};

/// Original file indices mapped to signed 32-bit application words.
/// These indices belong to the source stream, not the imported bodies.
pub type UserFields = BTreeMap<u32, Vec<i32>>;

pub(super) fn visible(tag: u32) -> bool {
    match tag {
        10..=19 | 29..=32 | 38 => true, // parts, topology, analytic curves
        50..=54 | 56 | 60 | 67 | 68 => true, // analytic and derived surfaces
        70 | 80 | 81 | 90 | 100 => true, // lists, attributes, groups, transforms
        124 | 133 | 134 | 137 => true,  // B-surfaces, trims, B-curves, SP-curves
        _ => false,
    }
}

/// Read bodies and return the application words separately. Use
/// `rewrite_text` to retain them through record-level rewrites.
pub fn read_with_user_fields(input: &str) -> Result<(Vec<Body>, UserFields)> {
    let mut fields = UserFields::new();
    let (part, roots) = Part::parse_fields(input, Some(&mut fields))?;
    let parts = part.split(roots)?;
    let bodies = parts
        .iter()
        .map(crate::import::plain)
        .collect::<Result<_>>()?;
    Ok((bodies, fields))
}

pub(super) fn rewrite(part: Part, roots: Option<Vec<Index>>, words: UserFields) -> Result<String> {
    let width = words.values().next().map_or(0, Vec::len);
    let mut out = String::new();
    // Keep original indices, including shared definitions in part arrays.
    if matches!(part.nodes.get(&1), Some(crate::Node::Assembly { .. })) {
        crate::assembly::split_graph(part.clone(), roots)?;
    } else if let Some(indices) = roots {
        part.clone().extract(indices.clone())?;
        let count = indices.len();
        write!(out, "74 {count} 1 {count} 0 ").unwrap();
        for i in indices {
            write!(out, "{i} ").unwrap()
        }
    } else {
        part.validate()?;
    }
    for (&i, node) in part.nodes.iter() {
        node.emit(i, part.tails.get(&i), &mut out)?;
        if let Some(values) = words.get(&i) {
            for v in values {
                write!(out, "{v} ").unwrap()
            }
        }
    }
    for (&i, array) in &part.arrays {
        array.emit(i, &mut out)?
    }
    text::wrap_fields(&out, width)
}
