//! Frozen V-periodic, U-polar STEP supports, independent of chart orientation.
use openkernel_geom::{NurbsCurve, NurbsDirection, NurbsSurface, Surface};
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
            let (u, v) = (i as f64 / 16., std::f64::consts::TAU * j as f64 / 16.);
            assert!(
                support(body)
                    .point(u, v)
                    .distance(support(expected).point(u, v))
                    < 1e-6
            );
        }
    }
}
fn transposed_body(s: &NurbsSurface) -> openkernel_topo::Body {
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
    let mut body = Body::new(BodyKind::Sheet);
    let size = net.points().iter().fold(body.res_size(), |m, p| {
        m.max(2. * p.x.abs())
            .max(2. * p.y.abs())
            .max(2. * p.z.abs())
    });
    body.set_resolution(size, body.res_linear()).unwrap();
    let shell = body.add_shell(body.exterior());
    let sid = body.add_surface(net, Sense::Positive);
    body.add_face(Some(sid), Sense::Negative, shell, shell);
    body
}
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
                    let height = [0.6, 1., 1.4][mode];
                    let high = std::f64::consts::PI;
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
                        Ok(original) => {
                            let body = transposed_body(support(&original));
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
                                    match openkernel_step::read_text(&s) {
                                        Ok(bodies) => {
                                            assert_eq!(bodies.len(), 1);
                                            verify_readback(&bodies[0], &body);
                                            write!(row, ",\"step_readback\":true").unwrap();
                                        }
                                        Err(e) => {
                                            write!(
                                                row,
                                                ",\"step_readback\":false,\"step_read_error\":{:?}",
                                                e.to_string()
                                            )
                                            .unwrap();
                                        }
                                    }
                                }
                                Err(e) => {
                                    write!(row, ",\"step_error\":{:?}", e.to_string()).unwrap();
                                }
                            }
                            match openkernel_xt::write_text(&[&body], &Default::default()) {
                                Ok(s) => {
                                    std::fs::write(out.join(format!("{key}.x_t")), &s).unwrap();
                                    let bodies = openkernel_xt::read_text(&s).unwrap();
                                    assert_eq!(bodies.len(), 1);
                                    verify_readback(&bodies[0], &body);
                                    write!(row, ",\"xt_readback\":true").unwrap();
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
