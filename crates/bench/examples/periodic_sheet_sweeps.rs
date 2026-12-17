//! Frozen periodic sheet-sweep fixtures, with native STEP/XT readbacks.
use openkernel_geom::{Circle, Curve, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::{mass_properties, sweep_sheet, SheetSweepOptions};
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
                for curved in [false, true] {
                    let key = format!("{scale}-{reverse}-{mode}-{curved}");
                    let section = NurbsCurve::conic(
                        Vec3::ZERO,
                        Vec3::X * scale,
                        Vec3::Y * (if mode == 2 { 0.7 } else { 1. }) * scale,
                    )
                    .unwrap();
                    let section = if reverse { section.reversed() } else { section };
                    let path: Curve = if curved {
                        Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 6. * scale)
                            .unwrap()
                            .into()
                    } else {
                        NurbsCurve::segment(Vec3::ZERO, Vec3::Z * (3. * scale))
                            .unwrap()
                            .into()
                    };
                    let options = SheetSweepOptions {
                        twist: if mode == 2 { vec![0., 0.4] } else { vec![0.] },
                        scale: if mode == 0 { vec![1.] } else { vec![1., 1.3] },
                        x_axis: if curved { Vec3::Z } else { Vec3::X },
                        tolerance: 1e-11 * scale,
                    };
                    let result =
                        sweep_sheet(&section, &path, 0., if curved { 0.6 } else { 1. }, &options);
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"curved\":{curved}");
                    match result {
                        Ok(body) => {
                            assert!(openkernel_topo::check(&body).is_empty());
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
                                assert_eq!(b.edges().count(), 2);
                                assert_eq!(b.vertices().count(), 0);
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
    println!("Generated {} periodic sweep cases", rows.len());
}
