//! Frozen single-guide rational sheet-loft fixtures, with native STEP/XT readbacks.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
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

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output directory"));
    let baseline = std::env::args().any(|s| s == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for mode in 0..3 {
                for guide_at in [0., 0.37] {
                    let key = format!("{scale}-{reverse}-{mode}-{guide_at}");
                    let parameters = vec![0., 1.];
                    let mut sections_json = String::new();
                    let sections: Vec<_> = parameters
                        .iter()
                        .map(|&t| {
                            let (centre, a, b) = match mode {
                                0 => (Vec3::Z * (3. * t), Vec3::X, Vec3::Y),
                                1 => (
                                    Vec3::Z * (3. * t),
                                    Vec3::X * (1. + 0.4 * t),
                                    Vec3::Y * (0.7 + 0.2 * t),
                                ),
                                _ => (
                                    Vec3::new(0.2 * t, -0.1 * t, 3. * t),
                                    Vec3::new(1. + 0.2 * t, 0.1 * t, 0.05 * t),
                                    Vec3::new(-0.1 * t, 0.8 + 0.1 * t, 0.),
                                ),
                            };
                            let (centre, a, b) = (centre * scale, a * scale, b * scale);
                            if !sections_json.is_empty() {
                                sections_json.push(',');
                            }
                            write!(
                                sections_json,
                                "{{\"centre\":{:?},\"a\":{:?},\"b\":{:?}}}",
                                [centre.x, centre.y, centre.z],
                                [a.x, a.y, a.z],
                                [b.x, b.y, b.z]
                            )
                            .unwrap();
                            let c = NurbsCurve::conic(centre, a, b).unwrap();
                            if reverse {
                                c.reversed()
                            } else {
                                c
                            }
                        })
                        .collect();
                    let ends: Vec<_> = sections
                        .iter()
                        .map(|c| c.over(0., 1.).unwrap().point(guide_at))
                        .collect();
                    // A cubic translation vanishing at both section stations:
                    // delta(v) = (0.8,-0.4,0.2) * v*(1-v)*(0.2+0.4*v).
                    let shift = Vec3::new(0.8, -0.4, 0.2) * scale;
                    let guide = NurbsCurve::new(
                        3,
                        KnotVector::bezier(3, 0., 1.).unwrap(),
                        vec![
                            ends[0],
                            ends[0] + (ends[1] - ends[0]) / 3. + shift * (0.2 / 3.),
                            ends[0] + (ends[1] - ends[0]) * (2. / 3.) + shift * 0.2,
                            ends[1],
                        ],
                        None,
                    )
                    .unwrap()
                    .insert_knot(0.29)
                    .unwrap()
                    .insert_knot(0.71)
                    .unwrap();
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
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"guide_at\":{guide_at},\"parameters\":{parameters:?},\"sections\":[{sections_json}]");
                    match result {
                        Ok(body) => {
                            assert!(openkernel_topo::check(&body).is_empty());
                            assert_eq!(body.edges().count(), 2);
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
    println!("Generated {} guided rational loft cases", rows.len());
}
