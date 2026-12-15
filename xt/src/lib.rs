//! Clean-room text XT codec for individual bodies in schema 12006.
//! See the crate README for supported geometry and file restrictions.
//!
//! ```
//! use openkernel_math::Frame;
//! use openkernel_model::sphere;
//! use openkernel_xt::{read_text, write_text, WriteOptions};
//!
//! let ball = sphere(&Frame::world(), 2.5).unwrap();
//! let text = write_text(&[&ball], &WriteOptions::default()).unwrap();
//! let parts = read_text(&text).unwrap();
//! assert_eq!(parts[0].census(), ball.census());
//! ```
#![forbid(unsafe_code)]

mod assembly;
mod blend;
pub use assembly::{
    read_assembly, read_graph, read_graph_with_user_fields, write_assembly, write_graph, Assembly,
    AssemblyDefinition, AssemblyGraph, Component, Instance,
};
mod annotations;
mod attribute;
mod colour;
mod contact;
pub use colour::{read_coloured, write_coloured, Colour};
mod export;
mod geometry;
mod group;
mod helix;
pub use helix::{read_with_helices, write_with_helices, HelixDescription, HelixForm};
mod import;
mod intersection;
mod links;
mod multipart;
mod nodes;
#[cfg(feature = "rayon")]
mod parallel;
mod radial;
mod records;
mod ruled;
mod seen;
mod spline;
mod sweep;
#[cfg(test)]
mod tests;
mod text;
mod trace;
mod trim;
mod user;
mod validate;
pub use user::{read_with_user_fields, UserFields};

pub use annotations::VertexLoopAttribute;
pub use export::write_with_vertex_loop_attributes;
pub use export::{write_text, WriteOptions};
pub use import::{read_text, read_with_vertex_loop_attributes};

use records::*;
use seen::Seen;
use std::collections::BTreeMap;
use std::fmt;
use XtError as Error;

#[derive(Debug, Clone, PartialEq)]
pub enum XtError {
    InvalidBody(Vec<openkernel_topo::Fault>),
    Syntax(&'static str),
    Unsupported(&'static str),
    InvalidNode(u32, &'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBody(faults) => {
                write!(f, "invalid body ({} faults)", faults.len())?;
                for fault in faults {
                    write!(f, "\n{fault}")?;
                }
                Ok(())
            }
            Self::Syntax(reason) => write!(f, "malformed XT text ({reason})"),
            Self::Unsupported(feature) => write!(f, "unsupported XT feature ({feature})"),
            Self::InvalidNode(index, reason) => write!(f, "invalid XT node {index} ({reason})"),
        }
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

/// Wire records keyed by file index. Index 1 denotes the body.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    tails: BTreeMap<Index, attribute::Payload>,
    arrays: BTreeMap<Index, spline::Array>,
    nodes: nodes::Nodes,
}

impl Part {
    #[cfg(test)]
    fn read(input: &str) -> Result<Self> {
        let mut parts = Self::read_all(input)?;
        if parts.len() != 1 {
            return Err(Error::Unsupported("single body expected"));
        }
        Ok(parts.remove(0))
    }
    fn read_all(input: &str) -> Result<Vec<Self>> {
        let (part, roots) = Self::parse(input)?;
        part.split(roots)
    }
    fn parse(input: &str) -> Result<(Self, Option<Vec<Index>>)> {
        Self::parse_fields(input, None)
    }
    fn parse_fields(
        input: &str,
        mut fields: Option<&mut UserFields>,
    ) -> Result<(Self, Option<Vec<Index>>)> {
        let mut roots = None;
        let text = text::unpack(input)?;
        let (mut reader, width) = text::Reader::start(&text)?;
        if width != 0 && fields.is_none() {
            return Err(Error::Unsupported(
                "user words require read_with_user_fields, read_graph_with_user_fields or rewrite_text",
            ));
        }
        #[cfg(feature = "rayon")]
        if width == 0 {
            if let Some((nodes, roots)) = parallel::parse(reader.0) {
                return Ok((
                    Self {
                        nodes,
                        arrays: BTreeMap::new(),
                        tails: BTreeMap::new(),
                    },
                    roots,
                ));
            }
        }
        // A part array keeps its root block separately. Leave slot 1
        // available so consecutive records starting at 2 stay dense.
        let mut nodes = nodes::Nodes::reserved(1);
        let mut arrays = BTreeMap::new();
        let mut tails = BTreeMap::new();
        loop {
            let tag = reader.number::<u32>()?;
            if matches!(tag, 45 | 127 | 128) {
                let len = reader.number::<usize>()?;
                let index = reader.number::<Index>()?;
                if index == 0 || nodes.contains_key(&index) || arrays.contains_key(&index) {
                    return Err(Error::InvalidNode(index, "zero or repeated index"));
                }
                arrays.insert(index, spline::Array::read(tag, len, &mut reader)?);
                continue;
            }
            let block_len = if matches!(tag, 40 | 41 | 74 | 79..=89 | 98 | 99 | 102) {
                Some(reader.number::<usize>()?)
            } else {
                None
            };
            if tag == 1 {
                if reader.0 != "0" {
                    return Err(Error::Syntax("bad terminator or trailing bytes"));
                }
                break;
            }
            let index = reader.number::<Index>()?;
            if let Some(len) = block_len {
                if tag == 74 && index == 1 {
                    if roots.is_some() {
                        return Err(Error::Syntax("repeated root list"));
                    }
                    roots = Some(multipart::read_roots(&mut reader, len)?);
                    continue;
                }
                if tag == 74 && len != 20 {
                    return Err(Error::Unsupported("variable record size"));
                }
            }
            if index == 0
                || arrays.contains_key(&index)
                || nodes.insert(index, Node::read(tag, &mut reader)?).is_some()
            {
                return Err(Error::InvalidNode(index, "zero or repeated index"));
            }
            if let Some(len) = block_len.filter(|_| tag != 74) {
                tails.insert(index, attribute::Payload::read(tag, len, &mut reader)?);
            }
            if width != 0 && user::visible(tag) {
                let words = (0..width)
                    .map(|_| reader.number::<i32>())
                    .collect::<Result<_>>()?;
                if let Some(map) = fields.as_deref_mut() {
                    map.insert(index, words);
                }
            }
        }
        // Unresolved indices are null only after all forward references
        // have had a chance to appear (public reference, printed p. 11).
        let mut indices = Seen::new(nodes.len() + arrays.len());
        for &index in nodes.keys().chain(arrays.keys()) {
            indices.insert(index);
        }
        if roots.is_some() && indices.contains(1) {
            return Err(Error::InvalidNode(1, "repeated root index"));
        }
        let roots = roots
            .map(|r| multipart::complete_roots(r, &mut nodes))
            .transpose()?;
        let resolve = |i: &mut Index| {
            if *i != 0 && !indices.contains(*i) {
                *i = 0;
            }
        };
        // Printed pp. 84 and 88 specify that readers ignore part
        // state and keys. Writers use state one and omit the key.
        let mut keys = std::collections::BTreeSet::new();
        for node in nodes.values_mut() {
            node.resolve_pointers(resolve);
            if let Node::Definition { next, .. } = node {
                // Outside a partition transmit, this link has no meaning (p. 103).
                *next = 0;
            }
            if let Node::Body { key, state, .. } | Node::Assembly { key, state, .. } = node {
                if *key != 0 {
                    keys.insert(std::mem::take(key));
                }
                *state = 1;
            }
        }
        for key in keys {
            if !matches!(nodes.remove(&key), Some(Node::Key {})) {
                return Err(Error::InvalidNode(key, "expected key record"));
            }
            tails.remove(&key);
        }
        for data in tails.values_mut() {
            data.resolve(resolve);
        }
        let mut definitions = std::collections::HashSet::new();
        for (&i, n) in nodes.iter() {
            if let Node::Definition { name, .. } = n {
                if let Some(attribute::Payload::Text(label)) = tails.get(name) {
                    if !definitions.insert(label.as_str()) {
                        return Err(Error::InvalidNode(i, "duplicate attribute name"));
                    }
                }
            }
        }
        let part = Self {
            nodes,
            arrays,
            tails,
        };
        Ok((part, roots))
    }
    fn split(self, roots: Option<Vec<Index>>) -> Result<Vec<Self>> {
        if let Some(roots) = roots {
            return self.extract(roots);
        }
        self.validate()?;
        Ok(vec![self])
    }

    fn write(&self) -> Result<String> {
        self.validate()?;
        let mut payload = String::new();
        for (&index, node) in self.nodes.iter() {
            node.emit(index, self.tails.get(&index), &mut payload)?;
        }
        for (&i, a) in &self.arrays {
            a.emit(i, &mut payload)?;
        }
        text::wrap(&payload)
    }
}

fn check_body(body: &openkernel_topo::Body) -> Result<()> {
    let faults = openkernel_topo::check(body);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(Error::InvalidBody(faults))
    }
}

/// Check schema 12006 record links and re-emit them without converting to
/// core bodies. This preserves supported dependent geometry, colour and
/// spline metadata. It does not perform the kernel's solid validity checks.
pub fn rewrite_text(input: &str) -> Result<String> {
    let mut fields = UserFields::new();
    let (part, roots) = Part::parse_fields(input, Some(&mut fields))?;
    if !fields.is_empty() || matches!(part.nodes.get(&1), Some(Node::Assembly { .. })) {
        return user::rewrite(part, roots, fields);
    }
    let parts = part.split(roots)?;
    if let [part] = parts.as_slice() {
        return part.write();
    }
    multipart::write(parts.into_iter().map(Ok))
}
