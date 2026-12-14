use openkernel_topo::{Body, BodyKind, Sense, Side};
use openkernel_xt::{read_text, write_text, WriteOptions, XtError};

const SPHERE: &str = include_str!("corpus/sphere.x_t");

fn ids(b: &Body) -> Vec<u32> {
    let mut ids: Vec<_> = b.node_ids().into_iter().map(|(_, id)| id.get()).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn corpus_through_core() {
    for (file, counts) in [
        (SPHERE, [1, 0, 0, 0, 0]),
        (include_str!("corpus/cylinder.x_t"), [3, 4, 4, 2, 0]),
        (include_str!("corpus/block.x_t"), [6, 6, 24, 12, 8]),
    ] {
        let bodies = read_text(file).unwrap();
        assert_eq!(bodies.len(), 1);
        let body = &bodies[0];
        let c = body.census();
        assert_eq!([c.faces, c.loops, c.fins, c.edges, c.vertices], counts);
        assert_eq!((c.regions, c.shells), (2, 2));
        assert_eq!(body.kind(), BodyKind::Solid);
        assert!(!body.region(body.exterior()).solid);
        for f in body.faces() {
            let solid_on_side = |side| {
                body.region(body.shell(body.face(f).shell(side)).region)
                    .solid
            };
            assert!(solid_on_side(Side::Back));
            assert!(!solid_on_side(Side::Front));
        }
        let encoded = write_text(&[body], &WriteOptions::default()).unwrap();
        let decoded = read_text(&encoded).unwrap();
        let copy = &decoded[0];
        assert_eq!(copy.census(), c);
        assert_eq!(ids(body), ids(copy));
        assert_eq!(
            write_text(&[copy], &WriteOptions::default()).unwrap(),
            encoded
        );
    }
}

#[test]
fn sparse_entity_ids_and_custom_resolution_survive() {
    let file = SPHERE
        .replace("12 1 6 ", "12 1 81234 ")
        .replace("53 8 6 ", "53 8 81234 ")
        .replace("1e3 1e-8", "100 2e-7");
    let bodies = read_text(&file).unwrap();
    let encoded = write_text(&[&bodies[0]], &WriteOptions::default()).unwrap();
    let restored = read_text(&encoded).unwrap();
    let b = &restored[0];
    assert_eq!(b.highest_node_id(), 81234);
    assert_eq!((b.res_size(), b.res_linear()), (100., 2e-7));
    let face = b.faces().next().unwrap();
    assert_eq!(b.face_orientation(face), Some(Sense::Positive));
    assert_eq!(
        b.surface(b.face(face).surface.unwrap()).node_id.get(),
        81234
    );
}

#[test]
fn unsupported_part_counts_are_explicit() {
    let bodies = read_text(SPHERE).unwrap();
    for parts in [&[][..], &[&bodies[0], &bodies[0]][..]] {
        assert!(matches!(
            write_text(parts, &WriteOptions::default()),
            Err(XtError::Unsupported(_))
        ));
    }
}
