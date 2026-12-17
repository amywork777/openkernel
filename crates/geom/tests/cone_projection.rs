use openkernel_geom::{Cone, Surface};
use openkernel_math::{Transform, Vec3};

#[test]
fn cone_normal_foot_is_orthogonal_on_both_sides() {
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.83)
        .unwrap()
        .then(&Transform::translation(Vec3::new(7., -3., 2.)));
    for scale in [0.01, 1., 100.] {
        for angle in [0.03, 0.2, 0.7] {
            let cone = Cone::new(Vec3::ZERO, Vec3::Z, 3. * scale, angle, Vec3::X).unwrap();
            for pose in [Transform::IDENTITY, pose] {
                let cone = cone.transformed(&pose);
                for u in [0.2, 1.3, 3.2, 5.9] {
                    for v in [-0.7 * scale, 0., 1.1 * scale] {
                        let expected = cone.derivs(u, v).point;
                        let n = cone.normal(u, v).unwrap();
                        for offset in [-0.1 * scale, 0., 0.1 * scale] {
                            let target = expected + n * offset;
                            let (a, b) = cone.normal_foot_parameters(target);
                            let d = cone.derivs(a, b);
                            assert!(d.point.distance(expected) < 1e-10 * scale);
                            let gap = target - d.point;
                            assert!(gap.dot(d.du).abs() < 1e-10 * scale * scale);
                            assert!(gap.dot(d.dv).abs() < 1e-10 * scale);
                            let surface = Surface::Cone(cone);
                            assert!(
                                (surface.signed_distance(target) - offset).abs() < 1e-10 * scale
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn cone_chart_inversion_preserves_height_for_off_surface_points() {
    let cone = Cone::new(Vec3::ZERO, Vec3::Z, 3., 0.2, Vec3::X).unwrap();
    for p in [Vec3::new(4., 0., 0.7), Vec3::new(2., 1., -0.3)] {
        let (_, v) = cone.parameters_of(p);
        assert_eq!(v, p.z);
        let (_, foot_v) = cone.normal_foot_parameters(p);
        assert!((foot_v - v).abs() > 1e-3);
    }
}
