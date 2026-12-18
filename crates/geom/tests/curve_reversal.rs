use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Vec3;

#[test]
fn unclamped_reversal_preserves_active_domain_and_normalized_jets() {
    for rational in [false, true] {
        for periodic in [false, true] {
            let (raw, points, width) = if periodic {
                (
                    vec![-4., -1., 0., 1., 2., 3., 4., 5., 12.],
                    vec![Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X, Vec3::Y],
                    4.,
                )
            } else {
                (
                    vec![-4., -1., 0., 0.4, 1., 2., 6.],
                    vec![
                        Vec3::ZERO,
                        Vec3::new(1., 0.8, 0.),
                        Vec3::new(2., -0.2, 0.),
                        Vec3::new(3., 0.5, 0.),
                    ],
                    1.,
                )
            };
            for (low, length) in [(-2., 5.), (8., 8.)] {
                let weights = rational.then(|| {
                    (0..points.len())
                        .map(|i| if i % 2 == 0 { 1. } else { 0.8 })
                        .collect()
                });
                let c = NurbsCurve::new(
                    2,
                    KnotVector::new(raw.iter().map(|k| low + length * k / width).collect())
                        .unwrap(),
                    points.clone(),
                    weights,
                )
                .unwrap()
                .with_periodic(periodic)
                .unwrap();
                let before = c.clone();
                let back = c.reversed();
                assert_eq!(back.domain(), c.domain());
                assert_eq!(back.is_periodic(), periodic);
                assert_eq!(
                    back.points(),
                    c.points().iter().rev().copied().collect::<Vec<_>>()
                );
                assert_eq!(
                    back.weights().map(|w| w.to_vec()),
                    c.weights()
                        .map(|w| w.iter().rev().copied().collect::<Vec<_>>())
                );
                for (&a, &b) in back
                    .knots()
                    .as_slice()
                    .iter()
                    .zip(c.knots().as_slice().iter().rev())
                {
                    assert!((a - (2. * low + length - b)).abs() < 1e-13);
                }
                let mut us: Vec<f64> = (0..=1024).map(|i| i as f64 / 1024.).collect();
                for &k in &raw {
                    if 0. < k && k < width {
                        let u = 1. - k / width;
                        us.retain(|x| (*x - u).abs() > 1e-14);
                        us.extend([-1e-6, -1e-8, -1e-10, 1e-10, 1e-8, 1e-6].map(|d| u + d));
                    }
                }
                let twice = back.reversed();
                for u in us {
                    let a = c.derivs(low + length * (1. - u));
                    let b = back.derivs(low + length * u);
                    assert!(a.point.distance(b.point) < 1e-12);
                    assert!((a.d1 + b.d1).norm() * length < 1e-10);
                    assert!(a.d2.distance(b.d2) * length * length < 1e-9);
                    assert!(
                        twice
                            .point(low + length * u)
                            .distance(c.point(low + length * u))
                            < 1e-12
                    );
                }
                assert_eq!(before, c);
            }
        }
    }
}
