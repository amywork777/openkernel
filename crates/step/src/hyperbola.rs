//! Bounded, positive-branch hyperbolas as exact rational quadratics.
use openkernel_geom::{Curve, KnotVector, NurbsCurve};
use openkernel_math::Vec3;

/// The axes include their semi-axis lengths. Project both endpoints
/// onto the sinh axis to recover the directed parameter interval.
/// The middle pole is where the endpoint tangents meet.
pub(super) fn span(origin: Vec3, x: Vec3, y: Vec3, ends: [Vec3; 2], tol: f64) -> Option<Curve> {
    let [a, b] = ends.map(|p| ((p - origin).dot(y) / y.dot(y)).asinh());
    let weight = ((b - a) * 0.5).cosh();
    let pole = |t: f64, w: f64| origin + (x * t.cosh() + y * t.sinh()) / w;
    let points = vec![pole(a, 1.), pole((a + b) * 0.5, weight), pole(b, 1.)];
    if a == b || points[0].distance(ends[0]) > tol || points[2].distance(ends[1]) > tol {
        return None;
    }
    let knots = KnotVector::new(vec![0., 0., 0., 1., 1., 1.]).ok()?;
    NurbsCurve::new(2, knots, points, Some(vec![1., weight, 1.]))
        .ok()
        .map(Curve::Nurbs)
}
