//! Vectors, frames, intervals and tolerances for openkernel.
//!
//! This crate has no dependencies and no knowledge of geometry or topology.
#![forbid(unsafe_code)]

mod frame;
mod interval;
pub mod tol;
mod transform;
mod vec3;

pub use frame::{Frame, FrameError};
pub use interval::{Aabb, Interval};
pub use transform::Transform;
pub use vec3::{Point3, Vec3};
