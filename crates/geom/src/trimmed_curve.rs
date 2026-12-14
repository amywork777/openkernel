//! A bounded part of another curve.

use crate::{Curve, CurveDerivs, GeomError, ParamRange};
use openkernel_math::{Interval, Point3, Transform};
use std::sync::Arc;

type Result<T> = std::result::Result<T, GeomError>;

/// The part of a basis curve between two of its parameters.
///
/// This is the trimmed curve of the XT format with its direction taken
/// out: the interval is stored low end first, the parameter of a point is
/// its parameter on the basis curve, and the natural tangent is the basis
/// curve's. Which way an edge or fin runs along it is the sense of the
/// curve entity that holds it, as for every other curve. In a file the two
/// points and parameters are written in the direction of travel, so a
/// trimmed curve held with negative sense is written from the high end to
/// the low end on a basis curve of negative sense.
///
/// A trimmed curve is what tells how much of a curve a tolerant edge
/// covers, since tolerant vertices need not lie on the curve.
#[derive(Clone, Debug, PartialEq)]
pub struct TrimmedCurve {
    basis: Arc<Curve>,
    interval: Interval,
}

impl TrimmedCurve {
    /// The part of `basis` from parameter `low` to parameter `high`.
    ///
    /// The ends must be finite with `low < high`. On a basis curve that is
    /// not periodic both must be in its range. On a periodic one they may
    /// be up to a period apart, and exactly a period apart for the whole
    /// curve. A trimmed curve cannot be trimmed again: trim its basis.
    pub fn new(basis: Curve, low: f64, high: f64) -> Result<TrimmedCurve> {
        if !(low.is_finite() && high.is_finite()) {
            return Err(GeomError::NotFinite("trimmed curve parameter"));
        }
        if low >= high {
            return Err(GeomError::OutOfRange("trimmed curve interval"));
        }
        if matches!(basis, Curve::Trimmed(_)) {
            return Err(GeomError::OutOfRange("basis of a trimmed curve"));
        }
        let range = basis.range();
        let slack = 1e-9 * (high - low);
        match range.period() {
            Some(period) => {
                if high - low > period + slack {
                    return Err(GeomError::OutOfRange("trimmed curve interval"));
                }
            }
            None => {
                if low < range.interval.low - slack || high > range.interval.high + slack {
                    return Err(GeomError::OutOfRange("trimmed curve interval"));
                }
            }
        }
        Ok(TrimmedCurve {
            basis: Arc::new(basis),
            interval: Interval::new(low, high),
        })
    }

    /// The curve this is a part of.
    pub fn basis(&self) -> &Curve {
        &self.basis
    }

    /// The parameters on the basis curve of the low and high ends.
    pub fn interval(&self) -> Interval {
        self.interval
    }

    /// The points at the low and high ends, which lie on the basis curve.
    pub fn ends(&self) -> [Point3; 2] {
        [
            self.basis.point(self.interval.low),
            self.basis.point(self.interval.high),
        ]
    }

    /// Whether this is the whole of a periodic basis curve.
    pub fn is_whole(&self) -> bool {
        (self.basis.range().period())
            .is_some_and(|period| self.interval.length() >= period * (1.0 - 1e-9))
    }

    pub fn derivs(&self, t: f64) -> CurveDerivs {
        self.basis.derivs(t)
    }

    /// The interval, which is periodic only for the whole of a periodic curve.
    pub fn range(&self) -> ParamRange {
        ParamRange {
            interval: self.interval,
            periodic: self.is_whole(),
        }
    }

    /// The parameter of the point of the trimmed part nearest to `p`.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        let mut t = self.basis.parameter_of(p);
        let (low, high) = (self.interval.low, self.interval.high);
        if let Some(period) = self.basis.range().period() {
            // The copy of the parameter nearest the middle of the interval.
            t -= period * ((t - self.interval.at(0.5)) / period).round();
        }
        if (low..=high).contains(&t) {
            return t;
        }
        // Off the end: the nearer end.
        let [start, end] = self.ends();
        if p.distance(start) <= p.distance(end) {
            low
        } else {
            high
        }
    }

    /// The image under a similarity transformation, and whether it runs
    /// the opposite way from the images of the curve's points, which
    /// happens when the image of the basis curve does.
    pub fn transformed(&self, t: &Transform) -> (TrimmedCurve, bool) {
        let (basis, reversed) = self.basis.transformed_reversed(t);
        let [start, end] = self.ends().map(|p| t.point(p));
        let (first, last) = if reversed { (end, start) } else { (start, end) };
        let range = basis.range();
        let low = match &basis {
            // The images of these keep each point's parameter.
            Curve::Circle(_) | Curve::Ellipse(_) | Curve::Nurbs(_) | Curve::Sp(_) => {
                self.interval.low
            }
            _ => basis.parameter_of(first),
        };
        let length = match &basis {
            Curve::Line(_) => t.length(self.interval.length()),
            Curve::Intersection(_) => {
                let mut high = basis.parameter_of(last);
                if let Some(period) = range.period() {
                    if self.is_whole() {
                        high = low + period;
                    } else if high <= low {
                        high += period;
                    }
                }
                high - low
            }
            _ => self.interval.length(),
        };
        let image = TrimmedCurve {
            basis: Arc::new(basis),
            interval: Interval::new(low, low + length),
        };
        (image, reversed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Circle, Line};
    use openkernel_math::Vec3;
    use std::f64::consts::{PI, TAU};

    #[test]
    fn a_trimmed_curve_is_a_part_of_its_basis() {
        let line: Curve = Line::new(Vec3::new(1.0, 0.0, 0.0), Vec3::Y).unwrap().into();
        let part = TrimmedCurve::new(line.clone(), -1.0, 2.5).unwrap();
        assert_eq!(
            part.ends(),
            [Vec3::new(1.0, -1.0, 0.0), Vec3::new(1.0, 2.5, 0.0)]
        );
        assert_eq!(part.range(), ParamRange::bounded(-1.0, 2.5));
        assert!(!part.is_whole());
        assert_eq!(part.derivs(0.5).point, line.point(0.5));
        // Points off the ends go to the nearer end.
        assert_eq!(part.parameter_of(Vec3::new(0.0, 1.0, 5.0)), 1.0);
        assert_eq!(part.parameter_of(Vec3::new(0.0, 9.0, 0.0)), 2.5);
        assert_eq!(part.parameter_of(Vec3::new(0.0, -9.0, 0.0)), -1.0);

        assert!(TrimmedCurve::new(line.clone(), 1.0, 1.0).is_err());
        assert!(TrimmedCurve::new(line.clone(), 2.0, 1.0).is_err());
        assert!(TrimmedCurve::new(line.clone(), 0.0, f64::INFINITY).is_err());
        assert!(TrimmedCurve::new(Curve::Trimmed(part), 0.0, 1.0).is_err());
    }

    #[test]
    fn an_arc_may_cross_the_seam_and_the_whole_circle_is_periodic() {
        let circle: Curve = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.0)
            .unwrap()
            .into();
        let arc = TrimmedCurve::new(circle.clone(), 1.5 * PI, 2.5 * PI).unwrap();
        assert!(!arc.range().periodic);
        // A point on the arc past the seam keeps a parameter in the interval.
        let t = arc.parameter_of(circle.point(0.25));
        assert!((t - (TAU + 0.25)).abs() < 1e-12);
        let before = arc.parameter_of(circle.point(1.75 * PI));
        assert!((before - 1.75 * PI).abs() < 1e-12);
        // Off the arc: the nearer end.
        assert_eq!(arc.parameter_of(circle.point(0.6 * PI)), 2.5 * PI);

        let whole = TrimmedCurve::new(circle.clone(), 1.0, 1.0 + TAU).unwrap();
        assert!(whole.is_whole());
        assert!(whole.range().periodic);
        let [start, end] = whole.ends();
        assert!(start.distance(end) < 1e-12);
        assert!(TrimmedCurve::new(circle, 0.0, 7.0).is_err());
    }

    #[test]
    fn a_trim_may_run_past_the_seam_of_a_periodic_spline() {
        // A rational circle of radius 2 with domain 0 to 4, a quarter turn
        // per unit, trimmed from 3 to 5: the end is at parameter 1.
        let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.0).unwrap();
        let spline = crate::NurbsCurve::circle(&circle).unwrap();
        let domain = spline.domain();
        let quarter = domain.length() / 4.0;
        let spline = spline.with_periodic(true).unwrap();
        let (low, high) = (domain.low + 3.0 * quarter, domain.low + 5.0 * quarter);
        let part = TrimmedCurve::new(spline.clone().into(), low, high).unwrap();
        let [start, end] = part.ends();
        assert!(start.distance(Vec3::new(0.0, -2.0, 0.0)) < 1e-12);
        assert!(end.distance(Vec3::new(0.0, 2.0, 0.0)) < 1e-12);
        let past = part.derivs(domain.low + 4.5 * quarter);
        let same = spline.derivs(domain.low + 0.5 * quarter);
        assert!(past.point.distance(same.point) < 1e-12);
        assert!(past.d1.distance(same.d1) < 1e-12);
        let t = part.parameter_of(same.point);
        assert!((t - (domain.low + 4.5 * quarter)).abs() < 1e-9);
    }

    #[test]
    fn images_cover_the_images_of_the_points() {
        let moves = [
            Transform::translation(Vec3::new(1.0, 2.0, 3.0)),
            Transform::scaling(Vec3::new(1.0, 0.0, 0.0), 3.0).unwrap(),
            Transform::rotation(
                Vec3::ZERO,
                Vec3::new(1.0, 1.0, 0.0).normalized().unwrap(),
                0.7,
            )
            .unwrap(),
            Transform::reflection(Vec3::new(0.5, 0.0, 0.0), Vec3::X).unwrap(),
        ];
        let line: Curve = Line::new(Vec3::new(1.0, 0.0, 0.0), Vec3::Y).unwrap().into();
        let circle: Curve = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.0)
            .unwrap()
            .into();
        let parts = [
            TrimmedCurve::new(line, -1.0, 2.5).unwrap(),
            TrimmedCurve::new(circle, 5.0, 8.0).unwrap(),
        ];
        for part in &parts {
            for t in &moves {
                let (image, reversed) = part.transformed(t);
                assert!(!reversed);
                let [start, end] = part.ends().map(|p| t.point(p));
                let found = image.ends();
                assert!(found[0].distance(start) < 1e-12, "{image:?}");
                assert!(found[1].distance(end) < 1e-12, "{image:?}");
                let middle = t.point(part.derivs(part.interval().at(0.5)).point);
                let at = image.interval().at(0.5);
                assert!(image.derivs(at).point.distance(middle) < 1e-12);
            }
        }
    }
}
