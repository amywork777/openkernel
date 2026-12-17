use openkernel_geom::{Line, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{heal_body, mass_properties, HealOptions};
use openkernel_topo::{check, Body, BodyKind, Sense};
use std::collections::BTreeMap;

#[test]
fn merging_adjacent_slivers_recomputes_the_surviving_faces_width() {
    for scale in [0.01, 1., 10.] {
        let frame = Frame::from_z(Vec3::new(3., -2., 1.) * scale, Vec3::new(1., 2., 3.)).unwrap();
        let mut body = Body::new(BodyKind::Sheet);
        body.set_resolution(1000. * scale, 1e-8 * scale).unwrap();
        let shell = body.add_shell(body.exterior());
        let surface = body.add_surface(
            Plane::new(frame.origin(), frame.z(), frame.x()).unwrap(),
            Sense::Positive,
        );
        let mut vertices = Vec::new();
        for x in [0., 1e-4, 2e-4, 1.] {
            for y in [0., 1.] {
                let p = body.add_point(frame.point(x * scale, y * scale, 0.));
                vertices.push(body.add_vertex(p));
            }
        }
        let mut edges = BTreeMap::new();
        for i in 0..3 {
            let corners = [2 * i, 2 * (i + 1), 2 * (i + 1) + 1, 2 * i + 1];
            let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
            let mut uses = Vec::new();
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                let pair = (a.min(b), a.max(b));
                let edge = *edges.entry(pair).or_insert_with(|| {
                    let (p, q) = (
                        body.position(vertices[pair.0]),
                        body.position(vertices[pair.1]),
                    );
                    let curve = body.add_curve(
                        Line::new(p, (q - p).normalized().unwrap()).unwrap(),
                        Sense::Positive,
                    );
                    body.add_edge(Some([vertices[pair.0], vertices[pair.1]]), Some(curve))
                });
                uses.push((
                    edge,
                    if a < b {
                        Sense::Positive
                    } else {
                        Sense::Negative
                    },
                ));
            }
            body.add_loop(face, &uses).unwrap();
        }
        assert!(check(&body).is_empty());
        let result = heal_body(
            &body,
            &HealOptions {
                tolerance: 1e-8 * scale,
                tiny_edge: 1e-12 * scale,
                sliver_width: 1.1e-4 * scale,
                rebuild_pcurves: false,
            },
        )
        .unwrap();
        assert!(result.report.after_faults.is_empty());
        assert_eq!(result.report.merged_sliver_faces, 1);
        assert_eq!(result.body.census().faces, 2);
        assert_eq!(body.census().faces, 3);
        assert!((mass_properties(&result.body).unwrap().area / (scale * scale) - 1.).abs() < 1e-10);
    }
}
