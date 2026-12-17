//! Finite windows of periodic parameter curves without refitting their locus.
use crate::{GeomError, KnotVector, NurbsCurve};

impl NurbsCurve {
    /// Retain a finite increasing parameter window, unwrapping at most one
    /// period. Nonperiodic curves require bounds inside their domain. The
    /// result is nonperiodic. Knot insertion and shifted knots retain the
    /// rational spans. A seam gap bounded by 32 machine epsilons at the control-point scale
    /// is closed onto the period's first point; larger gaps fail. Homogeneous
    /// weights are normalised across the seam; no fitting is used.
    pub fn unwrapped(&self, low: f64, high: f64) -> Result<Self, GeomError> {
        if !self.is_periodic() {
            return self.restricted(low, high);
        }
        let d = self.domain();
        let period = d.length();
        if !(low.is_finite() && high.is_finite() && low < high && high - low <= period) {
            return Err(GeomError::OutOfRange("periodic curve window"));
        }
        let start = d.low + (low - d.low).rem_euclid(period);
        let seam = low + (d.high - start);
        if high <= seam {
            return self
                .restricted(start, (start + (high - low)).min(d.high))?
                .over(low, high);
        }
        if seam <= low || seam >= high {
            return Err(GeomError::OutOfRange("periodic window precision"));
        }
        let a = self.restricted(start, d.high)?.over(low, seam)?;
        let b = self
            .restricted(d.low, (d.low + high - seam).min(d.high))?
            .over(seam, high)?;
        let degree = self.degree();
        let scale = self.points().iter().map(|p| p.norm()).fold(0., f64::max);
        if a.points().last().unwrap().distance(b.points()[0]) > 32. * f64::EPSILON * scale {
            return Err(GeomError::OutOfRange("periodic seam gap"));
        }
        let mut knots = a.knots().as_slice()[..a.knots().as_slice().len() - degree - 1].to_vec();
        knots.extend_from_slice(&b.knots().as_slice()[1..]);
        let mut points = a.points()[..a.points().len() - 1].to_vec();
        points.extend_from_slice(b.points());
        let weights = a.weights().map(|w| {
            let ratio = b.weights().unwrap()[0] / w.last().unwrap();
            let mut weights: Vec<_> = w[..w.len() - 1].iter().map(|w| w * ratio).collect();
            weights.extend_from_slice(b.weights().unwrap());
            weights
        });
        Self::new(degree, KnotVector::new(knots)?, points, weights)
    }
}
