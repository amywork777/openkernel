use openkernel_geom::{Line, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{heal_body, mass_properties, HealOptions};
use openkernel_topo::{check, Body, BodyKind, FaultCode, GroupKind, Sense};
use std::collections::BTreeMap;

fn touching_tetrahedra(scale: f64, oblique: bool, open: bool) -> Body {
    let frame = if oblique {
        Frame::from_z(Vec3::new(5., -3., 2.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let mut body = Body::new(BodyKind::Solid);
    body.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
    let points = [
        (0., 0., 0.),
        (0., 0., 2.),
        (2., 0., 0.),
        (0., 3., 0.),
        (-2., 0., 0.),
        (0., -3., 0.),
    ];
    let vertices = points.map(|(x, y, z)| {
        let p = body.add_point(frame.point(x * scale, y * scale, z * scale));
        body.add_vertex(p)
    });
    let mut edges = BTreeMap::new();
    for [a, b, c, d] in [[0, 1, 2, 3], [0, 1, 4, 5]] {
        let front = body.add_shell(body.exterior());
        let region = body.add_region(true);
        let back = body.add_shell(region);
        for mut triangle in [[a, b, c], [a, c, d], [a, d, b], [b, d, c]] {
            if open && c == 4 && triangle == [b, d, c] {
                continue;
            }
            let centroid = [a, b, c, d]
                .into_iter()
                .map(|i| body.position(vertices[i]))
                .fold(Vec3::ZERO, |x, y| x + y)
                / 4.;
            let p = triangle.map(|i| body.position(vertices[i]));
            if (p[1] - p[0]).cross(p[2] - p[0]).dot(centroid - p[0]) > 0. {
                triangle.swap(1, 2);
            }
            let p = triangle.map(|i| body.position(vertices[i]));
            let surface = body.add_surface(
                Plane::new(
                    p[0],
                    (p[1] - p[0]).cross(p[2] - p[0]).normalized().unwrap(),
                    (p[1] - p[0]).normalized().unwrap(),
                )
                .unwrap(),
                Sense::Positive,
            );
            let face = body.add_face(Some(surface), Sense::Positive, front, back);
            let mut uses = Vec::new();
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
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
    }
    let group = body.add_group(GroupKind::Edge);
    body.add_to_group(group, edges[&(0, 1)]).unwrap();
    body
}

#[test]
fn endpoint_connectivity_separates_independent_edge_fans() {
    for scale in [0.01, 1., 10.] {
        for oblique in [false, true] {
            let body = touching_tetrahedra(scale, oblique, false);
            assert!(check(&body)
                .iter()
                .any(|f| f.code == FaultCode::EdgeNotManifold));
            let result = heal_body(
                &body,
                &HealOptions {
                    tolerance: 1e-7 * scale,
                    tiny_edge: 1e-12 * scale,
                    sliver_width: 1e-12 * scale,
                    rebuild_pcurves: false,
                },
            )
            .unwrap();
            assert!(
                result.report.after_faults.is_empty(),
                "{:?}",
                result.report.after_faults
            );
            assert_eq!(result.report.split_edge_fans, 1);
            assert_eq!(result.report.split_vertices, 2);
            assert_eq!(result.body.census().edges, body.census().edges + 1);
            assert_eq!(result.body.census().vertices, body.census().vertices + 2);
            assert_eq!(result.body.census().faces, body.census().faces);
            assert_eq!(result.body.census().shells, body.census().shells);
            let group = body.groups().next().unwrap();
            assert_eq!(body.group(group).members.len(), 1);
            assert_eq!(result.body.group(group).members.len(), 2);
            for face in body.faces() {
                assert_eq!(body.face(face), result.body.face(face));
            }
            for vertex in body.vertices() {
                assert_eq!(body.position(vertex), result.body.position(vertex));
            }
            let mass = mass_properties(&result.body).unwrap();
            assert!((mass.volume / (4. * scale.powi(3)) - 1.).abs() < 1e-10);
            assert!((mass.area / (2. * (8. + 22_f64.sqrt()) * scale * scale) - 1.).abs() < 1e-10);
            assert!(!check(&body).is_empty());
            let again = heal_body(
                &result.body,
                &HealOptions {
                    rebuild_pcurves: false,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(again.body.census(), result.body.census());
        }
    }
}

#[test]
fn open_endpoint_fans_and_already_manifold_edges_reject_unchanged() {
    let mut body = touching_tetrahedra(1., false, true);
    let edge = body
        .edges()
        .find(|&e| body.edge(e).fins.len() == 4)
        .unwrap();
    let (census, held, faults) = (body.census(), body.edge(edge).clone(), check(&body));
    assert!(body.split_edge_fans(edge).is_err());
    assert_eq!(body.census(), census);
    assert_eq!(body.edge(edge), &held);
    assert_eq!(check(&body), faults);
    let mut block = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
    let census = block.census();
    for edge in block.edges().collect::<Vec<_>>() {
        let held = block.edge(edge).clone();
        assert!(block.split_edge_fans(edge).is_err());
        assert_eq!(block.edge(edge), &held);
    }
    assert_eq!(block.census(), census);
    assert!(check(&block).is_empty());
}
