//! openkernel: a clean-room open source B-rep CAD kernel.
//!
//! This crate re-exports the kernel's parts. See `ARCHITECTURE.md` in the
//! repository for how they fit together.
#![forbid(unsafe_code)]

pub use openkernel_geom as geom;
pub use openkernel_math as math;
pub use openkernel_model as model;
pub use openkernel_topo as topo;
