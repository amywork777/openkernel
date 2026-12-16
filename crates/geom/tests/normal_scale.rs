use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::Vec3;

#[test]
fn regular_patch_normals_do_not_depend_on_units_or_parameter_speed() {
    for scale in [1e-7, 1e-3, 1., 1e3] {
        for speed in [1e-4, 1., 1e4] {
            let direction = |high| NurbsDirection {
                degree: 1,
                count: 2,
                knots: KnotVector::bezier(1, 0., high).unwrap(),
            };
            let patch = NurbsSurface::new(
                direction(speed),
                direction(1. / speed),
                vec![
                    Vec3::ZERO,
                    Vec3::Y * scale,
                    Vec3::X * scale,
                    (Vec3::X + Vec3::Y) * scale,
                ],
                None,
            )
            .unwrap();
            for t in [0., 0.37, 1.] {
                assert_eq!(
                    patch.normal(t * speed, t / speed),
                    Some(Vec3::Z),
                    "scale={scale} speed={speed}"
                );
            }
        }
    }
}

#[test]
fn a_collapsed_patch_has_no_normal() {
    let direction = || NurbsDirection {
        degree: 1,
        count: 2,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
    };
    let patch = NurbsSurface::new(
        direction(),
        direction(),
        vec![Vec3::ZERO, Vec3::X, Vec3::X, 2. * Vec3::X],
        None,
    )
    .unwrap();
    assert_eq!(patch.normal(0.4, 0.6), None);
}
