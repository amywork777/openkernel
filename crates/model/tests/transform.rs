//! Transforming a body moves its geometry and keeps it valid, reflections included.

use openkernel_geom::Surface;
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, cylinder, sphere};
use openkernel_topo::{check, compare, compare_with, Body, Sense};

fn tilted() -> Frame {
    Frame::from_z(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0)).unwrap()
}

fn primitives() -> Vec<Body> {
    vec![
        block(&tilted(), 2.0, 3.0, 4.0).unwrap(),
        cylinder(&tilted(), 1.5, 4.0).unwrap(),
        sphere(&tilted(), 2.5).unwrap(),
    ]
}

fn transforms() -> Vec<Transform> {
    let turn =
        Transform::rotation(Vec3::new(1.0, 0.0, -2.0), Vec3::new(0.3, -1.0, 0.5), 1.1).unwrap();
    let grow = Transform::scaling(Vec3::new(0.5, 0.5, 0.0), 2.5).unwrap();
    let mirror =
        Transform::reflection(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, -0.5)).unwrap();
    let shift = Transform::translation(Vec3::new(-4.0, 2.0, 7.0));
    vec![
        turn,
        grow,
        mirror,
        shift,
        turn.then(&grow).then(&mirror).then(&shift),
    ]
}

/// Every face normal points away from a point inside the convex solid.
fn assert_normals_point_out(body: &Body, inside: Vec3) {
    for face in body.faces() {
        let surface = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap();
        // A point of the face: on one of its edges, or anywhere on a face with no loops.
        let on_face = match body.face(face).loops.first() {
            Some(&loop_id) => {
                let edge = body.fin(body.loop_(loop_id).fins()[0]).edge;
                let (curve, _) = body.edge_curve(edge).unwrap();
                curve.point(body.edge_interval(edge).unwrap().at(0.5))
            }
            None => surface.point(0.3, 0.2),
        };
        let (u, v) = surface.parameters_of(on_face);
        let normal = body.face_normal(face, u, v).unwrap();
        assert!(normal.dot(on_face - inside) > 0.0, "{face:?} faces inward");
    }
}

#[test]
fn transformed_primitives_stay_valid_and_face_outward() {
    let inside = tilted().point(0.0, 0.0, 1.0);
    for t in transforms() {
        for mut body in primitives() {
            let before = body.census();
            body.transform(&t);
            assert_eq!(check(&body), [], "after {t:?}");
            assert_eq!(body.census(), before);
            assert_normals_point_out(&body, t.point(inside));
        }
    }
}

#[test]
fn a_transform_moves_every_vertex_and_scales_sizes() {
    let t = transforms().pop().unwrap();
    let original = block(&tilted(), 2.0, 3.0, 4.0).unwrap();
    let mut moved = original.clone();
    moved.transform(&t);
    for vertex in original.vertices() {
        assert!(
            moved
                .position(vertex)
                .distance(t.point(original.position(vertex)))
                < 1e-12
        );
    }
    let mut tube = cylinder(&tilted(), 1.5, 4.0).unwrap();
    tube.transform(&t);
    let radii: Vec<f64> = tube
        .surfaces()
        .filter_map(|s| match tube.surface(s).def.as_basic() {
            Some(Surface::Cylinder(c)) => Some(c.radius),
            _ => None,
        })
        .collect();
    assert_eq!(radii, [1.5 * 2.5]);
}

#[test]
fn the_inverse_transform_restores_the_body() {
    for t in transforms() {
        for original in primitives() {
            let mut body = original.clone();
            body.transform(&t);
            assert!(compare(&body, &original).is_err() || t == Transform::IDENTITY);
            body.transform(&t.inverse());
            if t.is_reflection() {
                // Reflecting twice reverses every edge twice, but each
                // reflection also mirrors one parameter of the surfaces,
                // so only the shape is compared.
                assert_eq!(check(&body), []);
                for vertex in original.vertices() {
                    assert!(body.position(vertex).distance(original.position(vertex)) < 1e-9);
                }
            } else {
                assert_eq!(compare_with(&body, &original, 1e-9), Ok(()));
            }
        }
    }
}

#[test]
fn a_reflection_reverses_edges_and_loops_but_not_fins() {
    let original = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let mut mirrored = original.clone();
    mirrored.transform(&Transform::reflection(Vec3::ZERO, Vec3::X).unwrap());
    for edge in original.edges() {
        let [start, end] = original.edge(edge).ends.unwrap();
        assert_eq!(mirrored.edge(edge).ends, Some([end, start]));
        let curve = original.edge(edge).curve.unwrap();
        assert_eq!(
            mirrored.curve(curve).sense,
            original.curve(curve).sense.flipped()
        );
    }
    for loop_id in original.loops() {
        let mut fins = original.loop_(loop_id).fins().to_vec();
        fins.reverse();
        assert_eq!(mirrored.loop_(loop_id).fins(), fins);
    }
    for fin in original.fins() {
        assert_eq!(mirrored.fin(fin).sense, original.fin(fin).sense);
    }
    assert!(original
        .faces()
        .all(|f| mirrored.face(f).sense == Sense::Positive));
}
