//! `compare` matches bodies by node-id, ignores where rings start, and
//! reports the first real difference.

use openkernel_geom::{Line, Sphere};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, cylinder, sphere};
use openkernel_topo::{compare, compare_with, Body, BodyKind, EdgeId, NodeId, Sense};

fn tilted() -> Frame {
    Frame::from_z(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0)).unwrap()
}

#[test]
fn equal_bodies_compare_equal() {
    let frame = tilted();
    let build: [fn(&Frame) -> Body; 3] = [
        |f| sphere(f, 2.0).unwrap(),
        |f| cylinder(f, 1.5, 4.0).unwrap(),
        |f| block(f, 2.0, 3.0, 4.0).unwrap(),
    ];
    for make in build {
        let body = make(&frame);
        assert_eq!(compare(&body, &body.clone()), Ok(()));
        // Building is deterministic, so a second build has the same node-ids.
        assert_eq!(compare_with(&body, &make(&frame), 0.0), Ok(()));
    }
}

#[test]
fn different_shapes_differ() {
    let w = Frame::world();
    let d = compare(&sphere(&w, 1.0).unwrap(), &sphere(&w, 1.5).unwrap()).unwrap_err();
    assert_eq!(d.class, "surface");
    let d = compare(
        &block(&w, 1.0, 1.0, 1.0).unwrap(),
        &block(&w, 1.0, 1.0, 2.0).unwrap(),
    )
    .unwrap_err();
    assert_eq!(d.class, "point");
    let d = compare(&sphere(&w, 1.0).unwrap(), &cylinder(&w, 1.0, 1.0).unwrap()).unwrap_err();
    assert_eq!(
        d.class, "shell",
        "the first class in which the two differ: {d}"
    );
}

#[test]
fn real_numbers_match_within_the_tolerance() {
    let body = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let mut nudged = body.clone();
    let vertex = nudged.vertices().next().unwrap();
    let point = nudged.vertex(vertex).point;
    nudged.set_point_position(point, nudged.position(vertex) + Vec3::new(1e-10, 0.0, 0.0));
    assert_eq!(compare(&body, &nudged), Ok(()));
    let d = compare_with(&body, &nudged, 0.0).unwrap_err();
    assert_eq!((d.class, d.node_id), ("point", nudged.node_id(point)));
    nudged.set_point_position(point, nudged.position(vertex) + Vec3::new(1e-6, 0.0, 0.0));
    assert!(compare(&body, &nudged).is_err());
}

#[test]
fn topology_and_senses_must_match_exactly() {
    let body = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let face = body.faces().next().unwrap();

    let mut flipped = body.clone();
    flipped.set_face_surface(face, body.face(face).surface, Sense::Negative);
    let d = compare(&body, &flipped).unwrap_err();
    assert_eq!((d.class, d.node_id), ("face", body.node_id(face)));

    let mut renumbered = body.clone();
    renumbered.set_node_id(face, NodeId::new(999).unwrap());
    assert_eq!(compare(&body, &renumbered).unwrap_err().class, "shell");

    let mut other_kind = body.clone();
    other_kind.set_kind(BodyKind::General);
    assert_eq!(compare(&body, &other_kind).unwrap_err().class, "body");

    let mut tolerant = body.clone();
    let edge = tolerant.edges().next().unwrap();
    tolerant.set_edge_tolerance(edge, Some(1e-5)).unwrap();
    assert_eq!(compare(&body, &tolerant).unwrap_err().class, "edge");

    let mut coarse = body.clone();
    coarse.set_resolution(1000.0, 1e-6).unwrap();
    assert_eq!(compare(&body, &coarse).unwrap_err().class, "body");

    let mut extra = body.clone();
    extra.add_surface(
        Sphere::new(Vec3::ZERO, 1.0, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    let d = compare(&body, &extra).unwrap_err();
    assert_eq!(d.class, "surface");
    assert!(d.detail.contains("only in the second"));
}

/// A triangle face on a general body, its loop starting at the given corner.
fn triangle(first: usize) -> Body {
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
    let mut body = Body::new(BodyKind::General);
    let shell = body.add_shell(body.exterior());
    let vertices: Vec<_> = corners
        .iter()
        .map(|&p| {
            let point = body.add_point(p);
            body.add_vertex(point)
        })
        .collect();
    let edges: Vec<EdgeId> = (0..3)
        .map(|i| {
            let j = (i + 1) % 3;
            let line = body.add_curve(
                Line::through(corners[i], corners[j]).unwrap(),
                Sense::Positive,
            );
            body.add_edge(Some([vertices[i], vertices[j]]), Some(line))
        })
        .collect();
    let face = body.add_face(None, Sense::Positive, shell, shell);
    let uses: Vec<(EdgeId, Sense)> = (0..3)
        .map(|i| (edges[(first + i) % 3], Sense::Positive))
        .collect();
    body.add_loop(face, &uses).unwrap();
    body
}

#[test]
fn where_a_ring_starts_does_not_matter() {
    assert_eq!(compare(&triangle(0), &triangle(1)), Ok(()));
    assert_eq!(compare(&triangle(2), &triangle(0)), Ok(()));
}

#[test]
fn the_order_round_a_ring_does_matter() {
    let forwards = triangle(0);
    // The same edges, used in the opposite order: not a rotation of the ring.
    let mut backwards = Body::new(BodyKind::General);
    let shell = backwards.add_shell(backwards.exterior());
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
    let vertices: Vec<_> = corners
        .iter()
        .map(|&p| {
            let point = backwards.add_point(p);
            backwards.add_vertex(point)
        })
        .collect();
    let edges: Vec<EdgeId> = (0..3)
        .map(|i| {
            let j = (i + 1) % 3;
            let line = backwards.add_curve(
                Line::through(corners[i], corners[j]).unwrap(),
                Sense::Positive,
            );
            backwards.add_edge(Some([vertices[i], vertices[j]]), Some(line))
        })
        .collect();
    let face = backwards.add_face(None, Sense::Positive, shell, shell);
    backwards
        .add_loop(
            face,
            &[
                (edges[2], Sense::Positive),
                (edges[1], Sense::Positive),
                (edges[0], Sense::Positive),
            ],
        )
        .unwrap();
    assert_eq!(compare(&forwards, &backwards).unwrap_err().class, "loop");
}
