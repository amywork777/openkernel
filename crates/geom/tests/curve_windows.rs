use openkernel_geom::{Circle, NurbsCurve};
use openkernel_math::Vec3;
#[test]
fn periodic_windows_retain_native_positions_and_seam_sides() {
    let c =
        NurbsCurve::circle(&Circle::new(Vec3::new(0.5, 0.5, 0.), Vec3::Z, Vec3::X, 0.49).unwrap())
            .unwrap();
    let period = c.domain().length();
    for (a, b) in [(0.2, 0.7), (0.8, 1.2), (-0.2, 0.3), (2.8, 3.7), (0., 1.)] {
        let (a, b) = (a * period, b * period);
        let kept = c.unwrapped(a, b).unwrap();
        assert!(!kept.is_periodic());
        assert_eq!(kept.domain(), openkernel_math::Interval::new(a, b));
        for i in 0..=100 {
            let t = a + (b - a) * i as f64 / 100.;
            assert!(c.point(t).distance(kept.point(t)) < 1e-12);
            assert!(c.derivative(t).distance(kept.derivative(t)) < 1e-11);
        }
    }
    assert!(c.unwrapped(0., 2. * period).is_err());
    assert!(c.unwrapped(f64::NAN, period).is_err());
    let mut points = c.points().to_vec();
    points.last_mut().unwrap().y += 1e-9;
    let gapped = NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        points,
        c.weights().map(<[f64]>::to_vec),
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    assert!(gapped.unwrapped(0.8 * period, 1.2 * period).is_err());
}

#[test]
fn rational_seam_weights_are_normalised_without_changing_spans() {
    let c = NurbsCurve::new(
        1,
        openkernel_geom::KnotVector::new(vec![0., 0., 1., 2., 3., 3.]).unwrap(),
        vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ZERO],
        Some(vec![1., 0.7, 1.1, 2.]),
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    let window = c.unwrapped(2.5, 3.5).unwrap();
    for i in 0..=100 {
        let t = 2.5 + i as f64 / 100.;
        assert!(c.point(t).distance(window.point(t)) < 1e-12);
    }
}
