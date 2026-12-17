//! Original mixed fans whose stopping walls are cylindrical, not spherical.
use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, cylinder, intersect, sphere, tessellate, unite, FacetOptions};
use openkernel_topo::{check, Body};

fn network(n: usize, scale: f64, rotated: bool) -> Body {
    let frame = if rotated {
        Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let walls: Vec<_> = (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            let normal = frame.vector(a.cos(), a.sin(), 0.);
            let d = 3. * (1. + 0.15 * (i as f64 * 1.7 + 0.4).sin()) * scale;
            let radius = (64. * scale * scale + d * d).sqrt();
            let centre = frame.origin() + normal * d;
            if i < 2 {
                sphere(&Frame::at(centre), radius).unwrap()
            } else {
                let axis = frame.z().cross(normal);
                cylinder(
                    &Frame::from_z(centre - axis * (30. * scale), axis).unwrap(),
                    radius,
                    60. * scale,
                )
                .unwrap()
            }
        })
        .collect();
    walls[2..]
        .iter()
        .fold(unite(&walls[0], &walls[1]).unwrap(), |body, wall| {
            intersect(&body, wall).unwrap()
        })
}

fn verify(body: &Body, scale: f64) {
    assert_eq!(check(body), []);
    assert_eq!(body.regions().filter(|&r| body.region(r).solid).count(), 1);
    assert!(tessellate(body, &FacetOptions::new(0.02 * scale, 0.15))
        .unwrap()
        .is_closed());
    for edge in body.edges() {
        let faces = body.faces_of_edge(edge);
        assert_eq!(faces.len(), 2);
        let (curve, _) = body.edge_curve(edge).unwrap();
        let span = body.edge_interval(edge).unwrap();
        for i in 0..=24 {
            let p = curve.point(span.at(i as f64 / 24.));
            let normals: Vec<_> = faces
                .iter()
                .map(|&f| {
                    let s = body
                        .surface(body.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) <= body.res_linear());
                    body.face_normal(f, u, v).unwrap()
                })
                .collect();
            assert!(normals[0].distance(normals[1]) < 2e-5);
        }
    }
}

#[test]
fn cylindrical_stopping_fans_preserve_all_wall_contacts() {
    for n in [4, 5, 6] {
        for (scale, rotated) in [(0.1, false), (1., true), (10., true)] {
            let body = network(n, scale, rotated);
            assert_eq!(check(&body), []);
            assert!(body.vertices().all(|v| body.edges_at(v).len() == n));
            assert!(body.faces().any(|f| matches!(
                body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cylinder(_))
            )));
            let saved = body.clone();
            let rounded = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2 * scale)
                .unwrap_or_else(|err| panic!("n {n} scale {scale}: {err:?}"));
            openkernel_topo::compare(&body, &saved).unwrap();
            verify(&rounded, scale);
            for f in body.faces() {
                let original = body.surface(body.face(f).surface.unwrap()).def.as_basic();
                assert!(rounded.faces().any(|g| rounded
                    .surface(rounded.face(g).surface.unwrap())
                    .def
                    .as_basic()
                    == original));
            }
        }
    }
}

#[test]
fn oversized_cylindrical_stopping_fans_are_transactional() {
    for n in [4, 5, 6] {
        let body = network(n, 1., false);
        let saved = body.clone();
        assert!(blend_edges(&body, &body.edges().collect::<Vec<_>>(), 8.).is_err());
        openkernel_topo::compare(&body, &saved).unwrap();
    }
}
