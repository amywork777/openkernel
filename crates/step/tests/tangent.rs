//! Touching solids remain independent closed roots in exchange.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, copy_under, cylinder, mass_properties, torus, unite};
use openkernel_step::{
    read_assembly, read_text, write_assembly, write_text, Assembly, Instance, Schema,
};
use openkernel_topo::check;
#[test]
fn line_and_ring_contacts_roundtrip_as_touching_solids() {
    let rod = cylinder(&Frame::world(), 1., 3.).unwrap();
    let other = cylinder(&Frame::at(Vec3::X * 2.), 1., 3.).unwrap();
    let ring = torus(&Frame::world(), 3., 1.).unwrap();
    let plug = cylinder(&Frame::at(-Vec3::Z * 2.), 2., 4.).unwrap();
    let plate = block(&Frame::world(), 6., 6., 2.).unwrap();
    let resting = cylinder(
        &Frame::from_z(Vec3::new(-4., 0., 3.), Vec3::X).unwrap(),
        1.,
        8.,
    )
    .unwrap();
    for (a, b) in [(rod, other), (ring, plug), (plate, resting)] {
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.82)
            .unwrap()
            .then(&Transform::translation(Vec3::new(3., -2., 5.)));
        let joined = unite(&copy_under(&a, &pose), &copy_under(&b, &pose)).unwrap();
        let expected = mass_properties(&joined).unwrap();
        let xt = openkernel_xt::write_text(&[&joined], &Default::default()).unwrap();
        let native = openkernel_xt::read_text(&xt).unwrap().remove(0);
        openkernel_topo::compare(&joined, &native).unwrap();
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let text = write_text(&joined, schema).unwrap();
            let solids = read_text(&text).unwrap();
            assert_eq!(solids.len(), 2);
            let (mut v, mut area, mut first) = (0., 0., Vec3::ZERO);
            for s in solids {
                assert_eq!(check(&s), []);
                let m = mass_properties(&s).unwrap();
                v += m.volume;
                area += m.area;
                first += m.centre * m.volume;
            }
            assert!((v / expected.volume - 1.).abs() < 1e-10);
            assert!((area / expected.area - 1.).abs() < 1e-10);
            assert!((first / v).distance(expected.centre) < 1e-9);
            let assembly = Assembly {
                parts: vec![joined.clone()],
                instances: vec![
                    Instance {
                        part: 0,
                        transform: Transform::IDENTITY,
                    },
                    Instance {
                        part: 0,
                        transform: Transform::translation(Vec3::X * 10.),
                    },
                ],
            };
            let mut text = write_assembly(&assembly, schema).unwrap();
            for _ in 0..2 {
                let copy = read_assembly(&text).unwrap();
                assert_eq!(copy.parts.len(), 1);
                assert_eq!(copy.instances, assembly.instances);
                assert_eq!(
                    copy.parts[0]
                        .regions()
                        .filter(|&r| copy.parts[0].region(r).solid)
                        .count(),
                    2
                );
                let m = mass_properties(&copy.parts[0]).unwrap();
                assert!((m.volume / expected.volume - 1.).abs() < 1e-10);
                assert!((m.area / expected.area - 1.).abs() < 1e-10);
                text = write_assembly(&copy, schema).unwrap();
            }
        }
    }
}
