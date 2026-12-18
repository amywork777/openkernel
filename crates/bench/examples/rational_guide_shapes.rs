//! Frozen rational-guide changing-section fixtures, with native STEP/XT readbacks.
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

fn mapped(p: Vec3, v: f64, order: usize, mode: usize) -> Vec3 {
    let (a, b) = match mode {
        0 => (p * 0.2, p * 0.1),
        1 => (
            Vec3::new(0.3 * p.x, -0.15 * p.y, 0.),
            Vec3::new(0., 0.1 * p.y, 0.),
        ),
        _ => (
            Vec3::new(
                0.2 * p.x + 0.1 * p.y,
                -0.1 * p.x + 0.15 * p.y,
                0.03 * p.x + 0.02 * p.y,
            ),
            Vec3::new(0.05 * p.x, 0.1 * p.y, 0.),
        ),
    };
    match order {
        0 => p + a * v + b * (v * v),
        1 => a + b * (2. * v),
        _ => b * 2.,
    }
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
                    let base = if mode == 0 {
                        if periodic {
                            NurbsCurve::new(
                                2,
                                KnotVector::new(vec![-2., -1., 0., 1., 2., 3., 4., 5., 6.])
                                    .unwrap(),
                                vec![Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X, Vec3::Y],
                                None,
                            )
                            .unwrap()
                            .with_periodic(true)
                            .unwrap()
                            .clamped()
                            .unwrap()
                        } else {
                            NurbsCurve::new(
                                2,
                                KnotVector::bezier(2, 0., 1.).unwrap(),
                                vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
                                None,
                            )
                            .unwrap()
                        }
                    } else {
                        let c = NurbsCurve::conic(
                            Vec3::ZERO,
                            Vec3::X,
                            Vec3::Y * if mode == 2 { 0.8 } else { 1. },
                        )
                        .unwrap();
                        if periodic {
                            c
                        } else {
                            c.restricted(0., std::f64::consts::FRAC_PI_2).unwrap()
                        }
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
                            let anchor = base.point(guide_at);
                            let c = NurbsCurve::new(
                                base.degree(),
                                base.knots().clone(),
                                base.points()
                                    .iter()
                                    .map(|p| {
                                        mapped(*p - anchor, t, 0, mode) + anchor + motion.point(t)
                                    })
                                    .collect(),
                                base.weights().map(|w| w.to_vec()),
                            )
                            .unwrap()
                            .with_periodic(periodic)
                            .unwrap()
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
                                c.weights()
                                    .map(|ws| ws.iter().map(|w| w * factor).collect()),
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
                        .elevated(3)
                        .unwrap()
                        .insert_knot(0.43)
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
                    let before = sections.clone();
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
                    write!(
                        row,
                        ",\"degree\":{},\"knots\":{:?},\"points\":{:?},\"weights\":{:?}",
                        base.degree(),
                        base.knots().as_slice(),
                        base.points()
                            .iter()
                            .map(|p| [p.x, p.y, p.z])
                            .collect::<Vec<_>>(),
                        base.weights()
                            .map_or_else(|| vec![1.; base.points().len()], |w| w.to_vec())
                    )
                    .unwrap();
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
                            let (breaks, _) = base.knots().distinct();
                            let mut us: Vec<f64> = (0..=128)
                                .map(|i| i as f64 / 128.)
                                .filter(|u| {
                                    breaks
                                        .iter()
                                        .filter(|&&k| 0. < k && k < 1.)
                                        .all(|k| (u - k).abs() > 1e-14)
                                })
                                .collect();
                            for k in breaks.into_iter().filter(|&k| 0. < k && k < 1.) {
                                us.extend([-1e-6, -1e-8, 1e-8, 1e-6].map(|delta| k + delta));
                            }
                            let mut vs: Vec<_> = (0..=32).map(|j| j as f64 / 32.).collect();
                            vs.extend([0.37, 0.43 - 1e-8, 0.43 + 1e-8]);
                            let mut maximum = [0_f64; 6];
                            let mut seam = 0_f64;
                            for bodies in [
                                openkernel_step::read_text(&step).unwrap(),
                                openkernel_xt::read_text(&xt).unwrap(),
                            ] {
                                assert_eq!(bodies.len(), 1);
                                let b = &bodies[0];
                                assert!(openkernel_topo::check(b).is_empty());
                                assert_eq!(b.kind(), openkernel_topo::BodyKind::Sheet);
                                assert_eq!(b.faces().count(), 1);
                                assert_eq!(b.edges().count(), if periodic { 2 } else { 4 });
                                assert_eq!(b.vertices().count(), if periodic { 0 } else { 4 });
                                let s = support(b);
                                assert_eq!(s.is_periodic(), (periodic, false));
                                for &u in &us {
                                    for &v in &vs {
                                        let p = base.derivs(u);
                                        let g = motion.derivs(v);
                                        let anchor = base.point(guide_at);
                                        let delta = p.point - anchor;
                                        let expected = [
                                            transform.point(
                                                mapped(delta, v, 0, mode) + anchor + g.point,
                                            ),
                                            transform.vector(mapped(p.d1, v, 0, mode)),
                                            transform.vector(mapped(delta, v, 1, mode) + g.d1),
                                            transform.vector(mapped(p.d2, v, 0, mode)),
                                            transform.vector(mapped(p.d1, v, 1, mode)),
                                            transform.vector(mapped(delta, v, 2, mode) + g.d2),
                                        ];
                                        let d = s.derivs2(u, v);
                                        let actual = [
                                            d.first.point,
                                            d.first.du,
                                            d.first.dv,
                                            d.duu,
                                            d.duv,
                                            d.dvv,
                                        ];
                                        for i in 0..6 {
                                            maximum[i] =
                                                maximum[i].max(actual[i].distance(expected[i]));
                                        }
                                    }
                                }
                                if periodic {
                                    for &v in &vs {
                                        let a = s.derivs(0., v);
                                        let b = s.derivs(1., v);
                                        seam = seam
                                            .max(a.point.distance(b.point) / scale)
                                            .max(a.du.distance(b.du) / scale)
                                            .max(a.dv.distance(b.dv) / scale);
                                    }
                                }
                                assert!(
                                    (mass_properties(b).unwrap().area / area - 1.).abs() < 1e-7
                                );
                            }
                            assert!(maximum[0] < 1e-6, "{key}: {maximum:?}");
                            assert!(
                                maximum[1..].iter().all(|x| x / scale < 1e-7),
                                "{key}: {maximum:?}"
                            );
                            assert!(seam < 1e-7);
                            write!(row,",\"native_jet_errors\":{maximum:?},\"normalized_seam_error\":{seam}").unwrap();
                            write!(row, ",\"accepted\":true,\"native_area\":{area}").unwrap();
                        }
                        Err(e) => {
                            assert!(baseline, "{key}: {e}");
                            write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string())
                                .unwrap();
                        }
                    }
                    assert_eq!(before, sections);
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
    println!(
        "Generated {} rational-guide changing-section cases",
        rows.len()
    );
}
