//! Modelling operations for openkernel.
//!
//! Milestone 1 has the primitive solids. Each is positioned by a [`Frame`]
//! and returned as a valid solid [`Body`]: an exterior void region and one
//! solid region, whose shells share the faces, with face normals pointing
//! away from the material.
#![forbid(unsafe_code)]

mod primitives;

pub use primitives::{block, cylinder, sphere, ModelError};

#[doc(no_inline)]
pub use openkernel_math::Frame;
#[doc(no_inline)]
pub use openkernel_topo::Body;
