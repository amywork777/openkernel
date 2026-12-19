//! Frozen pole-ending meridians. No production code is changed for baseline collection.
use openkernel_geom::NurbsCurve;
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, revolved_sheet};
use std::{fmt::Write, path::PathBuf};
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output directory"));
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
                    // Circle/spheroid pole to pole, and a hemisphere with one open rim.
                    let height = if mode == 1 { 0.6 } else { 1. };
                    let high = if mode == 2 {
                        std::f64::consts::FRAC_PI_2
                    } else {
                        std::f64::consts::PI
                    };
                    let profile =
                        NurbsCurve::conic(Vec3::ZERO, Vec3::Z * (height * scale), Vec3::X * scale)
                            .unwrap()
                            .restricted(0., high)
                            .unwrap()
                            .over(0., 1.)
                            .unwrap()
                            .transformed(&pose);
                    let profile = if reverse { profile.reversed() } else { profile };
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"posed\":{posed}");
                    match revolved_sheet(&profile, pose.point(Vec3::ZERO), pose.vector(Vec3::Z)) {
                        Err(e) => {
                            write!(
                                row,
                                ",\"native_success\":false,\"error\":{:?}",
                                e.to_string()
                            )
                            .unwrap();
                        }
                        Ok(body) => {
                            let issues = openkernel_topo::check(&body);
                            write!(row, ",\"native_success\":true,\"valid\":{},\"edges\":{},\"vertices\":{}", issues.is_empty(), body.edges().count(), body.vertices().count()).unwrap();
                            match mass_properties(&body) {
                                Ok(p) => {
                                    write!(row, ",\"area\":{}", p.area).unwrap();
                                }
                                Err(e) => {
                                    write!(row, ",\"area_error\":{:?}", e.to_string()).unwrap();
                                }
                            }
                            match openkernel_step::write_text(&body, openkernel_step::Schema::Ap214)
                            {
                                Ok(s) => {
                                    std::fs::write(out.join(format!("{key}.step")), &s).unwrap();
                                }
                                Err(e) => {
                                    write!(row, ",\"step_error\":{:?}", e.to_string()).unwrap();
                                }
                            }
                            match openkernel_xt::write_text(&[&body], &Default::default()) {
                                Ok(s) => {
                                    std::fs::write(out.join(format!("{key}.x_t")), &s).unwrap();
                                }
                                Err(e) => {
                                    write!(row, ",\"xt_error\":{:?}", e.to_string()).unwrap();
                                }
                            }
                        }
                    }
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("native.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
}
