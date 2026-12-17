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

#[test]
fn a_spatial_ring_wraps_uv_jets_even_when_its_uv_curve_is_open() {
    use openkernel_geom::{Cylinder, SpCurve, Surface};
    let surface: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 2., Vec3::X)
        .unwrap()
        .into();
    let uv = NurbsCurve::segment(
        Vec3::new(0., 4., 0.),
        Vec3::new(std::f64::consts::TAU, 4., 0.),
    )
    .unwrap()
    .over(2., 5.)
    .unwrap();
    let curve = SpCurve::new(surface.clone(), uv).unwrap();
    assert!(curve.range().periodic);
    assert!(!curve.uv_curve().is_periodic());
    for t in [-4.3, 1.7, 2., 3.3, 5., 5.2, 12.7] {
        let (u, v) = curve.uv(t);
        assert!(surface.point(u, v).distance(curve.point(t)) < 1e-12);
        let j = curve.uv_derivs(t);
        assert_eq!(j.point, Vec3::new(u, v, 0.));
        let s = surface.derivs(u, v);
        assert!((s.du * j.d1.x + s.dv * j.d1.y - curve.derivs(t).d1).norm() < 1e-12);
        assert!(j.d1.x > 2.);
    }
}
