//! Intersection invariance under a change of parameter origin and knot spacing.
use openkernel_geom::{
    intersect_curve_surface, Curve, Cylinder, KnotVector, Line, NurbsCurve, Plane, Sphere, Surface,
};
use openkernel_math::{Interval, Vec3};

#[test]
fn changing_line_origin_preserves_contact_class() {
    let tol = 1e-8;
    for r in [1., 1e-4, 1e-5] {
        for surface in [
            Surface::from(Sphere::new(Vec3::ZERO, r, Vec3::Z, Vec3::X).unwrap()),
            Surface::from(Cylinder::new(Vec3::ZERO, Vec3::Z, r, Vec3::X).unwrap()),
        ] {
            for (delta, n) in [(-4., 2), (0., 1), (4., 0)] {
                for origin in [0., 400.] {
                    let line = Curve::Line(
                        Line::new(Vec3::new(-origin, r + delta * tol, 0.), Vec3::X).unwrap(),
                    );
                    let hits = intersect_curve_surface(
                        &line,
                        Interval::new(origin - 2., origin + 2.),
                        &surface,
                        tol,
                    );
                    assert_eq!(
                        hits.parameters.len(),
                        n,
                        "r {r} delta {delta} origin {origin} {surface:?}"
                    );
                    for t in hits.parameters {
                        assert!(
                            surface.distance_to(line.point(t)) <= tol,
                            "r {r} delta {delta} origin {origin} t {t} gap {} {surface:?}",
                            surface.distance_to(line.point(t))
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn narrow_nurbs_spans_retain_all_crossings() {
    let plane = Surface::Plane(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap());
    for width in [0.1, 0.00001] {
        let t = 0.231;
        let knots = KnotVector::new(vec![0., 0., t - width, t, t + width, 1., 1.]).unwrap();
        let poles = [2., 1., -1., 1., 2.]
            .into_iter()
            .enumerate()
            .map(|(i, z)| Vec3::new(i as f64, 0., z))
            .collect();
        let curve = Curve::Nurbs(NurbsCurve::new(1, knots, poles, None).unwrap());
        let hits = intersect_curve_surface(&curve, Interval::new(0., 1.), &plane, 1e-8);
        assert_eq!(hits.parameters.len(), 2, "{width}");
        for (t, x) in hits.parameters.into_iter().zip([1.5, 2.5]) {
            assert!(curve.point(t).distance(Vec3::X * x) < 1e-8)
        }
    }
}

#[test]
fn adjacent_short_spans_have_four_plane_hits() {
    let plane = Surface::Plane(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap());
    let knots = KnotVector::new(vec![0., 0., 0.231, 0.232, 0.233, 0.234, 0.235, 1., 1.]).unwrap();
    let poles = [2., 1., -1., 1., -1., 1., 2.]
        .into_iter()
        .enumerate()
        .map(|(i, z)| Vec3::new(i as f64, 0., z))
        .collect();
    let curve = Curve::Nurbs(NurbsCurve::new(1, knots, poles, None).unwrap());
    let hits = intersect_curve_surface(&curve, Interval::new(0., 1.), &plane, 1e-8);
    assert_eq!(hits.parameters.len(), 4, "{hits:?}");
}
