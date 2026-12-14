use std::fmt;

/// Why a piece of geometry is not well formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeomError {
    /// A coordinate, radius or knot is infinite or not a number.
    NotFinite(&'static str),
    /// A direction that must be a unit vector is not.
    NotUnit(&'static str),
    /// Two axes that must be perpendicular are not.
    NotPerpendicular(&'static str, &'static str),
    /// A scalar is outside its allowed range, for example a radius of zero.
    OutOfRange(&'static str),
    /// The counts of knots, control points and weights do not fit together.
    CountMismatch(&'static str),
    /// A knot vector decreases, or repeats a knot too many times.
    BadKnots(&'static str),
}

impl fmt::Display for GeomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeomError::NotFinite(what) => write!(f, "{what} is not finite"),
            GeomError::NotUnit(what) => write!(f, "{what} is not a unit vector"),
            GeomError::NotPerpendicular(a, b) => write!(f, "{a} and {b} are not perpendicular"),
            GeomError::OutOfRange(what) => write!(f, "{what} is out of range"),
            GeomError::CountMismatch(what) => write!(f, "{what} do not match"),
            GeomError::BadKnots(what) => write!(f, "bad knot vector: {what}"),
        }
    }
}

impl std::error::Error for GeomError {}

pub(crate) type Result<T> = std::result::Result<T, GeomError>;
