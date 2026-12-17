//! Original synthetic mixed-convexity networks, not benchmark cases.
use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, intersect, sphere, tessellate, unite, FacetOptions};
use openkernel_topo::{check, Body};

fn network(n: usize, mode: usize, scale: f64, rotated: bool) -> Body {
    let frame = if rotated {
        Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let balls: Vec<_> = (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            let d = 3. * (1. + 0.15 * (i as f64 * 1.7 + 0.4).sin()) * scale;
            sphere(
                &Frame::at(frame.origin() + frame.vector(a.cos(), a.sin(), 0.) * d),
                (64. * scale * scale + d * d).sqrt(),
            )
            .unwrap()
        })
        .collect();
    let combine = |items: &[Body], union: bool| {
        items.iter().skip(1).fold(items[0].clone(), |a, b| {
            if union {
                unite(&a, b).unwrap()
            } else {
                intersect(&a, b).unwrap()
            }
        })
    };
    match mode {
        0 => balls[2..]
            .iter()
            .fold(unite(&balls[0], &balls[1]).unwrap(), |a, b| {
                intersect(&a, b).unwrap()
            }),
        1 => intersect(
            &combine(&balls[..n / 2], true),
            &combine(&balls[n / 2..], true),
        )
        .unwrap(),
        2 => unite(
            &combine(&balls[..n / 2], false),
            &combine(&balls[n / 2..], false),
        )
        .unwrap(),
        _ => unreachable!(),
    }
}
fn verify(body: &Body, scale: f64) {
    assert_eq!(check(body), []);
    assert_eq!(body.regions().filter(|&r| body.region(r).solid).count(), 1);
    assert!(body.faces().any(|f| matches!(
        body.surface(body.face(f).surface.unwrap()).def.as_basic(),
        Some(Surface::Torus(_))
    )));
    assert!(tessellate(body, &FacetOptions::new(0.02 * scale, 0.15))
        .unwrap()
        .is_closed());
    for e in body.edges() {
        let faces = body.faces_of_edge(e);
        assert_eq!(faces.len(), 2);
        let (curve, _) = body.edge_curve(e).unwrap();
        let span = body.edge_interval(e).unwrap();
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
fn unequal_spherical_four_way_networks_preserve_all_contact_normals() {
    for mode in 0..3 {
        for (scale, rotated) in [(0.1, false), (1., true), (10., true)] {
            let body = network(4, mode, scale, rotated);
            assert!(body.vertices().all(|v| body.edges_at(v).len() == 4));
            let result = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2 * scale)
                .unwrap_or_else(|e| panic!("mode {mode} scale {scale}: {e:?}"));
            verify(&result, scale);
        }
    }
}
#[test]
fn boolean_reduced_six_input_fans_have_four_active_walls() {
    for mode in [1, 2] {
        for (scale, rotated) in [(0.1, false), (1., true), (10., true)] {
            let body = network(6, mode, scale, rotated);
            assert_eq!(body.faces().count(), 4);
            assert!(body.vertices().all(|v| body.edges_at(v).len() == 4));
            let result = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2 * scale)
                .unwrap_or_else(|e| panic!("mode {mode} scale {scale}: {e:?}"));
            verify(&result, scale);
        }
    }
}
#[test]
fn asymmetric_four_way_seams_preserve_all_contact_normals() {
    // Five inputs reduce to four active walls but retain asymmetric seam
    // continuations that cannot all use the same primary traversal order.
    for mode in [1, 2] {
        for (scale, rotated) in [(0.1, false), (1., true), (10., true)] {
            let body = network(5, mode, scale, rotated);
            assert_eq!(body.faces().count(), 4);
            assert!(body.vertices().all(|v| body.edges_at(v).len() == 4));
            let result = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2 * scale)
                .unwrap_or_else(|e| panic!("mode {mode} scale {scale}: {e:?}"));
            verify(&result, scale);
        }
    }
}
#[test]
fn unresolved_stopping_face_consumption_is_transactional() {
    for n in [5, 6] {
        let body = network(n, 0, 1., false);
        assert!(body.vertices().all(|v| body.edges_at(v).len() == n));
        let saved = body.clone();
        let result = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2);
        // This records graceful rejection, not support for the higher-valence cap.
        assert!(result.is_err());
        openkernel_topo::compare(&body, &saved).unwrap();
    }
}
