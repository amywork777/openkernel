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
fn rail(a: Vec3, b: Vec3, shift: Vec3) -> NurbsCurve {
    // Translation v*(v-.5)*(v-1), zero at all three section stations.
    NurbsCurve::new(
        3,
        KnotVector::bezier(3, 0., 1.).unwrap(),
        vec![
            a,
            a + (b - a) / 3. + shift / 6.,
            a + (b - a) * (2. / 3.) - shift / 6.,
            b,
        ],
        None,
    )
    .unwrap()
    .insert_knot(0.29)
    .unwrap()
    .insert_knot(0.71)
    .unwrap()
}
fn options(guide: NurbsCurve, parameter: f64) -> SheetLoftOptions {
    SheetLoftOptions {
        parameters: Some(vec![0., 0.5, 1.]),
        guides: vec![SheetGuide {
            curve: guide,
            parameter,
        }],
        ..Default::default()
    }
}

#[test]
fn single_guide_preserves_complete_rational_sections_and_periodic_seam() {
    for scale in [0.01, 1., 10.] {
        for reverse in [false, true] {
            for at in [0., 0.37, 1.] {
                let sections: Vec<_> = [0., 0.5, 1.]
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let c = NurbsCurve::conic(
                            Vec3::Z * (3. * t * scale),
                            Vec3::X * ((1. + 0.2 * t) * scale),
                            Vec3::Y * ((0.8 + 0.1 * t) * scale),
                        )
                        .unwrap()
                        .over(0., 1.)
                        .unwrap();
                        let c = if i == 1 {
                            c.elevated(3).unwrap()
                        } else {
                            c.insert_knot(0.37).unwrap()
                        };
                        // Equivalent homogeneous scalings must not change the guide construction.
                        let factor = [1e-8, 7., 3e9][i];
                        let c = NurbsCurve::new(
                            c.degree(),
                            c.knots().clone(),
                            c.points().to_vec(),
                            Some(c.weights().unwrap().iter().map(|w| w * factor).collect()),
                        )
                        .unwrap()
                        .with_periodic(true)
                        .unwrap();
                        if reverse {
                            c.reversed()
                        } else {
                            c
                        }
                    })
                    .collect();
                let before = sections.clone();
                let shift = Vec3::new(0.8, -0.4, 0.2) * scale;
                let guide = rail(sections[0].point(at), sections[2].point(at), shift);
                let body = loft_sheet(&sections, &options(guide.clone(), at)).unwrap();
                assert!(check(&body).is_empty());
                assert_eq!(body.kind(), BodyKind::Sheet);
                assert_eq!(body.edges().count(), 2);
                assert_eq!(body.vertices().count(), 0);
                let s = support(&body);
                assert_eq!(s.is_periodic(), (true, false));
                assert!(s
                    .weights()
                    .unwrap()
                    .chunks(s.counts().1)
                    .all(|row| row.iter().all(|w| *w == row[0])));
                for i in 0..=64 {
                    let u = i as f64 / 64.;
                    for j in 0..=32 {
                        let v = j as f64 / 32.;
                        let expected = sections[0].point(u) * (1. - v)
                            + sections[2].point(u) * v
                            + shift * (v * (v - 0.5) * (v - 1.));
                        assert!(s.point(u, v).distance(expected) < 1e-10 * scale);
                    }
                    for (section, v) in sections.iter().zip([0., 0.5, 1.]) {
                        assert!(s.point(u, v).distance(section.point(u)) < 1e-10 * scale);
                    }
                    assert!(s.point(at, u).distance(guide.point(u)) < 1e-10 * scale);
                    let (a, b) = (s.derivs(0., u), s.derivs(1., u));
                    assert!(a.point.distance(b.point) < 1e-10 * scale);
                    assert!(a.du.distance(b.du) < 1e-9 * scale);
                    assert!(a.dv.distance(b.dv) < 1e-9 * scale);
                }
                assert_eq!(sections, before);
            }
        }
    }
}

#[test]
fn single_guide_also_retains_open_rational_arcs() {
    let arc = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
        Some(vec![1., 0.5_f64.sqrt(), 1.]),
    )
    .unwrap();
    let sections: Vec<_> = [0., 0.5, 1.]
        .into_iter()
        .map(|t| arc.transformed(&Transform::translation(Vec3::Z * (3. * t))))
        .collect();
    let shift = Vec3::new(0.8, -0.4, 0.2);
    let body = loft_sheet(
        &sections,
        &options(
            rail(sections[0].point(0.37), sections[2].point(0.37), shift),
            0.37,
        ),
    )
    .unwrap();
    assert!(check(&body).is_empty());
    assert_eq!(body.edges().count(), 4);
    assert_eq!(body.vertices().count(), 4);
    let s = support(&body);
    assert_eq!(s.is_periodic(), (false, false));
    for i in 0..=32 {
        for j in 0..=32 {
            let (u, v) = (i as f64 / 32., j as f64 / 32.);
            let expected = arc.point(u) + Vec3::Z * (3. * v) + shift * (v * (v - 0.5) * (v - 1.));
            assert!(s.point(u, v).distance(expected) < 1e-10);
        }
    }
}

#[test]
fn rational_guides_reject_unrelated_denominators_and_incompatible_constraints() {
    let sections: Vec<_> = [0., 0.5, 1.]
        .into_iter()
        .map(|t| {
            NurbsCurve::conic(Vec3::Z * (3. * t), Vec3::X, Vec3::Y)
                .unwrap()
                .over(0., 1.)
                .unwrap()
        })
        .collect();
    let guide = rail(Vec3::X, Vec3::X + Vec3::Z * 3., Vec3::Y);
    let valid = options(guide.clone(), 0.);
    let mut changed = sections.clone();
    let c = &sections[1];
    let mut w = c.weights().unwrap().to_vec();
    w[1] *= 0.9;
    changed[1] = NurbsCurve::new(c.degree(), c.knots().clone(), c.points().to_vec(), Some(w))
        .unwrap()
        .with_periodic(true)
        .unwrap();
    // These rails sit where the changed weight leaves the section fixed, so a
    // common denominator now represents this fixture exactly. Its geometry is
    // certified in sheet_unequal_weight_guides.rs; interior rails still miss.
    loft_sheet(&changed, &valid).unwrap();
    let mut bad = valid.clone();
    bad.guides.push(bad.guides[0].clone());
    assert!(loft_sheet(&sections, &bad).is_err());
    let mut bad = valid.clone();
    bad.guides[0].curve = NurbsCurve::new(
        guide.degree(),
        guide.knots().clone(),
        guide.points().to_vec(),
        Some(vec![1.; guide.points().len()]),
    )
    .unwrap();
    // Constant rational weights describe the same guide. These sections are
    // translations, so the rational-guide tensor construction now retains it.
    assert!(loft_sheet(&sections, &bad).is_ok());
    let mut bad = valid.clone();
    bad.guides[0].curve = guide.transformed(&Transform::translation(Vec3::X * 1e-4));
    assert!(loft_sheet(&sections, &bad).is_err());
    for at in [-0.1, 1.1, f64::NAN] {
        let mut bad = valid.clone();
        bad.guides[0].parameter = at;
        assert!(loft_sheet(&sections, &bad).is_err());
    }
    let mut unmarked = sections.clone();
    for curve in &mut unmarked {
        *curve = curve.clone().with_periodic(false).unwrap();
    }
    assert!(loft_sheet(&unmarked, &valid).is_err());
    let mut closed = valid.clone();
    closed.guides[0].curve = NurbsCurve::new(
        3,
        KnotVector::bezier(3, 0., 1.).unwrap(),
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::X - Vec3::Y, Vec3::X],
        None,
    )
    .unwrap();
    assert!(loft_sheet(&sections, &closed).is_err());
    closed.guides[0].curve = closed.guides[0].curve.clone().with_periodic(true).unwrap();
    assert!(loft_sheet(&sections, &closed).is_err());
    let mut bad = valid;
    bad.guides[0].curve = NurbsCurve::segment(Vec3::X, Vec3::X + Vec3::Z * 3.)
        .unwrap()
        .insert_knot(0.5)
        .unwrap();
    // Matching only the two end sections is insufficient.
    let mut changed = sections;
    changed[1] = changed[1].transformed(&Transform::translation(Vec3::Y * 0.01));
    assert!(loft_sheet(&changed, &bad).is_err());
}
