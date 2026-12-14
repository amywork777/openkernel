//! Resolutions and the size box.
//!
//! The linear resolution and size box are the values the public XT format
//! reference gives for the `res_linear` and `res_size` fields of a body. The
//! angular resolution is a kernel choice and is not stored in a file.

/// Linear resolution: two points closer than this are the same point.
pub const LINEAR: f64 = 1.0e-8;

/// Angular resolution in radians: two directions closer than this are parallel.
pub const ANGULAR: f64 = 1.0e-11;

/// Edge length of the cube, centred on the origin, that every body must fit in.
pub const SIZE_BOX: f64 = 1000.0;

/// How far a stored unit vector may be from unit length, and how far two
/// stored axes may be from perpendicular, before geometry is rejected.
///
/// Text files round reals, so this is looser than [`ANGULAR`].
pub const UNIT: f64 = 1.0e-9;

/// The tolerance of an accurate edge or vertex: half the linear resolution.
pub fn accurate(res_linear: f64) -> f64 {
    0.5 * res_linear
}

/// True when `a` and `b` differ by no more than the linear resolution.
pub fn same_length(a: f64, b: f64) -> bool {
    (a - b).abs() <= LINEAR
}
