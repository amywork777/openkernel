use openkernel_geom::NurbsCurve;
use openkernel_math::Vec3;
use openkernel_model::{mass_properties, revolved_sheet};
#[test]
fn full_spherical_revolution_has_no_collapsed_boundary_edges() {
    let meridian = NurbsCurve::conic(Vec3::ZERO, Vec3::Z, Vec3::X)
        .unwrap()
        .restricted(0., std::f64::consts::PI)
        .unwrap();
    let body = revolved_sheet(&meridian, Vec3::ZERO, Vec3::Z).unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert_eq!(body.edges().count(), 0);
    assert_eq!(body.vertices().count(), 0);
    assert!((mass_properties(&body).unwrap().area / (4. * std::f64::consts::PI) - 1.).abs() < 1e-7);
}

#[test]
fn polar_rims_preserve_both_meridian_directions_and_rigid_poses() {
    use openkernel_math::Transform;
    for scale in [0.01, 1., 10.] {
        for reverse in [false, true] {
            let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                .unwrap()
                .then(&Transform::translation(Vec3::new(300., -200., 100.)));
            for pose in [Transform::IDENTITY, pose] {
                let profile = NurbsCurve::conic(Vec3::ZERO, Vec3::Z * scale, Vec3::X * scale)
                    .unwrap()
                    .restricted(0., std::f64::consts::FRAC_PI_2)
                    .unwrap()
                    .transformed(&pose);
                let profile = if reverse { profile.reversed() } else { profile };
                let body =
                    revolved_sheet(&profile, pose.point(Vec3::ZERO), pose.vector(Vec3::Z)).unwrap();
                assert!(openkernel_topo::check(&body).is_empty());
                assert_eq!((body.edges().count(), body.vertices().count()), (1, 0));
                assert!(
                    (mass_properties(&body).unwrap().area
                        / (2. * std::f64::consts::PI * scale * scale)
                        - 1.)
                        .abs()
                        < 1e-7
                );
            }
        }
    }
}

#[test]
fn small_nonzero_axis_clearance_keeps_both_real_rims() {
    for scale in [0.01, 1., 10.] {
        for radius in [1e-4, 0.1, 1.] {
            let profile = NurbsCurve::segment(
                Vec3::new(radius * scale, 0., scale),
                Vec3::new(radius * scale, 0., 2. * scale),
            )
            .unwrap();
            let body = revolved_sheet(&profile, Vec3::ZERO, Vec3::Z).unwrap();
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!((body.edges().count(), body.vertices().count()), (2, 0));
            assert!(
                (mass_properties(&body).unwrap().area
                    / (2. * std::f64::consts::PI * radius * scale * scale)
                    - 1.)
                    .abs()
                    < 1e-7
            );
        }
    }
}
