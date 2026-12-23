//! Frozen guided-loft gap: rational sections with genuinely different
//! denominators, with same-denominator controls. The expected surface is the
//! closed-form quadratic Lagrange blend of three rational arcs plus q(v).
use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::Vec3;
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
use openkernel_topo::Body;
use std::{fmt::Write, path::Path};

const STATIONS: [f64; 3] = [0., 0.5, 1.];
const VARYING: [f64; 3] = [0.55, 0.9, 1.25];
const SHARED: [f64; 3] = [0.9; 3];

fn place(p: Vec3, pose: bool) -> Vec3 {
    if pose {
        Vec3::new(p.z + 2.7, p.x - 1.3, p.y + 0.8)
    } else {
        p
    }
}
fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let degree = points.len() - 1;
    let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
    NurbsCurve::new(degree, knots, points, weights).unwrap()
}
fn arc(u: f64, w: f64) -> Vec3 {
    let b = [(1. - u) * (1. - u), 2. * u * (1. - u) * w, u * u];
    Vec3::new(b[0] + b[1], b[1] + b[2], 0.) / (b[0] + b[1] + b[2])
}
fn offsets() -> [Vec3; 4] {
    [
        Vec3::ZERO,
        Vec3::new(0.4 / 3., -0.3 / 6., 1.),
        Vec3::new(0.4 / 3., 0.3 / 6., 2.),
        Vec3::Z * 3.,
    ]
}
fn translation(v: f64, weights: &[f64; 4]) -> Vec3 {
    let s = 1. - v;
    let b = [s * s * s, 3. * v * s * s, 3. * v * v * s, v * v * v];
    let mut h = Vec3::ZERO;
    let mut w = 0.;
    for i in 0..4 {
        h += offsets()[i] * (b[i] * weights[i]);
        w += b[i] * weights[i];
    }
    h / w
}
fn expected(u: f64, v: f64, middle: &[f64; 3], path: &[f64; 4]) -> Vec3 {
    let l = [
        2. * (v - 0.5) * (v - 1.),
        4. * v * (1. - v),
        2. * v * (v - 0.5),
    ];
    (0..3).fold(translation(v, path), |p, i| {
        p + arc(u, middle[i]) * (l[i] * (1. + 0.2 * STATIONS[i]))
    })
}
fn verify(body: &Body, want: impl Fn(f64, f64) -> Vec3) {
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline support")
    };
    assert_eq!(s.is_periodic(), (false, false));
    for i in 0..=48 {
        for j in 0..=24 {
            let (u, v) = (i as f64 / 48., j as f64 / 24.);
            assert!(s.point(u, v).distance(want(u, v)) < 1e-9);
        }
    }
}
fn export(body: &Body, out: &Path, stem: &str) {
    let topology = |b: &Body| {
        assert!(openkernel_topo::check(b).is_empty());
        assert_eq!(b.faces().count(), 1);
        assert_eq!(b.edges().count(), 4);
        assert_eq!(b.vertices().count(), 4);
    };
    topology(body);
    let area = mass_properties(body).unwrap().area;
    let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    std::fs::write(out.join(format!("{stem}.x_t")), &xt).unwrap();
    for (label, schema) in [
        ("Ap214", openkernel_step::Schema::Ap214),
        ("Ap242", openkernel_step::Schema::Ap242),
    ] {
        let step = openkernel_step::write_text(body, schema).unwrap();
        std::fs::write(out.join(format!("{stem}-{label}.step")), &step).unwrap();
        for bodies in [
            openkernel_step::read_text(&step).unwrap(),
            openkernel_xt::read_text(&xt).unwrap(),
        ] {
            assert_eq!(bodies.len(), 1);
            topology(&bodies[0]);
            assert!((mass_properties(&bodies[0]).unwrap().area / area - 1.).abs() < 1e-7);
        }
    }
}
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    let baseline = std::env::args().any(|a| a == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for pose in [false, true] {
                for mode in 0..3 {
                    let key = format!("{scale}-{reverse}-{pose}-{mode}");
                    let path = if mode == 0 {
                        [1.; 4]
                    } else {
                        [1., 0.8, 1.2, 1.]
                    };
                    let native = |u: f64| if reverse { 1. - u } else { u };
                    let sections = |middle: &[f64; 3]| -> Vec<_> {
                        (0..3)
                            .map(|i| {
                                let q = translation(STATIONS[i], &path);
                                let radius = 1. + 0.2 * STATIONS[i];
                                let points = [Vec3::X, Vec3::X + Vec3::Y, Vec3::Y]
                                    .iter()
                                    .map(|p| place((*p * radius + q) * scale, pose))
                                    .collect();
                                let c = bezier(points, Some(vec![1., middle[i], 1.]));
                                if reverse {
                                    c.reversed()
                                } else {
                                    c
                                }
                            })
                            .collect()
                    };
                    let at: &[f64] = match mode {
                        0 => &[0.],
                        1 => &[1.],
                        _ => &[0., 1.],
                    };
                    let guides = at
                        .iter()
                        .map(|&u| {
                            // Every arc shares its endpoints up to the linear radius.
                            // Degree-four Bernstein product with the cubic denominator.
                            let p = if native(u) == 0. { Vec3::X } else { Vec3::Y };
                            let q = offsets();
                            let mut points = Vec::new();
                            let mut weights = Vec::new();
                            for i in 0..=4 {
                                let t = i as f64 / 4.;
                                let mut h = Vec3::ZERO;
                                let mut w = 0.;
                                if i < 4 {
                                    let a = (1. - t) * path[i];
                                    h += (p + q[i]) * a;
                                    w += a;
                                }
                                if i > 0 {
                                    let a = t * path[i - 1];
                                    h += (p * 1.2 + q[i - 1]) * a;
                                    w += a;
                                }
                                points.push(place(h / w * scale, pose));
                                weights.push(w);
                            }
                            let curve = bezier(points, (mode != 0).then_some(weights));
                            for j in 0..=32 {
                                let v = j as f64 / 32.;
                                let want = (p * (1. + 0.2 * v) + translation(v, &path)) * scale;
                                assert!(curve.point(v).distance(place(want, pose)) < 1e-10);
                            }
                            SheetGuide {
                                parameter: u,
                                curve,
                            }
                        })
                        .collect();
                    let options = SheetLoftOptions {
                        degree: 2,
                        parameters: Some(STATIONS.to_vec()),
                        guides,
                    };
                    let want = |u: f64, v: f64, middle: &[f64; 3]| {
                        place(expected(native(u), v, middle, &path) * scale, pose)
                    };
                    let control = loft_sheet(&sections(&SHARED), &options).unwrap();
                    verify(&control, |u, v| want(u, v, &SHARED));
                    export(&control, &out, &format!("{key}-control"));
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"pose\":{pose},\"mode\":{mode},\"control_area\":{}", mass_properties(&control).unwrap().area);
                    match loft_sheet(&sections(&VARYING), &options) {
                        Ok(body) => {
                            verify(&body, |u, v| want(u, v, &VARYING));
                            export(&body, &out, &key);
                            let area = mass_properties(&body).unwrap().area;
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
    println!(
        "Generated {} varying rational section guided loft cases",
        rows.len()
    );
}
