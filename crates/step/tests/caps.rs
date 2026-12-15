//! Circular cuts should stay latitudes on their exported sphere.
use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{mass_properties, sphere, split_by_plane};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare};

#[test]
fn oblique_spherical_caps_and_polar_halves() {
    let centre = Vec3::new(0.003, -0.004, 0.005);
    let blank = sphere(&Frame::at(centre), 0.02).unwrap();
    for (axis, d) in [(Vec3::new(1., 2., 2.) / 3., 0.01), (Vec3::Y, 0.)] {
        let split = split_by_plane(&blank, centre + d * axis, axis).unwrap();
        for body in [split.above.unwrap(), split.below.unwrap()] {
            let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
            let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
            compare(&body, &copy).unwrap();
            let before = mass_properties(&body).unwrap();
            for schema in [Schema::Ap203, Schema::Ap214] {
                let file = write_text(&copy, schema).unwrap();
                let back = read_text(&file).unwrap().remove(0);
                let c = back.census();
                assert_eq!((c.faces, c.edges, c.vertices), (2, 1, 0));
                assert_eq!(check(&back), []);
                let s = back
                    .faces()
                    .find_map(
                        |f| match back.surface(back.face(f).surface?).def.as_basic()? {
                            Surface::Sphere(s) => Some(s),
                            _ => None,
                        },
                    )
                    .unwrap();
                assert!(s.axis.cross(axis).norm() < 1e-12);
                assert!(s.centre.distance(centre) < 1e-12);
                let after = mass_properties(&back).unwrap();
                assert!((before.volume / after.volume - 1.).abs() < 1e-8);
                assert!((before.area / after.area - 1.).abs() < 1e-8);
                assert!(before.centre.distance(after.centre) < 1e-8);
            }
        }
    }
}
