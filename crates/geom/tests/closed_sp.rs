use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Vec3;

#[test]
fn a_cornered_sp_curve_is_closed_without_becoming_periodic() {
    use openkernel_geom::{Plane, SpCurve};
    let uv = NurbsCurve::new(
        1,
        KnotVector::new(vec![0., 0., 0.3, 0.7, 1., 1.]).unwrap(),
        vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ZERO],
        None,
    )
    .unwrap();
    let c = SpCurve::new(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(), uv).unwrap();
    assert!(c.is_closed());
    assert!(!c.range().periodic);
}
