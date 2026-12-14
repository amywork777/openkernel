use openkernel_geom::{intersect_surfaces, Curve, Cylinder, Surface, SurfaceMeeting};
use openkernel_math::{Frame, Interval, Vec3};
use openkernel_topo::Sense;
use std::f64::consts::TAU;

// Each cross-section of the small cylinder lies strictly inside |y|<1,
// so x = ±sqrt(1-y²) gives two separate closed branches.
fn branches(radius: f64, reverse: bool) {
    let a = Surface::Cylinder(Cylinder::new(Vec3::ZERO, Vec3::Z, 1., Vec3::X).unwrap());
    let b = Surface::Cylinder(
        Cylinder::new(Vec3::new(0., 0.2, 0.123), Vec3::X, radius, Vec3::Y).unwrap(),
    );
    let (first, second) = if reverse { (&b, &a) } else { (&a, &b) };
    let window = [Interval::new(0., TAU), Interval::new(-2., 2.)];
    let SurfaceMeeting::Curves(curves) = intersect_surfaces(first, second, window, 1e-8).unwrap()
    else {
        panic!("distinct cylinders")
    };
    assert_eq!(curves.len(), 2, "radius {radius} reverse {reverse}");
    // Keep the untrimmed results as construction geometry. Both
    // curves share the same two supports and geometric-owner rings.
    let mut body = openkernel_model::sphere(&Frame::world(), 4.).unwrap();
    body.add_surface(a.clone(), Sense::Negative);
    body.add_surface(b.clone(), Sense::Positive);
    for c in curves {
        body.add_curve(c, Sense::Positive);
    }
    let input = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let restored = openkernel_xt::read_text(&input).unwrap().remove(0);
    openkernel_topo::compare(&body, &restored).unwrap();
    let mut signs = vec![];
    for id in restored.curves() {
        let Some(Curve::Intersection(curve)) = restored.curve(id).def.as_basic() else {
            panic!("branch")
        };
        assert!(curve.is_closed());
        let side = curve.chart()[0].point.x.signum();
        signs.push(side as i32);
        for k in 0..128 {
            let p = curve.point(curve.domain().at(k as f64 / 128.));
            assert_eq!(side, p.x.signum());
            assert!((p.x * p.x + p.y * p.y - 1.).abs() < 1e-9);
            assert!(((p.y - 0.2).hypot(p.z - 0.123) - radius).abs() < 1e-9);
        }
    }
    signs.sort();
    assert_eq!(signs, [-1, 1]);
}
#[test]
fn two_saddles_survive_xt() {
    for reverse in [false, true] {
        branches(0.4, reverse)
    }
}
#[test]
fn narrow_saddles_survive_xt() {
    for reverse in [true, false] {
        branches(0.001, reverse)
    }
}

#[test]
fn clipping_a_small_crossing_respects_the_first_surface_window() {
    let outside = Surface::Cylinder(Cylinder::new(Vec3::ZERO, Vec3::Z, 1., Vec3::X).unwrap());
    let inside =
        Surface::Cylinder(Cylinder::new(Vec3::Z * 0.123, Vec3::X, 0.001, Vec3::Y).unwrap());
    let window = [Interval::new(0., TAU * 0.5), Interval::new(-2., 2.)];
    let SurfaceMeeting::Curves(curves) =
        intersect_surfaces(&outside, &inside, window, 1e-8).unwrap()
    else {
        panic!("distinct cylinders")
    };
    assert_eq!(curves.len(), 2);
    for curve in curves {
        let Curve::Intersection(branch) = curve else {
            panic!("expected a chart")
        };
        assert!(!branch.is_closed());
        let chart = branch.chart();
        let a = chart[0].point;
        let b = chart.last().unwrap().point;
        assert!(a.y.abs() < 1e-8 && b.y.abs() < 1e-8);
        assert!(((b.z - a.z).abs() - 0.002).abs() < 1e-8);
        assert!(chart.iter().all(|p| p.point.y >= -1e-8));
    }
}
