use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, cylinder, mass_properties, subtract, tessellate, FacetOptions};
use openkernel_topo::check;

#[test]
fn diagonal_windows_leave_a_meshable_periodic_wall() {
    let outer = cylinder(&Frame::world(), 10., 20.).unwrap();
    let inner = cylinder(&Frame::at(-Vec3::Z), 8., 22.).unwrap();
    let mut body = subtract(&outer, &inner).unwrap();
    for i in 0..12 {
        let a = i as f64 * std::f64::consts::TAU / 12.;
        let radial = Vec3::new(a.cos(), a.sin(), 0.);
        let tangent = Vec3::Z.cross(radial);
        let along = Vec3::Z * 0.8 + tangent * 0.6;
        let frame = Frame::new(radial * 9. + Vec3::Z * 10. - along * 6., along, radial).unwrap();
        let tool = block(&frame, 6., 1., 12.).unwrap();
        body = subtract(&body, &tool).unwrap();
    }
    assert_eq!(check(&body), []);
    let volume = mass_properties(&body).unwrap().volume;
    for chord in [0.03, 0.01] {
        let mesh = tessellate(&body, &FacetOptions::new(chord, 0.15)).unwrap();
        assert!(mesh.is_closed());
        assert!((mesh.volume() / volume - 1.).abs() < 0.01);
    }
}
