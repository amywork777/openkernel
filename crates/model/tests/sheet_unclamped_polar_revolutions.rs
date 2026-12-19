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
