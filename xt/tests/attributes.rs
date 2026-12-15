use openkernel_xt::{read_coloured, read_text, rewrite_text};
fn sample() -> String {
    include_str!("corpus/sphere.x_t")
        .replace("12 1 6 0", "12 1 7 0")
        .replace("14 7 5 0", "14 7 5 11")
        .replace("4 0 20 8", "4 1 20 8")
        .replace("T74 20 10 0 0\n 0 ", "T74 20 10 1 0\n 11 ")
        .replace(
            " 0 0 0 0 1 0\n",
            concat!(
                " 0 0 0 0 81 7 11 7 12 7 0 0 0 0 13 14 15 16 17 18 19\n",
                " 80 7 12 0 20 9000 0 0 0 0 3 5 0 0 0 FFFFTFFFFFFFFF1 2 3 4 5 6 7\n",
                " 82 2 13 -7 9 83 1 14 2.5 84 7 15 Top cap85 1 16 0 0 2\n",
                " 86 1 17 2 0 0 89 1 18 0 1 0 87 2 19 1 2 3 0 0 1\n",
                " 79 13 20 Example/Notes1 0\n"
            ),
        )
}
#[test]
fn custom_definition_survives_record_rewrite() {
    let canonical = rewrite_text(&sample()).unwrap();
    assert_eq!(rewrite_text(&canonical).unwrap(), canonical);
    assert!(canonical.replace('\n', "").contains("Top cap"));
    let body = read_text(&sample()).unwrap().remove(0);
    let out = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let restored = read_text(&out).unwrap().remove(0);
    openkernel_topo::compare(&body, &restored).unwrap();
    assert_eq!(body.attributes().count(), restored.attributes().count());
    assert_eq!(body.groups().count(), restored.groups().count());
    assert!(read_coloured(&sample()).is_err());
}
#[test]
fn reject_count_kind_and_owner_mismatches() {
    for (a, b) in [
        ("81 7", "81 6"),
        ("13 14 15", "14 13 15"),
        ("FFFFT", "FFFFF"),
        ("0 1 0 87", "0 2 0 87"),
        ("1 2 3 0 0 1", "1 2 3 0 0 2"),
        ("81 7", "81 999999999"),
    ] {
        let bad = sample().replace(a, b);
        assert_ne!(bad, sample());
        assert!(rewrite_text(&bad).is_err(), "{a}");
    }
}

#[test]
fn attribute_text_cannot_stall_physical_record_wrapping() {
    let input = sample().replace("84 7 15 Top cap", &format!("84 80 15 {}", " ".repeat(80)));
    assert!(rewrite_text(&input).is_err());
}

#[test]
fn attributes_on_bodies_shells_and_groups() {
    let base = sample().replace("14 7 5 11", "14 7 5 0");
    let body = base
        .replace("12 1 7 0", "12 1 7 11")
        .replace("11 7 12 7", "11 7 12 1")
        .replace("FFFFTFFFFFFFFF", "FFTFFFFFFFFFFF");
    let shell = base
        .replace("13 5 3 0", "13 5 3 11")
        .replace("11 7 12 7", "11 7 12 5")
        .replace("FFFFTFFFFFFFFF", "FFFTFFFFFFFFFF");
    let group = base
        .replace("12 1 7 0", "12 1 8 22")
        .replace("11 7 12 7", "11 7 12 22")
        .replace("FFFFTFFFFFFFFF", "FFFFFFFFTFFFFF")
        .replace("Example/Notes1 0", "Example/Notes90 22 8 11 1 0 0 9 0 1 0");
    for input in [body, shell, group] {
        let text = rewrite_text(&input).unwrap();
        assert_eq!(rewrite_text(&text).unwrap(), text);
        let b = read_text(&text).unwrap().remove(0);
        let file = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        assert_eq!(read_text(&file).unwrap()[0].attributes().count(), 1);
    }
}

#[test]
fn labelled_fields_and_unicode_values_retain_their_references() {
    let labelled = sample()
        .replace("3 5 0 0 0 FFFFT", "3 5 0 0 30 FFFFT")
        .replace("1 2 3 4 5 6 7", "1 2 10 4 5 6 7")
        .replace("84 7 15 Top cap", "98 2 15 233 243 ")
        .replace(
            "Example/Notes1 0",
            concat!(
                "Example/Notes99 7 30 31 32 33 34 35 36 37\n",
                " 84 1 31 i84 1 32 r84 1 33 t84 1 34 p84 1 35 v84 1 36 d98 1 37 65 1 0"
            ),
        );
    let tagged = read_text(&labelled).unwrap().remove(0);
    let document = openkernel_xt::write_text(&[&tagged, &tagged], &Default::default()).unwrap();
    let copies = read_text(&document).unwrap();
    assert_eq!(copies.len(), 2);
    for copy in copies {
        openkernel_topo::compare(&tagged, &copy).unwrap();
    }
    let text = rewrite_text(&labelled).unwrap();
    assert_eq!(rewrite_text(&text).unwrap(), text);
    assert!(rewrite_text(&labelled.replace("35 36 37", "35 36 12")).is_err());
}

#[test]
fn annotations_follow_an_euler_split_and_a_transform() {
    use openkernel_math::{Transform, Vec3};
    use openkernel_topo::{
        compare, AttributeDef, FieldKind, FieldValue as F, GroupKind, OwnerKind,
    };
    let mut body = read_text(include_str!("corpus/block.x_t"))
        .unwrap()
        .remove(0);
    let edge = body.edges().next().unwrap();
    let group = body.add_group(GroupKind::Mixed);
    body.add_to_group(group, edge).unwrap();
    let mut spec = AttributeDef::new(
        "Fixture/axis",
        4,
        &[OwnerKind::Edge],
        vec![
            FieldKind::Axis,
            FieldKind::Pointer,
            FieldKind::Unicode,
            FieldKind::Real,
        ],
    );
    spec.field_names = Some(
        ["axis", "handle", "名称", "values"]
            .map(str::to_owned)
            .to_vec(),
    );
    let def = body.add_attribute_def(spec).unwrap();
    body.add_attribute(
        def,
        edge,
        vec![
            F::Axes(vec![(Vec3::X, Vec3::Z)]),
            F::Pointer,
            F::unicode("外側 🧊"),
            F::Reals(vec![]),
        ],
    )
    .unwrap();
    let roundtrip = |b: &openkernel_topo::Body| {
        let file = openkernel_xt::write_text(&[b], &Default::default()).unwrap();
        let copy = read_text(&file).unwrap().remove(0);
        compare(b, &copy).unwrap();
        copy
    };
    let mut b = roundtrip(&body);
    let e = b.edges().find(|&e| !b.attributes_of(e).is_empty()).unwrap();
    let [a, z] = b.edge_ends(e).unwrap().map(|v| b.position(v));
    b.split_edge(e, a.lerp(z, 0.5));
    b.transform(&Transform::translation(Vec3::Y));
    let restored = roundtrip(&b);
    assert_eq!(restored.attributes().count(), 2);
    assert_eq!(
        restored
            .group(restored.groups().next().unwrap())
            .members
            .len(),
        2
    );
    for id in restored.attributes() {
        let F::Axes(v) = &restored.attribute(id).fields[0] else {
            panic!()
        };
        assert_eq!(v, &vec![(Vec3::X + Vec3::Y, Vec3::Z)]);
    }
}

#[test]
fn many_attribute_types_share_one_body_chain() {
    use openkernel_topo::{compare, AttributeDef, FieldKind, FieldValue, Owner, OwnerKind};
    let mut body = read_text(include_str!("corpus/sphere.x_t"))
        .unwrap()
        .remove(0);
    for i in 0..45 {
        let def = AttributeDef::new(
            format!("Fixture/n{i}"),
            1,
            &[OwnerKind::Body],
            vec![FieldKind::Int],
        );
        let def = body.add_attribute_def(def).unwrap();
        body.add_attribute(def, Owner::Body, vec![FieldValue::Ints(vec![i])])
            .unwrap();
    }
    let file = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let copy = read_text(&file).unwrap().remove(0);
    compare(&body, &copy).unwrap();
    assert_eq!(copy.attributes_of(Owner::Body).len(), 45);
}

#[test]
fn a_single_definition_serves_multiple_independent_parts() {
    let b = read_text(&sample()).unwrap().remove(0);
    let file = openkernel_xt::write_text(&[&b, &b, &b], &Default::default()).unwrap();
    assert_eq!(file.replace('\n', "").matches("Example/Notes").count(), 1);
    let parts = read_text(&file).unwrap();
    assert_eq!(parts.len(), 3);
    for part in &parts {
        openkernel_topo::compare(&b, part).unwrap();
    }
    let out = rewrite_text(&file).unwrap();
    assert_eq!(file, out);
    let changed = read_text(&sample().replace("3 5 0 0 0 FFFFT", "3 6 0 0 0 FFFFT"))
        .unwrap()
        .remove(0);
    assert!(openkernel_xt::write_text(&[&b, &changed], &Default::default()).is_err());
}

#[test]
fn directed_and_vertex_loop_fin_attributes() {
    use openkernel_math::Frame;
    use openkernel_topo::{compare, AttributeDef, FieldKind, FieldValue, NodeId, OwnerKind};
    use openkernel_xt::{
        read_with_vertex_loop_attributes as read, write_with_vertex_loop_attributes as write,
        VertexLoopAttribute,
    };

    let mut b = openkernel_model::cone(&Frame::world(), 0.011, 0., 0.039).unwrap();
    let fin = b.fins().next().unwrap();
    let vertex_loop = b
        .loops()
        .find(|&l| b.loop_(l).isolated_vertex().is_some())
        .unwrap();
    let def = b
        .add_attribute_def(AttributeDef::new(
            "Fixture/topology",
            4,
            &[OwnerKind::Fin],
            vec![FieldKind::Int],
        ))
        .unwrap();
    b.add_attribute(def, fin, vec![FieldValue::Ints(vec![7])])
        .unwrap();
    let ordinary = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    compare(&b, &read_text(&ordinary).unwrap()[0]).unwrap();

    let mut a = VertexLoopAttribute {
        loop_id: b.node_id(vertex_loop).unwrap(),
        node_id: NodeId::new(100).unwrap(),
        def,
        fields: vec![FieldValue::Ints(vec![8])],
    };
    let emit = |a| write(&b, &[a], &Default::default());
    let file = emit(a.clone()).unwrap();
    assert!(read_text(&file).is_err());
    let (body, fields) = read(&rewrite_text(&file).unwrap()).unwrap().remove(0);
    compare(&b, &body).unwrap();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].loop_id, a.loop_id);
    assert_eq!(fields[0].node_id, a.node_id);
    assert_eq!(fields[0].fields, a.fields);
    assert_eq!(body.attribute_def(fields[0].def).name, "Fixture/topology");

    let numbered = file.replace("70 2 0 1 ", "70 2 90 1 ");
    assert_ne!(file, numbered);
    assert!(read(&numbered).is_ok());
    assert!(read(&numbered.replace("70 2 90 1 ", "70 2 100 1 ")).is_err());
    a.node_id = a.loop_id;
    assert!(emit(a.clone()).is_err());
    a.node_id = NodeId::new(100).unwrap();
    a.loop_id = NodeId::new(500).unwrap();
    assert!(emit(a).is_err());
}
