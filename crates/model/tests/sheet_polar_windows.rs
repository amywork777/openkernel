//! Polar ends are coordinate singularities rather than support-window rims.
use openkernel_geom::{NurbsCurve, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Interval, Vec3};
use openkernel_model::{extend_sheet, mass_properties, revolved_sheet, trim_sheet, untrim_sheet};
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
fn polar_support_restoration_has_no_collapsed_rims_in_either_chart() {
    for transpose in [false, true] {
        for reverse in [false, true] {
            let c = NurbsCurve::conic(Vec3::ZERO, Vec3::Z * 0.6, Vec3::X)
                .unwrap()
                .restricted(0., std::f64::consts::PI)
                .unwrap()
                .over(-3., 7.)
                .unwrap();
            let c = if reverse { c.reversed() } else { c };
            let original = revolved_sheet(&c, Vec3::ZERO, Vec3::Z).unwrap();
            let source = sheet(support(&original), transpose);
            let s = support(&source).clone();
            let (u, v) = (s.u_domain(), s.v_domain());
            let interior =
                |d: Interval| Interval::new(d.low + 0.2 * d.length(), d.low + 0.8 * d.length());
            let partial = trim_sheet(&source, interior(u), interior(v)).unwrap();
            for restored in [
                untrim_sheet(&partial),
                trim_sheet(&source, u, v),
                extend_sheet(&partial, u, v),
            ] {
                let restored = restored.unwrap();
                assert!(openkernel_topo::check(&restored).is_empty());
                assert_eq!(
                    (restored.edges().count(), restored.vertices().count()),
                    (0, 0)
                );
                // Trimming may insert knots and round homogeneous controls.
                // The active support domain and evaluated geometry must stay fixed.
                let actual = support(&restored);
                assert_eq!(actual.u_domain(), u);
                assert_eq!(actual.v_domain(), v);
                assert_eq!(actual.is_periodic(), s.is_periodic());
                for i in 0..=16 {
                    for j in 0..=16 {
                        let a = u.low + u.length() * f64::from(i) / 16.;
                        let b = v.low + v.length() * f64::from(j) / 16.;
                        assert!((actual.point(a, b) - s.point(a, b)).norm() < 1e-6);
                    }
                }
                assert_eq!(
                    restored.face_orientation(restored.faces().next().unwrap()),
                    source.face_orientation(source.faces().next().unwrap())
                );
                assert!(
                    (mass_properties(&restored).unwrap().area
                        / mass_properties(&source).unwrap().area
                        - 1.)
                        .abs()
                        < 1e-7
                );
            }
            assert_eq!(support(&source), &s);
        }
    }
}
#[test]
fn polar_caps_keep_real_rims_and_near_pole_bands_do_not_collapse() {
    for transpose in [false, true] {
        for reverse in [false, true] {
            let c = NurbsCurve::conic(Vec3::ZERO, Vec3::Z * 0.6, Vec3::X)
                .unwrap()
                .restricted(0., std::f64::consts::PI)
                .unwrap()
                .over(-3., 7.)
                .unwrap();
            let c = if reverse { c.reversed() } else { c };
            let original = revolved_sheet(&c, Vec3::ZERO, Vec3::Z).unwrap();
            let source = sheet(support(&original), transpose);
            let s = support(&source);
            let (u, v) = (s.u_domain(), s.v_domain());
            let across = if transpose { u } else { v };
            for low_fraction in [0., 1e-5, 0.1] {
                let band = Interval::new(
                    across.low + low_fraction * across.length(),
                    across.low + 0.5 * across.length(),
                );
                let (a, b) = if transpose { (band, v) } else { (u, band) };
                let result = trim_sheet(&source, a, b).unwrap();
                assert!(openkernel_topo::check(&result).is_empty());
                assert_eq!(
                    result.edges().count(),
                    if low_fraction == 0. { 1 } else { 2 }
                );
                assert_eq!(result.vertices().count(), 0);
                if low_fraction == 0. {
                    assert!(
                        (mass_properties(&result).unwrap().area
                            / mass_properties(&source).unwrap().area
                            - 0.5)
                            .abs()
                            < 1e-7
                    );
                }
            }
        }
    }
}
