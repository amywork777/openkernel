//! openkernel: a clean-room open source B-rep CAD kernel.
//!
//! This crate re-exports the kernel's parts:
//!
//! - [`math`]: vectors, frames, intervals and tolerances;
//! - [`geom`]: analytic and NURBS curves and surfaces;
//! - [`topo`]: the B-rep model, its build API, the checker and `compare`;
//! - [`model`]: modelling operations, for now the primitive solids;
//! - [`xt`]: reading and writing XT text (`.x_t`) files.
//!
//! ```
//! use openkernel::math::Frame;
//! use openkernel::model::cylinder;
//! use openkernel::topo::{check, compare};
//! use openkernel::xt::{read_text, write_text, WriteOptions};
//!
//! // A cylinder of radius 1 and height 3: three faces, two ring edges, no vertices.
//! let body = cylinder(&Frame::world(), 1.0, 3.0)?;
//! assert!(check(&body).is_empty());
//! assert_eq!((body.census().faces, body.census().edges, body.census().vertices), (3, 2, 0));
//!
//! // Out to XT text and back again.
//! let text = write_text(&[&body], &WriteOptions::default())?;
//! let read = read_text(&text)?;
//! compare(&body, &read[0])?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! See `ARCHITECTURE.md` in the repository for how the parts fit together.
#![forbid(unsafe_code)]

pub use openkernel_geom as geom;
pub use openkernel_math as math;
pub use openkernel_model as model;
pub use openkernel_topo as topo;
pub use openkernel_xt as xt;
