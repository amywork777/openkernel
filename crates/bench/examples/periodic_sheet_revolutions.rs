//! Frozen periodic sheet-revolution fixtures, with native STEP/XT readbacks.
use openkernel_geom::{NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, revolved_sheet};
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
                for posed in [false, true] {
                    let key = format!("{scale}-{reverse}-{mode}-{posed}");
                    let pose = if posed {
                        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                            .unwrap()
                            .then(&Transform::translation(Vec3::new(3., -2., 1.) * scale))
                    } else {
                        Transform::IDENTITY
                    };
                    let (a, b) = match mode {
                        0 => (Vec3::X, Vec3::Z),
                        1 => (Vec3::X, Vec3::Z * 0.6),
                        _ => (Vec3::new(1., 0., 0.2), Vec3::new(0.15, 0., 0.8)),
                    };
                    let profile = NurbsCurve::conic(Vec3::X * (3. * scale), a * scale, b * scale)
                        .unwrap()
                        .over(0., 1.)
                        .unwrap()
                        .transformed(&pose);
                    let profile = if reverse { profile.reversed() } else { profile };
                    let result =
                        revolved_sheet(&profile, pose.point(Vec3::ZERO), pose.vector(Vec3::Z));
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"posed\":{posed}");
                    match result {
                        Ok(body) => {
                            row.push_str(",\"native_success\":true");
                            if baseline
                                && (!openkernel_topo::check(&body).is_empty()
                                    || body.edges().count() != 0
                                    || body.vertices().count() != 0)
                            {
                                write!(row, ",\"accepted\":false,\"error\":\"periodic meridian produced physical boundary\",\"edges\":{}",body.edges().count()).unwrap();
                                row.push('}');
                                rows.push(row);
                                continue;
                            }
                            assert!(openkernel_topo::check(&body).is_empty());
                            assert_eq!(body.edges().count(), 0);
                            assert_eq!(body.vertices().count(), 0);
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
                                assert_eq!(b.edges().count(), 0);
                                assert_eq!(b.vertices().count(), 0);
                                for i in 0..=32 {
                                    for j in 0..=16 {
                                        let (u, v) = (
                                            std::f64::consts::TAU * i as f64 / 32.,
                                            j as f64 / 16.,
                                        );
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
                            row.push_str(",\"native_success\":false");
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
    println!("Generated {} periodic revolution cases", rows.len());
}
