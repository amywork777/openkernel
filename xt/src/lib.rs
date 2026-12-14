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
