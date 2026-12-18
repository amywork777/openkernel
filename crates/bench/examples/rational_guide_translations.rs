//! Frozen rational-guide translated-section fixtures, with native STEP/XT readbacks.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
use std::{fmt::Write, path::PathBuf};

fn support(body: &openkernel_topo::Body) -> &NurbsSurface {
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

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output directory"));
    let baseline = std::env::args().any(|s| s == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for mode in 0..3 {
                for periodic in [false, true] {
                    let key = format!("{scale}-{reverse}-{mode}-{periodic}");
                    let parameters = vec![0., 0.37, 1.];
                    let guide_at = if reverse { 0.67 } else { 0.23 };
                    let base = NurbsCurve::conic(
                        Vec3::ZERO,
                        Vec3::X,
                        Vec3::Y * if mode == 2 { 0.8 } else { 1. },
                    )
                    .unwrap();
                    let base = if periodic {
                        base
                    } else {
                        base.restricted(0., std::f64::consts::FRAC_PI_2).unwrap()
                    }
                    .over(0., 1.)
                    .unwrap();
                    let base = if reverse { base.reversed() } else { base };
                    let (middle, end, weight) = match mode {
                        0 => (Vec3::Z * 1.5, Vec3::Z * 3., 0.7),
                        1 => (Vec3::new(1.5, 0., 1.5), Vec3::Z * 3., 0.5_f64.sqrt()),
                        _ => (Vec3::new(0.6, -0.3, 1.2), Vec3::new(0.3, 0.2, 3.), 0.85),
                    };
                    let motion = NurbsCurve::new(
                        2,
                        KnotVector::bezier(2, 0., 1.).unwrap(),
                        vec![Vec3::ZERO, middle, end],
                        Some(vec![1., weight, 1.]),
                    )
                    .unwrap();
                    let pose = if mode == 2 {
                        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                            .unwrap()
                            .then(&Transform::translation(Vec3::new(3., -2., 1.)))
                    } else {
                        Transform::IDENTITY
                    };
                    let transform = pose.then(&Transform::scaling(Vec3::ZERO, scale).unwrap());
                    let sections: Vec<_> = parameters
                        .iter()
                        .enumerate()
                        .map(|(i, &t)| {
                            let c = base
                                .transformed(&Transform::translation(motion.point(t)))
                                .transformed(&transform)
                                .elevated(2 + i)
                                .unwrap()
                                .insert_knot([0.19, 0.41, 0.63][i])
                                .unwrap();
                            let factor = [1., 0.02, 3.][i];
                            NurbsCurve::new(
                                c.degree(),
                                c.knots().clone(),
                                c.points().to_vec(),
                                Some(c.weights().unwrap().iter().map(|w| w * factor).collect()),
                            )
                            .unwrap()
                            .with_periodic(periodic)
                            .unwrap()
                            .over(i as f64 * 2., i as f64 * 2. + 3.)
                            .unwrap()
                        })
                        .collect();
                    let g = motion
                        .transformed(&Transform::translation(base.point(guide_at)))
                        .transformed(&transform)
                        .elevated(4)
                        .unwrap()
                        .insert_knot(0.41)
                        .unwrap();
                    let guide = NurbsCurve::new(
                        g.degree(),
                        g.knots().clone(),
                        g.points().to_vec(),
                        Some(g.weights().unwrap().iter().map(|w| w * 7e-4).collect()),
                    )
                    .unwrap()
                    .over(-3., 4.)
                    .unwrap();
                    let result = loft_sheet(
                        &sections,
                        &SheetLoftOptions {
                            parameters: Some(parameters.clone()),
                            guides: vec![SheetGuide {
                                curve: guide,
                                parameter: guide_at,
                            }],
                            ..Default::default()
                        },
                    );
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"periodic\":{periodic},\"guide_at\":{guide_at},\"parameters\":{parameters:?}");
                    match result {
                        Ok(body) => {
                            assert!(openkernel_topo::check(&body).is_empty());
                            assert_eq!(body.kind(), openkernel_topo::BodyKind::Sheet);
                            assert_eq!(body.faces().count(), 1);
                            assert_eq!(body.edges().count(), if periodic { 2 } else { 4 });
                            assert_eq!(body.vertices().count(), if periodic { 0 } else { 4 });
                            let area = mass_properties(&body).unwrap().area;
                            let step =
                                openkernel_step::write_text(&body, openkernel_step::Schema::Ap214)
                                    .unwrap();
                            let xt =
                                openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
                            std::fs::write(out.join(format!("{key}.step")), &step).unwrap();
                            std::fs::write(out.join(format!("{key}.x_t")), &xt).unwrap();
                            for bodies in [
                                openkernel_step::read_text(&step).unwrap(),
                                openkernel_xt::read_text(&xt).unwrap(),
                            ] {
                                assert_eq!(bodies.len(), 1);
                                let b = &bodies[0];
                                assert!(openkernel_topo::check(b).is_empty());
                                assert_eq!(b.faces().count(), 1);
                                assert_eq!(b.kind(), openkernel_topo::BodyKind::Sheet);
                                assert_eq!(b.edges().count(), if periodic { 2 } else { 4 });
                                assert_eq!(b.vertices().count(), if periodic { 0 } else { 4 });
                                for i in 0..=32 {
                                    for j in 0..=16 {
                                        let (u, v) = (i as f64 / 32., j as f64 / 16.);
                                        let a = support(&body).derivs(u, v);
                                        let c = support(b).derivs(u, v);
                                        assert!(a.point.distance(c.point) < 1e-6);
                                        assert!(a.du.distance(c.du) / scale < 1e-7);
                                        assert!(a.dv.distance(c.dv) / scale < 1e-7);
                                    }
                                }
                                let measured = mass_properties(b).unwrap().area;
                                assert!((area - measured).abs() / area < 1e-7);
                            }
                            write!(row, ",\"accepted\":true,\"native_area\":{area}").unwrap();
                        }
                        Err(e) => {
                            assert!(baseline, "{key}: {e}");
                            write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string())
                                .unwrap();
                        }
                    }
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
    println!("Generated {} rational-guide translation cases", rows.len());
}
