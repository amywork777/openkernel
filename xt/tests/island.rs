use openkernel_math::Frame;
use openkernel_model::sphere;
#[test]
fn island_in_a_void_has_outward_normal() {
    use openkernel_geom::{Sphere, Surface};
    use openkernel_math::Vec3;
    use openkernel_topo::Sense;
    let mut b = sphere(&Frame::world(), 3.).unwrap();
    let solid = b.regions().find(|&r| b.region(r).solid).unwrap();
    let hole = b.add_region(false);
    let island = b.add_region(true);
    for (back, radius, sense) in [(solid, 2., Sense::Negative), (island, 1., Sense::Positive)] {
        let front = b.add_shell(hole);
        let back = b.add_shell(back);
        let s = b.add_surface(
            Surface::Sphere(Sphere::new(Vec3::ZERO, radius, Vec3::Z, Vec3::X).unwrap()),
            Sense::Positive,
        );
        b.add_face(Some(s), sense, front, back);
    }
    let file = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&file).unwrap().remove(0);
    openkernel_topo::compare(&b, &xt).unwrap();
}
