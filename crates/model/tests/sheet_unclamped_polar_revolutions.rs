use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Vec3;
use openkernel_model::revolved_sheet;
#[test]
fn active_endpoint_poles_do_not_require_clamped_input_storage() {
    let profile = NurbsCurve::new(
        2,
        KnotVector::new(vec![-2., -1., 0., 1., 2., 3.]).unwrap(),
        vec![Vec3::new(-1., 0., 2.), Vec3::X, Vec3::new(-1., 0., -2.)],
        None,
    )
    .unwrap();
    let body = revolved_sheet(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert_eq!((body.edges().count(), body.vertices().count()), (0, 0));
}

#[test]
fn clamping_preserves_active_parameters_geometry_and_input_in_rigid_poses() {
    use openkernel_geom::{NurbsSurface, Surface};
    use openkernel_math::Transform;
    for scale in [0.01, 1.] {
        for rational in [false, true] {
            for reverse in [false, true] {
                let w = if rational { 0.8 } else { 1. };
                let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                    .unwrap()
                    .then(&Transform::translation(Vec3::new(300., -200., 100.)));
                let profile = NurbsCurve::new(
                    2,
                    KnotVector::new(vec![-2., -1., 0., 1., 2., 3.]).unwrap(),
                    vec![
                        Vec3::new(-w, 0., 2.) * scale,
                        Vec3::X * scale,
                        Vec3::new(-w, 0., -2.) * scale,
                    ],
                    rational.then(|| vec![1., w, 1.]),
                )
                .unwrap()
                .over(-3., 7.)
                .unwrap()
                .transformed(&pose);
                let profile = if reverse { profile.reversed() } else { profile };
                let before = profile.clone();
                let origin = pose.point(Vec3::ZERO);
                let axis = pose.vector(Vec3::Z);
                let reference = NurbsSurface::revolve(&profile, origin, axis).unwrap();
                let body = revolved_sheet(&profile, origin, axis).unwrap();
                assert_eq!(profile, before);
                assert!(openkernel_topo::check(&body).is_empty());
                assert_eq!((body.edges().count(), body.vertices().count()), (0, 0));
                let sid = body.face(body.faces().next().unwrap()).surface.unwrap();
                let Surface::Nurbs(surface) = body.surface(sid).def.as_basic().unwrap() else {
                    panic!()
                };
                assert_eq!(surface.v_domain(), profile.domain());
                for i in 0..=16 {
                    for j in 0..=16 {
                        let u = std::f64::consts::TAU * i as f64 / 16.;
                        let v = profile.domain().at(j as f64 / 16.);
                        let a = reference.derivs2(u, v);
                        let b = surface.derivs2(u, v);
                        assert!(a.first.point.distance(b.first.point) < 1e-6);
                        for error in [
                            a.first.du.distance(b.first.du),
                            a.first.dv.distance(b.first.dv),
                            a.duu.distance(b.duu),
                            a.duv.distance(b.duv),
                            a.dvv.distance(b.dvv),
                        ] {
                            assert!(error / scale < 1e-7);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn unclamped_nonzero_endpoint_radii_remain_physical_rims() {
    let profile = NurbsCurve::new(
        2,
        KnotVector::new(vec![-2., -1., 0., 1., 2., 3.]).unwrap(),
        vec![
            Vec3::new(-0.9, 0., 2.),
            Vec3::new(1.1, 0., 0.),
            Vec3::new(-0.9, 0., -2.),
        ],
        None,
    )
    .unwrap();
    let body = revolved_sheet(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert_eq!((body.edges().count(), body.vertices().count()), (2, 0));
}
