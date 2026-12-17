use openkernel_geom::{Cylinder, IntersectionCurve};
use openkernel_math::{Frame, Vec3};
use std::f64::consts::TAU;

#[test]
fn cylinder_intersection_acceleration_obeys_both_support_equations_at_chart_joins() {
    for scale in [0.1, 1., 10.] {
        for oblique in [false, true] {
            let frame = if oblique {
                Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.)).unwrap()
            } else {
                Frame::world()
            };
            for closed in [false, true] {
                let first = Cylinder::new(frame.origin(), frame.z(), scale, frame.x()).unwrap();
                let second =
                    Cylinder::new(frame.origin(), frame.x(), 0.5 * scale, frame.y()).unwrap();
                let last = if closed { 24 } else { 18 };
                let points = (0..=last)
                    .map(|i| {
                        let q = (i % 24) as f64 / 24.;
                        let angle = TAU * (q + 0.04 * (TAU * q).sin());
                        let (y, z) = (0.5 * angle.cos(), 0.5 * angle.sin());
                        frame.origin() + frame.vector((1. - y * y).sqrt(), y, z) * scale
                    })
                    .collect();
                let curve =
                    IntersectionCurve::new(first.into(), second.into(), points, closed).unwrap();
                for chart in &curve.chart()[1..curve.chart().len() - 1] {
                    // Chart speeds are format-defined, but the geometric
                    // tangent and curvature must agree from both sides.
                    let h = 1e-10 * scale;
                    let left = curve.derivs(chart.t - h);
                    let right = curve.derivs(chart.t + h);
                    let lt = left.d1.normalized().unwrap();
                    let rt = right.d1.normalized().unwrap();
                    assert!(lt.distance(rt) < 1e-7);
                    let lc = (left.d2 - lt * lt.dot(left.d2)) / left.d1.norm_squared();
                    let rc = (right.d2 - rt * rt.dot(right.d2)) / right.d1.norm_squared();
                    assert!(lc.distance(rc) * scale < 1e-7);

                    for offset in [-1e-10 * scale, 0., 1e-10 * scale] {
                        let jet = curve.derivs(chart.t + offset);
                        let p = jet.point - frame.origin();
                        for axis in [frame.z(), frame.x()] {
                            let radial = p - axis * p.dot(axis);
                            let transverse = jet.d1 - axis * jet.d1.dot(axis);
                            let residual = radial.dot(jet.d2) + transverse.norm_squared();
                            assert!(
                                residual.abs() < 1e-10 * jet.d1.norm_squared(),
                                "scale {scale} oblique {oblique} closed {closed} t {} residual {residual}",
                                chart.t + offset,
                            );
                        }
                    }
                }
            }
        }
    }
}
