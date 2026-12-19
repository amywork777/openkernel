//! Local monotone chart map. The stored intersection curve is never changed.
use openkernel_geom::Curve;

pub(super) fn adjacent(t: f64, increasing: bool) -> f64 {
    if t == 0. {
        return if increasing {
            f64::from_bits(1)
        } else {
            -f64::from_bits(1)
        };
    }
    f64::from_bits(if (t > 0.) == increasing {
        t.to_bits() + 1
    } else {
        t.to_bits() - 1
    })
}

pub(super) struct Jet {
    pub value: f64,
    pub first: f64,
    pub second: f64,
}

struct Segment {
    start: f64,
    width: f64,
    a: f64,
    b: f64,
    // Endpoint derivatives with respect to this segment's unit interval.
    slopes: [f64; 2],
    bends: [f64; 2],
}

pub(super) struct Parameter {
    breaks: Vec<f64>,
    segments: Vec<Segment>,
    lengths: Vec<(f64, f64)>,
}

fn intersection(curve: &Curve) -> bool {
    match curve {
        Curve::Trimmed(t) => intersection(t.basis()),
        Curve::Intersection(_) => true,
        _ => false,
    }
}

// Positive Bezier derivative controls certify a monotone map.
fn monotone(a: f64, b: f64, slopes: [f64; 2], bends: [f64; 2]) -> bool {
    let [m, n] = slopes;
    let [aa, bb] = bends;
    // Translation does not affect monotonicity. Keep the controls relative
    // to the segment origin, as in at(): adding a large origin can collapse
    // distinct controls of a short interval to the same floating-point value.
    let h = b - a;
    let controls = [
        0.,
        m / 5.,
        2. * m / 5. + aa / 20.,
        h - 2. * n / 5. + bb / 20.,
        h - n / 5.,
        h,
    ];
    controls.iter().all(|x| x.is_finite()) && controls.windows(2).all(|w| w[1] > w[0])
}

impl Parameter {
    pub fn new(
        curve: &Curve,
        start: f64,
        end: f64,
        native: &[f64],
        distances: &[f64],
        total: f64,
    ) -> Option<Self> {
        if !intersection(curve) {
            return Some(Self {
                breaks: native.to_vec(),
                segments: Vec::new(),
                lengths: native
                    .iter()
                    .copied()
                    .zip(distances.iter().copied())
                    .collect(),
            });
        }
        let delta = end - start;
        let breaks: Vec<_> = distances.iter().map(|s| s / total).collect();
        // Stopping faces may retain a strip beyond either trimmed endpoint.
        // Those stations still use the underlying intersection curve: carry
        // its chart map across every join in the stop-search range instead of
        // extrapolating one chart's polynomial across a different chart.
        let range = curve.range();
        let (low, high) = if let Some(period) = range.period() {
            (start.min(end) - period, start.max(end) + period)
        } else {
            (range.interval.low, range.interval.high)
        };
        let mut outer = curve.breaks_within(low, high);
        outer.extend([low, high]);
        let mut outer: Vec<_> = outer.into_iter().map(|t| (t - start) / delta).collect();
        outer.sort_by(f64::total_cmp);
        outer.dedup();
        let distance = |a, b| {
            super::length(
                |s| curve.derivative(start + delta * (a + s)).norm() * delta.abs(),
                b - a,
            )
        };
        let mut before = Vec::new();
        let (mut at, mut length) = (0., 0.);
        for &a in outer.iter().rev().filter(|&&a| a < 0.) {
            length -= distance(a, at);
            before.push((a, length));
            at = a;
            if -length >= super::MAX_STOP_EXTENSION * total {
                break;
            }
        }
        before.reverse();
        let mut extended: Vec<_> = before;
        extended.extend(native.iter().copied().zip(distances.iter().copied()));
        let (mut at, mut length) = (1., total);
        for &b in outer.iter().filter(|&&b| b > 1.) {
            length += distance(at, b);
            extended.push((b, length));
            at = b;
            if length - total >= super::MAX_STOP_EXTENSION * total {
                break;
            }
        }
        let mut segments = Vec::new();
        for w in extended.windows(2) {
            let [(a, sa), (b, sb)] = [w[0], w[1]];
            let [ta, tb] = [start + delta * a, start + delta * b];
            // Select each chart's own endpoint jet, including reversed rails.
            let inside = |mut t: f64, direction: f64| {
                // Normalizing and restoring a breakpoint can round by an ulp.
                for _ in 0..8 {
                    t = if direction > 0. {
                        adjacent(t, true)
                    } else {
                        adjacent(t, false)
                    };
                }
                t
            };
            let jets = [inside(ta, delta), inside(tb, -delta)].map(|t| curve.derivs(t));
            let velocities = jets.map(|j| j.d1 * delta);
            let distance = sb - sa;
            let slopes = velocities.map(|v| distance / v.norm());
            // Zero the tangential acceleration at chart joins. The resulting
            // geometric jet is C2, even when native chart speeds jump.
            let bends = [0, 1].map(|k| {
                let v = velocities[k];
                let acceleration = jets[k].d2 * delta.powi(2);
                -v.dot(acceleration) / v.norm_squared() * slopes[k].powi(2)
            });
            if !monotone(a, b, slopes, bends) {
                return None;
            }
            segments.push(Segment {
                start: sa / total,
                width: sb / total - sa / total,
                a,
                b,
                slopes,
                bends,
            });
        }
        Some(Self {
            breaks,
            segments,
            lengths: extended,
        })
    }

    // Radius is a function of physical distance, not the local fit
    // parameter. Sum complete native charts before the remaining smooth
    // span, including charts outside the original trimmed edge.
    pub fn distance(&self, native: f64, integral: impl Fn(f64, f64) -> f64) -> f64 {
        let i = self
            .lengths
            .partition_point(|&(at, _)| at <= native)
            .saturating_sub(1);
        let (at, distance) = self.lengths[i];
        distance + integral(at, native)
    }

    pub fn breaks(&self) -> &[f64] {
        &self.breaks
    }

    pub fn at(&self, u: f64) -> Option<Jet> {
        if self.segments.is_empty() {
            return Some(Jet {
                value: u,
                first: 1.,
                second: 0.,
            });
        }
        let i = self
            .segments
            .partition_point(|s| s.start <= u)
            .saturating_sub(1)
            .min(self.segments.len() - 1);
        let s = &self.segments[i];
        let x = (u - s.start) / s.width;
        let h = s.b - s.a;
        let [m, n] = s.slopes;
        let [aa, bb] = s.bends;
        let c = aa * 0.5;
        let d = 10. * h - 6. * m - 4. * n - 1.5 * aa + 0.5 * bb;
        let e = -15. * h + 8. * m + 7. * n + 1.5 * aa - bb;
        let f = 6. * h - 3. * m - 3. * n - 0.5 * aa + 0.5 * bb;
        let jet = Jet {
            value: s.a + x * (m + x * (c + x * (d + x * (e + x * f)))),
            first: (m + x * (2. * c + x * (3. * d + x * (4. * e + x * 5. * f)))) / s.width,
            second: (2. * c + x * (6. * d + x * (12. * e + x * 20. * f))) / s.width.powi(2),
        };
        (jet.value.is_finite() && jet.first.is_finite() && jet.second.is_finite() && jet.first > 0.)
            .then_some(jet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonicity_is_independent_of_the_parameter_origin() {
        for a in [0.0_f64, 1., 1024.] {
            let width = 6. * f64::EPSILON * a.max(1.);
            let b = a + width;
            let h = b - a;
            assert!(monotone(a, b, [1.05 * h; 2], [0.; 2]), "origin {a}");
            assert!(!monotone(a, b, [2. * h; 2], [0.; 2]));
            assert!(!monotone(a, a, [0.; 2], [0.; 2]));
        }
    }

    #[test]
    fn quintic_map_has_exact_endpoints_and_one_sided_jets() {
        let parameter = Parameter {
            breaks: vec![0., 0.4, 1.],
            lengths: vec![(0., 0.), (0.3, 0.4), (1., 1.)],
            segments: vec![
                Segment {
                    start: 0.,
                    width: 0.4,
                    a: 0.,
                    b: 0.3,
                    slopes: [0.25, 0.35],
                    bends: [0., 0.],
                },
                Segment {
                    start: 0.4,
                    width: 0.6,
                    a: 0.3,
                    b: 1.,
                    slopes: [0.6, 0.8],
                    bends: [0., 0.],
                },
            ],
        };
        assert_eq!(parameter.at(0.).unwrap().value, 0.);
        assert_eq!(parameter.at(0.4).unwrap().value, 0.3);
        assert!((parameter.at(1.).unwrap().value - 1.).abs() < 1e-15);
        for (u, expected) in [(0., 0.25 / 0.4), (0.4, 0.6 / 0.6), (1., 0.8 / 0.6)] {
            assert!((parameter.at(u).unwrap().first - expected).abs() < 1e-14);
        }
        for i in 1..1000 {
            let u = i as f64 / 1000.;
            let jet = parameter.at(u).unwrap();
            let h = 1e-6;
            let numerical = (parameter.at(u + h).unwrap().value
                - parameter.at(u - h).unwrap().value)
                / (2. * h);
            if (u - 0.4).abs() > h {
                assert!((numerical - jet.first).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn intersection_chart_map_preserves_locus_and_continuous_geometric_jets() {
        use openkernel_geom::{Cylinder, IntersectionCurve};
        use openkernel_math::{Frame, Vec3};
        use std::f64::consts::TAU;
        for scale in [0.1, 1., 10.] {
            for rotated in [false, true] {
                let frame = if rotated {
                    Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                for closed in [false, true] {
                    let surfaces = [
                        Cylinder::new(frame.origin(), frame.z(), scale, frame.x()).unwrap(),
                        Cylinder::new(frame.origin(), frame.x(), 0.5 * scale, frame.y()).unwrap(),
                    ];
                    let points = (0..=if closed { 24 } else { 18 })
                        .map(|i| {
                            let q = (i % 24) as f64 / 24.;
                            let angle = TAU * (q + 0.04 * (TAU * q).sin());
                            let (y, z) = (0.5 * angle.cos(), 0.5 * angle.sin());
                            frame.origin() + frame.vector((1. - y * y).sqrt(), y, z) * scale
                        })
                        .collect();
                    let intersection = IntersectionCurve::new(
                        surfaces[0].into(),
                        surfaces[1].into(),
                        points,
                        closed,
                    )
                    .unwrap();
                    let extent = [
                        intersection.chart()[0].t,
                        intersection.chart().last().unwrap().t,
                    ];
                    let curve = Curve::Intersection(intersection);
                    for reverse in [false, true] {
                        let [start, end] = if reverse {
                            [extent[1], extent[0]]
                        } else {
                            extent
                        };
                        let delta = end - start;
                        let mut native = vec![0., 1.];
                        native.extend(
                            curve
                                .breaks_within(start.min(end), start.max(end))
                                .into_iter()
                                .map(|t| (t - start) / delta),
                        );
                        native.sort_by(f64::total_cmp);
                        let mut sums = vec![0.];
                        for w in native.windows(2) {
                            let distance = super::super::length(
                                |s| {
                                    curve.derivative(start + delta * (w[0] + s)).norm()
                                        * delta.abs()
                                },
                                w[1] - w[0],
                            );
                            sums.push(sums.last().unwrap() + distance);
                        }
                        let total = *sums.last().unwrap();
                        let map =
                            Parameter::new(&curve, start, end, &native, &sums, total).unwrap();
                        let jet = |u| {
                            let mapped = map.at(u).unwrap();
                            let raw = curve.derivs(start + delta * mapped.value);
                            (
                                raw.d1 * (delta * mapped.first),
                                raw.d2 * (delta * mapped.first).powi(2)
                                    + raw.d1 * (delta * mapped.second),
                            )
                        };
                        for &u in &map.breaks()[1..map.breaks().len() - 1] {
                            let (lv, la) = jet(u - 1e-10);
                            let (rv, ra) = jet(u + 1e-10);
                            assert!(
                                lv.distance(rv) < 1e-7 * total,
                                "velocity jump {}",
                                lv.distance(rv)
                            );
                            assert!((lv.norm() - total).abs() < 1e-7 * total);
                            assert!(
                                la.distance(ra) < 1e-6 * total,
                                "acceleration jump {}",
                                la.distance(ra)
                            );
                        }
                        for i in 0..=100 {
                            let mapped = map.at(i as f64 / 100.).unwrap();
                            assert!((-1e-14..=1. + 1e-14).contains(&mapped.value));
                            let p = curve.point(start + delta * mapped.value);
                            for surface in surfaces {
                                let d = p - surface.point;
                                let radial = d - surface.axis * d.dot(surface.axis);
                                assert!((radial.norm() - surface.radius).abs() < 1e-10 * scale);
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn extended_intersection_rail_keeps_geometric_jets_across_chart_joins() {
        use openkernel_geom::{Cylinder, IntersectionCurve};
        use openkernel_math::{Frame, Vec3};
        use std::f64::consts::TAU;
        for scale in [0.1, 1., 10.] {
            let frame =
                Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.)).unwrap();
            for closed in [false, true] {
                let surfaces = [
                    Cylinder::new(frame.origin(), frame.z(), scale, frame.x()).unwrap(),
                    Cylinder::new(frame.origin(), frame.x(), 0.5 * scale, frame.y()).unwrap(),
                ];
                let points = (0..=if closed { 24 } else { 18 })
                    .map(|i| {
                        let q = (i % 24) as f64 / 24.;
                        let angle = TAU * (q + 0.04 * (TAU * q).sin());
                        let (y, z) = (0.5 * angle.cos(), 0.5 * angle.sin());
                        frame.origin() + frame.vector((1. - y * y).sqrt(), y, z) * scale
                    })
                    .collect();
                let held =
                    IntersectionCurve::new(surfaces[0].into(), surfaces[1].into(), points, closed)
                        .unwrap();
                let chart: Vec<_> = held.chart().iter().map(|p| p.t).collect();
                let curve = Curve::Intersection(held);
                // Stop planes can extend the retained strip beyond either
                // trimmed endpoint and across a neighbouring native chart.
                let extent = [
                    chart[4] + 0.02 * (chart[5] - chart[4]),
                    chart[8] - 0.02 * (chart[8] - chart[7]),
                ];
                for reverse in [false, true] {
                    let [start, end] = if reverse {
                        [extent[1], extent[0]]
                    } else {
                        extent
                    };
                    let delta = end - start;
                    let mut native = vec![0., 1.];
                    native.extend(
                        curve
                            .breaks_within(start.min(end), start.max(end))
                            .into_iter()
                            .map(|t| (t - start) / delta),
                    );
                    native.sort_by(f64::total_cmp);
                    let mut sums = vec![0.];
                    for w in native.windows(2) {
                        let d = super::super::length(
                            |s| curve.derivative(start + delta * (w[0] + s)).norm() * delta.abs(),
                            w[1] - w[0],
                        );
                        sums.push(sums.last().unwrap() + d);
                    }
                    let total = *sums.last().unwrap();
                    let map = Parameter::new(&curve, start, end, &native, &sums, total).unwrap();
                    for t in [chart[4], chart[8]] {
                        let target = (t - start) / delta;
                        let (mut a, mut b) = (-0.25, 1.25);
                        for _ in 0..60 {
                            let m = (a + b) * 0.5;
                            if map.at(m).unwrap().value < target {
                                a = m;
                            } else {
                                b = m;
                            }
                        }
                        let u = (a + b) * 0.5;
                        let jet = |u| {
                            let mapped = map.at(u).unwrap();
                            let raw = curve.derivs(start + delta * mapped.value);
                            (
                                raw.d1 * (delta * mapped.first),
                                raw.d2 * (delta * mapped.first).powi(2)
                                    + raw.d1 * (delta * mapped.second),
                            )
                        };
                        let (lv, la) = jet(u - 1e-9);
                        let (rv, ra) = jet(u + 1e-9);
                        assert!(
                            lv.distance(rv) < 1e-6 * total,
                            "extended chart velocity jump {} at {u}",
                            lv.distance(rv)
                        );
                        assert!(
                            la.distance(ra) < 1e-5 * total,
                            "extended chart acceleration jump {} at {u}",
                            la.distance(ra)
                        );
                        assert!((lv.norm() - total).abs() < 1e-6 * total);
                    }
                }
            }
        }
    }
    #[test]
    fn extended_rail_distance_preserves_the_analytic_radius_law() {
        use openkernel_geom::{Cylinder, IntersectionCurve, Plane};
        use openkernel_math::{Frame, Vec3};
        use std::f64::consts::TAU;
        for radius in [0.1, 1., 10.] {
            let frame =
                Frame::from_z(Vec3::new(12., -4., 8.) * radius, Vec3::new(1., 2., 3.)).unwrap();
            for closed in [false, true] {
                let points = (0..=if closed { 24 } else { 18 })
                    .map(|i| {
                        let q = (i % 24) as f64 / 24.;
                        let angle = TAU * (q + 0.04 * (TAU * q).sin());
                        frame.origin() + frame.vector(angle.cos(), angle.sin(), 0.) * radius
                    })
                    .collect();
                let held = IntersectionCurve::new(
                    Plane::new(frame.origin(), frame.z(), frame.x())
                        .unwrap()
                        .into(),
                    Cylinder::new(frame.origin(), frame.z(), radius, frame.x())
                        .unwrap()
                        .into(),
                    points,
                    closed,
                )
                .unwrap();
                let chart: Vec<_> = held.chart().iter().map(|p| p.t).collect();
                let curve = Curve::Intersection(held);
                // Include both periodic-seam sides, and both rail directions.
                let starts: &[usize] = if closed { &[0, 4, 20] } else { &[4] };
                for &k in starts {
                    let extent = [
                        chart[k] + 0.02 * (chart[k + 1] - chart[k]),
                        chart[k + 4] - 0.02 * (chart[k + 4] - chart[k + 3]),
                    ];
                    for reverse in [false, true] {
                        let [start, end] = if reverse {
                            [extent[1], extent[0]]
                        } else {
                            extent
                        };
                        let delta = end - start;
                        let integral = |a, b| {
                            super::super::length(
                                |x| curve.derivative(start + delta * (a + x)).norm() * delta.abs(),
                                b - a,
                            )
                        };
                        let mut native = vec![0., 1.];
                        native.extend(
                            curve
                                .breaks_within(start.min(end), start.max(end))
                                .into_iter()
                                .map(|t| (t - start) / delta),
                        );
                        native.sort_by(f64::total_cmp);
                        let mut sums = vec![0.];
                        for w in native.windows(2) {
                            sums.push(sums.last().unwrap() + integral(w[0], w[1]));
                        }
                        let total = *sums.last().unwrap();
                        let map =
                            Parameter::new(&curve, start, end, &native, &sums, total).unwrap();
                        let from = curve.point(start) - frame.origin();
                        for u in [-0.24, -0.1, -0.02, 0., 0.4, 1., 1.02, 1.1, 1.24] {
                            let mapped = map.at(u).unwrap();
                            let to = curve.point(start + delta * mapped.value) - frame.origin();
                            let angle = from.cross(to).dot(frame.z()).atan2(from.dot(to));
                            let exact = radius * angle * delta.signum();
                            let measured = map.distance(mapped.value, integral);
                            assert!(
                                (measured - exact).abs() < 2e-11 * radius,
                                "distance error {} at {u}",
                                measured - exact
                            );
                            // A linearly varying ball must use that same signed
                            // arc length when a stop lies outside the edge.
                            let ball = 0.02 * radius + 0.01 * radius * measured / total;
                            let expected = 0.02 * radius + 0.01 * radius * exact / total;
                            assert!((ball - expected).abs() < 2e-12 * radius);
                        }
                    }
                }
            }
        }
    }
}
