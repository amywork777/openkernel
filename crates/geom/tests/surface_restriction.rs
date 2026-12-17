use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Vec3};

#[test]
fn rational_tensor_restriction_retains_positions_and_two_jets() {
    for rational in [false, true] {
        for clamped in [false, true] {
            let direction = |degree, count| NurbsDirection {
                degree,
                knots: if clamped {
                    KnotVector::bezier(degree, -2., 3.).unwrap()
                } else {
                    KnotVector::new((0..count + degree + 1).map(|i| i as f64 - 4.).collect())
                        .unwrap()
                },
                count,
            };
            let surface = NurbsSurface::new(
                direction(3, 4),
                direction(2, 3),
                (0..12)
                    .map(|i| Vec3::new((i / 3) as f64, (i % 3) as f64, (i as f64).sin()))
                    .collect(),
                rational.then(|| (0..12).map(|i| 0.7 + 0.1 * i as f64).collect()),
            )
            .unwrap();
            let u = Interval::new(surface.u_domain().at(0.13), surface.u_domain().at(0.83));
            let v = Interval::new(surface.v_domain().at(0.21), surface.v_domain().at(0.91));
            let part = surface.restricted(u, v).unwrap();
            assert_eq!(part.u_domain(), u);
            assert_eq!(part.v_domain(), v);
            assert_eq!(part.is_rational(), rational);
            for i in 0..=10 {
                for j in 0..=10 {
                    let a = surface.derivs2(u.at(i as f64 / 10.), v.at(j as f64 / 10.));
                    let b = part.derivs2(u.at(i as f64 / 10.), v.at(j as f64 / 10.));
                    for (a, b) in [
                        (a.first.point, b.first.point),
                        (a.first.du, b.first.du),
                        (a.first.dv, b.first.dv),
                        (a.duu, b.duu),
                        (a.duv, b.duv),
                        (a.dvv, b.dvv),
                    ] {
                        assert!(a.distance(b) < 1e-10, "{a:?} != {b:?}");
                    }
                }
            }
            for invalid in [
                Interval::new(u.high, u.low),
                Interval::new(f64::NAN, u.high),
                Interval::new(surface.u_domain().low - 1., u.high),
            ] {
                assert!(surface.restricted(invalid, v).is_err());
            }
        }
    }
}
