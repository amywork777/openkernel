//! The primitive solids have the topology the XT reference describes, sit
//! where their frame puts them, and pass the checker.

use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, cone, cylinder, sphere, torus, ModelError};
use openkernel_topo::{check, Body, BodyKind, Census, LoopBoundary, Sense, Side};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// A frame with nothing aligned to the world axes.
fn tilted() -> Frame {
    Frame::from_z(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0)).unwrap()
}

fn assert_valid(body: &Body) {
    let faults = check(body);
    assert!(faults.is_empty(), "unexpected faults: {faults:#?}");
}

/// Every solid primitive has the exterior void region and one solid region,
/// each with one shell, and the two shells use the same faces on opposite sides.
fn assert_one_lump(body: &Body) {
    assert_eq!(body.kind(), BodyKind::Solid);
    let regions: Vec<_> = body.regions().collect();
    assert_eq!(regions.len(), 2);
    assert_eq!(regions[0], body.exterior());
    assert!(!body.region(regions[0]).solid);
    assert!(body.region(regions[1]).solid);
    let void_shell = body.shell(body.region(regions[0]).shells[0]);
    let solid_shell = body.shell(body.region(regions[1]).shells[0]);
    assert!(void_shell.faces.iter().all(|u| u.side == Side::Front));
    assert!(solid_shell.faces.iter().all(|u| u.side == Side::Back));
    let faces =
        |uses: &[openkernel_topo::FaceUse]| uses.iter().map(|u| u.face).collect::<BTreeSet<_>>();
    assert_eq!(faces(&void_shell.faces), faces(&solid_shell.faces));
    assert_eq!(faces(&void_shell.faces).len(), body.census().faces);
}

#[test]
fn sphere_is_one_loopless_face() {
    let frame = tilted();
    let body = sphere(&frame, 2.5).unwrap();
    assert_valid(&body);
    assert_one_lump(&body);
    assert_eq!(
        body.census(),
        Census {
            regions: 2,
            shells: 2,
            faces: 1,
            surfaces: 1,
            ..Census::default()
        }
    );
    let face = body.faces().next().unwrap();
    assert!(body.face(face).loops.is_empty());
    let Some(Surface::Sphere(s)) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
    else {
        panic!("the face of a sphere lies on a sphere");
    };
    assert_eq!(
        (s.centre, s.radius, s.axis, s.x_axis),
        (frame.origin(), 2.5, frame.z(), frame.x())
    );
    // The face normal points away from the centre, out of the material.
    for &(u, v) in &[(0.0, 0.0), (2.0, 1.0), (5.0, -1.2)] {
        let outward = (Surface::Sphere(*s).point(u, v) - frame.origin()) / 2.5;
        assert!(body.face_normal(face, u, v).unwrap().distance(outward) < 1e-14);
    }
}

#[test]
fn cylinder_has_three_faces_two_ring_edges_and_no_vertices() {
    let frame = tilted();
    let body = cylinder(&frame, 1.5, 4.0).unwrap();
    assert_valid(&body);
    assert_one_lump(&body);
    assert_eq!(
        body.census(),
        Census {
            regions: 2,
            shells: 2,
            faces: 3,
            loops: 4,
            fins: 4,
            edges: 2,
            curves: 2,
            surfaces: 3,
            ..Census::default()
        }
    );
    for edge in body.edges() {
        let edge = body.edge(edge);
        assert_eq!(edge.ends, None, "ring edge");
        let senses: Vec<Sense> = edge.fins.iter().map(|&f| body.fin(f).sense).collect();
        assert!(senses.len() == 2 && senses[0] != senses[1]);
    }
    let mut loops_per_face: Vec<usize> = body.faces().map(|f| body.face(f).loops.len()).collect();
    loops_per_face.sort();
    assert_eq!(loops_per_face, [1, 1, 2], "two caps and a side");
}

#[test]
fn cylinder_faces_point_outward_and_lie_on_their_loops_left() {
    let frame = tilted();
    let (radius, height) = (1.5, 4.0);
    let body = cylinder(&frame, radius, height).unwrap();
    let centre = frame.point(0.0, 0.0, 0.5 * height);
    for face in body.faces() {
        let surface = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
            .clone();
        for &loop_id in &body.face(face).loops {
            let fin_id = body.loop_(loop_id).fins()[0];
            let fin = body.fin(fin_id);
            let (curve, curve_sense) = body.edge_curve(fin.edge).unwrap();
            for &t in &[0.3, 2.0, 4.4] {
                let d = curve.derivs(t);
                let (u, v) = surface.parameters_of(d.point);
                let normal = body.face_normal(face, u, v).unwrap();
                assert!(
                    normal.dot(d.point - centre) > 0.0,
                    "normal points out of the solid"
                );
                // Looking down the normal with the fin running forwards, left is normal × tangent.
                let forwards = d.d1.normalized().unwrap() * (curve_sense.sign() * fin.sense.sign());
                let left = normal.cross(forwards);
                // A point of the face near the loop: towards the axis on a cap,
                // towards mid-height on the side.
                let into_face = match surface {
                    Surface::Plane(_) => frame.point(0.0, 0.0, frame.local(d.point).z) - d.point,
                    _ => frame.z() * (0.5 * height - frame.local(d.point).z),
                };
                assert!(
                    left.dot(into_face) > 0.0,
                    "the face is on the left of its loop"
                );
            }
        }
    }
}

#[test]
fn block_has_six_faces_twelve_edges_and_eight_vertices() {
    let frame = tilted();
    let body = block(&frame, 2.0, 3.0, 4.0).unwrap();
    assert_valid(&body);
    assert_one_lump(&body);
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
            curves: 12,
            surfaces: 6
        }
    );
    // The base is centred on the frame origin and the block rises along z.
    let corners: BTreeSet<[i64; 3]> = body
        .vertices()
        .map(|v| {
            let l = frame.local(body.position(v));
            [
                (l.x * 1e9).round() as i64,
                (l.y * 1e9).round() as i64,
                (l.z * 1e9).round() as i64,
            ]
        })
        .collect();
    let expected: BTreeSet<[i64; 3]> = [-1.0, 1.0]
        .iter()
        .flat_map(|&x| {
            [-1.5, 1.5]
                .iter()
                .flat_map(move |&y| [0.0, 4.0].iter().map(move |&z| [x, y, z]))
        })
        .map(|c: [f64; 3]| {
            [
                (c[0] * 1e9) as i64,
                (c[1] * 1e9) as i64,
                (c[2] * 1e9) as i64,
            ]
        })
        .collect();
    assert_eq!(corners, expected);
    for vertex in body.vertices() {
        assert_eq!(body.edges_at(vertex).len(), 3);
    }
}

#[test]
fn block_edges_and_faces_are_consistently_oriented() {
    let frame = tilted();
    let body = block(&frame, 2.0, 3.0, 4.0).unwrap();
    let centre = frame.point(0.0, 0.0, 2.0);
    for edge_id in body.edges() {
        let edge = body.edge(edge_id);
        let [start, end] = edge.ends.unwrap();
        let (curve, sense) = body.edge_curve(edge_id).unwrap();
        // The edge runs from its start to its end along its oriented curve.
        let along = (body.position(end) - body.position(start))
            .normalized()
            .unwrap();
        assert!(curve.tangent(0.0).unwrap().distance(along * sense.sign()) < 1e-14);
        let interval = body.edge_interval(edge_id).unwrap();
        assert!(curve.point(interval.start).distance(body.position(start)) < 1e-14);
        assert!(curve.point(interval.end).distance(body.position(end)) < 1e-14);
        // Two faces meet at each edge and use it in opposite directions.
        let faces = body.faces_of_edge(edge_id);
        assert!(faces.len() == 2 && faces[0] != faces[1]);
        assert_ne!(body.fin(edge.fins[0]).sense, body.fin(edge.fins[1]).sense);
    }
    for face in body.faces() {
        let LoopBoundary::Fins(fins) = &body.loop_(body.face(face).loops[0]).boundary else {
            panic!("block faces have edge loops");
        };
        assert_eq!(fins.len(), 4);
        let corners: Vec<Vec3> = fins
            .iter()
            .map(|&f| body.position(body.fin_vertex(f).unwrap()))
            .collect();
        let normal = body.face_normal(face, 0.0, 0.0).unwrap();
        let middle = corners.iter().fold(Vec3::ZERO, |a, &b| a + b) / 4.0;
        assert!(
            normal.dot(middle - centre) > 0.0,
            "normal points out of the solid"
        );
        // Anticlockwise seen from outside: each corner turns left about the normal.
        for i in 0..4 {
            let (a, b, c) = (corners[i], corners[(i + 1) % 4], corners[(i + 2) % 4]);
            assert!((b - a).cross(c - b).dot(normal) > 0.0);
        }
    }
}

#[test]
fn node_ids_are_unique_and_dense() {
    for body in [
        sphere(&Frame::world(), 1.0).unwrap(),
        cylinder(&Frame::world(), 1.0, 1.0).unwrap(),
        block(&Frame::world(), 1.0, 1.0, 1.0).unwrap(),
    ] {
        let ids: BTreeSet<u32> = body.node_ids().iter().map(|(_, id)| id.get()).collect();
        let census = body.census();
        // Everything but fins has a node-id.
        let with_ids = census.regions
            + census.shells
            + census.faces
            + census.loops
            + census.edges
            + census.vertices
            + census.points
            + census.curves
            + census.surfaces;
        assert_eq!(ids.len(), with_ids);
        assert_eq!(body.highest_node_id() as usize, with_ids);
    }
}

#[test]
fn sphere_face_encloses_the_volume_of_a_ball() {
    // By the divergence theorem the flux of the position field through the
    // boundary is three times the volume. The one face is the whole
    // parameter rectangle of its surface, so it can be integrated directly.
    let frame = tilted();
    let body = sphere(&frame, 2.0).unwrap();
    let face = body.faces().next().unwrap();
    let surface = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap();
    let n = 400;
    let (du, dv) = (2.0 * PI / n as f64, PI / n as f64);
    let mut flux = 0.0;
    for i in 0..n {
        for j in 0..n {
            let (u, v) = (du * (i as f64 + 0.5), -PI / 2.0 + dv * (j as f64 + 0.5));
            let d = surface.derivs(u, v);
            let area = d.du.cross(d.dv).norm() * du * dv;
            flux += (d.point - frame.origin()).dot(body.face_normal(face, u, v).unwrap()) * area;
        }
    }
    let volume = flux / 3.0;
    assert!(
        (volume - 4.0 / 3.0 * PI * 8.0).abs() < 1e-3,
        "sphere volume {volume}"
    );
}

#[test]
fn bad_dimensions_are_refused() {
    let w = Frame::world();
    assert_eq!(
        sphere(&w, 0.0).unwrap_err(),
        ModelError::BadDimension("sphere radius")
    );
    assert_eq!(
        sphere(&w, f64::NAN).unwrap_err(),
        ModelError::BadDimension("sphere radius")
    );
    assert_eq!(
        cylinder(&w, 1.0, -2.0).unwrap_err(),
        ModelError::BadDimension("cylinder height")
    );
    assert_eq!(
        block(&w, 1.0, f64::INFINITY, 1.0).unwrap_err(),
        ModelError::BadDimension("block y extent")
    );
}

#[test]
fn bodies_must_fit_in_the_size_box() {
    let w = Frame::world();
    assert!(sphere(&w, 500.0).is_ok());
    assert_eq!(sphere(&w, 500.1).unwrap_err(), ModelError::OutsideSizeBox);
    assert_eq!(
        sphere(&Frame::at(Vec3::new(499.0, 0.0, 0.0)), 2.0).unwrap_err(),
        ModelError::OutsideSizeBox
    );
    assert_eq!(
        cylinder(&w, 1.0, 501.0).unwrap_err(),
        ModelError::OutsideSizeBox
    );
    assert_eq!(
        block(&w, 1001.0, 1.0, 1.0).unwrap_err(),
        ModelError::OutsideSizeBox
    );
    assert!(block(&w, 1000.0, 1000.0, 500.0).is_ok());
}

#[test]
fn frustums_have_three_faces_and_pointed_cones_two() {
    let frame = tilted();
    for (base, top) in [(2.0, 1.0), (1.0, 2.0), (2.0, 0.0), (0.0, 2.0)] {
        let body = cone(&frame, base, top, 3.0).unwrap();
        assert_valid(&body);
        assert_one_lump(&body);
        let pointed = base == 0.0 || top == 0.0;
        let census = body.census();
        if pointed {
            assert_eq!(
                (census.faces, census.edges, census.vertices, census.loops),
                (2, 1, 1, 3)
            );
            let apex = body.vertices().next().unwrap();
            let tip = frame.point(0.0, 0.0, if top == 0.0 { 3.0 } else { 0.0 });
            assert!(body.position(apex).distance(tip) < 1e-12);
        } else {
            assert_eq!(
                (census.faces, census.edges, census.vertices, census.loops),
                (3, 2, 0, 4)
            );
        }
        // Every face normal points away from a point on the axis inside the solid.
        let inside = frame.point(0.0, 0.0, 1.5);
        for face in body.faces() {
            let surface = body
                .surface(body.face(face).surface.unwrap())
                .def
                .as_basic()
                .unwrap();
            let ring = body
                .face(face)
                .loops
                .iter()
                .find(|&&l| !body.loop_(l).fins().is_empty())
                .unwrap();
            let (curve, _) = body
                .edge_curve(body.fin(body.loop_(*ring).fins()[0]).edge)
                .unwrap();
            for t in [0.4, 2.9, 5.0] {
                let on_face = curve.point(t);
                let (u, v) = surface.parameters_of(on_face);
                let normal = body.face_normal(face, u, v).unwrap();
                assert!(
                    normal.dot(on_face - inside) > 0.0,
                    "cone {base} to {top}: {face:?} faces inward"
                );
                assert!(surface.point(u, v).distance(on_face) < 1e-12);
            }
            // The slanted face leans the way the solid tapers.
            if let Surface::Cone(_) = surface {
                let on_face = curve.point(1.0);
                let (u, v) = surface.parameters_of(on_face);
                let along_axis = body.face_normal(face, u, v).unwrap().dot(frame.z());
                assert_eq!(along_axis > 0.0, base > top);
            }
        }
    }
    assert_eq!(
        cone(&frame, 1.0, 1.0, 3.0).unwrap_err(),
        ModelError::BadDimension("cone radii, which are equal")
    );
    assert!(matches!(
        cone(&frame, -1.0, 1.0, 3.0),
        Err(ModelError::BadDimension(_))
    ));
    assert!(matches!(
        cone(&frame, 1.0, 2.0, 0.0),
        Err(ModelError::BadDimension(_))
    ));
}

#[test]
fn torus_is_one_loopless_face_facing_away_from_its_spine() {
    let frame = tilted();
    let body = torus(&frame, 3.0, 1.0).unwrap();
    assert_valid(&body);
    assert_one_lump(&body);
    let census = body.census();
    assert_eq!(
        (census.faces, census.loops, census.edges, census.vertices),
        (1, 0, 0, 0)
    );
    let face = body.faces().next().unwrap();
    let surface = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap();
    for (u, v) in [(0.0, 0.0), (1.0, 2.0), (4.0, 3.5), (5.5, 6.0)] {
        let on_face = surface.point(u, v);
        let local = frame.local(on_face);
        let spine = frame.point(local.x, local.y, 0.0) - frame.origin();
        let spine = frame.origin() + spine.normalized().unwrap() * 3.0;
        assert!((on_face.distance(spine) - 1.0).abs() < 1e-12);
        assert!(body.face_normal(face, u, v).unwrap().dot(on_face - spine) > 0.0);
    }
    assert!(matches!(
        torus(&frame, 1.0, 1.0),
        Err(ModelError::BadDimension(_))
    ));
    assert!(matches!(
        torus(&frame, 1.0, 0.0),
        Err(ModelError::BadDimension(_))
    ));
    assert_eq!(
        torus(&frame, 600.0, 1.0).unwrap_err(),
        ModelError::OutsideSizeBox
    );
}
