//! Whole-support STEP bounds must not depend on the spline chart orientation.
use openkernel_geom::{NurbsCurve, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, revolved_sheet};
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

#[test]
fn whole_polar_support_import_is_chart_independent() {
    for transpose in [false, true] {
        for reverse in [false, true] {
            for posed in [false, true] {
                let pose = if posed {
                    Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                        .unwrap()
                        .then(&Transform::translation(Vec3::new(3., -2., 1.)))
                } else {
                    Transform::IDENTITY
                };
                let curve = NurbsCurve::conic(Vec3::ZERO, Vec3::Z * 0.6, Vec3::X)
                    .unwrap()
                    .restricted(0., std::f64::consts::PI)
                    .unwrap()
                    .over(-3., 7.)
                    .unwrap()
                    .transformed(&pose);
                let curve = if reverse { curve.reversed() } else { curve };
                let original =
                    revolved_sheet(&curve, pose.point(Vec3::ZERO), pose.vector(Vec3::Z)).unwrap();
                let body = sheet(support(&original), transpose);
                assert!(openkernel_topo::check(&body).is_empty());
                for schema in [
                    openkernel_step::Schema::Ap214,
                    openkernel_step::Schema::Ap242,
                ] {
                    let text = openkernel_step::write_text(&body, schema).unwrap();
                    assert!(text.contains("POINT_ON_SURFACE"));
                    let decoded = openkernel_step::read_text(&text).unwrap();
                    assert_eq!(decoded.len(), 1);
                    let restored = &decoded[0];
                    assert!(openkernel_topo::check(restored).is_empty());
                    assert_eq!(
                        (
                            restored.faces().count(),
                            restored.edges().count(),
                            restored.vertices().count()
                        ),
                        (1, 0, 0)
                    );
                    assert!(
                        (mass_properties(restored).unwrap().area
                            / mass_properties(&body).unwrap().area
                            - 1.)
                            .abs()
                            < 1e-7
                    );
                    let s = support(&body);
                    for i in 0..=16 {
                        for j in 0..=16 {
                            let u = s.u_domain().low + s.u_domain().length() * i as f64 / 16.;
                            let v = s.v_domain().low + s.v_domain().length() * j as f64 / 16.;
                            assert!(support(restored).point(u, v).distance(s.point(u, v)) < 1e-6);
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn whole_support_point_does_not_close_open_or_singly_capped_periodic_bands() {
    for low in [0., 0.2] {
        let curve = NurbsCurve::conic(Vec3::ZERO, Vec3::Z, Vec3::X)
            .unwrap()
            .restricted(low, std::f64::consts::FRAC_PI_2)
            .unwrap();
        let original = revolved_sheet(&curve, Vec3::ZERO, Vec3::Z).unwrap();
        for transpose in [false, true] {
            // Deliberately omit the genuine rim wires. A point bound cannot replace them.
            let body = sheet(support(&original), transpose);
            for schema in [
                openkernel_step::Schema::Ap214,
                openkernel_step::Schema::Ap242,
            ] {
                let text = openkernel_step::write_text(&body, schema).unwrap();
                assert!(text.contains("POINT_ON_SURFACE"));
                assert!(openkernel_step::read_text(&text).is_err());
            }
        }
    }
}
