//! A branch of the intersection of two surfaces, held exactly.
//!
//! Following the public XT format reference, the curve is the two surfaces
//! and a chart: an ordered array of points on both. The chart picks out the
//! branch and fixes the parametrisation. Any other point is found by
//! solving for the point of both surfaces at a given distance along the
//! tangent at the chart point before it, so the curve is as exact as the
//! surfaces, however coarse the chart.
//!
//! An end of the chart may be a point where the surfaces touch and two
//! curves of their intersection cross. There the two equations say the same
//! to first order, and beside it a point found from them is known no better
//! than rounding over the distance from the crossing. The way the curve
//! leaves is known from the curvatures, though, and a stretch short enough
//! for a cubic to be as exact as the surfaces is evaluated as that cubic.

use crate::curve::CurveDerivs;
use crate::error::{GeomError, Result};
use crate::implicit::solve3;
use crate::param::ParamRange;
use crate::touch::{self, Contact};
use crate::Surface;
use openkernel_math::{Interval, Point3, Transform, Vec3};
use std::sync::Arc;

/// A point of the chart of an [`IntersectionCurve`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartPoint {
    pub point: Point3,
    /// The unit tangent: the cross product of the natural normals of the
    /// first and second surface.
    pub tangent: Vec3,
    /// The curve parameter here.
    pub t: f64,
    /// The scale factor of the parametrisation here: parameter per unit
    /// of length along the chord to the next chart point.
    pub scale: f64,
}

/// One branch of the intersection of two surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct IntersectionCurve {
    surfaces: [Arc<Surface>; 2],
    chart: Vec<ChartPoint>,
    closed: bool,
    base_scale: f64,
    /// Whether each end is where the surfaces touch.
    touching: [bool; 2],
    /// Whether the chart interval at each end is held as a cubic.
    cubic: [bool; 2],
}

/// The parameters and scales of a chart after its first point, as the
/// reference gives them: with chords of length C and angles a and b between
/// the tangent at a chart point and the chords after and before it,
///   t[i+1] = t[i] + C[i] f[i],   f[i] = f[i-1] cos b[i] / cos a[i],
/// from the parameter and the scale at the first point.
fn parametrise(chart: &mut [ChartPoint]) -> Result<()> {
    const SHARP: GeomError =
        GeomError::OutOfRange("intersection curve chart, which turns too sharply");
    let (mut t, mut scale) = (chart[0].t, chart[0].scale);
    for i in 1..chart.len() {
        let (from, at) = (chart[i - 1], chart[i]);
        let before = at.point - from.point;
        let length = before.norm();
        let cos_b = at.tangent.dot(before) / length;
        if cos_b.is_nan() || cos_b <= 0.0 || from.tangent.dot(before) <= 0.0 {
            return Err(SHARP);
        }
        t += length * scale;
        if let Some(next) = chart.get(i + 1) {
            let after = next.point - at.point;
            let cos_a = at.tangent.dot(after) / after.norm();
            if cos_a.is_nan() || cos_a <= 0.0 {
                return Err(SHARP);
            }
            scale *= cos_b / cos_a;
        }
        chart[i].t = t;
        chart[i].scale = scale;
    }
    Ok(())
}

impl IntersectionCurve {
    /// A curve on both surfaces through the given points in order.
    ///
    /// The points must lie on both surfaces, away from places where the
    /// surfaces are tangent to each other save that a curve that is not
    /// closed may end where they cross themselves, and close enough together that
    /// the curve turns by well under a right angle from one to the next. A
    /// closed curve repeats its first point at the end. The curve runs in
    /// the direction of the cross product of the surfaces' natural normals,
    /// so the points are taken in reverse if they were given the other way.
    pub fn new(
        first: Surface,
        second: Surface,
        points: Vec<Point3>,
        closed: bool,
    ) -> Result<IntersectionCurve> {
        IntersectionCurve::with_base(first, second, points, closed, 0.0, 1.0)
    }

    /// As [`IntersectionCurve::new`], with the parameter of the first chart
    /// point and the scale of the parametrisation there: parameter per unit
    /// of chord length.
    pub fn with_base(
        first: Surface,
        second: Surface,
        mut points: Vec<Point3>,
        closed: bool,
        base_parameter: f64,
        base_scale: f64,
    ) -> Result<IntersectionCurve> {
        if points.len() < 2 || (closed && points.len() < 4) {
            return Err(GeomError::CountMismatch("intersection curve chart"));
        }
        if !(base_parameter.is_finite() && base_scale.is_finite() && base_scale > 0.0) {
            return Err(GeomError::OutOfRange("intersection curve base scale"));
        }
        let tangent_at = |p: Point3| -> Result<Vec3> {
            let (a, b) = (first.normal_near(p), second.normal_near(p));
            a.zip(b)
                .and_then(|(a, b)| a.cross(b).normalized())
                .ok_or(GeomError::OutOfRange(
                    "intersection curve chart point, where the surfaces are tangent",
                ))
        };
        // Where the surfaces touch at an end the tangent there is the way,
        // of the two they cross along, that the chart takes.
        let last = points.len() - 1;
        let ways = [0, last].map(|i| {
            let normals = (first.normal_near(points[i]), second.normal_near(points[i]));
            let sine = normals.0.zip(normals.1).map(|(a, b)| a.cross(b).norm());
            if closed || !sine.is_some_and(|sine| sine < touch::SINGULAR) {
                return None;
            }
            match touch::contact([&first, &second], points[i])?.contact {
                Contact::Crossing(ways) => Some(ways),
                Contact::Isolated => None,
            }
        });
        // Run with the tangent, not against it.
        let mut along = 0.0;
        for (i, pair) in points.windows(2).enumerate() {
            let chord = pair[1] - pair[0];
            if i > 0 || ways[0].is_none() {
                along += tangent_at(pair[0])?.dot(chord);
            } else if last == 1 {
                // Nothing but this chord tells which way the curve runs.
                if ways[1].is_some() {
                    return Err(GeomError::CountMismatch("intersection curve chart"));
                }
                along += tangent_at(pair[1])?.dot(chord);
            }
        }
        let mut ways = ways;
        if along < 0.0 {
            points.reverse();
            ways.reverse();
        }
        let nearest = |ways: [Vec3; 2], chord: Vec3| {
            let ways = ways.map(|w| if w.dot(chord) < 0.0 { -w } else { w });
            ways[usize::from(ways[1].dot(chord) > ways[0].dot(chord))]
        };
        let tangents = (points.iter().enumerate())
            .map(|(i, &p)| match ways {
                [Some(ways), _] if i == 0 => Ok(nearest(ways, points[1] - p)),
                [_, Some(ways)] if i == last => Ok(nearest(ways, p - points[last - 1])),
                _ => tangent_at(p),
            })
            .collect::<Result<Vec<Vec3>>>()?;
        let mut chart: Vec<ChartPoint> = (points.into_iter().zip(tangents))
            .map(|(point, tangent)| ChartPoint {
                point,
                tangent,
                t: base_parameter,
                scale: base_scale,
            })
            .collect();
        parametrise(&mut chart)?;
        let mut curve = IntersectionCurve {
            surfaces: [Arc::new(first), Arc::new(second)],
            chart,
            closed,
            base_scale,
            touching: ways.map(|w| w.is_some()),
            cubic: [false; 2],
        };
        curve.cubic = [(0, 0), (1, last - 1)]
            .map(|(end, i)| curve.touching[end] && curve.cubic_is_exact(i, end));
        Ok(curve)
    }

    /// As [`IntersectionCurve::with_base`], for an open curve whose chart
    /// stops short of points where the surfaces touch, as the XT format
    /// writes it: such an end is given beside the chart, and the base
    /// parameter and scale are those of the first point of the chart itself.
    /// The points run in the direction of the curve.
    pub fn with_touching_ends(
        first: Surface,
        second: Surface,
        points: Vec<Point3>,
        ends: [Option<Point3>; 2],
        base_parameter: f64,
        base_scale: f64,
    ) -> Result<IntersectionCurve> {
        let (mut base, mut scale) = (base_parameter, base_scale);
        if let (Some(start), [p, q, ..]) = (ends[0], points.as_slice()) {
            // The rule for the parameters, run backwards over one chord.
            let (before, after) = (*p - start, *q - *p);
            let cosines = (first.normal_near(*p).zip(second.normal_near(*p)))
                .and_then(|(a, b)| a.cross(b).normalized())
                .map(|t| [before, after].map(|chord| t.dot(chord) / chord.norm()));
            match cosines {
                Some([b, a]) if a > 0.0 && b > 0.0 => {
                    scale *= a / b;
                    base -= before.norm() * scale;
                }
                _ => {
                    return Err(GeomError::OutOfRange(
                        "intersection curve chart, which runs against the curve",
                    ))
                }
            }
        }
        let all = (ends[0].into_iter())
            .chain(points)
            .chain(ends[1])
            .collect::<Vec<_>>();
        let start = all[0];
        let mut curve = IntersectionCurve::with_base(first, second, all, false, base, scale)?;
        if ends[0].is_some() && curve.chart[0].point == start {
            // Back over a chord and on again rounds. What was given holds.
            curve.chart[1].t = base_parameter;
            curve.chart[1].scale = base_scale;
            parametrise(&mut curve.chart[1..])?;
        }
        let touches = [0, 1].map(|end| ends[end].is_none() || curve.touching[end]);
        if curve.chart[0].point != start || touches != [true; 2] {
            return Err(GeomError::OutOfRange(
                "intersection curve end, where the surfaces do not touch and cross",
            ));
        }
        Ok(curve)
    }

    /// Whether the cubic over a chart interval is as near both surfaces as
    /// rounding allows, or as the end where they touch is itself.
    fn cubic_is_exact(&self, i: usize, end: usize) -> bool {
        let off = |p: Point3| {
            (self.surfaces.iter())
                .map(|s| s.signed_distance(p).abs())
                .fold(0.0, f64::max)
        };
        let ends = [self.chart[i].point, self.chart[i + 1].point];
        let allowed = off(ends[end]) + 64.0 * f64::EPSILON * (1.0 + ends[end].norm());
        [0.25, 0.5, 0.75]
            .iter()
            .all(|&s| off(self.cubic_at(i, s).point) <= allowed)
    }

    /// The curve over a chart interval as the cubic with the chart's points
    /// and tangents at the ends. The parameter is the way gone along the
    /// first tangent, as it is everywhere else.
    fn cubic_at(&self, i: usize, s: f64) -> CurveDerivs {
        let (from, to) = (&self.chart[i], &self.chart[i + 1]);
        let chord = to.point - from.point;
        let length = chord.dot(from.tangent);
        // What is left of the chord and of the last tangent across the first.
        let aside = chord - from.tangent * length;
        let turn = (to.tangent / to.tangent.dot(from.tangent) - from.tangent) * length;
        let (quadratic, cubic) = (aside * 3.0 - turn, turn - aside * 2.0);
        let rate = 1.0 / (to.t - from.t);
        CurveDerivs {
            point: from.point
                + from.tangent * (length * s)
                + quadratic * (s * s)
                + cubic * (s * s * s),
            d1: (from.tangent * length + quadratic * (2.0 * s) + cubic * (3.0 * s * s)) * rate,
            d2: (quadratic * 2.0 + cubic * (6.0 * s)) * (rate * rate),
        }
    }

    /// The cubic at a parameter, where the curve is held as one.
    fn beside_a_touch(&self, t: f64) -> Option<CurveDerivs> {
        if self.cubic == [false; 2] {
            return None;
        }
        let (i, t) = self.locate(t);
        let held = (self.cubic[0] && i == 0) || (self.cubic[1] && i + 2 == self.chart.len());
        let (from, to) = (self.chart[i].t, self.chart[i + 1].t);
        held.then(|| self.cubic_at(i, (t - from) / (to - from)))
    }

    /// Whether the first and the last chart point are where the surfaces
    /// touch, and another curve of their intersection crosses this one.
    pub fn ends_where_surfaces_touch(&self) -> [bool; 2] {
        self.touching
    }

    /// The scale of the parametrisation at the first chart point.
    pub fn base_scale(&self) -> f64 {
        self.base_scale
    }

    /// The two surfaces the curve lies on.
    pub fn surfaces(&self) -> [&Surface; 2] {
        [&self.surfaces[0], &self.surfaces[1]]
    }

    /// The chart: points along the curve with increasing parameter.
    pub fn chart(&self) -> &[ChartPoint] {
        &self.chart
    }

    /// Whether the curve closes on itself.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The parameters of the first and last chart points.
    pub fn domain(&self) -> Interval {
        Interval::new(self.chart[0].t, self.chart[self.chart.len() - 1].t)
    }

    pub fn range(&self) -> ParamRange {
        ParamRange {
            interval: self.domain(),
            periodic: self.closed,
        }
    }

    /// The chart point at or before `t`, with `t` brought into the domain
    /// of a closed curve.
    fn locate(&self, t: f64) -> (usize, f64) {
        let domain = self.domain();
        let t = if self.closed {
            domain.low + (t - domain.low).rem_euclid(domain.length())
        } else {
            t
        };
        let after = self.chart.partition_point(|c| c.t <= t);
        (after.clamp(1, self.chart.len() - 1) - 1, t)
    }

    /// The unit tangent at a point of the curve.
    fn tangent_at(&self, p: Point3, like: Vec3) -> Vec3 {
        let normals = (
            self.surfaces[0].normal_near(p),
            self.surfaces[1].normal_near(p),
        );
        match normals
            .0
            .zip(normals.1)
            .and_then(|(a, b)| a.cross(b).normalized())
        {
            Some(tangent) => tangent,
            None => like,
        }
    }

    pub fn point(&self, t: f64) -> Point3 {
        if let Some(held) = self.beside_a_touch(t) {
            return held.point;
        }
        let (i, t) = self.locate(t);
        let (from, to) = (&self.chart[i], &self.chart[i + 1]);
        // Between chart points the parameter is the projection onto the
        // tangent at the chart point before, scaled to reach the next.
        let fraction = (t - from.t) / (to.t - from.t);
        let along = fraction * (to.point - from.point).dot(from.tangent);
        // Start on the chord, then pull onto both surfaces while keeping
        // the distance along the chart tangent.
        let mut p = from.point + (to.point - from.point) * fraction;
        for _ in 0..24 {
            let [(da, na), (db, nb)] = [0, 1].map(|i| self.surfaces[i].distance_and_normal(p));
            let rows = [
                na.unwrap_or(from.tangent),
                nb.unwrap_or(from.tangent),
                from.tangent,
            ];
            let residual = [-da, -db, along - (p - from.point).dot(from.tangent)];
            let Some(step) = solve3(rows, residual) else {
                break;
            };
            p += step;
            if step.norm() <= 1e-15 * (1.0 + p.norm()) {
                break;
            }
        }
        p
    }

    /// The point and chart-scaled first derivative, without the neighboring
    /// surface projections used to estimate the second derivative.
    pub fn point_and_derivative(&self, t: f64) -> (Point3, Vec3) {
        if let Some(held) = self.beside_a_touch(t) {
            return (held.point, held.d1);
        }
        let (i, _) = self.locate(t);
        let (from, to) = (&self.chart[i], &self.chart[i + 1]);
        let rate = (to.t - from.t) / (to.point - from.point).dot(from.tangent);
        let point = self.point(t);
        let tangent = self.tangent_at(point, from.tangent);
        (point, tangent / (tangent.dot(from.tangent) * rate))
    }

    pub fn derivs(&self, t: f64) -> CurveDerivs {
        if let Some(held) = self.beside_a_touch(t) {
            return held;
        }
        let (i, _) = self.locate(t);
        let (from, to) = (&self.chart[i], &self.chart[i + 1]);
        // Parameter per unit of distance along the chart tangent.
        let rate = (to.t - from.t) / (to.point - from.point).dot(from.tangent);
        let velocity = |p: Point3| {
            let tangent = self.tangent_at(p, from.tangent);
            // The point stays on the curve while its projection on the
            // chart tangent moves at 1 / rate.
            tangent / (tangent.dot(from.tangent) * rate)
        };
        let point = self.point(t);
        let d1 = velocity(point);
        // Differentiate the two support equations and the local chart plane.
        // Finite differences near a chart join mix two parameter speeds and
        // introduce noise into rolling-ball curvature and fitted surfaces.
        let exact = || -> Option<Vec3> {
            let mut normals = [Vec3::ZERO; 2];
            let mut rhs = [0.; 2];
            for i in 0..2 {
                let surface = &self.surfaces[i];
                let (u, v) = surface.parameters_of(point);
                let jet = surface.derivs2(u, v);
                let (du, dv) = (jet.first.du, jet.first.dv);
                let n = du.cross(dv).normalized()?;
                // Recover parameter rates using normalized tangent vectors,
                // avoiding a determinant scaled by the support's chart units.
                let (su, sv) = (du.norm(), dv.norm());
                let (au, av) = (du / su, dv / sv);
                let dot = au.dot(av);
                let det = 1. - dot * dot;
                if !det.is_finite() || det <= 64. * f64::EPSILON {
                    return None;
                }
                let (x, y) = (d1.dot(au), d1.dot(av));
                let (ut, vt) = ((x - dot * y) / (det * su), (y - dot * x) / (det * sv));
                let bend = jet.duu * (ut * ut) + jet.duv * (2. * ut * vt) + jet.dvv * (vt * vt);
                normals[i] = n;
                rhs[i] = n.dot(bend);
            }
            let d2 = solve3([normals[0], normals[1], from.tangent], [rhs[0], rhs[1], 0.])?;
            d2.is_finite().then_some(d2)
        };
        // Singular parameter charts retain the previous bounded difference
        // estimate. Regular support charts use exact second support partials.
        let d2 = exact().unwrap_or_else(|| {
            let h = 1e-5 * (to.t - from.t);
            let domain = self.domain();
            let inside = |s: f64| self.closed || (domain.low..=domain.high).contains(&s);
            match (inside(t - h), inside(t + h)) {
                (true, true) => {
                    (velocity(self.point(t + h)) - velocity(self.point(t - h))) / (2.0 * h)
                }
                (false, true) => (velocity(self.point(t + h)) - d1) / h,
                (true, false) => (d1 - velocity(self.point(t - h))) / h,
                (false, false) => Vec3::ZERO,
            }
        });
        CurveDerivs { point, d1, d2 }
    }

    /// The parameter of the point of the curve nearest to `p`, for a point
    /// on or near the curve.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        // A long chart interval can pass close to the query even when both
        // endpoints are farther away than a point on a neighbouring branch.
        // Choose an interval by its chord, then refine that interval and its
        // neighbours on the exact supports.
        let distance = |i: usize| {
            let a = self.chart[i].point;
            let chord = self.chart[i + 1].point - a;
            let t = ((p - a).dot(chord) / chord.norm_squared()).clamp(0., 1.);
            (p - (a + chord * t)).norm_squared()
        };
        let last = self.chart.len() - 2;
        let nearest = (0..=last)
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
            .expect("a chart has intervals");
        let candidates = [
            nearest,
            if nearest > 0 {
                nearest - 1
            } else if self.closed {
                last
            } else {
                0
            },
            if nearest < last {
                nearest + 1
            } else if self.closed {
                0
            } else {
                last
            },
        ];
        let mut best = (f64::INFINITY, self.chart[nearest].t);
        for (index, &i) in candidates.iter().enumerate() {
            if candidates[..index].contains(&i) {
                continue;
            }
            let (from, to) = (&self.chart[i], &self.chart[i + 1]);
            let rate = (to.t - from.t) / (to.point - from.point).dot(from.tangent);
            let mut t = (from.t + rate * (p - from.point).dot(from.tangent)).clamp(from.t, to.t);
            // Close in on the foot of the perpendicular from `p`.
            for _ in 0..8 {
                let d = self.derivs(t);
                let step = (p - d.point).dot(d.d1) / d.d1.norm_squared();
                let next = (t + step).clamp(from.t, to.t);
                if (next - t).abs() <= 1e-15 * (1.0 + t.abs()) {
                    break;
                }
                t = next;
            }
            let gap = self.point(t).distance(p);
            if gap < best.0 {
                best = (gap, t);
            }
        }
        // Give the periodic seam its first chart parameter, regardless of
        // which adjacent interval won the distance comparison.
        if self.closed && best.1 == self.domain().high {
            self.domain().low
        } else {
            best.1
        }
    }

    /// The image of the curve, and whether it runs the other way from the
    /// images of its points: the cross product of two normals reverses
    /// under a reflection unless one of the surfaces reverses its normal
    /// too.
    pub fn transformed(&self, transform: &Transform) -> (IntersectionCurve, bool) {
        let points: Vec<Point3> = self
            .chart
            .iter()
            .map(|c| transform.point(c.point))
            .collect();
        let second = points[1];
        let image = IntersectionCurve::with_base(
            self.surfaces[0].transformed(transform),
            self.surfaces[1].transformed(transform),
            points,
            self.closed,
            self.chart[0].t * transform.scale(),
            self.base_scale,
        )
        .expect("the image of a valid chart is a valid chart");
        let reversed = image.chart[1].point != second;
        (image, reversed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cylinder, Plane, Sphere};
    use std::f64::consts::TAU;

    /// The curve where a cylinder of radius 1/2 along x leaves the +x side
    /// of a cylinder of radius 1 along z.
    fn saddle() -> (IntersectionCurve, Surface, Surface) {
        let upright: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X)
            .unwrap()
            .into();
        let across: Surface = Cylinder::new(Vec3::ZERO, Vec3::X, 0.5, Vec3::Y)
            .unwrap()
            .into();
        let n = 24;
        let points: Vec<Point3> = (0..=n)
            .map(|i| {
                let angle = TAU * (i % n) as f64 / n as f64;
                let (y, z) = (0.5 * angle.cos(), 0.5 * angle.sin());
                Vec3::new((1.0 - y * y).sqrt(), y, z)
            })
            .collect();
        let curve = IntersectionCurve::new(upright.clone(), across.clone(), points, true).unwrap();
        (curve, upright, across)
    }

    #[test]
    fn every_point_lies_on_both_surfaces() {
        let (curve, upright, across) = saddle();
        let domain = curve.domain();
        for i in 0..=1000 {
            let t = domain.at(i as f64 / 1000.0);
            let p = curve.point(t);
            assert!(
                upright.signed_distance(p).abs() < 1e-14 && across.signed_distance(p).abs() < 1e-14
            );
            assert!(p.x > 0.0, "the curve stays on its own branch");
            assert!(
                (curve.parameter_of(p) - t).abs() < 1e-9 || i == 1000,
                "t {t} against {}",
                curve.parameter_of(p)
            );
        }
        // The chart points are where the chart says.
        for chart in curve.chart() {
            assert!(curve.point(chart.t).distance(chart.point) < 1e-14);
        }
        assert!(curve.range().periodic);
        assert!(
            curve
                .point(domain.low - 0.25)
                .distance(curve.point(domain.high - 0.25))
                < 1e-13
        );
    }

    #[test]
    fn first_order_evaluation_preserves_traced_curves_at_chart_boundaries() {
        let (closed, a, b) = saddle();
        let points = closed.chart().iter().take(8).map(|c| c.point).collect();
        let open = IntersectionCurve::new(a, b, points, false).unwrap();
        for curve in [closed, open] {
            let mut parameters: Vec<_> = (-2..=102)
                .map(|i| curve.domain().at(i as f64 / 100.))
                .collect();
            for chart in curve.chart() {
                parameters.extend([chart.t - 1e-10, chart.t, chart.t + 1e-10]);
            }
            for t in parameters {
                let d = curve.derivs(t);
                assert_eq!(curve.point_and_derivative(t), (d.point, d.d1));
            }
        }
    }

    #[test]
    fn the_tangent_is_the_cross_product_of_the_normals_and_is_continuous() {
        let (curve, upright, across) = saddle();
        for chart in &curve.chart()[1..curve.chart().len() - 1] {
            let (before, after) = (curve.derivs(chart.t - 1e-9), curve.derivs(chart.t + 1e-9));
            // The direction is continuous at chart points; the speed
            // steps by the square of the angle between chords.
            let (b, a) = (
                before.d1.normalized().unwrap(),
                after.d1.normalized().unwrap(),
            );
            assert!(b.distance(a) < 1e-6);
            assert!((before.d1.norm() / after.d1.norm() - 1.0).abs() < 0.1);
            let expected = upright
                .normal_near(chart.point)
                .unwrap()
                .cross(across.normal_near(chart.point).unwrap());
            assert!(
                after
                    .d1
                    .normalized()
                    .unwrap()
                    .distance(expected.normalized().unwrap())
                    < 1e-8
            );
        }
        // The derivative agrees with differences.
        let t = curve.domain().at(0.3137);
        let h = 1e-6;
        let d = curve.derivs(t);
        let numeric = (curve.point(t + h) - curve.point(t - h)) / (2.0 * h);
        assert!(d.d1.distance(numeric) < 1e-8);
        let numeric = (curve.derivs(t + h).d1 - curve.derivs(t - h).d1) / (2.0 * h);
        assert!(d.d2.distance(numeric) < 1e-4);
    }

    #[test]
    fn support_curvature_stays_exact_at_both_sides_of_chart_joins() {
        let plane: Surface = Plane::new(Vec3::Z * 0.3, Vec3::Z, Vec3::X).unwrap().into();
        let sphere: Surface = Sphere::new(Vec3::ZERO, 1., Vec3::Z, Vec3::X)
            .unwrap()
            .into();
        let radius = (1.0_f64 - 0.09).sqrt();
        let points = (0..=12)
            .map(|i| {
                let angle = i as f64 * 0.19;
                Vec3::new(radius * angle.cos(), radius * angle.sin(), 0.3)
            })
            .collect();
        let curve = IntersectionCurve::new(plane, sphere, points, false).unwrap();
        for chart in &curve.chart()[1..curve.chart().len() - 1] {
            for offset in [-1e-10, 0., 1e-10] {
                let d = curve.derivs(chart.t + offset);
                let curvature = d.d1.cross(d.d2).norm() / d.d1.norm().powi(3);
                assert!((curvature - 1. / radius).abs() < 1e-11);
                assert!(d.d2.z.abs() < 1e-12);
                assert!((d.point.dot(d.d2) + d.d1.norm_squared()).abs() < 1e-11);
            }
        }
    }

    #[test]
    fn a_plane_and_a_sphere_meet_in_an_exact_circle() {
        let plane: Surface = Plane::new(Vec3::Z * 0.3, Vec3::Z, Vec3::X).unwrap().into();
        let sphere: Surface = Sphere::new(Vec3::ZERO, 1.0, Vec3::Z, Vec3::X)
            .unwrap()
            .into();
        let radius = (1.0_f64 - 0.09).sqrt();
        // Given clockwise: plane normal × sphere normal runs anticlockwise about z.
        let points: Vec<Point3> = (0..=12)
            .map(|i| {
                let angle = -TAU * (i % 12) as f64 / 12.0;
                Vec3::new(radius * angle.cos(), radius * angle.sin(), 0.3)
            })
            .collect();
        let curve = IntersectionCurve::new(plane, sphere, points.clone(), true).unwrap();
        assert!(
            curve.chart()[1].point.distance(points[11]) < 1e-15,
            "the chart was reversed to run with the tangent"
        );
        for i in 0..200 {
            let p = curve.point(curve.domain().at(i as f64 / 200.0));
            assert!((p.z - 0.3).abs() < 1e-15 && (p.x.hypot(p.y) - radius).abs() < 1e-15);
        }
        // Under a reflection the image runs against the images of the points.
        let mirror = Transform::reflection(Vec3::ZERO, Vec3::X).unwrap();
        let (image, reversed) = curve.transformed(&mirror);
        assert!(reversed);
        assert!(image.point(image.domain().at(0.4)).z - 0.3 < 1e-15);
        let (_, reversed) = curve.transformed(&Transform::translation(Vec3::X));
        assert!(!reversed);
    }

    #[test]
    fn bad_charts_are_refused() {
        let plane: Surface = Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into();
        let sphere: Surface = Sphere::new(Vec3::ZERO, 1.0, Vec3::Z, Vec3::X)
            .unwrap()
            .into();
        let one = vec![Vec3::X];
        assert!(IntersectionCurve::new(plane.clone(), sphere.clone(), one, false).is_err());
        // Tangent surfaces have no intersection direction.
        let touching: Surface = Plane::new(Vec3::Z, Vec3::Z, Vec3::X).unwrap().into();
        assert!(
            IntersectionCurve::new(touching, sphere.clone(), vec![Vec3::Z, Vec3::Z], false)
                .is_err()
        );
        // Half a turn between chart points is too coarse.
        let coarse = vec![Vec3::X, -Vec3::X, Vec3::X, -Vec3::X];
        assert!(IntersectionCurve::new(plane, sphere, coarse, true).is_err());
    }
}
