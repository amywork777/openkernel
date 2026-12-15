//! Public system attribute layouts, XT printed pp. 123–127.
use openkernel_topo::{compare, AttributeDef, FieldKind, FieldValue, Owner, OwnerKind};
use openkernel_xt::{read_text, write_text};

#[test]
fn density_overrides_and_point_masses_remain_distinct() {
    let mut b = read_text(include_str!("corpus/block.x_t"))
        .unwrap()
        .remove(0);
    let region = b.regions().find(|&r| b.region(r).solid).unwrap();
    let face = b.faces().next().unwrap();
    let edge = b.edges().next().unwrap();
    let vertex = b.vertices().next().unwrap();
    for (token, name, owner, value, units) in [
        (8004, "DENSITY", Owner::Body, 2700., "kg/m^3"),
        (8023, "REGION_DENSITY", region.into(), 7800., "kg/m^3"),
        (8024, "FACE_DENSITY", face.into(), 0.5, "kg/m^2"),
        (8025, "EDGE_DENSITY", edge.into(), 2.5, "kg/m"),
        (8026, "VERTEX_DENSITY", vertex.into(), 7., "kg"),
    ] {
        let mut d = AttributeDef::new(
            format!("SDL/TYSA_{name}"),
            1,
            &[owner.kind()],
            vec![FieldKind::Real, FieldKind::Text],
        );
        d.type_id = token;
        let def = b.add_attribute_def(d).unwrap();
        b.add_attribute(
            def,
            owner,
            vec![
                FieldValue::Reals(vec![value]),
                FieldValue::Text(units.into()),
            ],
        )
        .unwrap();
    }
    let file = write_text(&[&b], &Default::default()).unwrap();
    let restored = read_text(&file).unwrap().remove(0);
    compare(&b, &restored).unwrap();
    assert_eq!(restored.attributes().count(), 5);
    use openkernel_model::{weighted_mass, Densities};
    let before = weighted_mass(&b, &Densities::of(&b)).unwrap();
    let after = weighted_mass(&restored, &Densities::of(&restored)).unwrap();
    // 2 × 3 × 4 block, bottom face, first edge and one point.
    let [a, z] = b.edge(edge).ends.unwrap();
    let length = b.position(a).distance(b.position(z));
    let expected = 24. * 7800. + 6. * 0.5 + length * 2.5 + 7.;
    assert!((after.mass - expected).abs() < 1e-8);
    assert_eq!(before.mass, after.mass);
    assert_eq!(before.centre, after.centre);
    assert_eq!(before.inertia, after.inertia);
    assert!(read_text(&file.replacen("8004 ", "8024 ", 1)).is_err());
}

#[test]
fn transparency_is_a_single_bounded_face_coefficient() {
    let mut b = read_text(include_str!("corpus/sphere.x_t"))
        .unwrap()
        .remove(0);
    let mut definition = AttributeDef::new(
        "SDL/TYSA_TRANSLUCENCY",
        1,
        &[OwnerKind::Face],
        vec![FieldKind::Real],
    );
    definition.type_id = 8015;
    let def = b.add_attribute_def(definition).unwrap();
    let face = b.faces().next().unwrap();
    let id = b
        .add_attribute(def, face, vec![FieldValue::Reals(vec![0.25])])
        .unwrap();
    let file = write_text(&[&b], &Default::default()).unwrap();
    compare(&b, &read_text(&file).unwrap()[0]).unwrap();
    for invalid in [vec![1.1], vec![-0.5], vec![0., 1.], vec![]] {
        b.set_attribute_fields(id, vec![FieldValue::Reals(invalid)])
            .unwrap();
        assert!(write_text(&[&b], &Default::default()).is_err());
    }
}
