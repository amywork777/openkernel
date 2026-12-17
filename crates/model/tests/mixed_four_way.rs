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
fn oversized_consumed_fans_are_transactional() {
    for n in [5, 6] {
        let body = network(n, 0, 1., false);
        assert!(body.vertices().all(|v| body.edges_at(v).len() == n));
        let saved = body.clone();
        let result = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 8.);
        // Unsupported large offsets still fail without changing the input.
        assert!(result.is_err());
        openkernel_topo::compare(&body, &saved).unwrap();
    }
}

#[test]
fn consumed_five_and_six_way_stops_preserve_the_remaining_faces() {
    for n in [5, 6] {
        for (scale, rotated) in [(0.1, false), (1., true), (10., true)] {
            let body = network(n, 0, scale, rotated);
            let selected: Vec<_> = body
                .edges()
                .filter(|&e| {
                    let fins = &body.edge(e).fins;
                    let (curve, _) = body.edge_curve(e).unwrap();
                    let span = body.edge_interval(e).unwrap();
                    let (p, d) = curve.point_and_derivative(span.at(0.5));
                    let ns: Vec<_> = fins
                        .iter()
                        .map(|&h| {
                            let f = body.fin_face(h);
                            let s = body
                                .surface(body.face(f).surface.unwrap())
                                .def
                                .as_basic()
                                .unwrap();
                            s.normal_near(p).unwrap() * body.face_orientation(f).unwrap().sign()
                        })
                        .collect();
                    ns[1].dot(ns[0].cross(
                        d.normalized().unwrap()
                            * (span.end - span.start).signum()
                            * body.fin(fins[0]).sense.sign(),
                    )) > 1e-6
                })
                .collect();
            assert_eq!(selected.len(), 1);
            let original = body.clone();
            let result = blend_edges(&body, &selected, 0.2 * scale)
                .unwrap_or_else(|e| panic!("n {n} scale {scale}: {e:?}"));
            openkernel_topo::compare(&body, &original).unwrap();
            assert!(check(&result).is_empty());
            assert_eq!(result.faces().count(), body.faces().count() + 1);
            assert_eq!(
                result.regions().filter(|&r| result.region(r).solid).count(),
                1
            );
            assert!(tessellate(&result, &FacetOptions::new(0.02 * scale, 0.15))
                .unwrap()
                .is_closed());
            for f in body.faces() {
                let old = body
                    .surface(body.face(f).surface.unwrap())
                    .def
                    .as_basic()
                    .unwrap();
                assert!(result.faces().any(|g| result
                    .surface(result.face(g).surface.unwrap())
                    .def
                    .as_basic()
                    == Some(old)));
            }
            let torus = result
                .faces()
                .find(|&f| {
                    matches!(
                        result
                            .surface(result.face(f).surface.unwrap())
                            .def
                            .as_basic(),
                        Some(Surface::Torus(_))
                    )
                })
                .unwrap();
            let mut tangent_rails = 0;
            for e in result.edges() {
                let fs = result.faces_of_edge(e);
                let (curve, _) = result.edge_curve(e).unwrap();
                let span = result.edge_interval(e).unwrap();
                let tangent = (0..=32).all(|i| {
                    let p = curve.point(span.at(i as f64 / 32.));
                    let ns: Vec<_> = fs
                        .iter()
                        .map(|&f| {
                            let s = result
                                .surface(result.face(f).surface.unwrap())
                                .def
                                .as_basic()
                                .unwrap();
                            let (u, v) = s.parameters_of(p);
                            assert!(s.point(u, v).distance(p) <= result.res_linear());
                            result.face_normal(f, u, v).unwrap()
                        })
                        .collect();
                    ns[0].distance(ns[1]) < 2e-5
                });
                if tangent && fs.contains(&torus) {
                    tangent_rails += 1;
                }
            }
            assert_eq!(tangent_rails, 2);
            // These tiny bridge edges preserve the skipped stopping faces;
            // they are not a claim that every sharp edge is now rounded.
            assert!(body.vertices().all(|v| result
                .vertices()
                .any(|w| body.position(v).distance(result.position(w)) < result.res_linear())));
        }
    }
}

#[test]
fn complete_five_and_six_way_fans_preserve_all_contact_normals() {
    for n in [5, 6] {
        for (scale, rotated) in [(0.1, false), (1., true), (10., true)] {
            let body = network(n, 0, scale, rotated);
            let saved = body.clone();
            let result = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2 * scale)
                .unwrap_or_else(|e| panic!("n {n} scale {scale}: {e:?}"));
            openkernel_topo::compare(&body, &saved).unwrap();
            verify(&result, scale);
        }
    }
}
