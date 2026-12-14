//! Clean-room text XT codec. See the crate README for the supported schema.
#![forbid(unsafe_code)]

mod text;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Syntax(&'static str),
    Unsupported(&'static str),
    InvalidNode(u32, &'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(reason) => write!(f, "malformed XT text ({reason})"),
            Self::Unsupported(feature) => write!(f, "unsupported XT feature ({feature})"),
            Self::InvalidNode(index, reason) => write!(f, "invalid XT node {index} ({reason})"),
        }
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

mod records;
pub use records::*;
use std::collections::BTreeMap;

/// Wire records keyed by file index. Index 1 denotes the body.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub nodes: BTreeMap<Index, Node>,
}

impl Part {
    pub fn read(input: &str) -> Result<Self> {
        let text = text::unpack(input)?;
        let mut reader = text::Reader::start(&text)?;
        let mut nodes = BTreeMap::new();
        loop {
            let tag = reader.number::<u32>()?;
            if tag == 74 && reader.number::<u32>()? != 20 {
                return Err(Error::Unsupported("pointer list size"));
            }
            if tag == 1 {
                if reader.0 != "0" {
                    return Err(Error::Syntax("bad terminator or trailing bytes"));
                }
                break;
            }
            let index = reader.number::<Index>()?;
            if index == 0 || nodes.insert(index, Node::read(tag, &mut reader)?).is_some() {
                return Err(Error::InvalidNode(index, "zero or repeated index"));
            }
        }
        // Unresolved indices are null only after all forward references
        // have had a chance to appear (public reference, printed p. 11).
        let indices: std::collections::BTreeSet<_> = nodes.keys().copied().collect();
        for node in nodes.values_mut() {
            node.resolve_pointers(|i| {
                if *i != 0 && !indices.contains(i) {
                    *i = 0;
                }
            });
        }
        let part = Self { nodes };
        part.validate()?;
        Ok(part)
    }

    pub fn write(&self) -> Result<String> {
        self.validate()?;
        let mut payload = String::new();
        for (&index, node) in &self.nodes {
            node.emit(index, &mut payload)?;
        }
        Ok(text::wrap(&payload))
    }
}
mod geometry;
mod validate;

mod export;
mod import;
mod links;
pub use export::{write_text, WriteOptions};
pub use import::read_text;
pub use Error as XtError;
