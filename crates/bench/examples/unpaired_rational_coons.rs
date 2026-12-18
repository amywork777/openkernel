//! Frozen classical Coons patches with unrelated opposite rational weights.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{boundary_sheet, mass_properties};
use std::{fmt::Write, path::PathBuf};

fn support(body: &openkernel_topo::Body) -> &NurbsSurface {
    let f = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline support")
    };
    s
}
fn arc(centre: Vec3, a: Vec3, b: Vec3) -> NurbsCurve {
    NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![centre + a, centre + a + b, centre + b],
        Some(vec![1., 0.5_f64.sqrt(), 1.]),
    )
    .unwrap()
}
fn side(a: Vec3, b: Vec3, bow: Vec3, rational: bool) -> NurbsCurve {
    if rational {
        NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![a, (a + b) * 0.5 + bow, b],
            Some(vec![1., 0.85, 1.]),
        )
        .unwrap()
    } else {
        NurbsCurve::segment(a, b).unwrap()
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
                for posed in [false, true] {
                    let key = format!("{scale}-{reverse}-{mode}-{posed}");
                    let (centre, a, b) = match mode {
                        0 => (Vec3::Z * 3., Vec3::X, Vec3::Y),
                        1 => (Vec3::Z * 3., Vec3::X * 1.4, Vec3::Y * 1.4),
                        _ => (
                            Vec3::new(0.2, -0.1, 3.),
                            Vec3::new(1.2, 0.1, 0.05),
                            Vec3::new(-0.1, 0.9, 0.),
                        ),
                    };
                    let mut bottom = arc(
                        Vec3::ZERO,
                        Vec3::X * scale,
                        Vec3::Y * (if mode == 2 { 0.8 } else { 1. }) * scale,
                    );
                    let mut top = arc(centre * scale, a * scale, b * scale);
                    top = NurbsCurve::new(
                        2,
                        top.knots().clone(),
                        top.points().to_vec(),
                        Some(vec![1., if mode == 1 { 0.9 } else { 0.55 }, 1.]),
                    )
                    .unwrap();
                    if mode == 0 {
                        let line = |y, w| {
                            NurbsCurve::new(
                                2,
                                KnotVector::bezier(2, 0., 1.).unwrap(),
                                vec![
                                    Vec3::new(0., y, 0.) * scale,
                                    Vec3::new(0.5, y, 0.) * scale,
                                    Vec3::new(1., y, 0.) * scale,
                                ],
                                Some(vec![1., w, 1.]),
                            )
                            .unwrap()
                        };
                        bottom = line(0., 0.7);
                        top = line(2., 0.9);
                    }
                    let left = side(
                        bottom.point(0.),
                        top.point(0.),
                        Vec3::new(0.12, -0.08, 0.1) * scale,
                        mode == 2,
                    );
                    let mut right = side(
                        bottom.point(1.),
                        top.point(1.),
                        Vec3::new(-0.08, 0.1, -0.05) * scale,
                        mode == 2,
                    );
                    if mode == 2 {
                        right = NurbsCurve::new(
                            right.degree(),
                            right.knots().clone(),
                            right.points().to_vec(),
                            Some(vec![1., 0.65, 1.]),
                        )
                        .unwrap();
                    }
                    let mut curves = if reverse {
                        [bottom.reversed(), left, top.reversed(), right]
                    } else {
                        [bottom, right, top, left]
                    };
                    let pose = if posed {
                        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                            .unwrap()
                            .then(&Transform::translation(Vec3::new(3., -2., 1.) * scale))
                    } else {
                        Transform::IDENTITY
                    };
                    for (index, curve) in curves.iter_mut().enumerate() {
                        let c = curve
                            .elevated(if index < 2 { 3 } else { 4 })
                            .unwrap()
                            .insert_knot(if index < 2 { 0.23 } else { 0.61 })
                            .unwrap()
                            .transformed(&pose);
                        let factor = [1., 7e-4, 3., 1.][index];
                        *curve = NurbsCurve::new(
                            c.degree(),
                            c.knots().clone(),
                            c.points().to_vec(),
                            c.weights().map(|w| w.iter().map(|w| w * factor).collect()),
                        )
                        .unwrap()
                        .over(index as f64 * 2., index as f64 * 2. + 3.)
                        .unwrap();
                    }
                    let result = boundary_sheet(&curves[0], &curves[1], &curves[2], &curves[3]);
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"posed\":{posed}");
                    match result {
                        Ok(body) => {
                            assert!(openkernel_topo::check(&body).is_empty());
                            assert_eq!(body.kind(), openkernel_topo::BodyKind::Sheet);
                            assert_eq!(body.faces().count(), 1);
                            assert_eq!(body.edges().count(), 4);
                            assert_eq!(body.vertices().count(), 4);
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
                                assert_eq!(b.kind(), openkernel_topo::BodyKind::Sheet);
                                assert_eq!(b.faces().count(), 1);
                                assert_eq!(b.edges().count(), 4);
                                assert_eq!(b.vertices().count(), 4);
                                assert!(
                                    (mass_properties(b).unwrap().area - area).abs() / area < 1e-7
                                );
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
    println!("Generated {} unpaired rational Coons patches", rows.len());
}
