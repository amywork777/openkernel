mod sheet_checks;
use openkernel_geom::Surface;
use openkernel_math::Frame;
use openkernel_model::*;
use sheet_checks::exchange;
#[test]
fn inward_miter_removes_a_bevel_and_collapses_the_cavity() {
    use openkernel_math::Vec3;
    let profile = Profile::polygon(
        Vec3::Z,
        &[
            Vec3::new(0., 0., 0.),
            Vec3::new(3., 0., 0.),
            Vec3::new(3., 2., 0.),
            Vec3::new(0.2, 2., 0.),
            Vec3::new(0., 1.8, 0.),
        ],
    )
    .unwrap();
    let solid = extrude(&profile, Vec3::Z).unwrap();
    let sides: Vec<_> = solid
        .faces()
        .filter(|&f| solid.face_normal(f, 0., 0.).unwrap().z.abs() < 0.5)
        .collect();
    let sheet = extract_sheet(&solid, &sides).unwrap();
    for (d, expected) in [(-0.4, 5.98 - 2.2 * 1.2), (-1.1, 5.98)] {
        let result = thicken_sheet(&sheet, d).unwrap();
        assert!((mass_properties(&result).unwrap().volume - expected).abs() < 1e-8);
        exchange(&result);
        for scale in [0.1, 10.] {
            use openkernel_math::Transform;
            let pose = Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.4).unwrap())
                .then(&Transform::translation(Vec3::new(4., -3., 2.)));
            let moved = copy_under(&sheet, &pose);
            let result = thicken_sheet(&moved, d * scale).unwrap();
            assert!(
                (mass_properties(&result).unwrap().volume - expected * scale.powi(3)).abs()
                    < 1e-7 * scale.powi(3).max(1.)
            );
            exchange(&result);
        }
    }
}

#[test]
fn curved_miter_closure_removes_collapsed_radial_and_axial_cavities() {
    use openkernel_math::Vec3;
    for frame in [
        Frame::world(),
        Frame::from_z(Vec3::new(4., -3., 2.), Vec3::new(1., 2., 3.)).unwrap(),
    ] {
        for (radius, height, distance) in [(2., 3., -2.1), (4., 1., -1.1)] {
            let source = cylinder(&frame, radius, height).unwrap();
            let faces: Vec<_> = source
                .faces()
                .filter(|&f| {
                    matches!(
                        source
                            .surface(source.face(f).surface.unwrap())
                            .def
                            .as_basic(),
                        Some(Surface::Cylinder(_))
                    ) || source.face_normal(f, 0., 0.).unwrap().dot(frame.z()) > 0.9
                })
                .collect();
            let sheet = extract_sheet(&source, &faces).unwrap();
            let body = thicken_sheet(&sheet, distance).unwrap();
            assert!(
                (mass_properties(&body).unwrap().volume
                    - std::f64::consts::PI * radius * radius * height)
                    .abs()
                    < 1e-7
            );
            exchange(&body);
        }
    }
}
