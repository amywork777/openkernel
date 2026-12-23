use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};
use openkernel_topo::{check, Body, BodyKind};

fn support(body: &Body) -> &NurbsSurface {
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline support")
    };
    s
}
fn whole_boundary(original: &NurbsCurve, actual: &NurbsCurve, scale: f64) {
    let mut expected = original
        .over(0., 1.)
        .unwrap()
        .clamped()
        .unwrap()
        .elevated(actual.degree())
        .unwrap();
    let (values, counts) = actual.knots().distinct();
    for (k, count) in values.into_iter().zip(counts) {
        if k <= 0. || k >= 1. {
            continue;
        }
        let held = expected
            .knots()
            .as_slice()
            .iter()
            .filter(|&&x| x == k)
            .count();
        for _ in held..count {
            expected = expected.insert_knot(k).unwrap();
        }
    }
    assert_eq!(expected.knots(), actual.knots());
    assert_eq!(expected.points().len(), actual.points().len());
    let weight = |c: &NurbsCurve, i| c.weights().map_or(1., |w| w[i]);
    for (i, (a, b)) in expected.points().iter().zip(actual.points()).enumerate() {
        assert!(a.distance(*b) < 1e-10 * scale);
        assert!(
            (weight(&expected, i) / weight(&expected, 0) - weight(actual, i) / weight(actual, 0))
                .abs()
                < 1e-11
        );
    }
}

fn motion(scale: f64) -> NurbsCurve {
    NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![
            Vec3::ZERO,
            Vec3::new(1.5, 0., 1.5) * scale,
            Vec3::Z * (3. * scale),
        ],
        Some(vec![1., 0.5_f64.sqrt(), 1.]),
    )
    .unwrap()
}
fn options(guide: NurbsCurve, at: f64) -> SheetLoftOptions {
    SheetLoftOptions {
        parameters: Some(vec![0., 0.37, 1.]),
        guides: vec![SheetGuide {
            curve: guide,
            parameter: at,
        }],
        ..Default::default()
    }
}
#[test]
fn rational_guide_translates_whole_open_and_periodic_sections_exactly() {
    for scale in [0.01, 1., 10.] {
        for periodic in [false, true] {
            for reverse in [false, true] {
                for at in [0., 0.37, 1.] {
                    let c = NurbsCurve::conic(Vec3::ZERO, Vec3::X * scale, Vec3::Y * (0.8 * scale))
                        .unwrap();
                    let c = if periodic {
                        c
                    } else {
                        c.restricted(0., std::f64::consts::FRAC_PI_2).unwrap()
                    }
                    .over(0., 1.)
                    .unwrap();
                    let c = if reverse { c.reversed() } else { c };
                    let m = motion(scale);
                    let sections: Vec<_> = [0., 0.37, 1.]
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let s = c
                                .transformed(&Transform::translation(m.point(v)))
                                .elevated(2 + i)
                                .unwrap()
                                .insert_knot([0.19, 0.41, 0.63][i])
                                .unwrap();
                            NurbsCurve::new(
                                s.degree(),
                                s.knots().clone(),
                                s.points().to_vec(),
                                Some(
                                    s.weights()
                                        .unwrap()
                                        .iter()
                                        .map(|w| w * [1e-8, 7., 3e9][i])
                                        .collect(),
                                ),
                            )
                            .unwrap()
                            .with_periodic(periodic)
                            .unwrap()
                            .over(i as f64 * 2., i as f64 * 2. + 3.)
                            .unwrap()
                        })
                        .collect();
                    let g = m
                        .transformed(&Transform::translation(c.point(at)))
                        .elevated(4)
                        .unwrap()
                        .insert_knot(0.41)
                        .unwrap();
                    let g = NurbsCurve::new(
                        g.degree(),
                        g.knots().clone(),
                        g.points().to_vec(),
                        Some(g.weights().unwrap().iter().map(|w| w * 7e-4).collect()),
                    )
                    .unwrap()
                    .over(-3., 4.)
                    .unwrap();
                    let before = sections.clone();
                    let held = g.clone();
                    let body = loft_sheet(&sections, &options(g.clone(), at)).unwrap();
                    assert!(check(&body).is_empty());
                    assert_eq!(body.kind(), BodyKind::Sheet);
                    assert_eq!(body.edges().count(), if periodic { 2 } else { 4 });
                    assert_eq!(body.vertices().count(), if periodic { 0 } else { 4 });
                    let s = support(&body);
                    assert_eq!(s.is_periodic(), (periodic, false));
                    for (c, v) in sections.iter().zip([0., 0.37, 1.]) {
                        whole_boundary(c, &s.iso_curve(true, v).unwrap(), scale);
                    }
                    whole_boundary(&g, &s.iso_curve(false, at).unwrap(), scale);
                    for i in 0..=32 {
                        for j in 0..=16 {
                            let (u, v) = (i as f64 / 32., j as f64 / 16.);
                            let a = s.derivs(u, v);
                            assert!(a.point.distance(c.point(u) + m.point(v)) < 1e-10 * scale);
                            assert!(a.du.distance(c.derivative(u)) < 1e-9 * scale);
                            assert!(a.dv.distance(m.derivative(v)) < 1e-9 * scale);
                            if periodic {
                                let a = s.derivs(0., v);
                                let b = s.derivs(1., v);
                                assert!(a.point.distance(b.point) < 1e-10 * scale);
                                assert!(a.du.distance(b.du) < 1e-9 * scale);
                                assert!(a.dv.distance(b.dv) < 1e-9 * scale);
                            }
                        }
                    }
                    assert_eq!(sections, before);
                    assert_eq!(g, held);
                }
            }
        }
    }
}
#[test]
fn polynomial_sections_and_constant_weight_guides_are_supported() {
    let c = NurbsCurve::segment(Vec3::ZERO, Vec3::Y * 2.).unwrap();
    for weights in [vec![1., 0.5_f64.sqrt(), 1.], vec![1., 1., 1.]] {
        let m = motion(1.);
        let m = NurbsCurve::new(
            m.degree(),
            m.knots().clone(),
            m.points().to_vec(),
            Some(weights),
        )
        .unwrap();
        let sections: Vec<_> = [0., 0.37, 1.]
            .iter()
            .map(|&v| c.transformed(&Transform::translation(m.point(v))))
            .collect();
        let g = m.transformed(&Transform::translation(c.point(0.3)));
        let body = loft_sheet(&sections, &options(g.clone(), 0.3)).unwrap();
        let s = support(&body);
        for (c, v) in sections.iter().zip([0., 0.37, 1.]) {
            whole_boundary(c, &s.iso_curve(true, v).unwrap(), 1.);
        }
        whole_boundary(&g, &s.iso_curve(false, 0.3).unwrap(), 1.);
        for u in [0., 0.2, 0.7, 1.] {
            for v in [0., 0.3, 0.8, 1.] {
                assert!(s.point(u, v).distance(c.point(u) + m.point(v)) < 1e-10);
            }
        }
    }
}
#[test]
fn changing_shapes_keep_whole_sections_and_invalid_rational_guides_are_rejected() {
    let c = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
        Some(vec![1., 0.5_f64.sqrt(), 1.]),
    )
    .unwrap();
    let m = motion(1.);
    let g = m.transformed(&Transform::translation(c.point(0.)));
    let sections: Vec<_> = [0., 0.37, 1.]
        .iter()
        .map(|&v| c.transformed(&Transform::translation(m.point(v))))
        .collect();
    let valid = options(g.clone(), 0.);
    let mut changed = sections.clone();
    let s = &sections[1];
    let mut points = s.points().to_vec();
    points[1] += Vec3::Y * 0.05;
    changed[1] = NurbsCurve::new(
        s.degree(),
        s.knots().clone(),
        points,
        s.weights().map(<[f64]>::to_vec),
    )
    .unwrap();
    // Matching crossings must not discard the changed interior section shape.
    assert_eq!(changed[1].point(0.), sections[1].point(0.));
    let body = loft_sheet(&changed, &valid).unwrap();
    whole_boundary(
        &changed[1],
        &support(&body).iso_curve(true, 0.37).unwrap(),
        1.,
    );
    let mut changed = sections.clone();
    let mut weights = s.weights().unwrap().to_vec();
    weights[1] *= 0.9;
    changed[1] = NurbsCurve::new(
        s.degree(),
        s.knots().clone(),
        s.points().to_vec(),
        Some(weights),
    )
    .unwrap();
    // These rails sit where the changed weight leaves the section fixed, so a
    // common denominator now represents this fixture exactly. Its geometry is
    // certified in sheet_unequal_weight_guides.rs; interior rails still miss.
    loft_sheet(&changed, &valid).unwrap();
    let mut bad = valid.clone();
    bad.guides[0].curve = g.transformed(&Transform::translation(Vec3::X * 0.01));
    assert!(loft_sheet(&sections, &bad).is_err());
    for at in [-0.1, 1.1, f64::NAN] {
        let mut bad = valid.clone();
        bad.guides[0].parameter = at;
        assert!(loft_sheet(&sections, &bad).is_err());
    }
    let mut bad = valid.clone();
    bad.guides.push(bad.guides[0].clone());
    assert!(loft_sheet(&sections, &bad).is_err());
    let mut bad = valid;
    bad.guides[0].curve = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
    assert!(loft_sheet(&sections, &bad).is_err());
    bad.guides[0].curve = bad.guides[0].curve.clone().with_periodic(false).unwrap();
    assert!(loft_sheet(&sections, &bad).is_err());
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y)
        .unwrap()
        .over(0., 1.)
        .unwrap()
        .with_periodic(false)
        .unwrap();
    let sections: Vec<_> = [0., 0.37, 1.]
        .iter()
        .map(|&v| ring.transformed(&Transform::translation(m.point(v))))
        .collect();
    assert!(loft_sheet(&sections, &options(g, 0.)).is_err());
}
