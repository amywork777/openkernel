use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};
#[test]
fn unclamped_sections_follow_normalized_interior_guides() {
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
            let before = c.clone();
            let anchor = c.point(c.domain().at(0.27));
            let offset = |t: f64| Vec3::new(0.2 * t * (1. - t), 0., 3. * t);
            let sections: Vec<_> = [0., 0.5, 1.]
                .iter()
                .map(|&t| c.transformed(&Transform::translation(offset(t))))
                .collect();
            let guide = NurbsCurve::new(
                2,
                KnotVector::bezier(2, 0., 1.).unwrap(),
                vec![
                    anchor,
                    anchor + Vec3::new(0.1, 0., 1.5),
                    anchor + Vec3::Z * 3.,
                ],
                None,
            )
            .unwrap();
            let body = loft_sheet(
                &sections,
                &SheetLoftOptions {
                    degree: 2,
                    parameters: Some(vec![0., 0.5, 1.]),
                    guides: vec![SheetGuide {
                        curve: guide,
                        parameter: 0.27,
                    }],
                },
            )
            .unwrap();
            let face = body.faces().next().unwrap();
            let Surface::Nurbs(s) = body
                .surface(body.face(face).surface.unwrap())
                .def
                .as_basic()
                .unwrap()
            else {
                panic!("spline")
            };
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!(body.edges().count(), if periodic { 2 } else { 4 });
            assert_eq!(s.u_domain().low, 0.);
            assert_eq!(s.u_domain().high, 1.);
            for i in 0..=64 {
                for j in 0..=16 {
                    let (u, v) = (i as f64 / 64., j as f64 / 16.);
                    let a = c.derivs(c.domain().at(u));
                    let b = s.derivs2(u, v);
                    let l = c.domain().length();
                    assert!(b.first.point.distance(a.point + offset(v)) < 1e-10);
                    assert!(b.first.du.distance(a.d1 * l) < 1e-9);
                    assert!(b.duu.distance(a.d2 * (l * l)) < 1e-8);
                    assert!(b.duv.norm() < 1e-9);
                }
            }
            assert_eq!(c, before);
        }
    }
}
