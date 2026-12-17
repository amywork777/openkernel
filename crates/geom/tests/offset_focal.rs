use openkernel_geom::{Circle, NurbsCurve, NurbsSurface};
use openkernel_math::{Transform, Vec3};
#[test]
fn offset_rejects_crossing_both_principal_focal_distances() {
    let rail = NurbsCurve::arc(
        &Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, 2.).unwrap(),
        -0.6,
        0.7,
    )
    .unwrap();
    let s = NurbsSurface::revolve(&rail, Vec3::ZERO, Vec3::Z).unwrap();
    for scale in [0.1, 1., 10.] {
        let pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7).unwrap())
            .then(&Transform::translation(Vec3::new(4., -5., 2.) * scale));
        let s = s.transformed(&pose);
        for d in [-2., -2.1, -4.] {
            assert!(
                s.offset(d * scale, 1e-8 * scale).is_err(),
                "accepted {d} at scale{scale}"
            );
        }
        for d in [-1.5, 0.5] {
            assert!(s.offset(d * scale, 1e-8 * scale).is_ok());
        }
    }
}
