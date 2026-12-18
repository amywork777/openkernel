use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::Vec3;
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};

fn check(section: NurbsCurve) {
    let at = 0.31;
    let anchor = section.point(at);
    let motion = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![
            anchor,
            anchor + Vec3::new(0.6, -0.2, 1.5),
            anchor + Vec3::Z * 3.,
        ],
        Some(vec![1., 0.7, 1.]),
    )
    .unwrap();
    let stations = vec![0., 0.37, 1.];
    let scale = |v: f64| 1. + 0.2 * v + 0.1 * v * v;
    let sections: Vec<_> = stations
        .iter()
        .map(|&v| {
            NurbsCurve::new(
                section.degree(),
                section.knots().clone(),
                section
                    .points()
                    .iter()
                    .map(|p| (*p - anchor) * scale(v) + motion.point(v))
                    .collect(),
                section.weights().map(|w| w.to_vec()),
            )
            .unwrap()
            .with_periodic(section.is_periodic())
            .unwrap()
        })
        .collect();
    let before = sections.clone();
    let body = loft_sheet(
        &sections,
        &SheetLoftOptions {
            degree: 2,
            parameters: Some(stations.clone()),
            guides: vec![SheetGuide {
                curve: motion.clone(),
                parameter: at,
            }],
        },
    )
    .unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert_eq!(
        body.edges().count(),
        if section.is_periodic() { 2 } else { 4 }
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
    for i in 0..=128 {
        let u = i as f64 / 128.;
        if section.is_periodic() && [0.25, 0.5, 0.75].contains(&u) {
            continue;
        }
        let p = section.derivs(u);
        for j in 0..=32 {
            let v = j as f64 / 32.;
            let g = motion.derivs(v);
            let a = s.derivs2(u, v);
            assert!(
                a.first
                    .point
                    .distance((p.point - anchor) * scale(v) + g.point)
                    < 1e-10
            );
            assert!(a.first.du.distance(p.d1 * scale(v)) < 1e-9);
            assert!(
                a.first
                    .dv
                    .distance((p.point - anchor) * (0.2 + 0.2 * v) + g.d1)
                    < 1e-9
            );
            assert!(a.duu.distance(p.d2 * scale(v)) < 1e-8);
            assert!(a.duv.distance(p.d1 * (0.2 + 0.2 * v)) < 1e-8);
            assert!(a.dvv.distance((p.point - anchor) * 0.2 + g.d2) < 1e-8);
        }
    }
    for (c, &v) in sections.iter().zip(&stations) {
        for i in 0..=128 {
            let u = i as f64 / 128.;
            assert!(s.point(u, v).distance(c.point(u)) < 1e-10);
        }
    }
    assert_eq!(before, sections);
}
#[test]
fn rational_guide_retains_changing_rational_open_and_periodic_sections() {
    for periodic in [false, true] {
        let c = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y * 0.8).unwrap();
        let c = if periodic {
            c
        } else {
            c.restricted(0., std::f64::consts::FRAC_PI_2).unwrap()
        }
        .over(0., 1.)
        .unwrap();
        check(c);
    }
}
#[test]
fn rational_guide_retains_changing_polynomial_sections() {
    check(
        NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
            None,
        )
        .unwrap(),
    );
}
