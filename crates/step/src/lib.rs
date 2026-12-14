//! STEP Part 21 interchange for B-reps.
#![forbid(unsafe_code)]
pub mod part21;
#[derive(Debug)]
pub enum Error {
    Syntax(usize),
    Invalid(u32, &'static str),
    Unsupported(String),
    Topology(Vec<openkernel_topo::Fault>),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(i) => write!(f, "STEP syntax error at byte {i}"),
            Self::Invalid(i, msg) => write!(f, "STEP entity #{i} ({msg})"),
            Self::Unsupported(msg) => write!(f, "unsupported STEP feature ({msg})"),
            Self::Topology(faults) => write!(f, "invalid STEP body ({faults:?})"),
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

mod write;
pub use write::{write_assembly, write_parts, write_text, Schema};
/// Flat product structure. Definitions are shared by occurrences.
pub struct Assembly {
    pub parts: Vec<openkernel_topo::Body>,
    pub instances: Vec<Instance>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
    /// Zero-based index in Assembly::parts.
    pub part: usize,
    pub transform: openkernel_math::Transform,
}
fn check(body: &openkernel_topo::Body) -> Result<()> {
    let faults = openkernel_topo::check(body);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(Error::Topology(faults))
    }
}
mod read;
pub use read::{read_assembly, read_text};
