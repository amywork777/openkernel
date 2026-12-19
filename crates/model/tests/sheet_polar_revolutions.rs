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
