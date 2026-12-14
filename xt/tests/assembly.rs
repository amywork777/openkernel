use openkernel_math::Vec3;
use openkernel_xt::{read_assembly, read_text, write_assembly};

// Two occurrences, one reflected, translated, then scaled. The reverse
// list attached to the part has the opposite order to the assembly list.
fn pair() -> String {
    include_str!("corpus/sphere.x_t")
        .replace(
            "12 1 6",
            concat!(
                "10 1 8 0 0 0 0 0 0 0 1000 1e-8 0 0 0 1 0 1 11\n",
                " 11 11 2 0 1 20 0 1 12 0 0 12\n",
                " 11 12 7 0 1 20 13 1 0 11 11 0\n",
                " 100 13 8 12 0 0 -1 0 0 0 1 0 0 0 1 4 5 6 2 15 ?\n",
                "12 20 6"
            ),
        )
        .replace("1e3 1e-8 0", "1e3 1e-8 12")
        .replace("19 2 1 0 1 3", "19 2 1 0 20 3")
        .replace("19 3 2 0 1 0", "19 3 2 0 20 0")
        .replace("13 6 4 0 1 0", "13 6 4 0 20 0")
        .replace("70 9 0 1 0", "70 9 0 20 0")
}
#[test]
fn shared_definition_and_transform_order() {
    assert!(read_text(&pair()).is_err());
    let a = read_assembly(&pair()).unwrap();
    assert_eq!(a.parts.len(), 1);
    assert_eq!(a.instances.len(), 2);
    assert_eq!(a.instances[0].part, 0);
    assert_eq!(a.instances[1].part, 0);
    assert!(a.instances[0].transform.is_none());
    let (id, t) = a.instances[1].transform.unwrap();
    assert_eq!(id, 8);
    assert_eq!(t.point(Vec3::new(1., -2., 3.)), Vec3::new(6., 6., 18.));
    let saved = write_assembly(&a).unwrap();
    let b = read_assembly(&saved).unwrap();
    assert_eq!(a.instances, b.instances);
    openkernel_topo::compare(&a.parts[0], &b.parts[0]).unwrap();
    assert_eq!(saved, write_assembly(&b).unwrap());
}
#[test]
fn reject_broken_occurrences_and_bad_transforms() {
    for (a, b) in [
        ("0 11 11 0", "0 11 12 0"),
        ("1 12 0 0 12", "1 11 0 0 12"),
        ("20 13 1", "20 13 20"),
        ("8 12 0 0", "8 11 0 0"),
        ("8 12 0 0", "7 12 0 0"),
        ("-1 0 0 0 1", "-1 1 0 0 1"),
        ("6 2 15 ?", "6 2 7 ?"),
        ("6 2 15 ?", "6 0 15 ?"),
        ("6 2 15 ?", "6 2 15 0 0 1"),
    ] {
        let bad = pair().replace(a, b);
        assert_ne!(bad, pair());
        assert!(read_assembly(&bad).is_err(), "{a}");
    }
    let mut a = read_assembly(&pair()).unwrap();
    a.instances[1].part = 1;
    assert!(write_assembly(&a).is_err());
    a.instances[1].part = 0;
    a.instances[1].id = a.instances[0].id;
    assert!(write_assembly(&a).is_err());
}

#[test]
fn interleaved_rotated_occurrences_use_part_local_ids() {
    use openkernel_math::Transform;
    use openkernel_xt::Instance;
    let mut a = read_assembly(&pair()).unwrap();
    let block = read_text(include_str!("corpus/block.x_t"))
        .unwrap()
        .remove(0);
    a.parts.push(block);
    let turn = Transform::rotation(Vec3::X, Vec3::Z, 0.4)
        .unwrap()
        .then(&Transform::scaling(Vec3::Y, 3.).unwrap());
    a.instances.insert(
        1,
        Instance {
            id: 4,
            part: 1,
            transform: Some((6, turn)),
        },
    );
    let copy = read_assembly(&write_assembly(&a).unwrap()).unwrap();
    assert_eq!(copy.parts.len(), 2);
    assert_eq!(
        copy.instances.iter().map(|i| i.part).collect::<Vec<_>>(),
        [0, 1, 0]
    );
    let decoded = copy.instances[1].transform.unwrap().1;
    for v in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
        assert!(decoded.point(v).distance(turn.point(v)) < 1e-12);
    }
    for (part, restored) in a.parts.iter().zip(copy.parts.iter()) {
        openkernel_topo::compare(part, restored).unwrap();
    }
}
