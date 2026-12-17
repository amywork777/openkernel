use openkernel_geom::{Circle, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
use openkernel_math::Vec3;
#[test]
fn rational_restriction_retains_the_original_parameters_and_derivatives() {
    let c = NurbsCurve::arc(
        &Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 3.).unwrap(),
        0.,
        4.5,
    )
    .unwrap();
    for c in [c.clone(), c.reversed()] {
        let d = c.restricted(0.17, 3.8).unwrap();
        assert_eq!(d.domain().low, 0.17);
        assert_eq!(d.domain().high, 3.8);
        for i in 0..=40 {
            let t = d.domain().at(i as f64 / 40.);
            assert!(d.point(t).distance(c.point(t)) < 1e-12);
            assert!(d.derivative(t).distance(c.derivative(t)) < 1e-11);
        }
        assert!(c.restricted(-1., 1.).is_err());
        assert!(c.restricted(2., 1.).is_err());
        assert!(c.restricted(0., f64::NAN).is_err());
    }
}
#[test]
fn translation_recognition_requires_constant_rulings_and_equal_paired_weights() {
    let u = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let points = vec![
        Vec3::ZERO,
        Vec3::Z,
        Vec3::X + Vec3::Y,
        Vec3::X + Vec3::Y + Vec3::Z,
        Vec3::X * 2.,
        Vec3::X * 2. + Vec3::Z,
    ];
    let weights = vec![1., 1., 0.7, 0.7, 1., 1.];
    let good =
        NurbsSurface::new(u.clone(), v.clone(), points.clone(), Some(weights.clone())).unwrap();
    let (profile, ruling, along) = good.translation_profile(1e-12).unwrap();
    assert_eq!(ruling, Vec3::Z);
    assert!(along);
    assert!(profile.is_rational());
    let mut bent = points.clone();
    bent[3].x += 0.01;
    assert!(
        NurbsSurface::new(u.clone(), v.clone(), bent, Some(weights.clone()))
            .unwrap()
            .translation_profile(1e-12)
            .is_none()
    );
    let mut weights = weights;
    weights[3] += 0.01;
    assert!(NurbsSurface::new(u, v, points, Some(weights))
        .unwrap()
        .translation_profile(1e-12)
        .is_none());
}
