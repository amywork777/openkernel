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
        openkernel_topo::compare(body, copy).unwrap();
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
fn multiple_parts_with_local_ids_and_over_twenty_entries() {
    assert!(matches!(
        write_text(&[], &Default::default()),
        Err(XtError::Unsupported(_))
    ));
    let sphere = &read_text(SPHERE).unwrap()[0];
    let block = &read_text(include_str!("corpus/block.x_t")).unwrap()[0];
    let expected: Vec<_> = (0..23)
        .map(|i| if i % 2 == 0 { sphere } else { block })
        .collect();
    let file = write_text(&expected, &Default::default()).unwrap();
    let got = read_text(&file).unwrap();
    assert_eq!(got.len(), 23);
    for (a, b) in expected.iter().zip(&got) {
        openkernel_topo::compare(a, b).unwrap();
    }
    let bad = file
        .replace('\n', "")
        .replace("74 23 1 23 0 2 ", "74 23 1 23 0 1 ");
    assert!(read_text(&bad).is_err());
}

#[test]
fn generated_solids_round_trip_in_world_and_oblique_frames() {
    use openkernel_math::{Frame, Vec3};
    use openkernel_model::{block, cylinder, sphere};
    let oblique = Frame::from_z(Vec3::new(-2.5, 3., 1.25), Vec3::new(2., -3., 1.)).unwrap();
    for frame in [Frame::world(), oblique] {
        for body in [
            sphere(&frame, 1.25).unwrap(),
            cylinder(&frame, 0.5, 2.).unwrap(),
            block(&frame, 1., 2., 3.).unwrap(),
        ] {
            let file = write_text(&[&body], &WriteOptions::default())
                .unwrap_or_else(|err| panic!("{frame:?} {:?} {err}", body.census()));
            let restored = read_text(&file).unwrap();
            let copy = &restored[0];
            openkernel_topo::compare(&body, copy).unwrap();
            assert_eq!(body.census(), copy.census());
            assert_eq!(ids(&body), ids(copy));
            for f in body.faces() {
                let g = copy
                    .faces()
                    .find(|&g| copy.face(g).node_id == body.face(f).node_id)
                    .unwrap();
                assert_eq!(body.face_normal(f, 0.4, 0.2), copy.face_normal(g, 0.4, 0.2));
            }
            for e in body.edges() {
                let other = copy
                    .edges()
                    .find(|&other| copy.edge(other).node_id == body.edge(e).node_id)
                    .unwrap();
                let ends = |b: &Body, edge| b.edge_ends(edge).map(|v| v.map(|id| b.position(id)));
                assert_eq!(ends(&body, e), ends(copy, other));
            }
        }
    }
}

#[test]
fn reject_geometry_that_disagrees_with_the_topology() {
    // Increase the wall radius while leaving both trim circles alone.
    let cylinder = include_str!("corpus/cylinder.x_t").replace("0 0 1 2 1 0 0", "0 0 1 3 1 0 0");
    assert!(
        matches!(read_text(&cylinder),Err(XtError::InvalidBody(faults)) if faults.iter().any(|f|f.code==openkernel_topo::FaultCode::EdgeOffSurface))
    );
    let mut bodies = read_text(include_str!("corpus/block.x_t")).unwrap();
    let body = &mut bodies[0];
    let corner = body.points().next().unwrap();
    body.set_point_position(corner, openkernel_math::Vec3::new(0.3, 0.4, 0.5));
    assert!(
        matches!(write_text(&[body],&WriteOptions::default()), Err(XtError::InvalidBody(faults)) if faults.iter().any(|f| f.code==openkernel_topo::FaultCode::VertexOffCurve))
    );
}

#[test]
fn cone_parameterization_and_outward_mantle() {
    use openkernel_math::Vec3;
    let file = include_str!("corpus/frustum.x_t");
    let bodies = read_text(file).unwrap();
    let b = &bodies[0];
    let f = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
    // The file's axis points down, away from the apex, so longitude
    // runs clockwise seen from above and the natural normal is outward.
    assert_eq!(b.face_orientation(f), Some(Sense::Positive));
    for u in [0., 1.5, 4.] {
        let expected = Vec3::new(0.8 * f64::cos(u), -0.8 * f64::sin(u), 0.6);
        assert!(b.face_normal(f, u, -2.).unwrap().distance(expected) < 1e-14);
    }
    openkernel_topo::compare(
        b,
        &read_text(&write_text(&[b], &Default::default()).unwrap()).unwrap()[0],
    )
    .unwrap();
}
#[test]
fn torus_and_ellipse() {
    let ellipses = include_str!("corpus/cylinder.x_t").replace(
        "31 22 17 0 20 23 0 0 +0 0 0 0 0 1 1 0 0 2",
        "32 22 17 0 20 23 0 0 0 0 0 +0 0 1 1 0 0 2 2",
    );
    for file in [include_str!("corpus/torus.x_t"), &ellipses] {
        let b = &read_text(file).unwrap()[0];
        openkernel_topo::compare(
            b,
            &read_text(&write_text(&[b], &Default::default()).unwrap()).unwrap()[0],
        )
        .unwrap();
    }
}

#[test]
fn ignore_obsolete_body_state_and_key() {
    let keyed = SPHERE
        .replace("0 0 0 0 1e3 1e-8 0 0 0 1 0", "0 0 0 45 1e3 1e-8 0 0 0 4 0")
        .replace(" 0 0 0 0 1 0\n", " 0 0 0 0 102 6 45 opaque1 0\n");
    let body = read_text(&keyed).unwrap().remove(0);
    openkernel_topo::compare(&body, &read_text(SPHERE).unwrap()[0]).unwrap();
    assert!(!openkernel_xt::rewrite_text(&keyed)
        .unwrap()
        .contains("opaque"));
    assert!(read_text(&keyed.replace("45 1e3", "7 1e3")).is_err());
}
