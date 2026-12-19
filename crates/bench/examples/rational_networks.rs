//! Frozen rational curve networks with one common-denominator family.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, network_sheet};
use std::{fmt::Write, path::PathBuf};
fn support(b: &openkernel_topo::Body) -> &NurbsSurface {
    let f = b.faces().next().unwrap();
    let Surface::Nurbs(s) = b
        .surface(b.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}
fn amplitude(u: f64, mode: usize) -> [f64; 3] {
    match mode {
        0 => [0.2 + 0.1 * u, 0.1, 0.],
        1 => [0.2 + 0.1 * u + 0.1 * u * u, 0.1 + 0.2 * u, 0.2],
        _ => [
            0.2 + 0.1 * u + 0.05 * u * u + 0.05 * u * u * u,
            0.1 + 0.1 * u + 0.15 * u * u,
            0.1 + 0.3 * u,
        ],
    }
}
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output"));
    let baseline = std::env::args().any(|x| x == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for transpose in [false, true] {
            for mode in 0..3 {
                for variant in [false, true] {
                    let key = format!("{scale}-{transpose}-{mode}-{variant}");
                    let c = NurbsCurve::new(
                        2,
                        KnotVector::bezier(2, 0., 1.).unwrap(),
                        vec![
                            Vec3::X,
                            Vec3::X + Vec3::Y,
                            Vec3::Y * if variant { 0.8 } else { 1. },
                        ],
                        Some(vec![1., if variant { 0.7 } else { 0.5_f64.sqrt() }, 1.]),
                    )
                    .unwrap();
                    let c = if variant { c.reversed() } else { c };
                    let parameters = vec![0., 0.5, 1.];
                    let us = match mode {
                        0 => vec![0., 1.],
                        1 => vec![0., 0.5, 1.],
                        _ => vec![0., 0.3, 0.7, 1.],
                    };
                    let sections: Vec<_> = parameters
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let n = c
                                .transformed(
                                    &Transform::scaling(Vec3::ZERO, 1. + 0.1 * v + 0.2 * v * v)
                                        .unwrap(),
                                )
                                .transformed(&Transform::translation(Vec3::Z * (3. * v)))
                                .transformed(&Transform::scaling(Vec3::ZERO, scale).unwrap())
                                .elevated(2 + i)
                                .unwrap()
                                .insert_knot([0.19, 0.41, 0.63][i])
                                .unwrap();
                            NurbsCurve::new(
                                n.degree(),
                                n.knots().clone(),
                                n.points().to_vec(),
                                Some(
                                    n.weights()
                                        .unwrap()
                                        .iter()
                                        .map(|w| w * [1., 0.02, 3.][i])
                                        .collect(),
                                ),
                            )
                            .unwrap()
                            .over(2. * i as f64, 2. * i as f64 + 3.)
                            .unwrap()
                        })
                        .collect();
                    let guides: Vec<_> = us
                        .iter()
                        .enumerate()
                        .map(|(i, &u)| {
                            let p = c.point(u);
                            let a = amplitude(u, mode)[0];
                            NurbsCurve::new(
                                3,
                                KnotVector::bezier(3, 0., 1.).unwrap(),
                                vec![
                                    p,
                                    p * (1. + 0.1 / 3.) + Vec3::Z + Vec3::Y * (a / 6.),
                                    p * (1. + 0.2 / 3. + 0.2 / 3.) + Vec3::Z * 2.
                                        - Vec3::Y * (a / 6.),
                                    p * 1.3 + Vec3::Z * 3.,
                                ]
                                .into_iter()
                                .map(|p| p * scale)
                                .collect(),
                                None,
                            )
                            .unwrap()
                            .insert_knot(0.43)
                            .unwrap()
                            .over(i as f64 - 3., i as f64 + 4.)
                            .unwrap()
                        })
                        .collect();
                    let before = sections.clone();
                    let body = if transpose {
                        network_sheet(&guides, &us, &sections, &parameters)
                    } else {
                        network_sheet(&sections, &parameters, &guides, &us)
                    };
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"transpose\":{transpose},\"mode\":{mode},\"variant\":{variant},\"periodic\":false,\"parameters\":{parameters:?},\"guide_parameters\":{us:?},\"degree\":2,\"knots\":{:?},\"points\":{:?},\"weights\":{:?}",c.knots().as_slice(),c.points().iter().map(|p|[p.x,p.y,p.z]).collect::<Vec<_>>(),c.weights().unwrap());
                    match body {
                        Err(e) => {
                            assert!(baseline, "{key}: {e}");
                            write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string())
                                .unwrap();
                        }
                        Ok(b) => {
                            assert!(openkernel_topo::check(&b).is_empty());
                            let area = mass_properties(&b).unwrap().area;
                            let step =
                                openkernel_step::write_text(&b, openkernel_step::Schema::Ap214)
                                    .unwrap();
                            let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
                            std::fs::write(out.join(format!("{key}.step")), &step).unwrap();
                            std::fs::write(out.join(format!("{key}.x_t")), &xt).unwrap();
                            let mut max = [0_f64; 6];
                            let mut samples: Vec<_> = (0..=128).map(|i| i as f64 / 128.).collect();
                            for k in us.iter().copied().chain([0.19, 0.41, 0.63]) {
                                if k > 0. && k < 1. {
                                    samples.extend([k - 1e-8, k, k + 1e-8]);
                                }
                            }
                            let mut vs: Vec<_> = (0..=32).map(|i| i as f64 / 32.).collect();
                            vs.extend([0.43 - 1e-8, 0.43 + 1e-8]);
                            let (samples, vs) = if transpose {
                                (vs, samples)
                            } else {
                                (samples, vs)
                            };
                            for bodies in [
                                openkernel_step::read_text(&step).unwrap(),
                                openkernel_xt::read_text(&xt).unwrap(),
                            ] {
                                assert_eq!(bodies.len(), 1);
                                let b = &bodies[0];
                                assert!(openkernel_topo::check(b).is_empty());
                                assert_eq!(b.kind(), openkernel_topo::BodyKind::Sheet);
                                assert_eq!(b.faces().count(), 1);
                                assert_eq!(b.edges().count(), 4);
                                assert_eq!(b.vertices().count(), 4);
                                assert!(
                                    (mass_properties(b).unwrap().area / area - 1.).abs() < 1e-7
                                );
                                let s = support(b);
                                assert_eq!(s.is_periodic(), (false, false));
                                for &u in &samples {
                                    for &v in &vs {
                                        let e = s.derivs2(u, v);
                                        let (u, v) = if transpose { (v, u) } else { (u, v) };
                                        let p = c.derivs(u);
                                        let m = 1. + 0.1 * v + 0.2 * v * v;
                                        let dm = 0.1 + 0.4 * v;
                                        let a = amplitude(u, mode);
                                        let f = v * (v - 0.5) * (v - 1.);
                                        let d = 3. * v * v - 3. * v + 0.5;
                                        let dd = 6. * v - 3.;
                                        let want = [
                                            p.point * m + Vec3::Z * (3. * v) + Vec3::Y * (a[0] * f),
                                            p.d1 * m + Vec3::Y * (a[1] * f),
                                            p.point * dm + Vec3::Z * 3. + Vec3::Y * (a[0] * d),
                                            p.d2 * m + Vec3::Y * (a[2] * f),
                                            p.d1 * dm + Vec3::Y * (a[1] * d),
                                            p.point * 0.4 + Vec3::Y * (a[0] * dd),
                                        ];
                                        let want = if transpose {
                                            [want[0], want[2], want[1], want[5], want[4], want[3]]
                                        } else {
                                            want
                                        };
                                        let actual = [
                                            e.first.point,
                                            e.first.du,
                                            e.first.dv,
                                            e.duu,
                                            e.duv,
                                            e.dvv,
                                        ];
                                        for i in 0..6 {
                                            max[i] =
                                                max[i].max(actual[i].distance(want[i] * scale));
                                        }
                                    }
                                }
                            }
                            assert!(max[0] < 1e-6, "{key}: {max:?}");
                            assert!(max[1..].iter().all(|x| x / scale < 1e-7), "{key}: {max:?}");
                            write!(row,",\"accepted\":true,\"native_area\":{area},\"native_jet_errors\":{max:?}").unwrap();
                        }
                    }
                    assert_eq!(before, sections);
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(","))).unwrap();
    println!("Completed {} rational network cases", rows.len());
}
