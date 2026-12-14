use openkernel_xt::{Error, Material, Node, Part, Sense};

const SPHERE: &str = include_str!("corpus/sphere.x_t");

#[test]
fn translated_sphere() {
    let part = Part::read(SPHERE).unwrap();
    assert!(matches!(
        part.nodes[&8],
        Node::Sphere {
            center: [1., -2., 3.],
            radius: 2.5,
            owner: 7,
            sense: Sense::Positive,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&7],
        Node::Face {
            surface: 8,
            loops: 0,
            front: 5,
            back: 6,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&2],
        Node::Region {
            material: Material::Void,
            shell: 5,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&3],
        Node::Region {
            material: Material::Solid,
            shell: 6,
            ..
        }
    ));
    let written = part.write().unwrap();
    assert_eq!(Part::read(&written).unwrap(), part);
    assert_ne!(written, SPHERE);
}

#[test]
fn reject_broken_envelopes() {
    for file in [
        SPHERE.replace("12006", "16000"),
        SPHERE.replace("1 0\n", "1 2\n"),
        SPHERE.replace("53 8 ", "53 7 "),
        SPHERE.replace("2.5", "NaN"),
        SPHERE.replace("T74 20", "T74 21"),
        format!("{SPHERE}0"),
    ] {
        assert!(Part::read(&file).is_err(), "{file}");
    }
    assert!(matches!(
        Part::read(&SPHERE.replace("12006", "13006")),
        Err(Error::Unsupported(_))
    ));
}

const CYLINDER: &str = include_str!("corpus/cylinder.x_t");

#[test]
fn cylinder_has_two_ring_edges_and_a_reversed_bottom() {
    let part = Part::read(CYLINDER).unwrap();
    assert!(matches!(
        part.nodes[&9],
        Node::Cylinder {
            radius: 2.,
            axis: [0., 0., 1.],
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&7],
        Node::Face {
            sense: Sense::Negative,
            surface: 10,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&16],
        Node::Fin {
            other: 18,
            edge: 20,
            vertex: 0,
            sense: Sense::Positive,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&18],
        Node::Fin {
            other: 16,
            edge: 20,
            vertex: 0,
            sense: Sense::Negative,
            ..
        }
    ));
    assert_eq!(
        part.nodes
            .values()
            .filter(|n| matches!(n, Node::Edge { .. }))
            .count(),
        2
    );
    assert_eq!(Part::read(&part.write().unwrap()).unwrap(), part);
}
