//! Euler operators build valid topology step by step, and each inverse
//! undoes its operator exactly.

use openkernel_geom::{Circle, Line, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, sphere};
use openkernel_topo::{
    check, compare, Body, Census, EdgeId, EulerError, FaceId, FinId, Sense, VertexId,
};

/// The fin of an edge with the given sense.
fn fin_of(body: &Body, edge: EdgeId, sense: Sense) -> FinId {
    *body
        .edge(edge)
        .fins
        .iter()
        .find(|&&f| body.fin(f).sense == sense)
        .unwrap()
}

/// A unit cube built from one vertex with Euler operators only, without geometry.
fn euler_cube() -> (Body, FaceId) {
    let corner = |i: usize| {
        let ring = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)][i % 4];
        Vec3::new(ring.0, ring.1, (i / 4) as f64)
    };
    let (mut body, _, top) = Body::minimal_solid(corner(0));
    let loop_id = body.face(top).loops[0];
    // Three spurs round the base, then close it: the base face splits off.
    let (e01, _) = body.make_edge_vertex(loop_id, None, corner(1)).unwrap();
    let (e12, _) = body
        .make_edge_vertex(
            loop_id,
            Some(fin_of(&body, e01, Sense::Positive)),
            corner(2),
        )
        .unwrap();
    let (e23, _) = body
        .make_edge_vertex(
            loop_id,
            Some(fin_of(&body, e12, Sense::Positive)),
            corner(3),
        )
        .unwrap();
    let (e30, _) = body
        .make_edge_face(
            fin_of(&body, e23, Sense::Positive),
            fin_of(&body, e01, Sense::Negative),
        )
        .unwrap();
    // A spur up from each base corner.
    let base = [e30, e01, e12, e23];
    let spurs: Vec<EdgeId> = (0..4)
        .map(|i| {
            body.make_edge_vertex(
                loop_id,
                Some(fin_of(&body, base[i], Sense::Positive)),
                corner(4 + i),
            )
            .unwrap()
            .0
        })
        .collect();
    // Join the tips in turn. Each join splits a side face off the top.
    let mut leads_to_tip = fin_of(&body, spurs[0], Sense::Positive);
    for i in 1..=4 {
        let next_tip = fin_of(&body, spurs[i % 4], Sense::Positive);
        let (rim, _) = body.make_edge_face(leads_to_tip, next_tip).unwrap();
        leads_to_tip = fin_of(&body, rim, Sense::Positive);
    }
    (body, top)
}

/// Gives every edge a line and every face a plane, from the vertex positions.
fn attach_flat_geometry(body: &mut Body) {
    for edge in body.edges().collect::<Vec<_>>() {
        let [start, end] = body.edge(edge).ends.unwrap();
        let line = Line::through(body.position(start), body.position(end)).unwrap();
        let curve = body.add_curve(line, Sense::Positive);
        body.set_edge_curve(edge, Some(curve));
    }
    for face in body.faces().collect::<Vec<_>>() {
        let corners: Vec<Vec3> = body
            .loop_(body.face(face).loops[0])
            .fins()
            .iter()
            .map(|&f| body.position(body.fin_vertex(f).unwrap()))
            .collect();
        // Newell's method: the normal about which the loop runs anticlockwise.
        let n = corners.len();
        let normal = (0..n)
            .fold(Vec3::ZERO, |sum, i| {
                sum + corners[i].cross(corners[(i + 1) % n])
            })
            .normalized()
            .unwrap();
        let x_axis = (corners[1] - corners[0]).normalized().unwrap();
        let plane = body.add_surface(
            Plane::new(corners[0], normal, x_axis).unwrap(),
            Sense::Positive,
        );
        body.set_face_surface(face, Some(plane), Sense::Positive);
    }
}

#[test]
fn a_cube_grows_from_one_vertex() {
    let (mut body, top) = euler_cube();
    assert_eq!(
        body.census(),
        Census {
            regions: 2,
            shells: 2,
            faces: 6,
            loops: 6,
            fins: 24,
            edges: 12,
            vertices: 8,
            points: 8,
            ..Census::default()
        }
    );
    // The face the cube grew from ends up as the top, at z = 1.
    let top_ring = body.loop_(body.face(top).loops[0]).fins().to_vec();
    assert!(top_ring
        .iter()
        .all(|&f| body.position(body.fin_vertex(f).unwrap()).z == 1.0));
    attach_flat_geometry(&mut body);
    assert_eq!(
        check(&body),
        [],
        "the result is a valid solid, outward normals included"
    );
    // It is the same shape as the block primitive: centre of every face is 0.5 from the middle.
    for face in body.faces() {
        let normal = body.face_normal(face, 0.0, 0.0).unwrap();
        let corner = body.position(
            body.fin_vertex(body.loop_(body.face(face).loops[0]).fins()[0])
                .unwrap(),
        );
        assert!(((corner - Vec3::new(0.5, 0.5, 0.5)).dot(normal) - 0.5).abs() < 1e-15);
    }
}

#[test]
fn every_step_of_the_cube_keeps_references_consistent() {
    // Without geometry the body is not a valid solid, but its references
    // and loops must be sound after every operator. A general body has no
    // geometry or manifold requirements, so the checker tests exactly that.
    let (mut body, _) = euler_cube();
    body.set_kind(openkernel_topo::BodyKind::General);
    assert_eq!(check(&body), []);
}

#[test]
fn kill_edge_vertex_undoes_make_edge_vertex() {
    let (mut body, _, face) = Body::minimal_solid(Vec3::ZERO);
    let loop_id = body.face(face).loops[0];
    let before = body.clone();
    let (first, _) = body.make_edge_vertex(loop_id, None, Vec3::X).unwrap();
    let one_spur = body.clone();
    let (second, tip) = body
        .make_edge_vertex(
            loop_id,
            Some(fin_of(&body, first, Sense::Positive)),
            Vec3::Y,
        )
        .unwrap();
    assert_eq!(body.edge(second).ends.unwrap()[1], tip);
    let two_spurs = body.clone();
    let (third, _) = body
        .make_edge_vertex(
            loop_id,
            Some(fin_of(&body, second, Sense::Positive)),
            Vec3::Z,
        )
        .unwrap();
    assert_eq!(body.loop_(loop_id).fins().len(), 6);
    // The middle edge of a chain of three has a neighbour at both ends.
    assert_eq!(body.kill_edge_vertex(second), Err(EulerError::NotASpur));
    body.kill_edge_vertex(third).unwrap();
    assert_eq!(compare(&body, &two_spurs), Ok(()));
    body.kill_edge_vertex(second).unwrap();
    assert_eq!(compare(&body, &one_spur), Ok(()));
    body.kill_edge_vertex(first).unwrap();
    assert_eq!(compare(&body, &before), Ok(()));
    assert!(body.loop_(loop_id).isolated_vertex().is_some());
}

#[test]
fn make_edge_vertex_checks_its_arguments() {
    let (mut body, _, face) = Body::minimal_solid(Vec3::ZERO);
    let loop_id = body.face(face).loops[0];
    let (edge, _) = body.make_edge_vertex(loop_id, None, Vec3::X).unwrap();
    let before = body.clone();
    assert_eq!(
        body.make_edge_vertex(loop_id, None, Vec3::Y),
        Err(EulerError::NotAnIsolatedLoop)
    );
    let fin = fin_of(&body, edge, Sense::Positive);
    let isolated = {
        let point = body.add_point(Vec3::Z);
        let vertex = body.add_vertex(point);
        body.add_vertex_loop(face, vertex)
    };
    assert_eq!(
        body.make_edge_vertex(isolated, Some(fin), Vec3::Y),
        Err(EulerError::IsolatedLoopHasNoFins)
    );
    assert_eq!(
        body.census().edges,
        before.census().edges,
        "refused operators change nothing"
    );
}

#[test]
fn kill_edge_face_undoes_make_edge_face() {
    let mut body = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let before = body.clone();
    let face = body.faces().next().unwrap();
    let ring = body.loop_(body.face(face).loops[0]).fins().to_vec();
    // A diagonal across a square face.
    let (diagonal, new_face) = body.make_edge_face(ring[0], ring[2]).unwrap();
    assert_eq!(body.census().faces, 7);
    assert_eq!(body.loop_(body.face(face).loops[0]).fins().len(), 3);
    assert_eq!(body.loop_(body.face(new_face).loops[0]).fins().len(), 3);
    assert_eq!(
        body.face(new_face).surface,
        body.face(face).surface,
        "the halves share the surface"
    );
    let [start, end] = body.edge(diagonal).ends.unwrap();
    let line = Line::through(body.position(start), body.position(end)).unwrap();
    let curve = body.add_curve(line, Sense::Positive);
    body.set_edge_curve(diagonal, Some(curve));
    assert_eq!(
        check(&body),
        [],
        "a block with one face cut in two is still a valid solid"
    );

    assert_eq!(body.kill_edge_face(diagonal), Ok(face));
    assert_eq!(compare(&body, &before), Ok(()));
    // An edge of the block separates two faces that are not coplanar, but
    // topologically it can still be removed.
    let edge = body.edges().next().unwrap();
    body.kill_edge_face(edge).unwrap();
    assert_eq!((body.census().faces, body.census().edges), (5, 11));
}

#[test]
fn make_edge_face_with_one_fin_makes_a_closed_edge() {
    let mut body = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let face = body.faces().next().unwrap();
    let fin = body.loop_(body.face(face).loops[0]).fins()[0];
    let (edge, new_face) = body.make_edge_face(fin, fin).unwrap();
    let vertex = body.fin_vertex(fin).unwrap();
    assert_eq!(body.edge(edge).ends, Some([vertex, vertex]));
    assert_eq!(body.loop_(body.face(new_face).loops[0]).fins().len(), 1);
    assert_eq!(body.loop_(body.face(face).loops[0]).fins().len(), 5);
    body.kill_edge_face(edge).unwrap();
    assert_eq!(
        body.census(),
        block(&Frame::world(), 1.0, 1.0, 1.0).unwrap().census()
    );
}

#[test]
fn split_edge_and_join_edges_are_inverses() {
    let mut body = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let before = body.clone();
    let edge = body.edges().next().unwrap();
    let [start, end] = body.edge(edge).ends.unwrap();
    let middle = (body.position(start) + body.position(end)) * 0.5;
    let (vertex, second) = body.split_edge(edge, middle);
    let second = second.unwrap();
    assert_eq!(body.edge(edge).ends, Some([start, vertex]));
    assert_eq!(body.edge(second).ends, Some([vertex, end]));
    assert_eq!(
        body.edge(second).curve,
        body.edge(edge).curve,
        "both halves lie on the one curve"
    );
    assert_eq!(
        (
            body.census().edges,
            body.census().vertices,
            body.census().fins
        ),
        (13, 9, 26)
    );
    assert_eq!(
        check(&body),
        [],
        "a block with a split edge is still a valid solid"
    );

    let corner: VertexId = start;
    assert_eq!(
        body.join_edges(corner),
        Err(EulerError::NotMergeable),
        "three edges meet at a corner"
    );
    body.join_edges(vertex).unwrap();
    assert_eq!(compare(&body, &before), Ok(()));
}

#[test]
fn a_sphere_splits_into_hemispheres_and_back() {
    let mut body = sphere(&Frame::world(), 1.0).unwrap();
    let before = body.clone();
    let face = body.faces().next().unwrap();
    let (equator, south) = body.make_ring_edge_face(face);
    assert_eq!(body.edge(equator).ends, None);
    // Anticlockwise about +z keeps the northern hemisphere on the left, seen from outside.
    let circle = body.add_curve(
        Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0).unwrap(),
        Sense::Positive,
    );
    body.set_edge_curve(equator, Some(circle));
    assert_eq!(check(&body), []);
    assert_eq!(
        body.census(),
        Census {
            regions: 2,
            shells: 2,
            faces: 2,
            loops: 2,
            fins: 2,
            edges: 1,
            curves: 1,
            surfaces: 1,
            ..Census::default()
        }
    );
    assert_eq!(body.face(south).surface, body.face(face).surface);

    // A vertex on the equator turns the ring edge into a closed edge.
    let (vertex, none) = body.split_edge(equator, Vec3::X);
    assert_eq!(none, None);
    assert_eq!(body.edge(equator).ends, Some([vertex, vertex]));
    assert_eq!(check(&body), []);
    body.join_edges(vertex).unwrap();
    assert_eq!(body.edge(equator).ends, None);

    assert_eq!(body.kill_edge_face(equator), Ok(face));
    assert_eq!(compare(&body, &before), Ok(()));
}

#[test]
fn loops_of_one_face_join_and_part() {
    // A square face with a square hole: two loops on one face of a sheet.
    let mut body = Body::new(openkernel_topo::BodyKind::General);
    let shell = body.add_shell(body.exterior());
    let face = body.add_face(None, Sense::Positive, shell, shell);
    let ring = |body: &mut Body, corners: [Vec3; 4]| {
        let vertices: Vec<VertexId> = corners
            .iter()
            .map(|&p| {
                let point = body.add_point(p);
                body.add_vertex(point)
            })
            .collect();
        let uses: Vec<(EdgeId, Sense)> = (0..4)
            .map(|i| {
                (
                    body.add_edge(Some([vertices[i], vertices[(i + 1) % 4]]), None),
                    Sense::Positive,
                )
            })
            .collect();
        body.add_loop(face, &uses).unwrap()
    };
    let outer = ring(
        &mut body,
        [
            Vec3::ZERO,
            Vec3::X * 3.0,
            Vec3::new(3.0, 3.0, 0.0),
            Vec3::Y * 3.0,
        ],
    );
    let hole = ring(
        &mut body,
        [
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
            Vec3::new(2.0, 2.0, 0.0),
            Vec3::new(2.0, 1.0, 0.0),
        ],
    );
    assert_eq!(check(&body), []);
    let (from, to) = (body.loop_(outer).fins()[3], body.loop_(hole).fins()[3]);

    let bridge = body.make_edge_kill_loop(from, to).unwrap();
    assert_eq!(body.face(face).loops, [outer]);
    assert_eq!(body.loop_(outer).fins().len(), 10);
    assert_eq!(check(&body), []);
    assert_eq!(
        body.make_edge_kill_loop(from, to),
        Err(EulerError::NotTwoLoopsOfOneFace)
    );

    let parted = body.kill_edge_make_loop(bridge).unwrap();
    assert_eq!(body.face(face).loops.len(), 2);
    assert_eq!(
        (
            body.loop_(outer).fins().len(),
            body.loop_(parted).fins().len()
        ),
        (4, 4)
    );
    assert_eq!(check(&body), []);
    assert_eq!((body.census().edges, body.census().fins), (8, 8));

    // An isolated vertex joins the same way, and parts again as an isolated loop.
    let point = body.add_point(Vec3::new(0.5, 0.5, 0.0));
    let vertex = body.add_vertex(point);
    let isolated = body.add_vertex_loop(face, vertex);
    let spur = body.make_edge_kill_isolated_loop(from, isolated).unwrap();
    assert_eq!(body.loop_(outer).fins().len(), 6);
    assert_eq!(check(&body), []);
    let again = body.kill_edge_make_loop(spur).unwrap();
    assert_eq!(body.loop_(again).isolated_vertex(), Some(vertex));
    assert_eq!(check(&body), []);
}
