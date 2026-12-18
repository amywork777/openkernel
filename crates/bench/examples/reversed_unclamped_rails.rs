//! Frozen asymmetric unclamped reversal/trim/ruled-sheet fixtures.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::{mass_properties, ruled_sheet};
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
                for trim in [false, true] {
                    let (degree, raw, points, weights, closed) = match mode {
                        0 => (
                            2,
                            vec![-4., -1., 0., 0.4, 1., 2., 6.],
                            vec![
                                Vec3::ZERO,
                                Vec3::new(1., 0.8, 0.),
                                Vec3::new(2., -0.2, 0.),
                                Vec3::new(3., 0.5, 0.),
                            ],
                            None,
                            false,
                        ),
                        1 => (
                            3,
                            vec![-6., -2., -1., 0., 0.37, 1., 2., 3., 9.],
                            vec![
                                Vec3::ZERO,
                                Vec3::new(1., 1., 0.),
                                Vec3::new(2., -0.4, 0.),
                                Vec3::new(3., 0.8, 0.),
                                Vec3::new(4., 0., 0.),
                            ],
                            Some(vec![1., 0.75, 1.3, 0.9, 1.1]),
                            false,
                        ),
                        _ => (
                            2,
                            vec![-4., -1., 0., 1., 2., 3., 4., 5., 12.],
                            vec![Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X, Vec3::Y],
                            Some(vec![1., 0.8, 1., 0.8, 1., 0.8]),
                            true,
                        ),
                    };
                    let width = if closed { 4. } else { 1. };
                    let (low, length) = if shift { (8., 8.) } else { (-2., 5.) };
                    let c = NurbsCurve::new(
                        degree,
                        KnotVector::new(raw.iter().map(|k| low + length * k / width).collect())
                            .unwrap(),
                        points.iter().map(|p| *p * scale).collect(),
                        weights,
                    )
                    .unwrap()
                    .with_periodic(closed)
                    .unwrap();
                    let before = c.clone();
                    let (a, b) = if trim {
                        (low + 0.15 * length, low + 0.85 * length)
                    } else {
                        (low, low + length)
                    };
                    let periodic = closed && !trim;
                    let key = format!("{scale}-{mode}-{shift}-{trim}");
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"mode\":{mode},\"shift\":{shift},\"trim\":{trim},\"periodic\":{periodic},\"degree\":{degree},\"domain\":[{a},{b}],\"knots\":{:?},\"points\":{:?},\"weights\":{:?}", c.knots().as_slice(),c.points().iter().map(|p|xyz(*p)).collect::<Vec<_>>(),c.weights().map_or_else(||vec![1.;c.points().len()],|w|w.to_vec()));
                    let reversed = c.reversed();
                    write!(
                        row,
                        ",\"reversed_domain\":[{},{}]",
                        reversed.domain().low,
                        reversed.domain().high
                    )
                    .unwrap();
                    let result = reversed
                        .restricted(a, b)
                        .and_then(|rail| rail.with_periodic(periodic));
                    match result {
                        Err(e) => {
                            assert!(baseline, "{key}: {e:?}");
                            write!(row, ",\"accepted\":false,\"error\":{:?}", format!("{e:?}"))
                                .unwrap();
                        }
                        Ok(rail) => {
                            assert_eq!(reversed.domain(), c.domain());
                            let offset = Vec3::new(0.2, -0.1, 3.) * scale;
                            let other = NurbsCurve::new(
                                rail.degree(),
                                rail.knots().clone(),
                                rail.points().iter().map(|p| *p * 1.3 + offset).collect(),
                                rail.weights().map(|w| w.to_vec()),
                            )
                            .unwrap()
                            .with_periodic(periodic)
                            .unwrap();
                            let body = ruled_sheet(&rail, &other).unwrap();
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
                            let knots: Vec<_> = raw
                                .iter()
                                .filter(|&&k| 0. < k && k < width)
                                .map(|&k| (low + length * (1. - k / width) - a) / (b - a))
                                .filter(|&u| 0. < u && u < 1.)
                                .collect();
                            let mut us: Vec<_> = (0..=128)
                                .map(|i| i as f64 / 128.)
                                .filter(|u| knots.iter().all(|k| (u - k).abs() > 1e-14))
                                .collect();
                            for k in knots {
                                us.extend([-1e-6, -1e-8, 1e-8, 1e-6].map(|d| k + d));
                            }
                            let mut maximum = [0_f64; 6];
                            let mut seam = 0_f64;
                            for read in [
                                openkernel_step::read_text(&step).unwrap(),
                                openkernel_xt::read_text(&xt).unwrap(),
                            ] {
                                assert_eq!(read.len(), 1);
                                let bdy = &read[0];
                                assert!(openkernel_topo::check(bdy).is_empty());
                                assert_eq!(bdy.kind(), openkernel_topo::BodyKind::Sheet);
                                assert_eq!(bdy.faces().count(), 1);
                                assert_eq!(bdy.edges().count(), if periodic { 2 } else { 4 });
                                assert!(
                                    (mass_properties(bdy).unwrap().area / area - 1.).abs() < 1e-7
                                );
                                let s = support(bdy);
                                assert_eq!(s.u_domain(), rail.domain());
                                assert_eq!(s.is_periodic(), (periodic, false));
                                for &u in &us {
                                    for j in 0..=16 {
                                        let v = j as f64 / 16.;
                                        let d = c.derivs(low + length - (a + (b - a) * u - low));
                                        let e = s.derivs2(a + (b - a) * u, v);
                                        let expected = [
                                            d.point * (1. + 0.3 * v) + offset * v,
                                            -d.d1 * ((b - a) * (1. + 0.3 * v)),
                                            d.point * 0.3 + offset,
                                            d.d2 * ((b - a).powi(2) * (1. + 0.3 * v)),
                                            -d.d1 * ((b - a) * 0.3),
                                            Vec3::ZERO,
                                        ];
                                        let actual = [
                                            e.first.point,
                                            e.first.du * (b - a),
                                            e.first.dv,
                                            e.duu * (b - a).powi(2),
                                            e.duv * (b - a),
                                            e.dvv,
                                        ];
                                        for n in 0..6 {
                                            maximum[n] =
                                                maximum[n].max(actual[n].distance(expected[n]));
                                        }
                                    }
                                }
                                if periodic {
                                    for j in 0..=32 {
                                        let v = j as f64 / 32.;
                                        let start = s.derivs(a, v);
                                        let end = s.derivs(b, v);
                                        seam = seam
                                            .max(start.point.distance(end.point) / scale)
                                            .max(start.du.distance(end.du) * (b - a) / scale)
                                            .max(start.dv.distance(end.dv) / scale);
                                    }
                                }
                            }
                            assert!(maximum[0] < 1e-6, "{key}: {maximum:?}");
                            assert!(
                                maximum[1..].iter().all(|x| x / scale < 1e-7),
                                "{key}: {maximum:?}"
                            );
                            assert!(seam < 1e-7, "{key}: {seam}");
                            write!(row,",\"accepted\":true,\"native_area\":{area},\"native_jet_errors\":{maximum:?},\"normalized_seam_error\":{seam}").unwrap();
                        }
                    }
                    assert_eq!(before, c);
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(","))).unwrap();
    println!("Completed {} reversed unclamped rail cases", rows.len());
}
