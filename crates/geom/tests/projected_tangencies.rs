use openkernel_geom::{projected_spline_contacts, KnotVector, NurbsCurve};
use openkernel_math::{Transform, Vec3};

#[test]
fn projected_contacts_distinguish_tangency_two_crossings_and_clearance() {
    for rational in [false, true] {
        for scale in [0.1, 1., 10.] {
            let pose = Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7).unwrap())
                .then(&Transform::translation(Vec3::new(3., -2., 1.)));
            let weight = if rational { 0.7 } else { 1. };
            let curve = |sign, gap| {
                NurbsCurve::new(
                    2,
                    KnotVector::bezier(2, -2., 3.).unwrap(),
                    [(-1., 1.), (0., -1. / weight), (1., 1.)]
                        .into_iter()
                        .map(|(x, y)| pose.point(Vec3::new(x, sign * y + gap, 0.)))
                        .collect(),
                    rational.then(|| vec![1., weight, 1.]),
                )
                .unwrap()
            };
            for (gap, count) in [(0., 1), (-1e-5, 0), (0.01, 2)] {
                let (a, b) = (curve(1., 0.), curve(-1., gap));
                let contacts =
                    projected_spline_contacts(&a, &b, pose.vector(Vec3::Z), 1e-8 * scale).unwrap();
                assert_eq!(
                    contacts.len(),
                    count,
                    "rational={rational} scale={scale} gap={gap}"
                );
                for (t, s) in contacts {
                    assert!(a.point(t).distance(b.point(s)) < 1e-8 * scale);
                    if gap == 0. {
                        assert!(a.point(t).distance(pose.point(Vec3::ZERO)) < 1e-8 * scale);
                    }
                }
            }
        }
    }
}
