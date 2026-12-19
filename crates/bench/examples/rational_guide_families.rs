//! Frozen lofts with common-weight rational sections and multiple rational guides.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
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
// Exact cubic homogeneous controls for C(at)*(1+slope*v)+D(v),
// where D is the independently prescribed rational quadratic path.
fn guide(point: Vec3, path: &NurbsCurve, slope: f64) -> NurbsCurve {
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
    NurbsCurve::new(
        3,
        KnotVector::bezier(3, 0., 1.).unwrap(),
        (0..4)
            .map(|i| (numerator[i] + point * scale[i]) / weights[i])
            .collect(),
        Some(weights.to_vec()),
    )
    .unwrap()
}
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output"));
    let baseline = std::env::args().any(|x| x == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for loft_degree in [1, 3] {
            let transpose = false;
            for mode in 0..3 {
                for variant in [false, true] {
                    let key = format!("{scale}-{loft_degree}-{mode}-{variant}");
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
                    let slope = 0.1 + 0.1 * mode as f64;
                    let path = NurbsCurve::new(
                        2,
                        KnotVector::bezier(2, 0., 1.).unwrap(),
                        vec![
                            Vec3::ZERO,
                            Vec3::new(0.25, 0.1, 1.),
                            Vec3::new(0.1, 0.3, 3.),
                        ],
                        Some(vec![1., 0.65 + 0.1 * mode as f64, 1.]),
                    )
                    .unwrap();
                    let parameters = vec![0., 0.5, 1.];
                    let us = match mode {
                        0 => vec![0., 1.],
                        1 => vec![0.2, 0.5, 0.8],
                        _ => vec![0., 0.3, 0.7, 0.9],
                    };
                    let sections: Vec<_> = parameters
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let n = c
                                .transformed(
                                    &Transform::scaling(Vec3::ZERO, 1. + slope * v).unwrap(),
                                )
                                .transformed(&Transform::translation(path.point(v)))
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
                            let n = guide(c.point(u), &path, slope)
                                .transformed(&Transform::scaling(Vec3::ZERO, scale).unwrap())
                                .elevated(3 + i % 2)
                                .unwrap()
                                .insert_knot([0.21, 0.47, 0.71, 0.83][i])
                                .unwrap();
                            NurbsCurve::new(
                                n.degree(),
                                n.knots().clone(),
                                n.points().to_vec(),
                                Some(
                                    n.weights()
                                        .unwrap()
                                        .iter()
                                        .map(|w| w * [1., 0.03, 4., 0.2][i])
                                        .collect(),
                                ),
                            )
                            .unwrap()
                            .over(i as f64 - 3., i as f64 + 4.)
                            .unwrap()
                        })
                        .collect();
                    let mut input_error = [0_f64; 3];
                    for (section, &v) in sections.iter().zip(&parameters) {
                        let section = section.over(0., 1.).unwrap();
                        for i in 0..=128 {
                            let u = i as f64 / 128.;
                            let p = section.derivs(u);
                            let q = c.derivs(u);
                            let m = 1. + slope * v;
                            let want = [q.point * m + path.point(v), q.d1 * m, q.d2 * m];
                            for (j, a) in [p.point, p.d1, p.d2].iter().enumerate() {
                                input_error[j] = input_error[j].max(a.distance(want[j] * scale));
                            }
                        }
                    }
                    for (guide, &u) in guides.iter().zip(&us) {
                        let guide = guide.over(0., 1.).unwrap();
                        for i in 0..=128 {
                            let v = i as f64 / 128.;
                            let p = guide.derivs(v);
                            let q = path.derivs(v);
                            let point = c.point(u);
                            let want = [
                                point * (1. + slope * v) + q.point,
                                point * slope + q.d1,
                                q.d2,
                            ];
                            for (j, a) in [p.point, p.d1, p.d2].iter().enumerate() {
                                input_error[j] = input_error[j].max(a.distance(want[j] * scale));
                            }
                        }
                    }
                    assert!(
                        input_error[0] < 1e-6 && input_error[1..].iter().all(|e| e / scale < 1e-7),
                        "invalid frozen constraints {key}: {input_error:?}"
                    );
                    let before = sections.clone();
                    let body = loft_sheet(
                        &sections,
                        &SheetLoftOptions {
                            degree: loft_degree,
                            parameters: Some(parameters.clone()),
                            guides: guides
                                .iter()
                                .zip(&us)
                                .rev()
                                .map(|(curve, &parameter)| SheetGuide {
                                    curve: curve.clone(),
                                    parameter,
                                })
                                .collect(),
                        },
                    );
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"transpose\":{transpose},\"mode\":{mode},\"variant\":{variant},\"periodic\":false,\"parameters\":{parameters:?},\"guide_parameters\":{us:?},\"degree\":2,\"knots\":{:?},\"points\":{:?},\"weights\":{:?}",c.knots().as_slice(),c.points().iter().map(|p|[p.x,p.y,p.z]).collect::<Vec<_>>(),c.weights().unwrap());
                    write!(row,",\"path_degree\":2,\"path_knots\":{:?},\"path_points\":{:?},\"path_weights\":{:?},\"slope\":{slope}",path.knots().as_slice(),path.points().iter().map(|p|[p.x,p.y,p.z]).collect::<Vec<_>>(),path.weights().unwrap()).unwrap();
                    write!(
                        row,
                        ",\"loft_degree\":{loft_degree},\"input_jet_errors\":{input_error:?}"
                    )
                    .unwrap();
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
                            let mut vs: Vec<_> = (0..=64).map(|i| i as f64 / 64.).collect();
                            for k in [0.21, 0.47, 0.71, 0.83] {
                                vs.extend([k - 1e-8, k, k + 1e-8]);
                            }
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
                                        let q = path.derivs(v);
                                        let m = 1. + slope * v;
                                        let want = [
                                            p.point * m + q.point,
                                            p.d1 * m,
                                            p.point * slope + q.d1,
                                            p.d2 * m,
                                            p.d1 * slope,
                                            q.d2,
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
    println!("Completed {} multiple-rational-guide lofts", rows.len());
}
