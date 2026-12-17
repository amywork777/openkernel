use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, revolved_sheet, Body};
use std::f64::consts::{PI, TAU};

fn support(body: &Body) -> &NurbsSurface {
    let f = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}

#[test]
fn periodic_meridians_revolve_without_physical_seams() {
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(3., -2., 1.)));
    for scale in [0.01, 1., 10.] {
        for reverse in [false, true] {
            for pose in [Transform::IDENTITY, pose] {
                let profile =
                    NurbsCurve::conic(Vec3::X * (3. * scale), Vec3::X * scale, Vec3::Z * scale)
                        .unwrap()
                        .elevated(3)
                        .unwrap()
                        .insert_knot(0.37)
                        .unwrap()
                        .transformed(&pose);
                let profile = if reverse { profile.reversed() } else { profile };
                let before = profile.clone();
                let body =
                    revolved_sheet(&profile, pose.point(Vec3::ZERO), pose.vector(Vec3::Z)).unwrap();
                assert!(openkernel_topo::check(&body).is_empty());
                assert_eq!(
                    (
                        body.faces().count(),
                        body.edges().count(),
                        body.vertices().count()
                    ),
                    (1, 0, 0)
                );
                assert!(body.face(body.faces().next().unwrap()).loops.is_empty());
                assert_eq!(support(&body).is_periodic(), (true, true));
                assert_eq!(profile, before);
                assert!(
                    (mass_properties(&body).unwrap().area / (12. * PI * PI * scale * scale) - 1.)
                        .abs()
                        < 1e-7
                );
                for i in 0..=41 {
                    let v = TAU * i as f64 / 41.;
                    assert!(support(&body).point(0., v).distance(profile.point(v)) < 1e-10 * scale);
                }
            }
        }
    }
}

#[test]
fn closed_revolutions_reject_axis_crossings_and_nonmeridians() {
    for centre in [Vec3::ZERO, Vec3::X] {
        let profile = NurbsCurve::conic(centre, Vec3::X, Vec3::Z).unwrap();
        assert!(revolved_sheet(&profile, Vec3::ZERO, Vec3::Z).is_err());
    }
    let nonplanar = NurbsCurve::conic(Vec3::X * 3., Vec3::X, Vec3::new(0., 0.2, 1.)).unwrap();
    assert!(revolved_sheet(&nonplanar, Vec3::ZERO, Vec3::Z).is_err());
    let stationary = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::X * 3.; 3],
        None,
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    assert!(revolved_sheet(&stationary, Vec3::ZERO, Vec3::Z).is_err());
    let unmarked = NurbsCurve::conic(Vec3::X * 3., Vec3::X, Vec3::Z)
        .unwrap()
        .with_periodic(false)
        .unwrap();
    assert!(revolved_sheet(&unmarked, Vec3::ZERO, Vec3::Z).is_err());
}

#[test]
fn open_revolutions_keep_two_rims() {
    let profile = NurbsCurve::segment(Vec3::X * 2., Vec3::new(2., 0., 3.)).unwrap();
    let body = revolved_sheet(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert_eq!(
        (
            body.faces().count(),
            body.edges().count(),
            body.vertices().count()
        ),
        (1, 2, 0)
    );
    assert_eq!(support(&body).is_periodic(), (true, false));
    assert!((mass_properties(&body).unwrap().area / (12. * PI) - 1.).abs() < 1e-7);
}
