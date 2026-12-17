use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, ruled_sheet};
use openkernel_topo::{check, Body, BodyKind};

fn support(body: &Body) -> &NurbsSurface {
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
fn whole_boundary(original: &NurbsCurve, actual: &NurbsCurve, scale: f64) {
    let d = actual.domain();
    let mut expected = original
        .clamped()
        .unwrap()
        .elevated(actual.degree())
        .unwrap()
        .over(d.low, d.high)
        .unwrap();
    let (values, counts) = actual.knots().distinct();
    for (k, count) in values.into_iter().zip(counts) {
        if k <= d.low || k >= d.high {
            continue;
        }
        let held = expected
            .knots()
            .as_slice()
            .iter()
            .filter(|&&x| x == k)
            .count();
        for _ in held..count {
            expected = expected.insert_knot(k).unwrap();
        }
    }
    assert_eq!(expected.knots(), actual.knots());
    assert_eq!(expected.points().len(), actual.points().len());
    for (a, b) in expected.points().iter().zip(actual.points()) {
        assert!(a.distance(*b) < 1e-10 * scale);
    }
    let a = expected.weights().unwrap();
    let b = actual.weights().unwrap();
    for (x, y) in a.iter().zip(b) {
        assert!((x / a[0] - y / b[0]).abs() < 1e-11);
    }
}

#[test]
fn different_rational_rail_spaces_keep_domains_boundaries_and_rulings() {
    for scale in [0.01, 1., 10.] {
        for periodic in [false, true] {
            for reverse in [false, true] {
                let c = NurbsCurve::conic(Vec3::ZERO, Vec3::X * scale, Vec3::Y * (0.8 * scale))
                    .unwrap();
                let c = if periodic {
                    c
                } else {
                    c.restricted(0., std::f64::consts::FRAC_PI_2).unwrap()
                };
                let c = c.over(0., 1.).unwrap();
                let c = if reverse { c.reversed() } else { c };
                let a = c
                    .elevated(3)
                    .unwrap()
                    .insert_knot(0.19)
                    .unwrap()
                    .over(-2., 3.)
                    .unwrap();
                let b = c
                    .transformed(&Transform::scaling(Vec3::ZERO, 1.3).unwrap())
                    .transformed(&Transform::translation(Vec3::new(0.2, -0.1, 3.) * scale))
                    .elevated(4)
                    .unwrap()
                    .insert_knot(0.63)
                    .unwrap()
                    .over(4., 11.)
                    .unwrap();
                let b = NurbsCurve::new(
                    b.degree(),
                    b.knots().clone(),
                    b.points().to_vec(),
                    Some(b.weights().unwrap().iter().map(|w| w * 3.).collect()),
                )
                .unwrap()
                .with_periodic(periodic)
                .unwrap();
                let before = [a.clone(), b.clone()];
                for swap in [false, true] {
                    let (a, b, wa, wb) = if swap {
                        (&b, &a, 3., 1.)
                    } else {
                        (&a, &b, 1., 3.)
                    };
                    let body = ruled_sheet(a, b).unwrap();
                    let s = support(&body);
                    assert!(check(&body).is_empty());
                    assert_eq!(body.kind(), BodyKind::Sheet);
                    assert_eq!(body.edges().count(), if periodic { 2 } else { 4 });
                    assert_eq!(body.vertices().count(), if periodic { 0 } else { 4 });
                    assert_eq!(s.u_domain(), a.domain());
                    assert_eq!(s.is_periodic(), (periodic, false));
                    whole_boundary(a, &s.iso_curve(true, 0.).unwrap(), scale);
                    whole_boundary(b, &s.iso_curve(true, 1.).unwrap(), scale);
                    for i in 0..=64 {
                        for j in 0..=16 {
                            let (t, v) = (i as f64 / 64., j as f64 / 16.);
                            let u = a.domain().low + a.domain().length() * t;
                            let q = b.domain().low + b.domain().length() * t;
                            let denominator = wa * (1. - v) + wb * v;
                            let expected = (a.point(u) * (wa * (1. - v)) + b.point(q) * (wb * v))
                                / denominator;
                            let du = (a.derivative(u) * (a.domain().length() * wa * (1. - v))
                                + b.derivative(q) * (b.domain().length() * wb * v))
                                / denominator;
                            let dv =
                                (b.point(q) - a.point(u)) * (wa * wb / (denominator * denominator));
                            let jet = s.derivs(u, v);
                            assert!(jet.point.distance(expected) < 1e-10 * scale);
                            assert!((jet.du * a.domain().length()).distance(du) < 1e-9 * scale);
                            assert!(jet.dv.distance(dv) < 1e-9 * scale);
                        }
                    }
                    assert!(mass_properties(&body).unwrap().area > 0.);
                }
                assert_eq!([a, b], before);
            }
        }
    }
}

#[test]
fn nearby_distinct_rail_knots_are_retained_without_snapping() {
    let curve = |k, z| {
        NurbsCurve::new(
            2,
            KnotVector::new(vec![0., 0., 0., k, 1., 1., 1.]).unwrap(),
            vec![
                Vec3::new(0., 0., z),
                Vec3::new(0.2, 200., z),
                Vec3::new(0.8, -100., z),
                Vec3::new(1., 0., z),
            ],
            None,
        )
        .unwrap()
    };
    let a = curve(0.5, 0.);
    let b = curve(0.5 + 2e-10, 3.);
    let body = ruled_sheet(&a, &b).unwrap();
    let s = support(&body);
    assert!(s.u_knots().as_slice().contains(&0.5));
    assert!(s.u_knots().as_slice().contains(&(0.5 + 2e-10)));
    for u in [
        0.,
        0.25,
        0.5 - 1e-10,
        0.5,
        0.5 + 1e-10,
        0.5 + 2e-10,
        0.75,
        1.,
    ] {
        for v in [0., 0.31, 1.] {
            assert!(
                s.point(u, v)
                    .distance(a.point(u) * (1. - v) + b.point(u) * v)
                    < 1e-10
            );
        }
    }
}

#[test]
fn compatible_rails_stay_exact_and_invalid_topology_still_rejects() {
    let a = NurbsCurve::segment(Vec3::ZERO, Vec3::X * 2.).unwrap();
    let b = a.transformed(&Transform::translation(Vec3::Z * 3.));
    let body = ruled_sheet(&a, &b).unwrap();
    assert!(check(&body).is_empty());
    assert!((mass_properties(&body).unwrap().area - 6.).abs() < 1e-10);
    assert!(ruled_sheet(&a, &a).is_err());
    let circle = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
    assert!(ruled_sheet(&circle, &a).is_err());
}
