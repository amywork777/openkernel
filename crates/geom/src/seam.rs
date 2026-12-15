//! Sampled agreement of two untrimmed NURBS patch boundaries.
use crate::{GeomError, NurbsSurface, SurfaceDerivs2};
use openkernel_math::Interval;

/// The fixed parameter and end of its domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchSide {
    LowU,
    HighU,
    LowV,
    HighV,
}

/// Worst sampled discrepancies under a linear correspondence of the two
/// parameter ranges. These samples cannot certify continuity between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamDeviation {
    /// Whether the second boundary runs backwards relative to the first.
    pub reversed: bool,
    /// Largest distance between corresponding positions.
    pub max_gap: f64,
    /// Largest unsigned angle between tangent planes in radians, or
    /// None if either patch has a singular normal at any sample.
    pub max_angle: Option<f64>,
    /// Largest difference in normal curvature perpendicular to the seam,
    /// in inverse length, after aligning the normals at each sample.
    /// None for singular samples or perpendicular normals. Interpret
    /// together with gap and angle, not as a certificate of continuity.
    pub max_curvature_gap: Option<f64>,
}

impl PatchSide {
    fn uv(self, s: &NurbsSurface, t: f64) -> (f64, f64) {
        let (u, v) = (s.u_domain(), s.v_domain());
        let at = |range: Interval| if t == 1. { range.high } else { range.at(t) };
        match self {
            Self::LowU => (u.low, at(v)),
            Self::HighU => (u.high, at(v)),
            Self::LowV => (at(u), v.low),
            Self::HighV => (at(u), v.high),
        }
    }

    // Remove the component parallel to the boundary. The other
    // parameter line need not meet it at a right angle.
    fn transverse(self, d: SurfaceDerivs2) -> Option<f64> {
        let (u, v) = (d.first.du, d.first.dv);
        match self {
            Self::LowU | Self::HighU => d.normal_curvature(1., -u.dot(v) / v.norm_squared()),
            Self::LowV | Self::HighV => d.normal_curvature(-u.dot(v) / u.norm_squared(), 1.),
        }
    }

    fn breaks(self, s: &NurbsSurface, reverse: bool, out: &mut Vec<f64>) {
        let (knots, d) = match self {
            Self::LowU | Self::HighU => (s.v_knots(), s.v_domain()),
            Self::LowV | Self::HighV => (s.u_knots(), s.u_domain()),
        };
        for &k in knots.as_slice() {
            if k > d.low && k < d.high {
                let t = (k - d.low) / d.length();
                out.push(if reverse { 1. - t } else { t });
            }
        }
    }
}

impl NurbsSurface {
    /// Compare two sides in both directions and keep the smaller maximum
    /// gap. Sample both endpoints, every knot of either side and the
    /// interior of each resulting interval. At least two subdivisions
    /// are required. Tangent planes ignore surface orientation.
    pub fn seam_deviation(
        &self,
        side: PatchSide,
        other: &Self,
        opposite: PatchSide,
        subdivisions: usize,
    ) -> Result<SeamDeviation, GeomError> {
        if subdivisions < 2 {
            return Err(GeomError::OutOfRange("seam subdivisions"));
        }
        let compare = |reversed| {
            let mut stops = vec![0., 1.];
            side.breaks(self, false, &mut stops);
            opposite.breaks(other, reversed, &mut stops);
            stops.sort_by(f64::total_cmp);
            stops.dedup();
            let samples = stops.windows(2).flat_map(|w| {
                (0..subdivisions)
                    .map(move |i| w[0] + (w[1] - w[0]) * (i as f64 / subdivisions as f64))
            });
            let mut max_gap = 0_f64;
            let mut max_angle = Some(0_f64);
            let mut max_curvature_gap = Some(0_f64);
            for t in samples.chain([1.]) {
                let (u, v) = side.uv(self, t);
                let (s, r) = opposite.uv(other, if reversed { 1. - t } else { t });
                let a = self.derivs2(u, v);
                let b = other.derivs2(s, r);
                let gap = a.first.point.distance(b.first.point);
                if !gap.is_finite() {
                    return Err(GeomError::NotFinite("seam distance"));
                }
                max_gap = max_gap.max(gap);
                let normals = |d: SurfaceDerivs2| d.first.du.cross(d.first.dv).normalized();
                let Some((n, m)) = normals(a).zip(normals(b)) else {
                    max_angle = None;
                    max_curvature_gap = None;
                    continue;
                };
                let dot = n.dot(m);
                max_angle = max_angle.map(|angle| angle.max(n.cross(m).norm().atan2(dot.abs())));
                max_curvature_gap = max_curvature_gap.and_then(|worst| {
                    if dot.abs() <= openkernel_math::tol::ANGULAR {
                        return None;
                    }
                    let delta = side.transverse(a)? - dot.signum() * opposite.transverse(b)?;
                    Some(worst.max(delta.abs()))
                });
            }
            Ok(SeamDeviation {
                reversed,
                max_gap,
                max_angle,
                max_curvature_gap,
            })
        };
        let forward = compare(false)?;
        let backward = compare(true)?;
        Ok(if backward.max_gap < forward.max_gap {
            backward
        } else {
            forward
        })
    }
}

#[cfg(test)]
mod tests {
    use super::PatchSide::*;
    use crate::{KnotVector, NurbsDirection, NurbsSurface};
    use openkernel_math::Vec3;
    fn linear(low: f64, high: f64) -> NurbsDirection {
        NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::bezier(1, low, high).unwrap(),
        }
    }
    fn flat() -> NurbsSurface {
        NurbsSurface::new(
            linear(-1., 0.),
            linear(3., 8.),
            vec![-Vec3::X, Vec3::Y - Vec3::X, Vec3::ZERO, Vec3::Y],
            None,
        )
        .unwrap()
    }
    #[test]
    fn reversed_transposed_sides_and_a_crease() {
        let a = flat();
        for slope in [0., 0.5] {
            let d = Vec3::X + Vec3::Z * slope;
            let b = NurbsSurface::new(
                linear(-2., 4.),
                linear(1., 3.),
                vec![Vec3::Y, Vec3::Y + d, Vec3::ZERO, d],
                Some(vec![1., 2., 1., 2.]),
            )
            .unwrap();
            let gap = a.seam_deviation(HighU, &b, LowV, 7).unwrap();
            assert!(gap.max_curvature_gap.unwrap() < 1e-14);
            assert!(gap.reversed && gap.max_gap < 1e-14);
            assert!((gap.max_angle.unwrap() - slope.atan()).abs() < 1e-14);
        }
    }
    #[test]
    fn tangent_parabolas_with_skew_parameters_and_opposite_normals() {
        // x goes out from the common edge. y = t + shear*x, z = k*x².
        let patch = |width: f64, shear: f64, k: f64| {
            let u = NurbsDirection {
                degree: 2,
                count: 3,
                knots: KnotVector::bezier(2, -1., 2.).unwrap(),
            };
            let points = (0..3)
                .flat_map(|i| {
                    let x = width * i as f64 / 2.;
                    let z = if i == 2 { k * width * width } else { 0. };
                    let p = Vec3::new(x, shear * x, z);
                    [p, p + Vec3::Y]
                })
                .collect();
            NurbsSurface::new(u, linear(2., 7.), points, None).unwrap()
        };
        let a = patch(-2., 3., 0.5);
        for k in [0.5, 0., -0.5] {
            let b = patch(1., -1., k);
            let d = a.seam_deviation(LowU, &b, LowU, 4).unwrap();
            assert!(d.max_gap < 1e-14 && d.max_angle.unwrap() < 1e-14);
            assert!((d.max_curvature_gap.unwrap() - (1. - 2. * k)).abs() < 1e-13);
        }
    }

    #[test]
    fn a_short_span_and_a_degenerate_edge() {
        let knots = [0., 0.411, 0.412, 0.413, 1.];
        let u = NurbsDirection {
            degree: 1,
            count: 5,
            knots: KnotVector::from_distinct(&knots, &[2, 1, 1, 1, 2]).unwrap(),
        };
        let points = knots
            .into_iter()
            .enumerate()
            .flat_map(|(i, t)| {
                let p = t * Vec3::Y + if i == 2 { 0.01 * Vec3::Z } else { Vec3::ZERO };
                [p + Vec3::X, p]
            })
            .collect();
        let b = NurbsSurface::new(u, linear(0., 1.), points, None).unwrap();
        let gap = flat().seam_deviation(HighU, &b, HighV, 2).unwrap();
        assert!(!gap.reversed && (gap.max_gap - 0.01).abs() < 1e-14);
        let tip = NurbsSurface::new(
            linear(0., 1.),
            linear(0., 1.),
            vec![Vec3::ZERO, Vec3::ZERO, Vec3::X, Vec3::Y],
            None,
        )
        .unwrap();
        assert!(flat()
            .seam_deviation(HighU, &tip, LowU, 4)
            .unwrap()
            .max_angle
            .is_none());
        assert!(flat().seam_deviation(HighU, &tip, LowU, 1).is_err());
    }
}
