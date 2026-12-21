use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};

fn fixture(at: &[f64]) -> (Vec<NurbsCurve>, SheetLoftOptions) {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y)
        .unwrap()
        .over(0., 1.)
        .unwrap();
    let path = NurbsCurve::new(
        3,
        KnotVector::bezier(3, 0., 1.).unwrap(),
        vec![
            Vec3::ZERO,
            Vec3::new(0.4 / 3., -0.3 / 6., 1.),
            Vec3::new(0.4 / 3., 0.3 / 6., 2.),
            Vec3::Z * 3.,
        ],
        Some(vec![1., 0.8, 1.2, 1.]),
    )
    .unwrap();
    let q = |v: f64| path.point(v);
    let sections = [0., 0.5, 1.]
        .iter()
        .map(|&v| ring.transformed(&Transform::translation(q(v))))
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
                        p + Vec3::new(0.4 / 3., -0.3 / 6., 1.),
                        p + Vec3::new(0.4 / 3., 0.3 / 6., 2.),
                        p + Vec3::Z * 3.,
                    ],
                    Some(vec![1., 0.8, 1.2, 1.]),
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
fn consistent_periodic_rational_guides_preserve_sections_seam_and_complete_rails() {
    for at in [
        vec![0.625, 0.125],
        vec![1., 0.5, 0.],
        vec![0.875, 0.125, 0.5],
    ] {
        let (sections, mut options) = fixture(&at);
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
    let (sections, mut options) = fixture(&[0.125, 0.625]);
    let c = &options.guides[1].curve;
    let mut points = c.points().to_vec();
    // This cubic perturbation vanishes at 0, 1/2 and 1, not in between.
    points[1] += Vec3::Y * (0.02 / 0.8);
    points[2] -= Vec3::Y * (0.02 / 1.2);
    options.guides[1].curve = NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        points,
        c.weights().map(<[f64]>::to_vec),
    )
    .unwrap();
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
    let (sections, options) = fixture(&[0.125, 0.625]);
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
fn reject_changed_section_weights_and_nontranslational_periodic_sections() {
    let (sections, options) = fixture(&[0.125, 0.625]);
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
fn mixed_polynomial_rail_matching_only_stations_is_rejected_in_either_order() {
    let (sections, mut options) = fixture(&[0.125, 0.625]);
    let u = options.guides[1].parameter;
    let a = sections[0].point(u);
    let b = sections[1].point(u);
    let c = sections[2].point(u);
    options.guides[1].curve = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![a, b * 2. - (a + c) * 0.5, c],
        None,
    )
    .unwrap();
    for (section, v) in sections.iter().zip([0., 0.5, 1.]) {
        assert!(section.point(u).distance(options.guides[1].curve.point(v)) < 1e-12);
    }
    assert!(loft_sheet(&sections, &options).is_err());
    options.guides.reverse();
    assert!(loft_sheet(&sections, &options).is_err());
}

#[test]
fn reversed_sections_and_reversed_rational_guides_preserve_full_geometry() {
    let (sections, mut options) = fixture(&[1., 0.5, 0.]);
    let sections: Vec<_> = sections.into_iter().rev().map(|c| c.reversed()).collect();
    for guide in &mut options.guides {
        guide.parameter = 1. - guide.parameter;
        guide.curve = guide.curve.reversed();
    }
    let body = loft_sheet(&sections, &options).unwrap();
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    for i in 0..=64 {
        let t = i as f64 / 64.;
        for guide in &options.guides {
            assert!(s.point(guide.parameter, t).distance(guide.curve.point(t)) < 1e-10);
        }
        for (section, v) in sections.iter().zip([0., 0.5, 1.]) {
            assert!(s.point(t, v).distance(section.point(t)) < 1e-10);
        }
    }
}

#[test]
fn compatible_mixed_polynomial_and_rational_rails_work_in_either_anchor_order() {
    let (original, mut options) = fixture(&[0.125, 0.625]);
    let ring = &original[0];
    let sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|v| ring.transformed(&Transform::translation(Vec3::Z * (3. * v))))
        .collect();
    for rational_first in [false, true] {
        for (i, guide) in options.guides.iter_mut().enumerate() {
            let p = ring.point(guide.parameter);
            guide.curve = NurbsCurve::new(
                1,
                KnotVector::bezier(1, 0., 1.).unwrap(),
                vec![p, p + Vec3::Z * 3.],
                ((i == 0) == rational_first).then(|| vec![2., 2.]),
            )
            .unwrap();
        }
        let body = loft_sheet(&sections, &options).unwrap();
        assert!(openkernel_topo::check(&body).is_empty());
        let face = body.faces().next().unwrap();
        let Surface::Nurbs(s) = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!("spline")
        };
        for i in 0..=32 {
            let v = i as f64 / 32.;
            for guide in &options.guides {
                assert!(s.point(guide.parameter, v).distance(guide.curve.point(v)) < 1e-10);
            }
        }
    }
}
