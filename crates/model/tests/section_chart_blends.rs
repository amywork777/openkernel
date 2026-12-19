//! End-to-end blends whose offset rail folds over its endpoint chord.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, cylinder, intersect, tessellate, unite, FacetOptions};
use openkernel_topo::{check, Body};

fn network(scale: f64, rotated: bool) -> (Body, f64) {
    // A spent synthetic development fixture, preserved without rounding.
    let values: Vec<f64> = include_str!("fixtures/folded-cylinder-fan.txt")
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!((values[0], values[1]), (4., 1.));
    let origin = Vec3::new(values[3], values[4], values[5]);
    let frame = Frame::from_z(origin, Vec3::new(values[6], values[7], values[8])).unwrap();
    let pose = if rotated {
        Frame::from_z(Vec3::new(4., -3., 2.), Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let vector = |p: Vec3| pose.vector(p.x, p.y, p.z);
    let point = |p: Vec3| pose.origin() + vector(p * scale);
    let walls: Vec<_> = values[9..]
        .chunks_exact(9)
        .map(|s| {
            assert_eq!(s[0], 1.);
            let normal = frame.vector(s[1], s[2], s[3]);
            let tangent = frame.vector(s[4], s[5], s[6]);
            cylinder(
                &Frame::from_z(
                    point(origin - normal * s[7] - tangent * (3. * s[7])),
                    vector(tangent),
                )
                .unwrap(),
                s[7] * scale,
                6. * s[7] * scale,
            )
            .unwrap()
        })
        .collect();
    let body = walls[2..]
        .iter()
        .fold(unite(&walls[0], &walls[1]).unwrap(), |b, w| {
            intersect(&b, w).unwrap()
        });
    (body, values[2] * scale)
}

#[test]
fn folded_cylinder_fan_keeps_its_branch_and_smooth_contacts() {
    for (scale, rotated) in [(1., false), (0.5, true), (2., true)] {
        let (body, radius) = network(scale, rotated);
        assert_eq!(check(&body), []);
        assert!(body.vertices().any(|v| body.edges_at(v).len() == 4));
        let saved = body.clone();
        let rounded = blend_edges(&body, &body.edges().collect::<Vec<_>>(), radius)
            .unwrap_or_else(|err| panic!("scale {scale}, rotated {rotated}: {err:?}"));
        openkernel_topo::compare(&body, &saved).unwrap();
        assert_eq!(check(&rounded), []);
        assert_eq!(
            rounded
                .regions()
                .filter(|&r| rounded.region(r).solid)
                .count(),
            1
        );
        assert!(tessellate(&rounded, &FacetOptions::new(radius * 0.1, 0.15))
            .unwrap()
            .is_closed());
        for edge in rounded.edges() {
            let faces = rounded.faces_of_edge(edge);
            assert_eq!(faces.len(), 2);
            let (curve, _) = rounded.edge_curve(edge).unwrap();
            let span = rounded.edge_interval(edge).unwrap();
            for i in 0..=32 {
                let p = curve.point(span.at(i as f64 / 32.));
                let normals: Vec<_> = faces
                    .iter()
                    .map(|&f| {
                        let surface = rounded
                            .surface(rounded.face(f).surface.unwrap())
                            .def
                            .as_basic()
                            .unwrap();
                        let (u, v) = surface.parameters_of(p);
                        assert!(surface.point(u, v).distance(p) <= rounded.res_linear());
                        rounded.face_normal(f, u, v).unwrap()
                    })
                    .collect();
                assert!(normals[0].distance(normals[1]) < 2e-5);
            }
        }
    }
}
