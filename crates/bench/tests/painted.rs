//! Follow the top face of a painted blank through a complete splitting cut.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, subtract};
use openkernel_topo::{
    compare, AttributeDef, Body, EntityRef, FieldKind, FieldValue, GroupKind, OwnerKind,
};
use openkernel_xt::{read_text, write_coloured, write_text, Colour};

fn paint(body: &Body, rgb: [f64; 3]) -> Vec<Colour> {
    body.faces()
        .enumerate()
        .map(|(i, face)| Colour {
            id: body.highest_node_id() + 1 + i as u32,
            owner: body.face(face).node_id.get(),
            rgb,
        })
        .collect()
}

#[test]
fn two_cut_walls_inherit_colour_and_both_top_halves_share_one_named_group() {
    let blank = block(&Frame::world(), 4., 4., 4.).unwrap();
    let cutter = block(&Frame::at(-Vec3::Z), 2., 6., 6.).unwrap();
    let red = [1., 0., 0.];
    let blue = [0., 0., 1.];
    let text = write_coloured(
        &[
            (&blank, &paint(&blank, red)),
            (&cutter, &paint(&cutter, blue)),
        ],
        &Default::default(),
    )
    .unwrap();
    let mut parts = read_text(&text).unwrap();
    let tool = parts.pop().unwrap();
    let mut stock = parts.pop().unwrap();
    let top = stock
        .faces()
        .find(|&f| stock.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let group = stock.add_group(GroupKind::Face);
    stock.add_to_group(group, top).unwrap();
    let def = stock
        .add_attribute_def(AttributeDef::new(
            "Fixture/surface",
            1,
            &[OwnerKind::Group, OwnerKind::Face],
            vec![FieldKind::Text],
        ))
        .unwrap();
    for owner in [openkernel_topo::Owner::Group(group), top.into()] {
        stock
            .add_attribute(def, owner, vec![FieldValue::Text("top".into())])
            .unwrap();
    }
    let result = subtract(&stock, &tool).unwrap();
    let text = write_text(&[&result], &Default::default()).unwrap();
    let part = read_text(&text).unwrap().remove(0);
    compare(&result, &part).unwrap();
    let group = part.groups().next().unwrap();
    assert_eq!(part.group(group).members.len(), 2);
    assert_eq!(part.attributes_of(group).len(), 1);
    let mut walls = 0;
    for f in part.faces() {
        let mut marked = false;
        let mut colour = None;
        for &id in part.attributes_of(f) {
            match &part.attribute(id).fields[..] {
                [FieldValue::Reals(v)] => colour = Some(v.as_slice()),
                [FieldValue::Text(label)] if label == "top" => marked = true,
                other => panic!("unexpected metadata {other:?}"),
            }
        }
        assert_eq!(marked, part.face_normal(f, 0., 0.) == Some(Vec3::Z));
        assert_eq!(
            marked,
            part.group(group).members.contains(&EntityRef::Face(f))
        );
        let cut = part
            .face(f)
            .loops
            .iter()
            .flat_map(|&l| part.loop_(l).fins())
            .all(|&u| part.position(part.fin_vertex(u).unwrap()).x.abs() == 1.);
        if cut {
            walls += 1;
        }
        assert_eq!(
            colour,
            Some(if cut { blue.as_slice() } else { red.as_slice() })
        );
    }
    assert_eq!(walls, 2);
}
