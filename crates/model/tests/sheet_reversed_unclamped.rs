use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::Vec3;
use openkernel_model::ruled_sheet;

#[test]
fn reversed_unclamped_rails_keep_original_trim_parameters() {
    for rational in [false, true] {
        let c = NurbsCurve::new(
            2,
            KnotVector::new(vec![-4., -1., 0., 0.4, 1., 2., 6.]).unwrap(),
            vec![
                Vec3::ZERO,
                Vec3::new(1., 0.8, 0.),
                Vec3::new(2., -0.2, 0.),
                Vec3::new(3., 0.5, 0.),
            ],
            rational.then(|| vec![1., 0.8, 1.3, 1.]),
        )
        .unwrap();
        let a = c.reversed().restricted(0.15, 0.85).unwrap();
        let b = NurbsCurve::new(
            a.degree(),
            a.knots().clone(),
            a.points().iter().map(|p| *p * 1.3 + Vec3::Z * 3.).collect(),
            a.weights().map(|w| w.to_vec()),
        )
        .unwrap();
        let body = ruled_sheet(&a, &b).unwrap();
        assert!(openkernel_topo::check(&body).is_empty());
        assert_eq!(body.edges().count(), 4);
        let face = body.faces().next().unwrap();
        let Surface::Nurbs(s) = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!("spline")
        };
        assert_eq!(s.u_domain(), a.domain());
        for i in 0..=128 {
            let u = a.domain().at(i as f64 / 128.);
            for j in 0..=8 {
                let v = j as f64 / 8.;
                let d = c.derivs(1. - u);
                let e = s.derivs2(u, v);
                assert!(
                    e.first
                        .point
                        .distance(d.point * (1. + 0.3 * v) + Vec3::Z * (3. * v))
                        < 1e-10
                );
                assert!(e.first.du.distance(-d.d1 * (1. + 0.3 * v)) < 1e-9);
                assert!(e.duu.distance(d.d2 * (1. + 0.3 * v)) < 1e-8);
                assert!(e.duv.distance(-d.d1 * 0.3) < 1e-9);
            }
        }
    }
}
