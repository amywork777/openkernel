use openkernel_geom::{KnotVector, NurbsCurve, Plane};
use openkernel_math::{Frame, Interval, Transform, Vec3};
use openkernel_model::*;
fn ribbon() -> Body {
    let a = NurbsCurve::new(
        3,
        KnotVector::bezier(3, 0., 1.).unwrap(),
        vec![
            Vec3::new(-1., 0., 0.),
            Vec3::new(2., 2., 0.),
            Vec3::new(-2., 2., 0.),
            Vec3::new(1., 0., 0.),
        ],
        None,
    )
    .unwrap();
    let b = a.transformed(&Transform::translation(Vec3::Z * 0.3));
    ruled_sheet(&a, &b).unwrap()
}
#[test]
fn detects_nonlocal_crossing_within_one_face_and_across_trimmed_faces() {
    let sheet = ribbon();
    let report = sheet_self_intersections(&sheet, 0.002).unwrap();
    assert_eq!(report.intersections.len(), 1);
    assert_eq!(
        report.intersections[0].faces[0],
        report.intersections[0].faces[1]
    );
    let a = trim_sheet(&sheet, Interval::new(0., 0.4), Interval::new(0., 1.)).unwrap();
    let mut wrong = a.clone();
    let f = wrong.faces().next().unwrap();
    let support = wrong
        .surface(wrong.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
        .transformed(&Transform::translation(Vec3::Z * 0.1));
    let sid = wrong.add_surface(support, openkernel_topo::Sense::Positive);
    wrong.set_face_surface(f, Some(sid), openkernel_topo::Sense::Positive);
    assert!(openkernel_topo::check(&wrong)
        .iter()
        .any(|f| f.code == openkernel_topo::FaultCode::EdgeOffSurface));
    let b = trim_sheet(&sheet, Interval::new(0.4, 0.6), Interval::new(0., 1.)).unwrap();
    let c = trim_sheet(&sheet, Interval::new(0.6, 1.), Interval::new(0., 1.)).unwrap();
    let joined = sew_sheets(&[&a, &b, &c]).unwrap();
    let report = sheet_self_intersections(&joined, 0.002).unwrap();
    assert!(report
        .intersections
        .iter()
        .any(|p| p.faces[0] != p.faces[1]));
}
#[test]
fn shared_edges_are_allowed_and_screen_scales_with_geometry() {
    let cube = block(&Frame::world(), 1., 1., 1.).unwrap();
    assert!(sheet_self_intersections(&cube, 0.01)
        .unwrap()
        .intersections
        .is_empty());
    let plane = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    assert!(sheet_self_intersections(&plane, 0.01)
        .unwrap()
        .intersections
        .is_empty());
    for scale in [0.01, 100.] {
        let mut sheet = ribbon();
        sheet.transform(&Transform::scaling(Vec3::new(0.2, 0.1, 0.), scale).unwrap());
        assert!(!sheet_self_intersections(&sheet, 0.002 * scale)
            .unwrap()
            .intersections
            .is_empty());
    }
    assert!(sheet_self_intersections(&plane, 0.).is_err());
}

#[test]
fn checked_thickening_rejects_global_crossings_and_accepts_a_regular_sheet() {
    assert!(thicken_sheet_checked(&ribbon(), 0.01, 0.002).is_err());
    let plane = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    let solid = thicken_sheet_checked(&plane, 0.1, 0.01).unwrap();
    assert!((mass_properties(&solid).unwrap().volume - 0.1).abs() < 1e-8);
    for body in [
        cylinder(&Frame::world(), 1., 2.).unwrap(),
        sphere(&Frame::world(), 1.).unwrap(),
    ] {
        assert!(sheet_self_intersections(&body, 0.02)
            .unwrap()
            .intersections
            .is_empty());
    }
}
