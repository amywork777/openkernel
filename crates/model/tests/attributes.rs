//! Attributes and groups: what may own them, how they are found from both
//! ends, and what the documented actions do when owners are moved, split,
//! merged and deleted.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{block, cylinder, intersect, subtract, unite};
use openkernel_topo::{
    check, compare, Action, AttributeDef, AttributeDefId, AttributeError, Body, EntityRef, Event,
    FaceId, FaultCode, FieldKind, FieldValue, FinId, GroupKind, NodeId, Owner, OwnerKind,
};
use std::collections::BTreeSet;

fn cube() -> Body {
    block(&Frame::at(Vec3::ZERO), 2.0, 2.0, 2.0).unwrap()
}

fn first_face(body: &Body) -> FaceId {
    body.faces().next().unwrap()
}

/// A definition of the given class for faces, with one integer field.
fn tag_def(body: &mut Body, name: &str, class: u8) -> AttributeDefId {
    let def = AttributeDef::new(name, class, &[OwnerKind::Face], vec![FieldKind::Int]);
    body.add_attribute_def(def).unwrap()
}

fn tag(value: i32) -> Vec<FieldValue> {
    vec![FieldValue::Ints(vec![value])]
}

/// The integer values of every attribute of a face with a definition.
fn tags(body: &Body, face: FaceId, def: AttributeDefId) -> Vec<i32> {
    let mut out: Vec<i32> = (body.attributes_of(face).iter())
        .map(|&a| body.attribute(a))
        .filter(|a| a.def == def)
        .map(|a| match &a.fields[0] {
            FieldValue::Ints(v) => v[0],
            other => panic!("unexpected field {other:?}"),
        })
        .collect();
    out.sort_unstable();
    out
}

/// Two fins of a face's loop that a new edge can join: a diagonal.
fn diagonal(body: &Body, face: FaceId) -> (FinId, FinId) {
    let fins = body.loop_(body.face(face).loops[0]).fins();
    (fins[0], fins[2])
}

#[test]
fn standard_classes_match_the_published_table() {
    use Action::*;
    let events = [
        Event::Split,
        Event::Merge,
        Event::Transfer,
        Event::Change,
        Event::Rotate,
        Event::Scale,
        Event::Translate,
        Event::Reflect,
    ];
    let table: [[Action; 8]; 7] = [
        [
            Propagate,
            KeepIfEqual,
            DoNothing,
            DoNothing,
            DoNothing,
            DoNothing,
            DoNothing,
            DoNothing,
        ],
        [
            Delete, Delete, Delete, Delete, DoNothing, Delete, DoNothing, DoNothing,
        ],
        [Delete; 8],
        [
            Propagate,
            KeepIfEqual,
            DoNothing,
            DoNothing,
            Transform,
            Transform,
            Transform,
            Transform,
        ],
        [
            Delete, Delete, Delete, Delete, Transform, Transform, Transform, Transform,
        ],
        [
            Propagate, Combine, DoNothing, DoNothing, DoNothing, DoNothing, DoNothing, DoNothing,
        ],
        [
            Propagate, Combine, DoNothing, DoNothing, Transform, Transform, Transform, Transform,
        ],
    ];
    for (class, row) in (1..=7).zip(table) {
        let def = AttributeDef::new("t", class, &[], vec![]);
        for (event, expected) in events.into_iter().zip(row) {
            assert_eq!(def.action(event), expected, "class {class} at {event:?}");
        }
    }
    assert_eq!(Action::for_class(0), None);
    assert_eq!(Action::for_class(8), None);
    for code in 0..=6 {
        assert_eq!(Action::from_code(code).unwrap().code(), code);
    }
    for code in 1..=10 {
        assert_eq!(FieldKind::from_code(code).unwrap().code(), code);
        assert_eq!(GroupKind::from_code(code).unwrap().code(), code);
    }
    assert_eq!(FieldKind::from_code(0), None);
    assert_eq!(GroupKind::from_code(11), None);
    assert_eq!(OwnerKind::ALL[13], OwnerKind::Fin);
    assert!(OwnerKind::ALL
        .iter()
        .enumerate()
        .all(|(i, &k)| k as usize == i));
}

#[test]
fn attributes_attach_only_where_their_definition_allows() {
    let mut body = cube();
    let face = first_face(&body);
    let edge = body.edges().next().unwrap();
    let def = AttributeDef {
        field_names: Some(vec!["red".into(), "label".into()]),
        ..AttributeDef::new(
            "test/paint",
            1,
            &[OwnerKind::Face, OwnerKind::Body, OwnerKind::Group],
            vec![FieldKind::Real, FieldKind::Unicode],
        )
    };
    let paint = body.add_attribute_def(def.clone()).unwrap();
    // The same definition again is the same definition; a different one
    // under the same name is refused.
    assert_eq!(body.add_attribute_def(def.clone()), Ok(paint));
    let clash = AttributeDef {
        type_id: 1,
        ..def.clone()
    };
    assert_eq!(
        body.add_attribute_def(clash),
        Err(AttributeError::NameTaken("test/paint".into()))
    );
    let misnamed = AttributeDef {
        name: "test/other".into(),
        field_names: Some(vec!["one".into()]),
        ..def
    };
    assert_eq!(
        body.add_attribute_def(misnamed),
        Err(AttributeError::FieldNames)
    );
    assert_eq!(body.find_attribute_def("test/paint"), Some(paint));
    assert_eq!(body.find_attribute_def("test/none"), None);

    let fields = vec![FieldValue::Reals(vec![0.25]), FieldValue::unicode("naïve")];
    let on_face = body.add_attribute(paint, face, fields.clone()).unwrap();
    let on_body = body
        .add_attribute(paint, Owner::Body, fields.clone())
        .unwrap();
    assert_eq!(
        body.add_attribute(paint, edge, fields.clone()),
        Err(AttributeError::IllegalOwner(OwnerKind::Edge))
    );
    assert_eq!(
        body.add_attribute(paint, face, vec![FieldValue::Reals(vec![1.0])]),
        Err(AttributeError::FieldMismatch(1))
    );
    assert_eq!(
        body.add_attribute(
            paint,
            face,
            vec![FieldValue::Ints(vec![1]), fields[1].clone()]
        ),
        Err(AttributeError::FieldMismatch(0))
    );

    assert_eq!(body.attributes_of(face), &[on_face]);
    assert_eq!(body.attributes_of(Owner::Body), &[on_body]);
    assert_eq!(body.attributes_of(edge), &[]);
    assert_eq!(body.find_attribute(face, paint), Some(on_face));
    assert_eq!(body.attributes_with(paint), vec![on_face, on_body]);
    assert_eq!(body.attribute(on_face).owner, Owner::Entity(face.into()));

    // Node-ids stay unique and the highest takes attributes into account.
    let mut seen: BTreeSet<NodeId> = body.node_ids().into_iter().map(|(_, id)| id).collect();
    for id in body.attributes() {
        assert!(seen.insert(body.attribute(id).node_id));
    }
    assert_eq!(body.highest_node_id(), seen.iter().last().unwrap().get());
    assert!(check(&body).is_empty());

    body.set_attribute_fields(
        on_face,
        vec![FieldValue::Reals(vec![0.5]), fields[1].clone()],
    )
    .unwrap();
    assert_eq!(
        body.set_attribute_fields(on_face, vec![]),
        Err(AttributeError::FieldMismatch(0))
    );
    assert_eq!(
        body.attribute(on_face).fields[0],
        FieldValue::Reals(vec![0.5])
    );

    // A clash of node-ids is a fault.
    let mut clashing = body.clone();
    let taken = clashing.node_id(face).unwrap();
    clashing.set_attribute_node_id(on_face, taken);
    assert_eq!(check(&clashing).len(), 1);

    body.remove_attribute(on_face);
    body.remove_attribute(on_face);
    assert_eq!(body.attributes_of(face), &[]);
    assert_eq!(body.attributes().count(), 1);
}

#[test]
fn groups_are_found_from_both_ends() {
    let mut body = cube();
    let faces: Vec<FaceId> = body.faces().collect();
    let edge = body.edges().next().unwrap();
    let sides = body.add_group(GroupKind::Face);
    let mixed = body.add_group(GroupKind::Mixed);
    body.add_to_group(sides, faces[0]).unwrap();
    body.add_to_group(sides, faces[1]).unwrap();
    body.add_to_group(sides, faces[0]).unwrap();
    body.add_to_group(mixed, faces[0]).unwrap();
    body.add_to_group(mixed, edge).unwrap();
    assert_eq!(
        body.add_to_group(sides, edge),
        Err(AttributeError::IllegalMember)
    );
    let fin = body.edge(edge).fins[0];
    assert_eq!(
        body.add_to_group(mixed, fin),
        Err(AttributeError::IllegalMember)
    );
    let instances = body.add_group(GroupKind::Instance);
    assert_eq!(
        body.add_to_group(instances, faces[0]),
        Err(AttributeError::IllegalMember)
    );

    let members: Vec<EntityRef> = vec![faces[0].into(), faces[1].into()];
    assert_eq!(body.group(sides).members, members);
    assert_eq!(body.groups_of(faces[0]), &[sides, mixed]);
    assert_eq!(body.groups_of(faces[1]), &[sides]);
    assert_eq!(body.groups_of(edge), &[mixed]);
    assert_eq!(body.groups_of(faces[2]), &[]);
    assert_eq!(body.groups().count(), 3);
    assert!(check(&body).is_empty());

    // A group can own attributes, which go with it.
    let def = AttributeDef::new("test/name", 1, &[OwnerKind::Group], vec![FieldKind::Text]);
    let def = body.add_attribute_def(def).unwrap();
    body.add_attribute(def, sides, vec![FieldValue::Text("sides".into())])
        .unwrap();
    assert_eq!(body.attributes_of(sides).len(), 1);

    assert!(body.remove_from_group(sides, faces[1]));
    assert!(!body.remove_from_group(sides, faces[1]));
    assert_eq!(body.groups_of(faces[1]), &[]);
    body.remove_group(sides);
    assert_eq!(body.groups_of(faces[0]), &[mixed]);
    assert_eq!(body.attributes().count(), 0);
    assert_eq!(body.groups().count(), 2);
}

#[test]
fn a_copy_compares_equal_until_an_attribute_or_group_changes() {
    let mut body = cube();
    let face = first_face(&body);
    let def = tag_def(&mut body, "test/tag", 1);
    let attribute = body.add_attribute(def, face, tag(7)).unwrap();
    let group = body.add_group(GroupKind::Face);
    body.add_to_group(group, face).unwrap();
    let copy = body.clone();
    assert_eq!(compare(&body, &copy), Ok(()));

    let mut changed = copy.clone();
    changed.set_attribute_fields(attribute, tag(8)).unwrap();
    assert_eq!(compare(&body, &changed).unwrap_err().class, "attribute");

    let mut moved = copy.clone();
    moved.remove_attribute(attribute);
    assert_eq!(compare(&body, &moved).unwrap_err().class, "attribute");

    let mut regrouped = copy.clone();
    regrouped.remove_from_group(group, face);
    assert_eq!(compare(&body, &regrouped).unwrap_err().class, "group");

    let mut redefined = copy;
    tag_def(&mut redefined, "test/extra", 1);
    assert_eq!(
        compare(&body, &redefined).unwrap_err().class,
        "attribute definition"
    );
}

#[test]
fn splitting_a_face_propagates_or_deletes_and_merging_undoes_it() {
    let mut body = cube();
    let face = first_face(&body);
    let kept = tag_def(&mut body, "test/kept", 1);
    let dropped = tag_def(&mut body, "test/dropped", 2);
    body.add_attribute(kept, face, tag(1)).unwrap();
    body.add_attribute(dropped, face, tag(2)).unwrap();
    let group = body.add_group(GroupKind::Face);
    body.add_to_group(group, face).unwrap();

    let (from, to) = diagonal(&body, face);
    let (edge, new_face) = body.make_edge_face(from, to).unwrap();
    assert_eq!(tags(&body, face, kept), [1]);
    assert_eq!(tags(&body, new_face, kept), [1]);
    assert_eq!(tags(&body, face, dropped), []);
    assert_eq!(tags(&body, new_face, dropped), []);
    assert_eq!(body.groups_of(new_face), &[group]);
    assert_eq!(body.group(group).members.len(), 2);
    // The diagonal has no curve yet, which is the only thing wrong.
    let faults = check(&body);
    assert!(faults.iter().all(|f| f.code == FaultCode::MissingGeometry));

    // Both halves hold the same values, so the attribute survives the merge
    // once, and the group loses the face that goes.
    let survivor = body.kill_edge_face(edge).unwrap();
    let other = if survivor == face { new_face } else { face };
    assert_eq!(tags(&body, survivor, kept), [1]);
    assert_eq!(body.attributes().count(), 1);
    assert_eq!(body.group(group).members, vec![EntityRef::from(survivor)]);
    assert_eq!(body.groups_of(other), &[]);
    assert!(check(&body).is_empty());
}

#[test]
fn merging_follows_each_definition() {
    let mut body = cube();
    let face = first_face(&body);
    let equal = tag_def(&mut body, "test/equal", 1);
    let combine = tag_def(&mut body, "test/combine", 6);
    let delete = tag_def(&mut body, "test/delete", 3);
    let mut dominant = AttributeDef::new("test/dominant", 1, &[OwnerKind::Face], vec![]);
    dominant.fields = vec![FieldKind::Int];
    dominant.actions[Event::Merge as usize] = Action::KeepSubDominant;
    let dominant = body.add_attribute_def(dominant).unwrap();
    let mut still = AttributeDef::new("test/still", 1, &[OwnerKind::Face], vec![FieldKind::Int]);
    still.actions[Event::Split as usize] = Action::DoNothing;
    still.actions[Event::Merge as usize] = Action::DoNothing;
    let still = body.add_attribute_def(still).unwrap();

    let (from, to) = diagonal(&body, face);
    let (edge, new_face) = body.make_edge_face(from, to).unwrap();
    // The positive fin's face survives the merge.
    let positive = (body.edge(edge).fins.iter())
        .find(|&&f| body.fin(f).sense.is_positive())
        .unwrap();
    let survivor = body.loop_(body.fin(*positive).loop_id).face;
    let dying = if survivor == face { new_face } else { face };
    for (def, on_survivor, on_dying) in [
        (equal, 1, 2),
        (combine, 3, 4),
        (delete, 5, 6),
        (dominant, 7, 8),
        (still, 9, 10),
    ] {
        body.add_attribute(def, survivor, tag(on_survivor)).unwrap();
        body.add_attribute(def, dying, tag(on_dying)).unwrap();
    }
    assert_eq!(body.kill_edge_face(edge), Ok(survivor));
    assert_eq!(tags(&body, survivor, equal), []);
    assert_eq!(tags(&body, survivor, combine), [3, 4]);
    assert_eq!(tags(&body, survivor, delete), []);
    assert_eq!(tags(&body, survivor, dominant), [8]);
    assert_eq!(tags(&body, survivor, still), [9]);
    assert_eq!(body.attributes().count(), 4);
    assert!(body
        .attributes()
        .all(|a| body.attribute(a).owner == Owner::Entity(survivor.into())));
    assert!(check(&body).is_empty());
}

#[test]
fn splitting_and_joining_an_edge_carries_its_attributes() {
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    let [start, end] = body.edge_ends(edge).unwrap();
    let middle = (body.point(body.vertex(start).point).position
        + body.point(body.vertex(end).point).position)
        * 0.5;
    let def = AttributeDef::new("test/edge", 1, &[OwnerKind::Edge], vec![FieldKind::Real]);
    let def = body.add_attribute_def(def).unwrap();
    body.add_attribute(def, edge, vec![FieldValue::Reals(vec![0.125])])
        .unwrap();
    let group = body.add_group(GroupKind::Edge);
    body.add_to_group(group, edge).unwrap();

    let (vertex, second) = body.split_edge(edge, middle);
    let second = second.unwrap();
    assert_eq!(body.attributes_of(second).len(), 1);
    assert_eq!(body.groups_of(second), &[group]);
    assert_eq!(body.attributes_with(def).len(), 2);
    assert!(check(&body).is_empty());

    body.join_edges(vertex).unwrap();
    assert_eq!(body.attributes_with(def).len(), 1);
    assert_eq!(body.attributes_of(edge).len(), 1);
    assert_eq!(body.group(group).members, vec![EntityRef::from(edge)]);
    assert!(check(&body).is_empty());
}

#[test]
fn transformations_move_delete_or_leave_attributes() {
    let geometric = vec![
        FieldKind::Point,
        FieldKind::Vector,
        FieldKind::Direction,
        FieldKind::Axis,
        FieldKind::Real,
    ];
    let values = vec![
        FieldValue::Points(vec![Vec3::new(1.0, 0.0, 0.0)]),
        FieldValue::Vectors(vec![Vec3::new(1.0, 0.0, 0.0)]),
        FieldValue::Directions(vec![Vec3::X]),
        FieldValue::Axes(vec![(Vec3::new(0.0, 1.0, 0.0), Vec3::X)]),
        FieldValue::Reals(vec![3.0]),
    ];
    let build = || {
        let mut body = cube();
        let face = first_face(&body);
        let ids: Vec<AttributeDefId> = (1..=7)
            .map(|class| {
                let def = AttributeDef::new(
                    format!("test/class{class}"),
                    class,
                    &[OwnerKind::Face],
                    geometric.clone(),
                );
                let def = body.add_attribute_def(def).unwrap();
                body.add_attribute(def, face, values.clone()).unwrap();
                def
            })
            .collect();
        (body, face, ids)
    };
    let fields = |body: &Body, face: FaceId, def: AttributeDefId| {
        (body.find_attribute(face, def)).map(|a| body.attribute(a).fields.clone())
    };
    let near = |found: Option<Vec<FieldValue>>, expected: &[FieldValue]| {
        let found = found.expect("the attribute survives");
        assert!(
            found.iter().zip(expected).all(|(a, b)| a.near(b, 1e-12)),
            "{found:?} is not {expected:?}"
        );
    };

    // A quarter turn about z through the origin, then doubled, then shifted.
    let turn = Transform::rotation(Point3::ZERO, Vec3::Z, std::f64::consts::FRAC_PI_2).unwrap();
    let double = Transform::scaling(Point3::ZERO, 2.0).unwrap();
    let shift = Transform::translation(Vec3::new(0.0, 0.0, 5.0));
    let all = turn.then(&double).then(&shift);
    let (mut body, face, defs) = build();
    body.transform(&all);
    let moved = [
        FieldValue::Points(vec![Vec3::new(0.0, 2.0, 5.0)]),
        FieldValue::Vectors(vec![Vec3::new(0.0, 2.0, 0.0)]),
        FieldValue::Directions(vec![Vec3::Y]),
        FieldValue::Axes(vec![(Vec3::new(-2.0, 0.0, 5.0), Vec3::Y)]),
        FieldValue::Reals(vec![3.0]),
    ];
    // Classes 1 and 6 ignore motion, 2 dies at a scale, 3 dies at any
    // motion, and 4, 5 and 7 follow the body.
    near(fields(&body, face, defs[0]), &values);
    assert_eq!(fields(&body, face, defs[1]), None);
    assert_eq!(fields(&body, face, defs[2]), None);
    near(fields(&body, face, defs[3]), &moved);
    near(fields(&body, face, defs[4]), &moved);
    near(fields(&body, face, defs[5]), &values);
    near(fields(&body, face, defs[6]), &moved);
    assert!(check(&body).is_empty());

    // Class 2 survives a motion without scale.
    let (mut body, face, defs) = build();
    body.transform(&turn.then(&shift));
    near(fields(&body, face, defs[1]), &values);
    assert_eq!(fields(&body, face, defs[2]), None);

    // A reflection in the plane x = 0 counts as a reflection alone.
    let mirror = Transform::reflection(Point3::ZERO, Vec3::X).unwrap();
    let (mut body, face, defs) = build();
    body.transform(&mirror);
    let mirrored = [
        FieldValue::Points(vec![Vec3::new(-1.0, 0.0, 0.0)]),
        FieldValue::Vectors(vec![Vec3::new(-1.0, 0.0, 0.0)]),
        FieldValue::Directions(vec![-Vec3::X]),
        FieldValue::Axes(vec![(Vec3::new(0.0, 1.0, 0.0), -Vec3::X)]),
        FieldValue::Reals(vec![3.0]),
    ];
    near(fields(&body, face, defs[3]), &mirrored);
    near(fields(&body, face, defs[1]), &values);
    assert!(check(&body).is_empty());

    // A definition can follow some parts of a motion and not others.
    let (mut body, face, _) = build();
    let mut partial = AttributeDef::new("test/partial", 4, &[OwnerKind::Face], geometric.clone());
    partial.actions[Event::Translate as usize] = Action::DoNothing;
    let partial = body.add_attribute_def(partial).unwrap();
    body.add_attribute(partial, face, values.clone()).unwrap();
    body.transform(&all);
    let unshifted = [
        FieldValue::Points(vec![Vec3::new(0.0, 2.0, 0.0)]),
        moved[1].clone(),
        moved[2].clone(),
        FieldValue::Axes(vec![(Vec3::new(-2.0, 0.0, 0.0), Vec3::Y)]),
        moved[4].clone(),
    ];
    near(fields(&body, face, partial), &unshifted);
}

#[test]
fn deleting_an_owner_takes_its_attributes_and_memberships() {
    let mut body = cube();
    let face = first_face(&body);
    let (from, to) = diagonal(&body, face);
    let (edge, _) = body.make_edge_face(from, to).unwrap();
    let def = AttributeDef::new(
        "test/any",
        1,
        &[OwnerKind::Edge, OwnerKind::Fin, OwnerKind::Loop],
        vec![],
    );
    let def = body.add_attribute_def(def).unwrap();
    let fin = body.edge(edge).fins[0];
    body.add_attribute(def, edge, vec![]).unwrap();
    body.add_attribute(def, fin, vec![]).unwrap();
    let group = body.add_group(GroupKind::Mixed);
    body.add_to_group(group, edge).unwrap();
    assert_eq!(body.attributes().count(), 2);

    body.kill_edge_face(edge).unwrap();
    assert_eq!(body.attributes().count(), 0);
    assert!(body.group(group).members.is_empty());
    assert!(check(&body).is_empty());

    // Change events delete where the definition says so.
    let fragile = tag_def(&mut body, "test/fragile", 2);
    let sturdy = tag_def(&mut body, "test/sturdy", 1);
    let face = first_face(&body);
    body.add_attribute(fragile, face, tag(1)).unwrap();
    body.add_attribute(sturdy, face, tag(2)).unwrap();
    body.notify_changed(face);
    assert_eq!(tags(&body, face, fragile), []);
    assert_eq!(tags(&body, face, sturdy), [2]);
}

/// The definitions the boolean tests paint with: a colour that propagates,
/// a mark that dies when its owner is split or transferred, and a note that
/// stays on one part.
fn paint_defs(body: &mut Body) -> [AttributeDefId; 3] {
    let owners = [
        OwnerKind::Face,
        OwnerKind::Edge,
        OwnerKind::Vertex,
        OwnerKind::Body,
    ];
    let colour = AttributeDef::new("test/colour", 1, &owners, vec![FieldKind::Int]);
    let mark = AttributeDef::new("test/mark", 2, &owners, vec![FieldKind::Int]);
    let mut note = AttributeDef::new("test/note", 1, &owners, vec![FieldKind::Int]);
    note.actions[Event::Split as usize] = Action::DoNothing;
    [colour, mark, note].map(|def| body.add_attribute_def(def).unwrap())
}

/// The integer value of each attribute with a definition, by the class of its owner.
fn painted(body: &Body, name: &str) -> Vec<(OwnerKind, i32)> {
    let Some(def) = body.find_attribute_def(name) else {
        return Vec::new();
    };
    let mut out: Vec<(OwnerKind, i32)> = (body.attributes_with(def).into_iter())
        .map(|a| body.attribute(a))
        .map(|a| match &a.fields[0] {
            FieldValue::Ints(v) => (a.owner.kind(), v[0]),
            other => panic!("unexpected field {other:?}"),
        })
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn booleans_carry_attributes_and_groups_onto_the_result() {
    // A plate with every face, edge and vertex painted with its own number,
    // and a bar through its middle painted with numbers from 100 up.
    let paint = |body: &mut Body, base: i32| {
        let defs = paint_defs(body);
        let owners: Vec<EntityRef> = (body.faces().map(EntityRef::from))
            .chain(body.edges().map(EntityRef::from))
            .chain(body.vertices().map(EntityRef::from))
            .collect();
        for (i, owner) in owners.into_iter().enumerate() {
            for def in defs {
                body.add_attribute(def, owner, tag(base + i as i32))
                    .unwrap();
            }
        }
        for def in defs {
            body.add_attribute(def, Owner::Body, tag(base - 1)).unwrap();
        }
    };
    let mut plate = block(&Frame::at(Vec3::ZERO), 4.0, 4.0, 1.0).unwrap();
    paint(&mut plate, 1);
    let top = (plate.faces())
        .find(|&f| {
            let loop_id = plate.face(f).loops[0];
            plate.loop_(loop_id).fins().iter().all(|&fin| {
                let [a, b] = plate.edge_ends(plate.fin(fin).edge).unwrap();
                [a, b]
                    .iter()
                    .all(|&v| plate.point(plate.vertex(v).point).position.z > 0.9)
            })
        })
        .unwrap();
    let faces = plate.add_group(GroupKind::Face);
    for face in plate.faces().collect::<Vec<_>>() {
        plate.add_to_group(faces, face).unwrap();
    }
    let mixed = plate.add_group(GroupKind::Mixed);
    plate.add_to_group(mixed, top).unwrap();
    let rim = plate.edges().next().unwrap();
    plate.add_to_group(mixed, rim).unwrap();
    let named = AttributeDef::new("test/group", 1, &[OwnerKind::Group], vec![FieldKind::Text]);
    let named = plate.add_attribute_def(named).unwrap();
    plate
        .add_attribute(named, mixed, vec![FieldValue::Text("top and rim".into())])
        .unwrap();
    let top_colour = tags(
        &plate,
        top,
        plate.find_attribute_def("test/colour").unwrap(),
    )[0];

    let mut bar = block(&Frame::at(Vec3::new(0.0, 0.0, -1.0)), 1.0, 1.0, 3.0).unwrap();
    paint(&mut bar, 100);

    // Drilling the square hole splits no face of the plate: the top and the
    // bottom each gain a hole. Four faces of the bar come across, cut down.
    let drilled = subtract(&plate, &bar).unwrap();
    assert!(check(&drilled).is_empty());
    assert_eq!(drilled.census().faces, 10);
    let count = |body: &Body, name: &str, kind: OwnerKind, from: std::ops::Range<i32>| {
        (painted(body, name).iter())
            .filter(|(k, v)| *k == kind && from.contains(v))
            .count()
    };
    // Every plate entity keeps all three; the bar's faces keep the colour and
    // the note, and lose the mark, which is deleted on transfer.
    for name in ["test/colour", "test/mark", "test/note"] {
        assert_eq!(count(&drilled, name, OwnerKind::Face, 1..100), 6, "{name}");
        assert_eq!(count(&drilled, name, OwnerKind::Edge, 1..100), 12, "{name}");
        assert_eq!(
            count(&drilled, name, OwnerKind::Vertex, 1..100),
            8,
            "{name}"
        );
        assert_eq!(count(&drilled, name, OwnerKind::Body, 0..1), 1, "{name}");
        assert_eq!(count(&drilled, name, OwnerKind::Body, 99..100), 0, "{name}");
    }
    assert_eq!(count(&drilled, "test/colour", OwnerKind::Face, 100..200), 4);
    assert_eq!(count(&drilled, "test/note", OwnerKind::Face, 100..200), 4);
    assert_eq!(count(&drilled, "test/mark", OwnerKind::Face, 100..200), 0);
    // The bar's long edges survive, cut short; its ends and corners do not.
    assert_eq!(count(&drilled, "test/colour", OwnerKind::Edge, 100..200), 4);
    assert_eq!(
        count(&drilled, "test/colour", OwnerKind::Vertex, 100..200),
        0
    );

    // The groups come across with the plate's members only.
    let groups: Vec<_> = drilled.groups().collect();
    assert_eq!(groups.len(), 2);
    assert_eq!(drilled.group(groups[0]).kind, GroupKind::Face);
    assert_eq!(drilled.group(groups[0]).members.len(), 6);
    let members = &drilled.group(groups[1]).members;
    assert_eq!(members.len(), 2);
    let colour = drilled.find_attribute_def("test/colour").unwrap();
    let EntityRef::Face(new_top) = members[0] else {
        panic!("the first member is the top face");
    };
    assert_eq!(tags(&drilled, new_top, colour), [top_colour]);
    assert_eq!(drilled.face(new_top).loops.len(), 2);
    assert!(matches!(members[1], EntityRef::Edge(_)));
    assert_eq!(drilled.attributes_of(groups[1]).len(), 1);
    assert_eq!(drilled.groups_of(new_top), &[groups[0], groups[1]]);

    // The bar minus the plate is two lumps: each side face of the bar is
    // split in two, so colours go to both halves, marks go (the bar is now
    // the first body, so this is the split) and notes stay on one half.
    let ends = subtract(&bar, &plate).unwrap();
    assert!(check(&ends).is_empty());
    assert_eq!(ends.census().faces, 12);
    assert_eq!(count(&ends, "test/colour", OwnerKind::Face, 100..200), 10);
    assert_eq!(count(&ends, "test/note", OwnerKind::Face, 100..200), 6);
    assert_eq!(count(&ends, "test/mark", OwnerKind::Face, 100..200), 2);
    // The plate's top and bottom each give one cap, whole.
    assert_eq!(count(&ends, "test/colour", OwnerKind::Face, 1..100), 2);
    assert_eq!(count(&ends, "test/mark", OwnerKind::Face, 1..100), 0);
    assert_eq!(count(&ends, "test/colour", OwnerKind::Body, 99..100), 1);

    // Uniting and intersecting keep every face's colour.
    for result in [
        unite(&plate, &bar).unwrap(),
        intersect(&plate, &bar).unwrap(),
    ] {
        assert!(check(&result).is_empty());
        let colour = result.find_attribute_def("test/colour").unwrap();
        for face in result.faces() {
            assert_eq!(tags(&result, face, colour).len(), 1);
        }
    }
}

#[test]
fn a_definition_that_clashes_is_left_behind_and_plain_bodies_gain_nothing() {
    let mut plate = block(&Frame::at(Vec3::ZERO), 4.0, 4.0, 1.0).unwrap();
    let drill = cylinder(&Frame::at(Vec3::new(0.0, 0.0, -1.0)), 0.5, 3.0).unwrap();
    let plain = subtract(&plate, &drill).unwrap();
    assert_eq!(plain.attribute_defs().count(), 0);
    assert_eq!(plain.attributes().count(), 0);

    let mut drill = drill;
    let here = tag_def(&mut plate, "test/tag", 1);
    let there = AttributeDef::new("test/tag", 6, &[OwnerKind::Face], vec![FieldKind::Int]);
    let there = drill.add_attribute_def(there).unwrap();
    for face in plate.faces().collect::<Vec<_>>() {
        plate.add_attribute(here, face, tag(1)).unwrap();
    }
    for face in drill.faces().collect::<Vec<_>>() {
        drill.add_attribute(there, face, tag(2)).unwrap();
    }
    let drilled = subtract(&plate, &drill).unwrap();
    assert!(check(&drilled).is_empty());
    assert_eq!(drilled.census().faces, 7);
    assert_eq!(painted(&drilled, "test/tag"), [(OwnerKind::Face, 1); 6]);
}
