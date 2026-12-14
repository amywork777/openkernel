//! The checker accepts valid bodies of every kind and names what is wrong
//! with broken ones.

use openkernel_geom::{Circle, Cylinder, Line, Plane, Sphere, Torus};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, cylinder, sphere};
use openkernel_topo::{
    check, Body, BodyKind, EdgeId, EntityRef, FaultCode, Sense, ShellId, VertexId,
};
use std::collections::BTreeSet;

fn codes(body: &Body) -> BTreeSet<FaultCode> {
    check(body).into_iter().map(|fault| fault.code).collect()
}

fn unit_block() -> Body {
    block(&Frame::world(), 1.0, 1.0, 1.0).unwrap()
}

/// Vertices at the given points, joined in a ring by straight edges.
fn polygon(body: &mut Body, corners: &[Vec3]) -> (Vec<VertexId>, Vec<EdgeId>) {
    let vertices: Vec<VertexId> = corners
        .iter()
        .map(|&p| {
            let point = body.add_point(p);
            body.add_vertex(point)
        })
        .collect();
    let edges = (0..corners.len())
        .map(|i| {
            let j = (i + 1) % corners.len();
            let line = body.add_curve(
                Line::through(corners[i], corners[j]).unwrap(),
                Sense::Positive,
            );
            body.add_edge(Some([vertices[i], vertices[j]]), Some(line))
        })
        .collect();
    (vertices, edges)
}

const SQUARE: [Vec3; 4] = [
    Vec3::new(0.0, 0.0, 0.0),
    Vec3::new(1.0, 0.0, 0.0),
    Vec3::new(1.0, 1.0, 0.0),
    Vec3::new(0.0, 1.0, 0.0),
];

/// A square face in the z = 0 plane whose two sides both face the exterior.
fn square_sheet() -> (Body, ShellId, Vec<EdgeId>) {
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let (_, edges) = polygon(&mut body, &SQUARE);
    let plane = body.add_surface(
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    let face = body.add_face(Some(plane), Sense::Positive, shell, shell);
    let uses: Vec<(EdgeId, Sense)> = edges.iter().map(|&e| (e, Sense::Positive)).collect();
    body.add_loop(face, &uses).unwrap();
    (body, shell, edges)
}

#[test]
fn valid_bodies_of_every_kind_pass() {
    let (sheet, _, _) = square_sheet();
    assert_eq!(check(&sheet), []);

    let mut wire = Body::new(BodyKind::Wire);
    let shell = wire.add_shell(wire.exterior());
    let (_, edges) = polygon(&mut wire, &SQUARE);
    for edge in edges {
        wire.add_wire_edge(shell, edge);
    }
    assert_eq!(check(&wire), []);

    let mut acorn = Body::new(BodyKind::Wire);
    let shell = acorn.add_shell(acorn.exterior());
    let point = acorn.add_point(Vec3::new(1.0, 2.0, 3.0));
    let vertex = acorn.add_vertex(point);
    acorn.set_acorn_vertex(shell, Some(vertex));
    assert_eq!(check(&acorn), []);

    // A general body may mix dimensions: a sheet with a dangling wire edge.
    let (mut general, shell, _) = square_sheet();
    general.set_kind(BodyKind::General);
    let (_, spur) = polygon(
        &mut general,
        &[Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 2.0)],
    );
    general.add_wire_edge(shell, spur[0]);
    // polygon() closes the ring, so its second edge runs back; make it a wire edge too.
    general.add_wire_edge(shell, spur[1]);
    assert_eq!(check(&general), []);
}

#[test]
fn a_sphere_with_an_isolated_vertex_loop_is_valid() {
    let mut body = sphere(&Frame::world(), 1.0).unwrap();
    let face = body.faces().next().unwrap();
    let point = body.add_point(Vec3::new(0.0, 0.0, 1.0));
    let vertex = body.add_vertex(point);
    let loop_id = body.add_vertex_loop(face, vertex);
    assert_eq!(body.loop_(loop_id).isolated_vertex(), Some(vertex));
    assert_eq!(check(&body), []);
}

#[test]
fn duplicate_node_ids_are_reported() {
    let mut body = unit_block();
    let faces: Vec<_> = body.faces().collect();
    let taken = body.node_id(faces[0]).unwrap();
    body.set_node_id(faces[1], taken);
    let faults = check(&body);
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].code, FaultCode::DuplicateNodeId);
    assert_eq!(faults[0].entity, Some(EntityRef::Face(faces[1])));
}

#[test]
fn a_solid_exterior_is_reported() {
    let mut body = unit_block();
    body.set_region_solid(body.exterior(), true);
    assert_eq!(
        codes(&body),
        BTreeSet::from([FaultCode::ExteriorRegionSolid, FaultCode::WrongFaceSides])
    );
}

#[test]
fn a_solid_body_needs_solid_behind_every_face() {
    let mut body = unit_block();
    let solid_region = body.regions().nth(1).unwrap();
    body.set_region_solid(solid_region, false);
    assert_eq!(
        codes(&body),
        BTreeSet::from([FaultCode::WrongRegions, FaultCode::WrongFaceSides])
    );
    // The same topology is no better as a sheet body: it would be a closed
    // sheet, which is fine, so only the kind was wrong.
    body.set_kind(BodyKind::Sheet);
    assert_eq!(check(&body), []);
}

#[test]
fn a_face_without_a_surface_is_reported() {
    let mut body = unit_block();
    let face = body.faces().next().unwrap();
    body.set_face_surface(face, None, Sense::Positive);
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::MissingGeometry]));
}

#[test]
fn a_face_turned_inside_out_is_reported() {
    let mut body = unit_block();
    let face = body.faces().next().unwrap();
    let surface = body.face(face).surface;
    body.set_face_surface(face, surface, Sense::Negative);
    let faults = check(&body);
    assert_eq!(faults.len(), 1);
    assert_eq!(
        (faults[0].code, faults[0].entity),
        (FaultCode::LoopOrientation, Some(EntityRef::Face(face)))
    );
}

#[test]
fn a_surface_of_the_opposite_sense_cancels_a_flipped_face() {
    // The face normal follows the natural normal when face and surface senses agree.
    let mut body = unit_block();
    let face = body.faces().next().unwrap();
    let old = body.surface(body.face(face).surface.unwrap()).clone();
    let reversed = body.add_surface(old.def, Sense::Negative);
    body.set_face_surface(face, Some(reversed), Sense::Negative);
    assert_eq!(body.face_orientation(face), Some(Sense::Positive));
    assert_eq!(check(&body), []);
    body.set_face_surface(face, Some(reversed), Sense::Positive);
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::LoopOrientation]));
}

#[test]
fn a_moved_vertex_is_off_its_curves_and_drags_edges_off_their_faces() {
    let mut body = unit_block();
    let vertex = body.vertices().next().unwrap();
    let point = body.vertex(vertex).point;
    let moved = body.position(vertex) + Vec3::new(1e-3, 2e-3, 3e-3);
    body.set_point_position(point, moved);
    let faults = check(&body);
    let off_curve: Vec<_> = faults
        .iter()
        .filter(|f| f.code == FaultCode::VertexOffCurve)
        .collect();
    assert_eq!(off_curve.len(), 3, "one per edge at the corner");
    assert!(off_curve
        .iter()
        .all(|f| f.entity == Some(EntityRef::Vertex(vertex))));
    // A move within the resolution is not a fault.
    body.set_point_position(
        point,
        moved - Vec3::new(1e-3, 2e-3, 3e-3) + Vec3::new(3e-9, 0.0, 0.0),
    );
    assert_eq!(check(&body), []);
}

#[test]
fn an_edge_on_the_wrong_curve_leaves_its_faces() {
    let mut body = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let edge = body.edges().next().unwrap();
    // A circle of the wrong radius in the right plane: on the cap, off the side.
    let wrong = body.add_curve(
        Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.25).unwrap(),
        Sense::Positive,
    );
    body.set_edge_curve(edge, Some(wrong));
    let faults = check(&body);
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert_eq!(
        (faults[0].code, faults[0].entity),
        (FaultCode::EdgeOffSurface, Some(EntityRef::Edge(edge)))
    );
}

#[test]
fn a_reversed_ring_edge_curve_turns_its_loops_round() {
    let mut body = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let edge = body.edges().next().unwrap();
    let old = body.curve(body.edge(edge).curve.unwrap()).clone();
    let reversed = body.add_curve(old.def, Sense::Negative);
    body.set_edge_curve(edge, Some(reversed));
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::LoopOrientation]));
}

#[test]
fn geometry_outside_the_size_box_or_malformed_is_reported() {
    let mut body = unit_block();
    let vertex = body.vertices().next().unwrap();
    body.set_point_position(body.vertex(vertex).point, Vec3::new(600.0, 0.0, 0.0));
    assert!(codes(&body).contains(&FaultCode::OutsideSizeBox));

    let mut body = unit_block();
    let mut circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0).unwrap();
    circle.radius = -1.0;
    let curve = body.add_curve(circle, Sense::Positive);
    let faults = check(&body);
    assert_eq!(faults.len(), 1);
    assert_eq!(
        (faults[0].code, faults[0].entity),
        (FaultCode::BadGeometry, Some(EntityRef::Curve(curve)))
    );
}

#[test]
fn a_tolerant_edge_may_not_keep_its_own_curve() {
    let mut body = unit_block();
    let edge = body.edges().next().unwrap();
    body.set_edge_tolerance(edge, Some(1e-5)).unwrap();
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::ToleranceMismatch]));
    assert!(body.set_edge_tolerance(edge, Some(-1.0)).is_err());
    body.set_edge_tolerance(edge, None).unwrap();
    assert_eq!(check(&body), []);
    // A fin curve belongs only on a tolerant edge.
    let fin = body.edge(edge).fins[0];
    let curve = body.edge(edge).curve;
    body.set_fin_curve(fin, curve);
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::ToleranceMismatch]));
}

#[test]
fn an_open_face_is_not_a_solid() {
    let (mut body, shell, _) = square_sheet();
    body.set_kind(BodyKind::Solid);
    let solid = body.add_region(true);
    let solid_shell = body.add_shell(solid);
    assert_ne!(shell, solid_shell);
    let found = codes(&body);
    // One fin per edge, no solid behind the face, an empty shell, and counts
    // that no closed surface has.
    for code in [
        FaultCode::EdgeNotManifold,
        FaultCode::WrongFaceSides,
        FaultCode::MalformedShell,
        FaultCode::EulerPoincare,
    ] {
        assert!(found.contains(&code), "{code:?} missing from {found:?}");
    }
}

#[test]
fn a_loop_whose_fins_do_not_meet_is_reported() {
    let (mut body, shell, edges) = square_sheet();
    let plane = body.add_surface(
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    let face = body.add_face(Some(plane), Sense::Negative, shell, shell);
    // Edges 0 and 2 are opposite sides of the square and share no vertex.
    let broken = body
        .add_loop(
            face,
            &[(edges[0], Sense::Negative), (edges[2], Sense::Negative)],
        )
        .unwrap();
    let faults = check(&body);
    assert!(faults
        .iter()
        .any(|f| f.code == FaultCode::LoopNotClosed && f.entity == Some(EntityRef::Loop(broken))));
}

#[test]
fn a_loop_may_not_use_an_edge_twice_the_same_way() {
    let mut body = Body::new(BodyKind::General);
    let shell = body.add_shell(body.exterior());
    let (_, edges) = polygon(&mut body, &[Vec3::ZERO, Vec3::X]);
    let face = body.add_face(None, Sense::Positive, shell, shell);
    // Out along edge 0 and back along edge 1 is a valid two-sided loop.
    let good = body
        .add_loop(
            face,
            &[(edges[0], Sense::Positive), (edges[1], Sense::Positive)],
        )
        .unwrap();
    assert_eq!(body.loop_(good).fins().len(), 2);
    assert_eq!(check(&body), []);
    // Out and out again along edge 0 is neither closed nor allowed.
    body.add_loop(
        face,
        &[(edges[0], Sense::Positive), (edges[0], Sense::Positive)],
    )
    .unwrap();
    let found = codes(&body);
    assert!(
        found.contains(&FaultCode::LoopRepeatsEdge) && found.contains(&FaultCode::LoopNotClosed)
    );
}

#[test]
fn a_ring_edge_fills_its_loop() {
    let mut body = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let edges: Vec<EdgeId> = body.edges().collect();
    let face = body.faces().next().unwrap();
    body.add_loop(
        face,
        &[(edges[0], Sense::Positive), (edges[1], Sense::Positive)],
    )
    .unwrap();
    assert!(codes(&body).contains(&FaultCode::RingEdgeNotAlone));
}

#[test]
fn two_lumps_in_one_shell_are_reported() {
    let mut body = sphere(&Frame::world(), 1.0).unwrap();
    let first = body.faces().next().unwrap();
    let (front, back) = (body.face(first).front_shell, body.face(first).back_shell);
    let far = body.add_surface(
        Sphere::new(Vec3::new(5.0, 0.0, 0.0), 1.0, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    body.add_face(Some(far), Sense::Positive, front, back);
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::ShellNotConnected]));
}

#[test]
fn stray_vertices_and_misfiled_wire_edges_are_reported() {
    let mut body = unit_block();
    let point = body.add_point(Vec3::ZERO);
    let stray = body.add_vertex(point);
    let faults = check(&body);
    assert_eq!(faults.len(), 1);
    assert_eq!(
        (faults[0].code, faults[0].entity),
        (FaultCode::UnusedVertex, Some(EntityRef::Vertex(stray)))
    );

    // An edge with no fins that no shell holds, and an edge with fins that one does.
    let (mut body, shell, edges) = square_sheet();
    body.set_kind(BodyKind::General);
    polygon(
        &mut body,
        &[Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 2.0)],
    );
    body.add_wire_edge(shell, edges[0]);
    let misfiled = check(&body)
        .iter()
        .filter(|f| f.code == FaultCode::WireEdgeMismatch)
        .count();
    assert_eq!(misfiled, 3);
}

#[test]
fn wire_bodies_are_one_dimensional_and_unbranched() {
    let mut wire = Body::new(BodyKind::Wire);
    let shell = wire.add_shell(wire.exterior());
    let hub_point = wire.add_point(Vec3::ZERO);
    let hub = wire.add_vertex(hub_point);
    for tip in [Vec3::X, Vec3::Y, Vec3::Z] {
        let point = wire.add_point(tip);
        let vertex = wire.add_vertex(point);
        let line = wire.add_curve(Line::through(Vec3::ZERO, tip).unwrap(), Sense::Positive);
        let edge = wire.add_edge(Some([hub, vertex]), Some(line));
        wire.add_wire_edge(shell, edge);
    }
    let faults = check(&wire);
    assert_eq!(faults.len(), 1);
    assert_eq!(
        (faults[0].code, faults[0].entity),
        (FaultCode::VertexNotManifold, Some(EntityRef::Vertex(hub)))
    );

    let (mut sheet, _, _) = square_sheet();
    sheet.set_kind(BodyKind::Wire);
    assert!(codes(&sheet).contains(&FaultCode::WrongDimension));
}

/// A sheet body with one face on a surface, bounded by circles of radius 1
/// about the z axis at the given heights. Each circle runs anticlockwise
/// seen from above, and the loop uses it with the given sense.
fn ringed_sheet(
    surface: impl Into<openkernel_topo::SurfaceDef>,
    face_sense: Sense,
    rings: &[(f64, Sense)],
) -> Body {
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let surface = body.add_surface(surface, Sense::Positive);
    let face = body.add_face(Some(surface), face_sense, shell, shell);
    for &(height, sense) in rings {
        let circle = Circle::new(Vec3::Z * height, Vec3::Z, Vec3::X, 1.0).unwrap();
        let curve = body.add_curve(circle, Sense::Positive);
        let edge = body.add_edge(None, Some(curve));
        body.add_loop(face, &[(edge, sense)]).unwrap();
    }
    body
}

#[test]
fn loops_round_a_torus_come_in_pairs() {
    use Sense::{Negative, Positive};
    // A face on a ring torus, bounded by the circles along its top and
    // along its bottom.
    let sheet = |rings: &[(f64, Sense)]| {
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let torus = Torus::new(Vec3::ZERO, Vec3::Z, 3.0, 1.0, Vec3::X).unwrap();
        let surface = body.add_surface(torus, Sense::Positive);
        let face = body.add_face(Some(surface), Positive, shell, shell);
        for &(height, sense) in rings {
            let circle = Circle::new(Vec3::Z * height, Vec3::Z, Vec3::X, 3.0).unwrap();
            let curve = body.add_curve(circle, Sense::Positive);
            let edge = body.add_edge(None, Some(curve));
            body.add_loop(face, &[(edge, sense)]).unwrap();
        }
        body
    };
    // One each way round: the outer half of the torus, or the inner half.
    assert_eq!(check(&sheet(&[(1.0, Positive), (-1.0, Negative)])), []);
    assert_eq!(check(&sheet(&[(1.0, Negative), (-1.0, Positive)])), []);
    // A torus has no end, so one loop round it bounds nothing, and nor
    // do two that run the same way.
    let orientation = BTreeSet::from([FaultCode::LoopOrientation]);
    assert_eq!(codes(&sheet(&[(1.0, Positive)])), orientation);
    assert_eq!(codes(&sheet(&[(-1.0, Negative)])), orientation);
    assert_eq!(
        codes(&sheet(&[(1.0, Positive), (-1.0, Positive)])),
        orientation
    );
}

#[test]
fn loops_round_a_cylinder_keep_the_face_between_them() {
    use Sense::{Negative, Positive};
    let tube = || Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X).unwrap();
    let orientation = BTreeSet::from([FaultCode::LoopOrientation]);
    // Seen from outside, anticlockwise about +z has the face above it.
    assert_eq!(
        check(&ringed_sheet(
            tube(),
            Positive,
            &[(0.0, Positive), (2.0, Negative)]
        )),
        []
    );
    // Seen from inside, everything is mirrored.
    assert_eq!(
        check(&ringed_sheet(
            tube(),
            Negative,
            &[(0.0, Negative), (2.0, Positive)]
        )),
        []
    );
    // Both loops the wrong way: the face would be everything but the band.
    assert_eq!(
        codes(&ringed_sheet(
            tube(),
            Positive,
            &[(0.0, Negative), (2.0, Positive)]
        )),
        orientation
    );
    assert_eq!(
        codes(&ringed_sheet(
            tube(),
            Negative,
            &[(0.0, Positive), (2.0, Negative)]
        )),
        orientation
    );
    // Loops that disagree about where the face is.
    assert_eq!(
        codes(&ringed_sheet(
            tube(),
            Positive,
            &[(0.0, Positive), (2.0, Positive)]
        )),
        orientation
    );
    assert_eq!(
        codes(&ringed_sheet(
            tube(),
            Positive,
            &[(0.0, Negative), (2.0, Negative)]
        )),
        orientation
    );
    // One loop leaves a cylinder face that never ends.
    assert_eq!(
        codes(&ringed_sheet(tube(), Positive, &[(0.0, Positive)])),
        orientation
    );
    // Three bands: the middle loop pair bounds a gap, not the face.
    let gapped = ringed_sheet(
        tube(),
        Positive,
        &[(0.0, Positive), (1.0, Positive), (2.0, Negative)],
    );
    assert_eq!(codes(&gapped), orientation);
}

#[test]
fn one_loop_on_a_sphere_bounds_a_cap_either_way_round() {
    use Sense::{Negative, Positive};
    let ball = || Sphere::new(Vec3::ZERO, 2.0_f64.sqrt(), Vec3::Z, Vec3::X).unwrap();
    // The circle of radius 1 at height 1 on a sphere of radius √2.
    for face_sense in [Positive, Negative] {
        for loop_sense in [Positive, Negative] {
            assert_eq!(
                check(&ringed_sheet(ball(), face_sense, &[(1.0, loop_sense)])),
                []
            );
        }
    }
    // The band between two latitudes, and the two caps outside them, which
    // are not one face.
    assert_eq!(
        check(&ringed_sheet(
            ball(),
            Positive,
            &[(-1.0, Positive), (1.0, Negative)]
        )),
        []
    );
    assert_eq!(
        codes(&ringed_sheet(
            ball(),
            Positive,
            &[(-1.0, Positive), (1.0, Positive)]
        )),
        BTreeSet::from([FaultCode::LoopOrientation])
    );
}

#[test]
fn a_hole_must_lie_inside_its_face() {
    let (mut body, _, _) = square_sheet();
    let face = body.faces().next().unwrap();
    let hole = |body: &mut Body, x: f64, clockwise: bool| {
        let mut corners = [
            Vec3::new(x + 0.25, 0.25, 0.0),
            Vec3::new(x + 0.75, 0.25, 0.0),
            Vec3::new(x + 0.75, 0.75, 0.0),
            Vec3::new(x + 0.25, 0.75, 0.0),
        ];
        if clockwise {
            corners.reverse();
        }
        let (_, edges) = polygon(body, &corners);
        let uses: Vec<(EdgeId, Sense)> = edges.iter().map(|&e| (e, Sense::Positive)).collect();
        body.add_loop(face, &uses).unwrap()
    };
    let mut holed = body.clone();
    hole(&mut holed, 0.0, true);
    assert_eq!(check(&holed), []);
    // An island: a second outer loop inside the first.
    let mut island = body.clone();
    hole(&mut island, 0.0, false);
    assert_eq!(codes(&island), BTreeSet::from([FaultCode::LoopOrientation]));
    // A hole beside the face rather than in it.
    hole(&mut body, 5.0, true);
    assert_eq!(codes(&body), BTreeSet::from([FaultCode::LoopOrientation]));
}

#[test]
fn faces_that_meet_only_at_a_vertex_are_not_manifold() {
    // Two squares in the z = 0 plane that share the corner at (1, 1).
    let (mut body, shell, _) = square_sheet();
    let shared = body
        .vertices()
        .find(|&v| body.position(v) == Vec3::new(1.0, 1.0, 0.0))
        .unwrap();
    let far = [
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(2.0, 2.0, 0.0),
        Vec3::new(1.0, 2.0, 0.0),
    ];
    let mut vertices = vec![shared];
    for p in far {
        let point = body.add_point(p);
        vertices.push(body.add_vertex(point));
    }
    let uses: Vec<(EdgeId, Sense)> = (0..4)
        .map(|i| {
            let (from, to) = (vertices[i], vertices[(i + 1) % 4]);
            let line = Line::through(body.position(from), body.position(to)).unwrap();
            let curve = body.add_curve(line, Sense::Positive);
            (
                body.add_edge(Some([from, to]), Some(curve)),
                Sense::Positive,
            )
        })
        .collect();
    let plane = body.face(body.faces().next().unwrap()).surface;
    let face = body.add_face(plane, Sense::Positive, shell, shell);
    body.add_loop(face, &uses).unwrap();
    let faults = check(&body);
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert_eq!(
        (faults[0].code, faults[0].entity),
        (
            FaultCode::VertexNotManifold,
            Some(EntityRef::Vertex(shared))
        )
    );
    // As a general body the same thing is allowed.
    body.set_kind(BodyKind::General);
    assert_eq!(check(&body), []);
}
