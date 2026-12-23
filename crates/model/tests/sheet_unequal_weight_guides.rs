//! Exact fixtures from four older refusal tests. Their rails sit where the
//! changed weight leaves the section fixed, so every station is met and a
//! common denominator now represents them. Interior rails still miss.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};

struct Case {
    name: &'static str,
    sections: Vec<NurbsCurve>,
    options: SheetLoftOptions,
    stations_met: bool,
}
fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let degree = points.len() - 1;
    let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
    NurbsCurve::new(degree, knots, points, weights).unwrap()
}
fn reweighted(c: &NurbsCurve, weights: Vec<f64>) -> NurbsCurve {
    NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        c.points().to_vec(),
        Some(weights),
    )
    .unwrap()
    .with_periodic(c.is_periodic())
    .unwrap()
}
fn lighter(c: &NurbsCurve) -> NurbsCurve {
    let mut weights = c.weights().unwrap().to_vec();
    weights[1] *= 0.9;
    reweighted(c, weights)
}
fn corners() -> Vec<Vec3> {
    vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y]
}
fn guide(parameter: f64, curve: NurbsCurve) -> SheetGuide {
    SheetGuide { parameter, curve }
}

// sheet_rational_multiple_guides.rs
fn multiple_guides() -> Case {
    let c = bezier(corners(), Some(vec![1., 0.7, 1.]));
    let mut sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|v| c.transformed(&Transform::translation(Vec3::Z * (3. * v))))
        .collect();
    sections[1] = bezier(sections[1].points().to_vec(), Some(vec![1., 0.8, 1.]));
    let guides = [0., 1.]
        .iter()
        .map(|&u| {
            let p = c.point(u);
            guide(u, bezier(vec![p, p + Vec3::Z * 3.], None))
        })
        .collect();
    Case {
        name: "rational_multiple_guides",
        sections,
        options: SheetLoftOptions {
            parameters: Some(vec![0., 0.5, 1.]),
            guides,
            ..Default::default()
        },
        stations_met: true,
    }
}
// sheet_rational_guide_translations.rs
fn guide_translations() -> Case {
    let c = bezier(corners(), Some(vec![1., 0.5_f64.sqrt(), 1.]));
    let m = bezier(
        vec![Vec3::ZERO, Vec3::new(1.5, 0., 1.5), Vec3::Z * 3.],
        Some(vec![1., 0.5_f64.sqrt(), 1.]),
    );
    let mut sections: Vec<_> = [0., 0.37, 1.]
        .iter()
        .map(|&v| c.transformed(&Transform::translation(m.point(v))))
        .collect();
    sections[1] = lighter(&sections[1]);
    let rail = m.transformed(&Transform::translation(c.point(0.)));
    Case {
        name: "rational_guide_translations",
        sections,
        options: SheetLoftOptions {
            parameters: Some(vec![0., 0.37, 1.]),
            guides: vec![guide(0., rail)],
            ..Default::default()
        },
        stations_met: true,
    }
}
// sheet_rational_guide_families.rs
fn family_rail(point: Vec3, path: &NurbsCurve, slope: f64) -> NurbsCurve {
    let p = path.points();
    let w = path.weights().unwrap();
    let end = 1. + slope;
    let weights = [w[0], (w[0] + 2. * w[1]) / 3., (2. * w[1] + w[2]) / 3., w[2]];
    let numerator = [
        p[0] * w[0],
        (p[0] * w[0] + p[1] * (2. * w[1])) / 3.,
        (p[1] * (2. * w[1]) + p[2] * w[2]) / 3.,
        p[2] * w[2],
    ];
    let scale = [
        w[0],
        (w[0] * end + 2. * w[1]) / 3.,
        (2. * w[1] * end + w[2]) / 3.,
        w[2] * end,
    ];
    bezier(
        (0..4)
            .map(|i| (numerator[i] + point * scale[i]) / weights[i])
            .collect(),
        Some(weights.to_vec()),
    )
}
fn guide_families() -> Case {
    let c = bezier(corners(), Some(vec![1., 0.7, 1.]));
    let d = bezier(
        vec![
            Vec3::ZERO,
            Vec3::new(0.25, 0.1, 1.),
            Vec3::new(0.1, 0.3, 3.),
        ],
        Some(vec![1., 0.8, 1.]),
    );
    let mut sections: Vec<_> = [0., 1.]
        .iter()
        .map(|&v| {
            c.transformed(&Transform::scaling(Vec3::ZERO, 1. + 0.2 * v).unwrap())
                .transformed(&Transform::translation(d.point(v)))
        })
        .collect();
    sections[1] = bezier(sections[1].points().to_vec(), Some(vec![1., 0.8, 1.]));
    let guides = [1., 0.]
        .iter()
        .map(|&u| guide(u, family_rail(c.point(u), &d, 0.2)))
        .collect();
    Case {
        name: "rational_guide_families",
        sections,
        options: SheetLoftOptions {
            degree: 3,
            parameters: Some(vec![0., 1.]),
            guides,
        },
        stations_met: true,
    }
}
// sheet_guided_rational_lofts.rs
fn guided_rational() -> Case {
    let mut sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|t| {
            NurbsCurve::conic(Vec3::Z * (3. * t), Vec3::X, Vec3::Y)
                .unwrap()
                .over(0., 1.)
                .unwrap()
        })
        .collect();
    sections[1] = lighter(&sections[1]);
    let (a, b, shift) = (Vec3::X, Vec3::X + Vec3::Z * 3., Vec3::Y);
    let rail = bezier(
        vec![
            a,
            a + (b - a) / 3. + shift / 6.,
            a + (b - a) * (2. / 3.) - shift / 6.,
            b,
        ],
        None,
    )
    .insert_knot(0.29)
    .unwrap()
    .insert_knot(0.71)
    .unwrap();
    Case {
        name: "guided_rational_lofts",
        sections,
        options: SheetLoftOptions {
            parameters: Some(vec![0., 0.5, 1.]),
            guides: vec![guide(0., rail)],
            ..Default::default()
        },
        stations_met: true,
    }
}
// The three periodic multiple-guide tests, whose rails sit at u=.125 and .625.
fn interior(name: &'static str, flare: f64, path: Option<Vec<f64>>) -> Case {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y)
        .unwrap()
        .over(0., 1.)
        .unwrap();
    let offsets = [
        Vec3::ZERO,
        Vec3::new(0.4 / 3., -0.3 / 6., 1.),
        Vec3::new(0.4 / 3., 0.3 / 6., 2.),
        Vec3::Z * 3.,
    ];
    let q = bezier(offsets.to_vec(), path.clone());
    let mut sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|&v| {
            ring.transformed(&Transform::scaling(Vec3::ZERO, 1. + flare * v).unwrap())
                .transformed(&Transform::translation(q.point(v)))
        })
        .collect();
    sections[1] = lighter(&sections[1]);
    let guides = [0.125, 0.625]
        .iter()
        .map(|&u| {
            let p = ring.point(u);
            let points = offsets
                .iter()
                .enumerate()
                .map(|(i, o)| p * (1. + flare * i as f64 / 3.) + *o)
                .collect();
            guide(u, bezier(points, path.clone()))
        })
        .collect();
    Case {
        name,
        sections,
        options: SheetLoftOptions {
            degree: 2,
            parameters: Some(vec![0., 0.5, 1.]),
            guides,
        },
        stations_met: false,
    }
}
fn lagrange(stations: &[f64], v: f64) -> Vec<f64> {
    stations
        .iter()
        .map(|a| {
            let others = stations.iter().filter(|b| *b != a);
            others.map(|b| (v - b) / (a - b)).product()
        })
        .collect()
}
// Rational de Casteljau per span of the supplied quadratic Bezier sections.
fn quadratic(c: &NurbsCurve, u: f64) -> Vec3 {
    let spans = (c.points().len() - 1) / 2;
    let span = ((u * spans as f64) as usize).min(spans - 1);
    let t = u * spans as f64 - span as f64;
    let b = [(1. - t) * (1. - t), 2. * t * (1. - t), t * t];
    let weights = &c.weights().unwrap()[2 * span..];
    let points = &c.points()[2 * span..];
    let scale: f64 = b.iter().zip(weights).map(|(b, w)| b * w).sum();
    b.iter()
        .zip(weights)
        .zip(points)
        .fold(Vec3::ZERO, |h, ((b, w), p)| h + *p * (b * w / scale))
}

#[test]
fn older_unequal_weight_fixtures_match_sections_rails_and_closed_surface() {
    for case in [
        multiple_guides(),
        guide_translations(),
        guide_families(),
        guided_rational(),
    ] {
        assert!(case.stations_met);
        let stations = case.options.parameters.clone().unwrap();
        for g in &case.options.guides {
            for (c, &v) in case.sections.iter().zip(&stations) {
                assert!(quadratic(c, g.parameter).distance(g.curve.point(v)) < 1e-9);
            }
        }
        let body = loft_sheet(&case.sections, &case.options).unwrap();
        assert!(openkernel_topo::check(&body).is_empty(), "{}", case.name);
        let face = body.faces().next().unwrap();
        let Surface::Nurbs(s) = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!("spline support")
        };
        let s: &NurbsSurface = s;
        assert_eq!(s.is_periodic(), (case.sections[0].is_periodic(), false));
        for i in 0..=64 {
            for j in 0..=64 {
                let (u, v) = (i as f64 / 64., j as f64 / 64.);
                let l = lagrange(&stations, v);
                // In each fixture all rails share one additive correction.
                let g = &case.options.guides[0];
                let want = case
                    .sections
                    .iter()
                    .zip(&l)
                    .fold(g.curve.point(v), |p, (c, l)| {
                        p + (quadratic(c, u) - quadratic(c, g.parameter)) * *l
                    });
                assert!(s.point(u, v).distance(want) < 1e-9, "{}", case.name);
            }
        }
        for g in &case.options.guides {
            for j in 0..=256 {
                let v = j as f64 / 256.;
                assert!(s.point(g.parameter, v).distance(g.curve.point(v)) < 1e-9);
            }
        }
    }
}

#[test]
fn interior_rails_of_the_unchanged_denominator_still_miss_their_station() {
    for case in [
        interior("polynomial", 0., None),
        interior("rational", 0., Some(vec![1., 0.8, 1.2, 1.])),
        interior("flared", -0.2, None),
    ] {
        assert!(!case.stations_met);
        let g = &case.options.guides[0];
        let miss = quadratic(&case.sections[1], g.parameter).distance(g.curve.point(0.5));
        assert!(miss > 1e-3, "{}", case.name);
        let error = loft_sheet(&case.sections, &case.options).unwrap_err();
        assert!(error.to_string().contains("section station"), "{error}");
    }
}

#[test]
fn older_fixtures_still_refuse_a_rail_moved_off_its_sections() {
    for case in [
        multiple_guides(),
        guide_translations(),
        guide_families(),
        guided_rational(),
    ] {
        for index in 0..case.options.guides.len() {
            let mut moved = case.options.clone();
            let shift = Transform::translation(Vec3::X * 1e-4);
            moved.guides[index].curve = moved.guides[index].curve.transformed(&shift);
            assert!(loft_sheet(&case.sections, &moved).is_err(), "{}", case.name);
        }
    }
}
