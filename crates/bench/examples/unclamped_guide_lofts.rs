//! Frozen unclamped active-domain guide-loft fixtures.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
use std::{fmt::Write, path::PathBuf};
fn xyz(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
fn support(body: &openkernel_topo::Body) -> &NurbsSurface {
    let f = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output"));
    let baseline = std::env::args().any(|s| s == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for mode in 0..3 {
            for shift in [false, true] {
                for reverse in [false, true] {
                    let (degree, raw, points, weights, periodic) = match mode {
                        0 => (
                            2,
                            vec![-2., -1., 0., 1., 2., 3.],
                            vec![Vec3::ZERO, Vec3::new(1., 0.8, 0.), Vec3::new(2., -0.2, 0.)],
                            None,
                            false,
                        ),
                        1 => (
                            3,
                            vec![-3., -2., -1., 0., 1., 2., 3., 4.],
                            vec![
                                Vec3::ZERO,
                                Vec3::new(1., 0.8, 0.),
                                Vec3::new(2., -0.2, 0.),
                                Vec3::new(3., 0.5, 0.),
                            ],
                            Some(vec![1., 0.7, 1.3, 1.]),
                            false,
                        ),
                        _ => (
                            2,
                            vec![-2., -1., 0., 1., 2., 3., 4., 5., 6.],
                            vec![Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X, Vec3::Y],
                            Some(vec![1., 0.8, 1., 0.8, 1., 0.8]),
                            true,
                        ),
                    };
                    let width = if periodic { 4. } else { 1. };
                    let (low, length) = if shift { (8., 8.) } else { (-2., 5.) };
                    let curve = NurbsCurve::new(
                        degree,
                        KnotVector::new(raw.iter().map(|k| low + length * k / width).collect())
                            .unwrap(),
                        points.iter().map(|p| *p * scale).collect(),
                        weights,
                    )
                    .unwrap()
                    .with_periodic(periodic)
                    .unwrap();
                    let curve = if reverse { curve.reversed() } else { curve };
                    let original = curve.clone();
                    let key = format!("{scale}-{mode}-{shift}-{reverse}");
                    let anchor = curve.point(curve.domain().at(0.27));
                    let offset = |t: f64| Vec3::new(0.2 * t * (1. - t), 0., 3. * t) * scale;
                    let sections: Vec<_> = [0., 0.5, 1.]
                        .iter()
                        .map(|&t| curve.transformed(&Transform::translation(offset(t))))
                        .collect();
                    let guide = NurbsCurve::new(
                        2,
                        KnotVector::bezier(2, 0., 1.).unwrap(),
                        vec![
                            anchor,
                            anchor + Vec3::new(0.1, 0., 1.5) * scale,
                            anchor + Vec3::Z * (3. * scale),
                        ],
                        None,
                    )
                    .unwrap();
                    let options = SheetLoftOptions {
                        degree: 2,
                        parameters: Some(vec![0., 0.5, 1.]),
                        guides: vec![SheetGuide {
                            curve: guide,
                            parameter: 0.27,
                        }],
                    };
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"mode\":{mode},\"shift\":{shift},\"reverse\":{reverse},\"periodic\":{periodic},\"degree\":{degree},\"knots\":{:?},\"points\":{:?},\"weights\":{:?}",curve.knots().as_slice(),curve.points().iter().map(|p|xyz(*p)).collect::<Vec<_>>(),curve.weights().map_or_else(||vec![1.;curve.points().len()],|w|w.to_vec()));
                    let mapped = curve.over(0., 1.).unwrap();
                    write!(
                        row,
                        ",\"mapped_domain\":[{},{}]",
                        mapped.domain().low,
                        mapped.domain().high
                    )
                    .unwrap();
                    match loft_sheet(&sections, &options) {
                        Err(e) => {
                            assert!(baseline, "{key}: {e:?}");
                            write!(row, ",\"accepted\":false,\"error\":{:?}", format!("{e:?}"))
                                .unwrap();
                        }
                        Ok(body) => {
                            assert!(openkernel_topo::check(&body).is_empty());
                            assert_eq!(body.kind(), openkernel_topo::BodyKind::Sheet);
                            assert_eq!(body.faces().count(), 1);
                            assert_eq!(body.edges().count(), if periodic { 2 } else { 4 });
                            let area = mass_properties(&body).unwrap().area;
                            let step =
                                openkernel_step::write_text(&body, openkernel_step::Schema::Ap214)
                                    .unwrap();
                            let xt =
                                openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
                            std::fs::write(out.join(format!("{key}.step")), &step).unwrap();
                            std::fs::write(out.join(format!("{key}.x_t")), &xt).unwrap();
                            let mut maximum = [0_f64; 6];
                            for read in [
                                openkernel_step::read_text(&step).unwrap(),
                                openkernel_xt::read_text(&xt).unwrap(),
                            ] {
                                assert_eq!(read.len(), 1);
                                let b = &read[0];
                                assert!(openkernel_topo::check(b).is_empty());
                                assert!(
                                    (mass_properties(b).unwrap().area / area - 1.).abs() < 1e-7
                                );
                                let s = support(b);
                                assert_eq!(s.is_periodic(), (periodic, false));
                                for i in 0..=64 {
                                    for j in 0..=16 {
                                        let (u, v) = (i as f64 / 64., j as f64 / 16.);
                                        let d = curve.derivs(curve.domain().at(u));
                                        let l = curve.domain().length();
                                        let d2 = s.derivs2(u, v);
                                        let expected = [
                                            d.point + offset(v),
                                            d.d1 * l,
                                            Vec3::new(0.2 * (1. - 2. * v), 0., 3.) * scale,
                                            d.d2 * (l * l),
                                            Vec3::ZERO,
                                            Vec3::X * (-0.4 * scale),
                                        ];
                                        let actual = [
                                            d2.first.point,
                                            d2.first.du,
                                            d2.first.dv,
                                            d2.duu,
                                            d2.duv,
                                            d2.dvv,
                                        ];
                                        for n in 0..6 {
                                            maximum[n] =
                                                maximum[n].max(actual[n].distance(expected[n]));
                                        }
                                    }
                                }
                            }
                            assert!(maximum[0] < 1e-6, "{key}: {maximum:?}");
                            assert!(
                                maximum[1..].iter().all(|x| x / scale < 1e-7),
                                "{key}: {maximum:?}"
                            );
                            write!(row,",\"accepted\":true,\"native_area\":{area},\"native_jet_errors\":{maximum:?}").unwrap();
                        }
                    }
                    assert_eq!(original, curve);
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(","))).unwrap();
    println!("Completed {} unclamped guide-loft cases", rows.len());
}
