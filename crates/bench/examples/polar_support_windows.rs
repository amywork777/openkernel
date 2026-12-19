//! Closed polar support window restoration, frozen before production changes.
use openkernel_geom::{NurbsCurve, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::{extend_sheet, mass_properties, revolved_sheet, trim_sheet, untrim_sheet};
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
fn sheet(s: &NurbsSurface, transpose: bool) -> openkernel_topo::Body {
    use openkernel_topo::{Body, BodyKind, Sense};
    let (nu, nv) = s.counts();
    let order: Vec<_> = (0..nv)
        .flat_map(|v| (0..nu).map(move |u| u * nv + v))
        .collect();
    let net = NurbsSurface::new(
        NurbsDirection {
            degree: s.v_degree(),
            count: nv,
            knots: s.v_knots().clone(),
        },
        NurbsDirection {
            degree: s.u_degree(),
            count: nu,
            knots: s.u_knots().clone(),
        },
        order.iter().map(|&i| s.points()[i]).collect(),
        s.weights().map(|w| order.iter().map(|&i| w[i]).collect()),
    )
    .unwrap()
    .with_periodic(s.is_periodic().1, s.is_periodic().0)
    .unwrap();
    let net = if transpose { net } else { s.clone() };
    let mut body = Body::new(BodyKind::Sheet);
    let size = net.points().iter().fold(body.res_size(), |m, p| {
        m.max(2. * p.x.abs())
            .max(2. * p.y.abs())
            .max(2. * p.z.abs())
    });
    body.set_resolution(size, body.res_linear()).unwrap();
    let shell = body.add_shell(body.exterior());
    let sid = body.add_surface(net, Sense::Positive);
    body.add_face(
        Some(sid),
        if transpose {
            Sense::Negative
        } else {
            Sense::Positive
        },
        shell,
        shell,
    );
    body
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for transpose in [false, true] {
                for mode in 0..3 {
                    let key = format!("{scale}-{reverse}-{transpose}-{mode}");
                    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                        .unwrap()
                        .then(&Transform::translation(Vec3::new(3., -2., 1.) * scale));
                    let profile =
                        NurbsCurve::conic(Vec3::ZERO, Vec3::Z * (0.6 * scale), Vec3::X * scale)
                            .unwrap()
                            .restricted(0., std::f64::consts::PI)
                            .unwrap()
                            .over(0., 1.)
                            .unwrap()
                            .transformed(&pose);
                    let profile = if reverse { profile.reversed() } else { profile };
                    let original =
                        revolved_sheet(&profile, pose.point(Vec3::ZERO), pose.vector(Vec3::Z))
                            .unwrap();
                    let source = sheet(support(&original), transpose);
                    let s = support(&source);
                    let (u, v) = (s.u_domain(), s.v_domain());
                    let interior = |d: Interval| {
                        Interval::new(d.low + 0.2 * d.length(), d.low + 0.8 * d.length())
                    };
                    let partial = trim_sheet(&source, interior(u), interior(v)).unwrap();
                    assert!(openkernel_topo::check(&source).is_empty());
                    assert!(openkernel_topo::check(&partial).is_empty());
                    std::fs::write(
                        out.join(format!("{key}-source.step")),
                        openkernel_step::write_text(&source, openkernel_step::Schema::Ap214)
                            .unwrap(),
                    )
                    .unwrap();
                    let result = match mode {
                        0 => untrim_sheet(&partial),
                        1 => trim_sheet(&source, u, v),
                        _ => extend_sheet(&partial, u, v),
                    };
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"reverse\":{reverse},\"transpose\":{transpose},\"mode\":{mode},\"posed\":true,\"source_area\":{}",mass_properties(&source).unwrap().area);
                    match result {
                        Err(e) => {
                            write!(
                                row,
                                ",\"native_success\":false,\"error\":{:?}",
                                e.to_string()
                            )
                            .unwrap();
                        }
                        Ok(body) => {
                            let edges = body.edges().count();
                            write!(row,",\"native_success\":true,\"valid\":{},\"edges\":{},\"vertices\":{}",openkernel_topo::check(&body).is_empty(),edges,body.vertices().count()).unwrap();
                            // Do not integrate already-wrong singular boundary topology.
                            if edges == 0 {
                                write!(row, ",\"area\":{}", mass_properties(&body).unwrap().area)
                                    .unwrap();
                                for i in 0..=16 {
                                    for j in 0..=16 {
                                        let (a, b) = (
                                            u.low + u.length() * i as f64 / 16.,
                                            v.low + v.length() * j as f64 / 16.,
                                        );
                                        assert!(
                                            support(&body).point(a, b).distance(s.point(a, b))
                                                < 1e-6
                                        );
                                    }
                                }
                                for (schema_name, schema) in [
                                    ("Ap214", openkernel_step::Schema::Ap214),
                                    ("Ap242", openkernel_step::Schema::Ap242),
                                ] {
                                    let text = openkernel_step::write_text(&body, schema).unwrap();
                                    std::fs::write(
                                        out.join(format!("{key}-{schema_name}.step")),
                                        &text,
                                    )
                                    .unwrap();
                                    let restored = openkernel_step::read_text(&text).unwrap();
                                    assert_eq!(restored.len(), 1);
                                    assert!(openkernel_topo::check(&restored[0]).is_empty());
                                    assert_eq!(restored[0].edges().count(), 0);
                                    assert_eq!(restored[0].vertices().count(), 0);
                                    assert!(
                                        (mass_properties(&restored[0]).unwrap().area
                                            / mass_properties(&body).unwrap().area
                                            - 1.)
                                            .abs()
                                            < 1e-7
                                    );
                                }
                                write!(row, ",\"step_readback\":true").unwrap();
                                let text = openkernel_xt::write_text(&[&body], &Default::default())
                                    .unwrap();
                                std::fs::write(out.join(format!("{key}.x_t")), &text).unwrap();
                                let restored = openkernel_xt::read_text(&text).unwrap();
                                assert_eq!(restored.len(), 1);
                                assert!(openkernel_topo::check(&restored[0]).is_empty());
                                assert_eq!(restored[0].edges().count(), 0);
                                assert_eq!(restored[0].vertices().count(), 0);
                                assert!(
                                    (mass_properties(&restored[0]).unwrap().area
                                        / mass_properties(&body).unwrap().area
                                        - 1.)
                                        .abs()
                                        < 1e-7
                                );
                                write!(row, ",\"xt_readback\":true").unwrap();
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
