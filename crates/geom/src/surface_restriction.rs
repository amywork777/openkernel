//! Tensor restriction using homogeneous curve knot insertion in each direction.
use crate::{GeomError, NurbsCurve, NurbsDirection, NurbsSurface};
use openkernel_math::Interval;

impl NurbsSurface {
    /// Recognise a native boundary isocurve by its complete rational control
    /// net. Returns `(along_u, fixed_parameter)` only for a unique match.
    /// The varying parameter is the curve's original parameter. Reparametrised,
    /// reversed and ambiguous carriers require an explicit parameter curve.
    pub fn boundary_isocurve(&self, curve: &NurbsCurve, tolerance: f64) -> Option<(bool, f64)> {
        if !(tolerance.is_finite() && tolerance >= 0.) {
            return None;
        }
        let mut found = None;
        for (along, at) in [
            (true, self.v_domain().low),
            (true, self.v_domain().high),
            (false, self.u_domain().low),
            (false, self.u_domain().high),
        ] {
            let iso = self.iso_curve(along, at).ok()?;
            if iso.degree() == curve.degree()
                && iso.knots() == curve.knots()
                && iso.weights() == curve.weights()
                && iso
                    .points()
                    .iter()
                    .zip(curve.points())
                    .all(|(a, b)| a.distance(*b) <= tolerance)
            {
                if found.is_some() {
                    return None;
                }
                found = Some((along, at));
            }
        }
        found
    }

    /// Restrict to a nonempty rectangle inside the native parameter domain.
    /// Knot insertion retains the rational geometry and parameter values;
    /// no approximation or reparametrisation is used. The resulting chart is
    /// clamped and nonperiodic, including when an entire periodic span is kept.
    pub fn restricted(&self, u: Interval, v: Interval) -> Result<Self, GeomError> {
        let (nu, nv) = self.counts();
        let columns = (0..nv)
            .map(|j| {
                NurbsCurve::new(
                    self.u_degree(),
                    self.u_knots().clone(),
                    (0..nu).map(|i| self.points()[i * nv + j]).collect(),
                    self.weights()
                        .map(|w| (0..nu).map(|i| w[i * nv + j]).collect()),
                )?
                .restricted(u.low, u.high)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let rows = (0..columns[0].points().len())
            .map(|i| {
                NurbsCurve::new(
                    self.v_degree(),
                    self.v_knots().clone(),
                    columns.iter().map(|c| c.points()[i]).collect(),
                    self.weights()
                        .map(|_| columns.iter().map(|c| c.weights().unwrap()[i]).collect()),
                )?
                .restricted(v.low, v.high)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(
            NurbsDirection {
                degree: self.u_degree(),
                knots: columns[0].knots().clone(),
                count: rows.len(),
            },
            NurbsDirection {
                degree: self.v_degree(),
                knots: rows[0].knots().clone(),
                count: rows[0].points().len(),
            },
            rows.iter()
                .flat_map(|c| c.points().iter().copied())
                .collect(),
            self.weights().map(|_| {
                rows.iter()
                    .flat_map(|c| c.weights().unwrap().iter().copied())
                    .collect()
            }),
        )
    }
}
