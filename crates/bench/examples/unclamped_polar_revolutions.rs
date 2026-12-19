//! Frozen active-domain pole profiles with unclamped storage.
use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Vec3;
use openkernel_model::{mass_properties, revolved_sheet};
use std::{fmt::Write, path::PathBuf};
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for mode in 0..3 {
                for rational in [false, true] {
                    let key = format!("{scale}-{reverse}-{mode}-{rational}");
                    let w = if rational { 0.8 } else { 1. };
                    let radial = match mode {
                        0 => [-w, 1., -w],
                        1 => [-w, 1., 3.],
                        _ => [3., 1., -w],
                    };
                    let profile = NurbsCurve::new(
                        2,
                        KnotVector::new(vec![-2., -1., 0., 1., 2., 3.]).unwrap(),
                        radial
                            .into_iter()
                            .zip([2., 0., -2.])
                            .map(|(r, z)| Vec3::new(r, 0., z) * scale)
                            .collect(),
                        rational.then(|| vec![1., w, 1.]),
                    )
                    .unwrap();
                    let profile = if reverse { profile.reversed() } else { profile };
                    let before = profile.clone();
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"mode\":{mode},\"rational\":{rational}");
                    match revolved_sheet(&profile, Vec3::ZERO, Vec3::Z) {
                        Ok(body) => {
                            write!(row,",\"native_success\":true,\"valid\":{},\"edges\":{},\"vertices\":{}",openkernel_topo::check(&body).is_empty(),body.edges().count(),body.vertices().count()).unwrap();
                            let expected_edges = usize::from(mode != 0);
                            if body.edges().count() == expected_edges {
                                if let Ok(p) = mass_properties(&body) {
                                    write!(row, ",\"area\":{}", p.area).unwrap();
                                }
                            }
                            if let Ok(s) =
                                openkernel_step::write_text(&body, openkernel_step::Schema::Ap214)
                            {
                                std::fs::write(out.join(format!("{key}.step")), s).unwrap();
                            }
                            if let Ok(s) = openkernel_xt::write_text(&[&body], &Default::default())
                            {
                                std::fs::write(out.join(format!("{key}.x_t")), s).unwrap();
                            }
                        }
                        Err(e) => {
                            write!(
                                row,
                                ",\"native_success\":false,\"error\":{:?}",
                                e.to_string()
                            )
                            .unwrap();
                        }
                    }
                    assert_eq!(profile, before);
                    row.push('}');
                    println!("{row}");
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(
        out.join("native.json"),
        format!("[\n{}\n]\n", rows.join(",\n")),
    )
    .unwrap();
}
