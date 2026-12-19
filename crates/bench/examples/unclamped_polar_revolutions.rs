//! Frozen active-domain pole profiles with unclamped storage.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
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
        panic!("spline support");
    };
    s
}
fn verify_readback(body: &openkernel_topo::Body, expected: &openkernel_topo::Body) {
    assert!(openkernel_topo::check(body).is_empty());
    assert_eq!(
        (
            body.faces().count(),
            body.edges().count(),
            body.vertices().count()
        ),
        (
            expected.faces().count(),
            expected.edges().count(),
            expected.vertices().count()
        )
    );
    let area = mass_properties(expected).unwrap().area;
    assert!((mass_properties(body).unwrap().area / area - 1.).abs() < 1e-7);
    for i in 0..=16 {
        for j in 0..=16 {
            let (u, v) = (std::f64::consts::TAU * i as f64 / 16., j as f64 / 16.);
            assert!(
                support(body)
                    .point(u, v)
                    .distance(support(expected).point(u, v))
                    < 1e-6
            );
        }
    }
}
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
                                std::fs::write(out.join(format!("{key}.step")), &s).unwrap();
                                let restored = openkernel_step::read_text(&s).unwrap();
                                assert_eq!(restored.len(), 1);
                                verify_readback(&restored[0], &body);
                                write!(row, ",\"step_readback\":true").unwrap();
                            }
                            if let Ok(s) = openkernel_xt::write_text(&[&body], &Default::default())
                            {
                                std::fs::write(out.join(format!("{key}.x_t")), &s).unwrap();
                                let restored = openkernel_xt::read_text(&s).unwrap();
                                assert_eq!(restored.len(), 1);
                                verify_readback(&restored[0], &body);
                                write!(row, ",\"xt_readback\":true").unwrap();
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
