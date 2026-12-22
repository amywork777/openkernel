use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};

fn fixture(at: &[f64], flare: f64) -> (Vec<NurbsCurve>, SheetLoftOptions) {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y)
        .unwrap()
        .over(0., 1.)
        .unwrap();
    let q = |v: f64| Vec3::new(0.4 * v * (1. - v), 0.3 * v * (1. - v) * (v - 0.5), 3. * v);
    let sections = [0., 0.5, 1.]
        .iter()
        .map(|&v| {
            ring.transformed(&Transform::scaling(Vec3::ZERO, 1. + flare * v).unwrap())
                .transformed(&Transform::translation(q(v)))
        })
        .collect();
    let guides = at
        .iter()
        .map(|&u| {
            let p = ring.point(u);
            SheetGuide {
                parameter: u,
                curve: NurbsCurve::new(
                    3,
                    KnotVector::bezier(3, 0., 1.).unwrap(),
                    vec![
                        p,
                        p * (1. + flare / 3.) + Vec3::new(0.4 / 3., -0.3 / 6., 1.),
                        p * (1. + 2. * flare / 3.) + Vec3::new(0.4 / 3., 0.3 / 6., 2.),
                        p * (1. + flare) + Vec3::Z * 3.,
                    ],
                    None,
                )
                .unwrap(),
            }
        })
        .collect();
    (
        sections,
        SheetLoftOptions {
            degree: 2,
            parameters: Some(vec![0., 0.5, 1.]),
            guides,
        },
    )
}

#[test]
fn flared_periodic_guides_preserve_sections_seam_and_complete_rails() {
    for at in [
        vec![0.625, 0.125],
        vec![1., 0.5, 0.],
        vec![0.875, 0.125, 0.5],
    ] {
        let (sections, mut options) = fixture(&at, 0.25);
        // Equivalent curves with unlike degree and knots must still agree.
        options.guides[1].curve = options.guides[1]
            .curve
            .elevated(4)
            .unwrap()
            .insert_knot(0.37)
            .unwrap();
        let body = loft_sheet(&sections, &options).unwrap();
        assert!(openkernel_topo::check(&body).is_empty());
        assert_eq!(
            (
                body.faces().count(),
                body.edges().count(),
                body.vertices().count()
            ),
            (1, 2, 0)
        );
        let face = body.faces().next().unwrap();
        let Surface::Nurbs(s) = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!("spline")
        };
        assert_eq!(s.is_periodic(), (true, false));
        for i in 0..=64 {
            let t = i as f64 / 64.;
            for guide in &options.guides {
                assert!(s.point(guide.parameter, t).distance(guide.curve.point(t)) < 1e-10);
            }
            for (section, &v) in sections.iter().zip([0., 0.5, 1.].iter()) {
                assert!(s.point(t, v).distance(section.point(t)) < 1e-10);
            }
            assert!(s.point(0., t).distance(s.point(1., t)) < 1e-10);
        }
    }
}

#[test]
fn reject_independent_guide_deformation_even_when_all_stations_intersect() {
    let (sections, mut options) = fixture(&[0.125, 0.625], -0.2);
    let c = &options.guides[1].curve;
    let mut points = c.points().to_vec();
    // This cubic perturbation vanishes at 0, 1/2 and 1, not in between.
    points[1] += Vec3::Y * 0.02;
    points[2] -= Vec3::Y * 0.02;
    options.guides[1].curve = NurbsCurve::new(c.degree(), c.knots().clone(), points, None).unwrap();
    for (section, &v) in sections.iter().zip([0., 0.5, 1.].iter()) {
        assert!(
            section
                .point(options.guides[1].parameter)
                .distance(options.guides[1].curve.point(v))
                < 1e-12
        );
    }
    assert!(loft_sheet(&sections, &options).is_err());
    options.guides.reverse();
    assert!(loft_sheet(&sections, &options).is_err());
}

#[test]
fn reject_duplicate_invalid_closed_or_missed_additional_guides() {
    let (sections, options) = fixture(&[0.125, 0.625], -0.2);
    for at in [0.125, -0.1, 1.1, f64::NAN, f64::INFINITY] {
        let mut bad = options.clone();
        bad.guides[1].parameter = at;
        assert!(loft_sheet(&sections, &bad).is_err());
    }
    let mut bad = options.clone();
    bad.guides[1].curve = bad.guides[1]
        .curve
        .transformed(&Transform::translation(Vec3::X * 1e-4));
    assert!(loft_sheet(&sections, &bad).is_err());
    for periodic in [false, true] {
        let mut bad = options.clone();
        let p = bad.guides[1].curve.point(0.);
        bad.guides[1].curve = NurbsCurve::new(
            3,
            KnotVector::bezier(3, 0., 1.).unwrap(),
            vec![p, p + Vec3::Z, p - Vec3::Z, p],
            None,
        )
        .unwrap()
        .with_periodic(periodic)
        .unwrap();
        assert!(loft_sheet(&sections, &bad).is_err());
    }
}

#[test]
fn reject_changed_weights_and_sections_inconsistent_with_common_correction() {
    let (sections, options) = fixture(&[0.125, 0.625], -0.2);
    let mut changed = sections.clone();
    let c = &sections[1];
    let mut weights = c.weights().unwrap().to_vec();
    weights[1] *= 0.9;
    changed[1] = NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        c.points().to_vec(),
        Some(weights),
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    assert!(loft_sheet(&changed, &options).is_err());
    let mut changed = sections.clone();
    let mut points = c.points().to_vec();
    points[1] += Vec3::X * 0.02;
    changed[1] = NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        points,
        c.weights().map(<[f64]>::to_vec),
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    assert!(loft_sheet(&changed, &options).is_err());
}

#[test]
fn tapered_guides_match_known_surface_including_between_stations() {
    let (sections, options) = fixture(&[1., 0.5, 0.], -0.2);
    let body = loft_sheet(&sections, &options).unwrap();
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline");
    };
    let ring = &sections[0];
    for i in 0..=64 {
        for j in 0..=32 {
            let (u, v) = (i as f64 / 64., j as f64 / 32.);
            let q = Vec3::new(0.4 * v * (1. - v), 0.3 * v * (1. - v) * (v - 0.5), 3. * v);
            assert!(s.point(u, v).distance(ring.point(u) * (1. - 0.2 * v) + q) < 1e-10);
        }
    }
}

#[test]
fn reject_periodic_seam_guides_that_only_agree_at_stations() {
    let (sections, mut options) = fixture(&[0., 0.5, 1.], 0.25);
    let c = &options.guides[2].curve;
    let mut points = c.points().to_vec();
    points[1] += Vec3::Y * 0.02;
    points[2] -= Vec3::Y * 0.02;
    options.guides[2].curve = NurbsCurve::new(c.degree(), c.knots().clone(), points, None).unwrap();
    for v in [0., 0.5, 1.] {
        assert!(
            options.guides[0]
                .curve
                .point(v)
                .distance(options.guides[2].curve.point(v))
                < 1e-12
        );
    }
    assert!(loft_sheet(&sections, &options).is_err());
}

#[test]
fn flared_rational_or_mixed_guides_keep_translated_section_restriction() {
    let (sections, options) = fixture(&[0.125, 0.625], 0.25);
    for index in [0, 1] {
        let mut bad = options.clone();
        let c = &bad.guides[index].curve;
        bad.guides[index].curve = NurbsCurve::new(
            c.degree(),
            c.knots().clone(),
            c.points().to_vec(),
            Some(vec![1., 0.8, 0.8, 1.]),
        )
        .unwrap();
        assert!(loft_sheet(&sections, &bad).is_err());
    }
}
