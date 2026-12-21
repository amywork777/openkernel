//! Frozen multiple-consistent-rational-guide periodic loft gap, with one-guide controls.
use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
use openkernel_topo::Body;
use std::{fmt::Write, path::Path};

fn posed(curve: &NurbsCurve, yes: bool) -> NurbsCurve {
    if !yes {
        return curve.clone();
    }
    let points = curve
        .points()
        .iter()
        .map(|p| Vec3::new(p.z + 2.7, p.x - 1.3, p.y + 0.8))
        .collect();
    NurbsCurve::new(
        curve.degree(),
        curve.knots().clone(),
        points,
        curve.weights().map(<[f64]>::to_vec),
    )
    .unwrap()
    .with_periodic(curve.is_periodic())
    .unwrap()
}
fn export(body: &Body, out: &Path, stem: &str) {
    assert!(openkernel_topo::check(body).is_empty());
    assert_eq!(body.faces().count(), 1);
    assert_eq!(body.edges().count(), 2);
    assert_eq!(body.vertices().count(), 0);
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
            let b = &bodies[0];
            assert!(openkernel_topo::check(b).is_empty());
            assert_eq!(b.faces().count(), 1);
            assert_eq!(b.edges().count(), 2);
            assert_eq!(b.vertices().count(), 0);
            let a = mass_properties(body).unwrap().area;
            assert!((mass_properties(b).unwrap().area / a - 1.).abs() < 1e-7);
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
                    let ring =
                        NurbsCurve::conic(Vec3::ZERO, Vec3::X * scale, Vec3::Y * scale).unwrap();
                    let ring = if reverse { ring.reversed() } else { ring };
                    let ring = ring.over(0., 1.).unwrap();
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
                    let q = |v: f64| path.point(v) * scale;
                    let parameters = vec![0., 0.5, 1.];
                    let sections: Vec<_> = parameters
                        .iter()
                        .map(|&v| posed(&ring.transformed(&Transform::translation(q(v))), pose))
                        .collect();
                    let at = match mode {
                        0 => vec![0.125, 0.625],
                        1 => vec![0., 0.5, 1.],
                        _ => vec![0.125, 0.5, 0.875],
                    };
                    let guides: Vec<_> = at
                        .iter()
                        .map(|&u| {
                            let p = ring.point(u);
                            let controls = path.points();
                            let curve = NurbsCurve::new(
                                3,
                                KnotVector::bezier(3, 0., 1.).unwrap(),
                                controls.iter().map(|v| p + *v * scale).collect(),
                                path.weights().map(<[f64]>::to_vec),
                            )
                            .unwrap();
                            SheetGuide {
                                parameter: u,
                                curve: posed(&curve, pose),
                            }
                        })
                        .collect();
                    let options = SheetLoftOptions {
                        degree: 2,
                        parameters: Some(parameters),
                        guides: guides.clone(),
                    };
                    let control = loft_sheet(
                        &sections,
                        &SheetLoftOptions {
                            guides: vec![guides[0].clone()],
                            ..options.clone()
                        },
                    )
                    .unwrap();
                    let face = control.faces().next().unwrap();
                    let Surface::Nurbs(s) = control
                        .surface(control.face(face).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                    else {
                        panic!("spline support")
                    };
                    assert_eq!(s.is_periodic(), (true, false));
                    for i in 0..=48 {
                        for j in 0..=24 {
                            let (u, v) = (i as f64 / 48., j as f64 / 24.);
                            let p = ring.point(u) + q(v);
                            let expected = if pose {
                                Vec3::new(p.z + 2.7, p.x - 1.3, p.y + 0.8)
                            } else {
                                p
                            };
                            assert!(s.point(u, v).distance(expected) < 1e-9);
                        }
                    }
                    export(&control, &out, &format!("{key}-control"));
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"pose\":{pose},\"mode\":{mode},\"control_area\":{}", mass_properties(&control).unwrap().area);
                    match loft_sheet(&sections, &options) {
                        Ok(body) => {
                            export(&body, &out, &key);
                            write!(
                                row,
                                ",\"accepted\":true,\"native_area\":{}",
                                mass_properties(&body).unwrap().area
                            )
                            .unwrap();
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
    println!("Generated {} periodic multiple-guide cases", rows.len());
}
