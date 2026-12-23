use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};
fn curve(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let p = points.len() - 1;
    NurbsCurve::new(p, KnotVector::bezier(p, 0., 1.).unwrap(), points, weights).unwrap()
}
#[test]
fn independent_polynomial_guides_preserve_rational_sections() {
    let c = curve(
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
        Some(vec![1., 0.7, 1.]),
    );
    let sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|v| c.transformed(&Transform::translation(Vec3::Z * (3. * v))))
        .collect();
    for us in [vec![0.2, 0.8], vec![0., 0.5, 1.]] {
        let guides = us
            .iter()
            .map(|&u| {
                let p = c.point(u);
                let a = 0.2 + 0.1 * u;
                SheetGuide {
                    parameter: u,
                    curve: curve(
                        vec![
                            p,
                            p + Vec3::Z + Vec3::Y * (a / 6.),
                            p + Vec3::Z * 2. - Vec3::Y * (a / 6.),
                            p + Vec3::Z * 3.,
                        ],
                        None,
                    ),
                }
            })
            .collect();
        let body = loft_sheet(
            &sections,
            &SheetLoftOptions {
                parameters: Some(vec![0., 0.5, 1.]),
                guides,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(openkernel_topo::check(&body).is_empty());
        assert_eq!(body.edges().count(), 4);
        let f = body.faces().next().unwrap();
        let Surface::Nurbs(s) = body
            .surface(body.face(f).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!("spline")
        };
        for i in 0..=128 {
            for j in 0..=32 {
                let (u, v) = (i as f64 / 128., j as f64 / 32.);
                let p = c.derivs(u);
                let f = v * (v - 0.5) * (v - 1.);
                let d = 3. * v * v - 3. * v + 0.5;
                let dd = 6. * v - 3.;
                let e = s.derivs2(u, v);
                let a = 0.2 + 0.1 * u;
                assert!(
                    e.first
                        .point
                        .distance(p.point + Vec3::Z * (3. * v) + Vec3::Y * (a * f))
                        < 1e-10
                );
                assert!(e.first.du.distance(p.d1 + Vec3::Y * (0.1 * f)) < 1e-9);
                assert!(e.first.dv.distance(Vec3::Z * 3. + Vec3::Y * (a * d)) < 1e-9);
                assert!(e.duu.distance(p.d2) < 1e-8);
                assert!(e.duv.distance(Vec3::Y * (0.1 * d)) < 1e-8);
                assert!(e.dvv.distance(Vec3::Y * (a * dd)) < 1e-8);
            }
        }
    }
}
#[test]
fn multiple_guides_still_require_common_weights_and_distinct_valid_crossings() {
    let c = curve(
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
        Some(vec![1., 0.7, 1.]),
    );
    let sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|v| c.transformed(&Transform::translation(Vec3::Z * (3. * v))))
        .collect();
    let guides: Vec<_> = [0., 1.]
        .iter()
        .map(|&u| SheetGuide {
            parameter: u,
            curve: curve(vec![c.point(u), c.point(u) + Vec3::Z * 3.], None),
        })
        .collect();
    let options = SheetLoftOptions {
        parameters: Some(vec![0., 0.5, 1.]),
        guides,
        ..Default::default()
    };
    let mut changed = sections.clone();
    changed[1] = curve(changed[1].points().to_vec(), Some(vec![1., 0.8, 1.]));
    // These rails sit where the changed weight leaves the section fixed, so a
    // common denominator now represents this fixture exactly. Its geometry is
    // certified in sheet_unequal_weight_guides.rs; interior rails still miss.
    loft_sheet(&changed, &options).unwrap();
    let mut bad = options.clone();
    bad.guides[1] = bad.guides[0].clone();
    assert!(loft_sheet(&sections, &bad).is_err());
    let mut bad = options.clone();
    bad.guides[0].curve = bad.guides[0]
        .curve
        .transformed(&Transform::translation(Vec3::X * 0.01));
    assert!(loft_sheet(&sections, &bad).is_err());
    let mut bad = options;
    bad.guides[0].parameter = f64::NAN;
    assert!(loft_sheet(&sections, &bad).is_err());
}
