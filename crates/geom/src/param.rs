use openkernel_math::Interval;
use std::f64::consts::TAU;

/// The parameter range of a curve, or of one direction of a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamRange {
    /// The base range. Either end may be infinite.
    pub interval: Interval,
    /// True when the geometry repeats with period `interval.length()`.
    pub periodic: bool,
}

impl ParamRange {
    /// The whole real line.
    pub const UNBOUNDED: ParamRange = ParamRange {
        interval: Interval::new(f64::NEG_INFINITY, f64::INFINITY),
        periodic: false,
    };

    /// One full turn, `[0, 2π]`, periodic.
    pub const TURN: ParamRange = ParamRange {
        interval: Interval::new(0.0, TAU),
        periodic: true,
    };

    pub const fn bounded(low: f64, high: f64) -> ParamRange {
        ParamRange {
            interval: Interval::new(low, high),
            periodic: false,
        }
    }

    /// The period, if the range is periodic.
    pub fn period(self) -> Option<f64> {
        self.periodic.then(|| self.interval.length())
    }
}

/// The angle of `(x, y)` from the x axis, in `[0, 2π)`.
pub(crate) fn turn_angle(y: f64, x: f64) -> f64 {
    let a = y.atan2(x);
    if a < 0.0 {
        let wrapped = a + TAU;
        // `-1e-17 + TAU` rounds to exactly TAU, which is outside [0, 2π).
        if wrapped >= TAU {
            0.0
        } else {
            wrapped
        }
    } else {
        a
    }
}
