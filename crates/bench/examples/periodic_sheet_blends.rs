//! Frozen periodic Hermite ring blend fixtures, with native STEP/XT readbacks.
use openkernel_geom::NurbsCurve;
use openkernel_math::Vec3;
use openkernel_model::{blend_sheet, mass_properties, SheetJet};
use std::{fmt::Write, path::PathBuf};

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output directory"));
    let baseline = std::env::args().any(|s| s == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for mode in 0..3 {
                for order in [1, 2] {
                    let key = format!("{scale}-{reverse}-{mode}-{order}");
                    let template = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
                    let field = |t: f64, derivative: usize| {
                        let coefficients = |axis: usize| -> [Vec3; 6] {
                            match (mode, axis) {
                                (_, 0) if mode < 2 => [
                                    Vec3::ZERO,
                                    Vec3::Z * 3.,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                ],
                                (0, 1) => [
                                    Vec3::X,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                ],
                                (0, _) => [
                                    Vec3::Y,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                ],
                                (1, 1) => [
                                    Vec3::X,
                                    Vec3::X * 0.4,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                ],
                                (1, _) => [
                                    Vec3::Y,
                                    Vec3::Y * 0.4,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                ],
                                (_, 0) => [
                                    Vec3::ZERO,
                                    Vec3::Z * 3.,
                                    Vec3::new(0.2, 0., 0.1),
                                    Vec3::Y * -0.1,
                                    Vec3::ZERO,
                                    Vec3::X * 0.03,
                                ],
                                (_, 1) => [
                                    Vec3::X,
                                    Vec3::new(0.2, 0.1, 0.),
                                    Vec3::Z * 0.05,
                                    Vec3::X * 0.05,
                                    Vec3::ZERO,
                                    Vec3::X * 0.02,
                                ],
                                _ => [
                                    Vec3::Y * 0.8,
                                    Vec3::X * -0.1,
                                    Vec3::Y * 0.1,
                                    Vec3::ZERO,
                                    Vec3::ZERO,
                                    Vec3::Y * 0.01,
                                ],
                            }
                        };
                        let values: Vec<_> = (0..3)
                            .map(|axis| {
                                coefficients(axis).iter().enumerate().skip(derivative).fold(
                                    Vec3::ZERO,
                                    |value, (power, coefficient)| {
                                        let factor = (0..derivative)
                                            .fold(1., |factor, i| factor * (power - i) as f64);
                                        value
                                            + *coefficient
                                                * (factor * t.powi((power - derivative) as i32))
                                    },
                                )
                            })
                            .collect();
                        let curve = NurbsCurve::new(
                            template.degree(),
                            template.knots().clone(),
                            template
                                .points()
                                .iter()
                                .map(|p| (values[0] + values[1] * p.x + values[2] * p.y) * scale)
                                .collect(),
                            Some(template.weights().unwrap().to_vec()),
                        )
                        .unwrap()
                        .with_periodic(true)
                        .unwrap();
                        if reverse {
                            curve.reversed()
                        } else {
                            curve
                        }
                    };
                    let first = SheetJet {
                        position: field(0., 0),
                        tangent: field(0., 1),
                        curvature: (order == 2).then(|| field(0., 2)),
                    };
                    let second = SheetJet {
                        position: field(1., 0),
                        tangent: field(1., 1),
                        curvature: (order == 2).then(|| field(1., 2)),
                    };
                    let result = blend_sheet(&first, &second);
                    let mut row = format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"order\":{order}");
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
    println!("Generated {} periodic Hermite blend cases", rows.len());
}
