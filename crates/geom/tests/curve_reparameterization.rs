use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::{Interval, Vec3};

#[test]
fn unclamped_active_domain_maps_with_chain_rule_and_preserves_extensions() {
    for rational in [false, true] {
        for periodic in [false, true] {
            let (knots, points) = if periodic {
                (
                    vec![-2., -1., 0., 1., 2., 3., 4., 5., 6.],
                    vec![Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X, Vec3::Y],
                )
            } else {
                (
                    vec![-2., -1., 0., 1., 2., 3.],
                    vec![Vec3::ZERO, Vec3::new(1., 0.8, 0.), Vec3::new(2., -0.2, 0.)],
                )
            };
            let weights = rational.then(|| {
                (0..points.len())
                    .map(|i| if i % 2 == 0 { 1. } else { 0.8 })
                    .collect()
            });
            let c = NurbsCurve::new(2, KnotVector::new(knots).unwrap(), points, weights)
                .unwrap()
                .with_periodic(periodic)
                .unwrap();
            for (low, high) in [(-4., 7.), (8., 16.), (0., 1.)] {
                let moved = c.over(low, high).unwrap();
                assert_eq!(moved.domain(), Interval::new(low, high));
                assert_eq!(moved.points(), c.points());
                assert_eq!(moved.weights(), c.weights());
                assert_eq!(moved.is_periodic(), periodic);
                assert!(moved.knots().as_slice()[0] < low);
                assert!(*moved.knots().as_slice().last().unwrap() > high);
                let ratio = c.domain().length() / (high - low);
                let mut us: Vec<f64> = (0..=256).map(|i| i as f64 / 256.).collect();
                for k in [0.25, 0.5, 0.75] {
                    us.extend([k - 1e-8, k + 1e-8]);
                }
                for u in us {
                    let a = c.derivs(c.domain().at(u));
                    let b = moved.derivs(low + (high - low) * u);
                    assert!(a.point.distance(b.point) < 1e-12);
                    assert!((a.d1 * ratio).distance(b.d1) < 1e-11);
                    assert!((a.d2 * (ratio * ratio)).distance(b.d2) < 1e-10);
                }
            }
        }
    }
}
