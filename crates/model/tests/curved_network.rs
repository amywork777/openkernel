use openkernel_geom::Surface;
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    blend_edges, cylinder, intersect, mass_properties, sphere, subtract, tessellate, unite,
    BlendError, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId};

fn pipe(axis: Vec3, radius: f64) -> Body {
    cylinder(&Frame::from_z(-axis * 50., axis).unwrap(), radius, 100.).unwrap()
}
fn sphere_junction() -> Body {
    [Vec3::Y, Vec3::Z]
        .into_iter()
        .fold(sphere(&Frame::at(Vec3::X * 3.), 8.).unwrap(), |b, axis| {
            intersect(&b, &sphere(&Frame::at(axis * 3.), 8.).unwrap()).unwrap()
        })
}
fn open_edges(body: &Body) -> Vec<EdgeId> {
    body.edges()
        .filter(|&e| body.edge(e).ends.is_some())
        .collect()
}
fn verify(body: &Body, contacts: usize) {
    assert_eq!(check(body), []);
    assert_eq!(body.regions().filter(|&r| body.region(r).solid).count(), 1);
    assert!(tessellate(body, &FacetOptions::new(0.05, 0.15))
        .unwrap()
        .is_closed());
    let mut count = 0;
    for edge in body.edges() {
        let faces = body.faces_of_edge(edge);
        if !faces.iter().any(|&f| {
            matches!(
                body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Nurbs(_) | Surface::Torus(_))
            )
        }) {
            continue;
        }
        count += 1;
        assert_eq!(faces.len(), 2);
        let (c, _) = body.edge_curve(edge).unwrap();
        let span = body.edge_interval(edge).unwrap();
        for i in 0..=24 {
            let p = c.point(span.at(i as f64 / 24.));
            let normals: Vec<_> = faces
                .iter()
                .map(|&f| {
                    let s = body
                        .surface(body.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) < body.res_linear());
                    body.face_normal(f, u, v).unwrap()
                })
                .collect();
            assert!(normals[0].distance(normals[1]) < 2e-5);
        }
    }
    assert_eq!(count, contacts);
}
#[test]
fn collector_has_external_junctions_and_internal_vertex_caps() {
    let mut body = sphere(&Frame::world(), 18.).unwrap();
    for axis in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z] {
        body = unite(
            &body,
            &cylinder(&Frame::from_z(axis * 10., axis).unwrap(), 11., 30.).unwrap(),
        )
        .unwrap();
    }
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        body = subtract(&body, &pipe(axis, 7.)).unwrap();
    }
    let outside: Vec<_> = body
        .edges()
        .filter(|&e| {
            let fs = body.faces_of_edge(e);
            fs.iter().any(|&f| {
                matches!(
                    body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Sphere(_))
                )
            }) && fs.iter().any(|&f| {
                matches!(
                    body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Cylinder(_))
                ) && body.face_orientation(f).unwrap().is_positive()
            })
        })
        .collect();
    assert_eq!(outside.len(), 5);
    let body = blend_edges(&body, &outside, 1.2).unwrap();
    let internal = open_edges(&body);
    assert_eq!(internal.len(), 12);
    let before = mass_properties(&body).unwrap().volume;
    let result = blend_edges(&body, &internal, 0.4).unwrap();
    verify(&result, 58);
    assert!(mass_properties(&result).unwrap().volume < before);
    assert_eq!(result.faces().filter(|&f|matches!(result.surface(result.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Sphere(s)) if (s.radius-0.4).abs()<1e-12)).count(),8);
}
#[test]
fn curved_vertex_caps_follow_scale_rotation_and_reflection() {
    let original = sphere_junction();
    let edges = open_edges(&original);
    assert_eq!(edges.len(), 3);
    for scale in [0.01, 1., 100.] {
        let t = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.37).unwrap())
            .then(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap())
            .then(&Transform::translation(Vec3::new(4., -2., 3.)));
        let mut body = original.clone();
        body.transform(&t);
        body.set_resolution(original.res_size() * scale.max(1.), original.res_linear())
            .unwrap();
        assert_eq!(check(&body), [], "input scale {scale}");
        let result = blend_edges(&body, &edges, 0.4 * scale)
            .unwrap_or_else(|e| panic!("scale {scale}: {e:?}"));
        // Validate in the requested model coordinates. Body::transform keeps
        // the global linear resolution fixed, so inverse scaling would change
        // the error budget of an already fitted accurate edge.
        verify(&result, 12);
        assert!(mass_properties(&result).unwrap().volume < mass_properties(&body).unwrap().volume);
    }
}
#[test]
fn excessive_network_radius_fails_without_changing_input() {
    let body = sphere_junction();
    let before = body.clone();
    let edges = open_edges(&body);
    for radius in [8., 40.] {
        assert!(matches!(
            blend_edges(&body, &edges, radius),
            Err(BlendError::TooLarge(_))
        ));
        openkernel_topo::compare(&body, &before).unwrap();
    }
}
#[test]
fn network_contacts_preserve_attribute_split_policies_and_groups() {
    use openkernel_topo::{AttributeDef, FieldKind, FieldValue, GroupKind, Owner, OwnerKind};
    let mut body = sphere_junction();
    let edges = open_edges(&body);
    let vertex = body.edge_ends(edges[0]).unwrap()[0];
    let carry = body
        .add_attribute_def(AttributeDef::new(
            "carry",
            1,
            &OwnerKind::ALL,
            vec![FieldKind::Text],
        ))
        .unwrap();
    let discard = body
        .add_attribute_def(AttributeDef::new(
            "discard",
            2,
            &OwnerKind::ALL,
            vec![FieldKind::Text],
        ))
        .unwrap();
    let value = vec![FieldValue::Text("junction".into())];
    for owner in [Owner::Body, Owner::from(edges[0]), Owner::from(vertex)] {
        body.add_attribute(carry, owner, value.clone()).unwrap();
    }
    body.add_attribute(discard, edges[0], value.clone())
        .unwrap();
    let group = body.add_group(GroupKind::Mixed);
    body.add_to_group(group, edges[0]).unwrap();
    body.add_to_group(group, vertex).unwrap();
    body.add_attribute(carry, group, value.clone()).unwrap();
    let result = blend_edges(&body, &edges, 0.4).unwrap();
    assert_eq!(check(&result), []);
    let def = result.find_attribute_def("carry").unwrap();
    assert_eq!(result.attributes_with(def).len(), 7);
    for id in result.attributes_with(def) {
        assert_eq!(result.attribute(id).fields, value);
    }
    assert!(result.find_attribute_def("discard").is_none());
    let g = result.groups().next().unwrap();
    assert_eq!(result.group(g).members.len(), 5);
}

#[test]
fn concave_pipe_junctions_share_inward_spherical_caps() {
    let body = [Vec3::Y, Vec3::Z]
        .into_iter()
        .fold(pipe(Vec3::X, 7.), |b, axis| {
            unite(&b, &pipe(axis, 7.)).unwrap()
        });
    let edges = open_edges(&body);
    assert_eq!(edges.len(), 12);
    let result = blend_edges(&body, &edges, 0.4).unwrap();
    verify(&result, 48);
    assert!(mass_properties(&result).unwrap().volume > mass_properties(&body).unwrap().volume);
}

#[test]
fn unequal_bores_roll_through_intersection_chart_joins() {
    let body = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .zip([7., 7.2, 7.4])
        .fold(sphere(&Frame::world(), 18.).unwrap(), |b, (axis, r)| {
            subtract(&b, &pipe(axis, r)).unwrap()
        });
    let edges = open_edges(&body);
    assert_eq!(edges.len(), 12);
    let result = blend_edges(&body, &edges, 0.4).unwrap();
    verify(&result, 48);
    assert!(mass_properties(&result).unwrap().volume < mass_properties(&body).unwrap().volume);
}

fn endpoint_radii(body: &Body, edges: &[EdgeId], base: f64) -> Vec<(EdgeId, [f64; 2])> {
    let vertices: std::collections::BTreeMap<_, _> = body
        .vertices()
        .enumerate()
        .map(|(i, v)| (v, base * (1. + (i % 4) as f64 * 0.2)))
        .collect();
    edges
        .iter()
        .map(|&e| (e, body.edge_ends(e).unwrap().map(|v| vertices[&v])))
        .collect()
}
#[test]
fn variable_network_caps_are_tangent_on_convex_and_concave_supports() {
    use openkernel_model::blend_variable_network;
    for body in [
        sphere_junction(),
        unite(
            &unite(&pipe(Vec3::X, 7.), &pipe(Vec3::Y, 7.)).unwrap(),
            &pipe(Vec3::Z, 7.),
        )
        .unwrap(),
    ] {
        let edges = open_edges(&body);
        let values = endpoint_radii(&body, &edges, 0.3);
        let result = blend_variable_network(&body, &values).unwrap();
        verify(&result, edges.len() * 4);
        let low = mass_properties(&blend_edges(&body, &edges, 0.3).unwrap())
            .unwrap()
            .volume;
        let high = mass_properties(&blend_edges(&body, &edges, 0.48).unwrap())
            .unwrap()
            .volume;
        let volume = mass_properties(&result).unwrap().volume;
        assert!(volume > low.min(high) && volume < low.max(high));
    }
}
#[test]
fn setback_network_joins_different_edge_radii_to_common_caps() {
    use openkernel_model::blend_setback_network;
    let body = sphere_junction();
    let edges = open_edges(&body);
    let values: Vec<_> = edges
        .iter()
        .enumerate()
        .map(|(i, &e)| (e, 0.3 + i as f64 * 0.1))
        .collect();
    let result = blend_setback_network(&body, &values, 3.).unwrap();
    verify(&result, 12);
    let spheres: Vec<_> = result
        .faces()
        .filter_map(|f| {
            match result
                .surface(result.face(f).surface.unwrap())
                .def
                .as_basic()
            {
                Some(Surface::Sphere(s)) if s.radius < 1. => Some(s.radius),
                _ => None,
            }
        })
        .collect();
    assert_eq!(spheres, vec![0.5; 2]);
    assert!(matches!(
        blend_setback_network(&body, &values, 1e-5),
        Err(BlendError::TooLarge(_))
    ));
    assert!(matches!(
        blend_setback_network(&body, &values, 100.),
        Err(BlendError::TooLarge(_))
    ));
}
#[test]
fn network_radius_validation_is_transactional() {
    use openkernel_model::{blend_setback_network, blend_variable_network};
    let body = sphere_junction();
    let before = body.clone();
    let edges = open_edges(&body);
    let mut values = endpoint_radii(&body, &edges, 0.3);
    values[0].1[0] *= 1.1;
    assert!(matches!(
        blend_variable_network(&body, &values),
        Err(BlendError::Unsupported(_, _))
    ));
    values[0].1[0] = f64::NAN;
    assert_eq!(
        blend_variable_network(&body, &values).unwrap_err(),
        BlendError::BadRadius
    );
    assert_eq!(
        blend_setback_network(&body, &[], 0.).unwrap_err(),
        BlendError::BadSetback
    );
    openkernel_topo::compare(&body, &before).unwrap();
}

#[test]
fn variable_caps_cover_planar_cube_and_four_sphere_networks() {
    use openkernel_model::{blend_setback_network, blend_variable_network, block};
    let four = [
        Vec3::new(1., -1., -1.),
        Vec3::new(-1., 1., -1.),
        Vec3::new(-1., -1., 1.),
    ]
    .into_iter()
    .fold(
        sphere(&Frame::at(Vec3::new(1., 1., 1.) * 1.5), 8.).unwrap(),
        |b, v| intersect(&b, &sphere(&Frame::at(v * 1.5), 8.).unwrap()).unwrap(),
    );
    for (body, count) in [
        (block(&Frame::world(), 10., 13., 16.).unwrap(), 12),
        (four, 6),
    ] {
        let edges = open_edges(&body);
        assert_eq!(edges.len(), count);
        let result = blend_variable_network(&body, &endpoint_radii(&body, &edges, 0.3)).unwrap();
        verify(&result, count * 4);
        let rounds: Vec<_> = edges
            .iter()
            .enumerate()
            .map(|(i, &e)| (e, 0.3 + 0.05 * (i % 3) as f64))
            .collect();
        let result = blend_setback_network(&body, &rounds, 1.5).unwrap();
        verify(&result, count * 4);
    }
}

#[test]
fn variable_unequal_bores_cross_chart_joins() {
    use openkernel_model::blend_variable_network;
    let w = 4.148401114674083;
    let variation = 0.00658129526714304;
    let mut body = sphere(&Frame::world(), w * 0.8).unwrap();
    for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        body = subtract(
            &body,
            &cylinder(
                &Frame::from_z(-axis * 2. * w, axis).unwrap(),
                w * (0.3 + i as f64 * variation),
                4. * w,
            )
            .unwrap(),
        )
        .unwrap();
    }
    body.transform(
        &Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 2.573267519809706)
            .unwrap()
            .then(&Transform::translation(Vec3::new(
                -1.2415421517947625,
                4.100226388807302,
                w,
            ))),
    );
    let vertices: std::collections::BTreeMap<_, _> = body
        .vertices()
        .enumerate()
        .map(|(i, v)| {
            (
                v,
                0.01921953634076743 * w * (1. + (i % 4) as f64 * variation * 5.),
            )
        })
        .collect();
    let edges = open_edges(&body);
    let rounds: Vec<_> = edges
        .iter()
        .map(|&e| (e, body.edge_ends(e).unwrap().map(|v| vertices[&v])))
        .collect();
    let out = blend_variable_network(&body, &rounds).unwrap();
    verify(&out, 48);
}

fn pyramid(sides: usize, irregular: bool) -> Body {
    polyhedral_apex(
        sides,
        if irregular { 0.12 } else { 0. },
        0.,
        if irregular {
            Vec3::new(0.3, -0.4, 5.)
        } else {
            Vec3::Z * 5.
        },
    )
}
fn polyhedral_apex(sides: usize, amplitude: f64, phase: f64, apex: Vec3) -> Body {
    use openkernel_geom::{Line, Plane};
    use openkernel_topo::{BodyKind, Sense};
    let mut body = Body::new(BodyKind::Solid);
    let outer = body.add_shell(body.exterior());
    let region = body.add_region(true);
    let inner = body.add_shell(region);
    let mut points: Vec<_> = (0..sides)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / sides as f64;
            let r = 3. * (1. + amplitude * (i as f64 * 1.7 + phase).sin());
            Vec3::new(r * a.cos(), r * a.sin(), 0.)
        })
        .collect();
    points.push(apex);
    let vertices: Vec<_> = points
        .iter()
        .map(|&p| {
            let id = body.add_point(p);
            body.add_vertex(id)
        })
        .collect();
    let mut faces = vec![(0..sides).rev().collect::<Vec<_>>()];
    for i in 0..sides {
        faces.push(vec![i, (i + 1) % sides, sides]);
    }
    let mut edges = std::collections::BTreeMap::new();
    for face in faces {
        let a = points[face[0]];
        let x = (points[face[1]] - a).normalized().unwrap();
        let n = x.cross(points[face[2]] - a).normalized().unwrap();
        let s = body.add_surface(Plane::new(a, n, x).unwrap(), Sense::Positive);
        let f = body.add_face(Some(s), Sense::Positive, outer, inner);
        let mut ring = vec![];
        for i in 0..face.len() {
            let a = face[i];
            let b = face[(i + 1) % face.len()];
            let pair = (a.min(b), a.max(b));
            let e = *edges.entry(pair).or_insert_with(|| {
                let c = body.add_curve(
                    Line::through(points[pair.0], points[pair.1]).unwrap(),
                    Sense::Positive,
                );
                body.add_edge(Some([vertices[pair.0], vertices[pair.1]]), Some(c))
            });
            ring.push((
                e,
                if a < b {
                    Sense::Positive
                } else {
                    Sense::Negative
                },
            ));
        }
        body.add_loop(f, &ring).unwrap();
    }
    assert_eq!(check(&body), []);
    body
}
#[test]
fn higher_valence_caps_follow_split_offset_vertices() {
    for n in [4, 5, 6, 8] {
        for irregular in [false, true] {
            let body = pyramid(n, irregular);
            let chosen: Vec<_> = body.edges().collect();
            let out = blend_edges(&body, &chosen, 0.2)
                .unwrap_or_else(|e| panic!("{n} irregular={irregular}: {e:?}"));
            let strips = out
                .faces()
                .filter(|&f| {
                    matches!(
                        out.surface(out.face(f).surface.unwrap()).def.as_basic(),
                        Some(Surface::Nurbs(_) | Surface::Torus(_))
                    )
                })
                .count();
            verify(&out, strips * 4);
            let caps = out
                .faces()
                .filter(|&f| {
                    matches!(
                        out.surface(out.face(f).surface.unwrap()).def.as_basic(),
                        Some(Surface::Sphere(_))
                    )
                })
                .count();
            assert_eq!(caps, if irregular { 2 * n - 2 } else { n + 1 });
            assert!(mass_properties(&out).unwrap().volume < mass_properties(&body).unwrap().volume);
        }
    }
}
#[test]
fn higher_valence_overflow_is_transactional() {
    let body = pyramid(5, true);
    let before = body.clone();
    let edges: Vec<_> = body.edges().collect();
    assert!(matches!(
        blend_edges(&body, &edges, 3.),
        Err(BlendError::TooLarge(_))
    ));
    openkernel_topo::compare(&body, &before).unwrap();
}

fn mixed_spheres(cut: bool) -> Body {
    let balls = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| sphere(&Frame::at(v * 3.), 8.).unwrap());
    let union = unite(&balls[0], &balls[1]).unwrap();
    if cut {
        subtract(&union, &balls[2]).unwrap()
    } else {
        intersect(&union, &balls[2]).unwrap()
    }
}
fn mixed_primary(body: &Body) -> EdgeId {
    body.edges().find(|&e|body.faces_of_edge(e).iter().all(|&f|matches!(body.surface(body.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Sphere(s)) if s.centre.z.abs()<1e-10))).unwrap()
}
#[test]
fn long_curved_stop_edges_can_be_trimmed_at_both_ends() {
    let body = mixed_spheres(true);
    let edge = mixed_primary(&body);
    let out = blend_edges(&body, &[edge], 0.3).unwrap();
    assert_eq!(check(&out), []);
    assert!(tessellate(&out, &FacetOptions::new(0.05, 0.15))
        .unwrap()
        .is_closed());
    assert!(mass_properties(&out).unwrap().volume > mass_properties(&body).unwrap().volume);
    assert_eq!(out.census().faces, 4);
    assert_eq!(out.census().edges, 6);
}
#[test]
fn curved_mixed_caps_cross_smooth_support_seams() {
    let body = mixed_spheres(false);
    let chosen: Vec<_> = body.edges().collect();
    let first = blend_edges(&body, &[mixed_primary(&body)], 0.3).unwrap();
    let out = blend_edges(&body, &chosen, 0.3).unwrap();
    verify(&out, 14);
    assert!(mass_properties(&out).unwrap().volume < mass_properties(&first).unwrap().volume);
}
#[test]
fn split_higher_valence_vertices_preserve_metadata() {
    use openkernel_topo::{AttributeDef, FieldKind, FieldValue, GroupKind, OwnerKind};
    let mut body = pyramid(5, true);
    let apex = body
        .vertices()
        .find(|&v| body.edges_at(v).len() == 5)
        .unwrap();
    let def = body
        .add_attribute_def(AttributeDef::new(
            "split-cap",
            1,
            &OwnerKind::ALL,
            vec![FieldKind::Text],
        ))
        .unwrap();
    body.add_attribute(def, apex, vec![FieldValue::Text("junction".into())])
        .unwrap();
    let group = body.add_group(GroupKind::Mixed);
    body.add_to_group(group, apex).unwrap();
    let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.2).unwrap();
    let def = out.find_attribute_def("split-cap").unwrap();
    assert_eq!(out.attributes_with(def).len(), 9);
    assert_eq!(out.group(out.groups().next().unwrap()).members.len(), 9);
}

#[test]
fn compatible_higher_valence_curved_supports_share_one_ball() {
    for n in [4, 5, 6] {
        let mut body = sphere(&Frame::at(Vec3::X * 3.), 8.).unwrap();
        for i in 1..n {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            body = intersect(
                &body,
                &sphere(&Frame::at(Vec3::new(a.cos(), a.sin(), 0.) * 3.), 8.).unwrap(),
            )
            .unwrap();
        }
        assert_eq!(body.vertices().count(), 2);
        assert!(body.vertices().all(|v| body.edges_at(v).len() == n));
        let chosen: Vec<_> = body.edges().collect();
        let out = blend_edges(&body, &chosen, 0.3).unwrap();
        verify(&out, 4 * n);
    }
}

#[test]
fn mixed_envelope_cliff_is_transactional() {
    let body = mixed_spheres(true);
    let before = body.clone();
    assert!(matches!(
        blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.3),
        Err(BlendError::TooLarge(_))
    ));
    openkernel_topo::compare(&body, &before).unwrap();
}

#[test]
fn complementary_mixed_caps_reverse_convexity() {
    use openkernel_model::block;
    let source = mixed_spheres(false);
    let box_ = block(&Frame::at(Vec3::new(0., 0., -20.)), 40., 40., 40.).unwrap();
    let body = subtract(&box_, &source).unwrap();
    let selected: Vec<_> = body
        .edges()
        .filter(|&e| {
            body.faces_of_edge(e).iter().all(|&f| {
                matches!(
                    body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Sphere(_))
                )
            })
        })
        .collect();
    assert_eq!(selected.len(), 3);
    let out = blend_edges(&body, &selected, 0.3).unwrap();
    verify(&out, 14);
    let positive = blend_edges(&source, &source.edges().collect::<Vec<_>>(), 0.3).unwrap();
    assert!(
        (mass_properties(&out).unwrap().volume + mass_properties(&positive).unwrap().volume
            - 64000.)
            .abs()
            < 1e-5
    );
}
#[test]
fn variable_strips_cross_existing_smooth_blend_seams() {
    use openkernel_model::{blend_setback_network, blend_variable_network};
    let source = mixed_spheres(false);
    let body = blend_edges(&source, &[mixed_primary(&source)], 0.5).unwrap();
    let selected: Vec<_> = body
        .edges()
        .filter(|&e| {
            let fs = body.faces_of_edge(e);
            let (c, _) = body.edge_curve(e).unwrap();
            let p = c.point(body.edge_interval(e).unwrap().at(0.5));
            let ns: Vec<_> = fs
                .iter()
                .map(|&f| {
                    body.surface(body.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                        .normal_near(p)
                        .unwrap()
                        * body.face_orientation(f).unwrap().sign()
                })
                .collect();
            ns[0].distance(ns[1]) > 0.01
        })
        .collect();
    assert_eq!(selected.len(), 4);
    let out = blend_variable_network(&body, &endpoint_radii(&body, &selected, 0.15)).unwrap();
    verify(&out, 14);
    let values: Vec<_> = selected
        .iter()
        .enumerate()
        .map(|(i, &e)| (e, 0.15 + 0.01 * (i % 2) as f64))
        .collect();
    let out = blend_setback_network(&body, &values, 0.04).unwrap();
    verify(&out, 14);
}

#[test]
fn irregular_polar_vertex_caps_have_manifold_meshes() {
    let mut body = polyhedral_apex(
        7,
        0.018273191623134566,
        5.9892271477089185,
        Vec3::new(0.37774024961892505, 0.29410463657333796, 3.3583577844063575),
    );
    let scale = 3.968557084474053;
    body.transform(
        &Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(
                &Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 5.760053230800657).unwrap(),
            )
            .then(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap()),
    );
    let out = blend_edges(
        &body,
        &body.edges().collect::<Vec<_>>(),
        0.015161447689691875 * scale,
    )
    .unwrap();
    assert_eq!(check(&out), []);
    for angle in [0.15, 0.1] {
        assert!(tessellate(&out, &FacetOptions::new(0.005 * scale, angle))
            .unwrap()
            .is_closed());
    }
}

#[test]
fn small_mixed_caps_retain_angular_accuracy_under_pose_changes() {
    for scale in [0.02, 0.1, 1., 4.] {
        let balls = [
            Vec3::new(-0.22, 0., 0.),
            Vec3::new(0.22, 0., 0.),
            Vec3::new(0., 0.1, 0.44),
        ]
        .into_iter()
        .zip([1., 1., 0.91])
        .map(|(p, r)| sphere(&Frame::at(p), r).unwrap())
        .collect::<Vec<_>>();
        let mut body = intersect(&unite(&balls[0], &balls[1]).unwrap(), &balls[2]).unwrap();
        body.transform(
            &Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 1.37).unwrap())
                .then(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap()),
        );
        let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.007 * scale).unwrap();
        verify(&out, 14);
    }
}

#[test]
fn variable_seam_tessellation_avoids_sub_resolution_endpoint_spans() {
    use openkernel_model::blend_variable_network;
    let (d, offset, r3, phase, scale, r) = (
        0.37949540726490283,
        0.580447364338768,
        0.9200627391873284,
        1.2063392357045843_f64,
        3.970495252809425,
        0.020048875079145725,
    );
    let (first, selected) = mixed_seam_body(d, offset, r3, phase, scale, r);
    let radii: std::collections::BTreeMap<_, _> = first
        .vertices()
        .enumerate()
        .map(|(i, v)| (v, r * scale * (0.8 + 0.1 * (i % 4) as f64)))
        .collect();
    let rounds: Vec<_> = selected
        .iter()
        .map(|&e| (e, first.edge_ends(e).unwrap().map(|v| radii[&v])))
        .collect();
    let out = blend_variable_network(&first, &rounds).unwrap();
    for edge in out.edges() {
        assert!(
            out.edge_polyline(edge, 0.002 * scale, 0.15)
                .unwrap()
                .points
                .len()
                < 2000
        );
    }
    assert!(tessellate(&out, &FacetOptions::new(0.002 * scale, 0.15))
        .unwrap()
        .is_closed());
    verify(&out, 14);
}

fn mixed_seam_body(
    d: f64,
    offset: f64,
    r3: f64,
    phase: f64,
    scale: f64,
    r: f64,
) -> (Body, Vec<EdgeId>) {
    let a = sphere(&Frame::at(-Vec3::X * d), 1.).unwrap();
    let b = sphere(&Frame::at(Vec3::X * d), 1.).unwrap();
    let c = sphere(
        &Frame::at(Vec3::new(0., phase.cos(), phase.sin()) * offset),
        r3,
    )
    .unwrap();
    let mut body = intersect(&unite(&a, &b).unwrap(), &c).unwrap();
    let primary=body.edges().find(|&e|body.faces_of_edge(e).iter().all(|&f|matches!(body.surface(body.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Sphere(s)) if s.centre.x.abs()>d*0.5))).unwrap();
    body.transform(
        &Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), phase).unwrap())
            .then(&Transform::translation(Vec3::new(0.2, -0.3, 0.4) * scale)),
    );
    if phase > 3. {
        body.transform(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap());
    }
    let first = blend_edges(&body, &[primary], 2. * r * scale).unwrap();
    let selected: Vec<_> = first
        .edges()
        .filter(|&e| {
            let (c, _) = first.edge_curve(e).unwrap();
            let p = c.point(first.edge_interval(e).unwrap().at(0.5));
            let ns: Vec<_> = first
                .faces_of_edge(e)
                .iter()
                .map(|&f| {
                    first
                        .surface(first.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                        .normal_near(p)
                        .unwrap()
                        * first.face_orientation(f).unwrap().sign()
                })
                .collect();
            ns[0].distance(ns[1]) > 1e-3
        })
        .collect();
    (first, selected)
}

#[test]
fn short_setback_continuations_match_each_others_tangent_planes() {
    use openkernel_model::blend_setback_network;
    let (scale, r) = (0.13938984008357674, 0.01590374854283161);
    let (body, selected) = mixed_seam_body(
        0.26641592729047386,
        0.5718675094757915,
        0.9910291223959884,
        5.985845123287678,
        scale,
        r,
    );
    let rounds: Vec<_> = selected
        .iter()
        .enumerate()
        .map(|(i, &e)| (e, r * scale * (0.9 + 0.1 * (i % 2) as f64)))
        .collect();
    let out = blend_setback_network(&body, &rounds, 0.2 * r * scale).unwrap();
    verify(&out, 14);
}

#[test]
fn short_setbacks_preserve_contacts_away_from_the_cap() {
    use openkernel_model::blend_setback_network;
    for (scale, d, offset, r3, phase, r) in [
        (
            0.029377137907029335,
            0.24889577987880868,
            0.6079502108942729,
            0.9986296050404726,
            0.2784041651472795,
            0.007313284111071667,
        ),
        (
            0.026119043052197904,
            0.2870375662066829,
            0.40996322580342515,
            0.9877366782472984,
            1.6299952680805985,
            0.005226988688460821,
        ),
    ] {
        let (body, selected) = mixed_seam_body(d, offset, r3, phase, scale, r);
        let rounds: Vec<_> = selected
            .iter()
            .enumerate()
            .map(|(i, &e)| (e, r * scale * (0.9 + 0.1 * (i % 2) as f64)))
            .collect();
        let out = blend_setback_network(&body, &rounds, 0.2 * r * scale).unwrap();
        verify(&out, 14);
        assert!(tessellate(&out, &FacetOptions::new(0.002 * scale, 0.15))
            .unwrap()
            .is_closed());
    }
}

fn asymmetric_spherical_fan(n: usize) -> Body {
    spherical_fan(n, 0.3, 0.4)
}

fn spherical_fan(n: usize, amplitude: f64, phase: f64) -> Body {
    let mut body = None;
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        let d = 3. * (1. + amplitude * (i as f64 * 1.7 + phase).sin());
        let ball = sphere(
            &Frame::at(Vec3::new(a.cos(), a.sin(), 0.) * d),
            (d * d + 64.).sqrt(),
        )
        .unwrap();
        body = Some(match body {
            None => ball,
            Some(b) => intersect(&b, &ball).unwrap(),
        });
    }
    body.unwrap()
}

#[test]
fn curved_convex_corners_split_the_exact_spherical_offset_network() {
    for n in [4, 5, 6] {
        let body = asymmetric_spherical_fan(n);
        assert_eq!(body.vertices().count(), 2);
        assert!(body.vertices().all(|v| body.edges_at(v).len() == n));
        let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.3).unwrap();
        assert_eq!(out.faces().count(), 6 * n - 10);
        verify(&out, 12 * n - 24);
        assert!(mass_properties(&out).unwrap().volume < mass_properties(&body).unwrap().volume);
        // The retained walls are the original exact spherical supports.
        for f in body.faces() {
            let Surface::Sphere(s) = body
                .surface(body.face(f).surface.unwrap())
                .def
                .as_basic()
                .unwrap()
            else {
                panic!("sphere")
            };
            assert!(out.faces().any(
                |g| matches!(out.surface(out.face(g).surface.unwrap()).def.as_basic(),
                Some(Surface::Sphere(t)) if s.centre == t.centre && s.radius == t.radius)
            ));
        }
    }
}

#[test]
fn curved_split_corners_follow_scale_pose_and_reflection() {
    for scale in [1e-3, 1., 1e3] {
        let mut body = asymmetric_spherical_fan(4);
        let pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7).unwrap())
            .then(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap())
            .then(&Transform::translation(Vec3::new(3., -2., 1.) * scale));
        body.transform(&pose);
        body.set_resolution(body.res_size().max(64. * scale), body.res_linear())
            .unwrap();
        let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.3 * scale).unwrap();
        assert_eq!(out.res_size(), body.res_size());
        assert_eq!(out.res_linear(), body.res_linear());
        verify(&out, 24);
        assert!(mass_properties(&out).unwrap().volume < mass_properties(&body).unwrap().volume);
    }
}

#[test]
fn split_spherical_corners_keep_distinct_vertex_ownership_and_overflow_is_transactional() {
    use openkernel_topo::{
        AttributeDef, EntityRef, FieldKind, FieldValue, GroupKind, Owner, OwnerKind,
    };
    let mut body = asymmetric_spherical_fan(4);
    let def = body
        .add_attribute_def(AttributeDef::new(
            "pole",
            1,
            &OwnerKind::ALL,
            vec![FieldKind::Text],
        ))
        .unwrap();
    let group = body.add_group(GroupKind::Mixed);
    for v in body.vertices().collect::<Vec<_>>() {
        let top = body.position(v).z > 0.;
        body.add_attribute(
            def,
            v,
            vec![FieldValue::Text(if top { "top" } else { "bottom" }.into())],
        )
        .unwrap();
        if top {
            body.add_to_group(group, v).unwrap();
        }
    }
    let selected: Vec<_> = body.edges().collect();
    let out = blend_edges(&body, &selected, 0.3).unwrap();
    let def = out.find_attribute_def("pole").unwrap();
    assert_eq!(out.attributes_with(def).len(), 12);
    for id in out.attributes_with(def) {
        let attribute = out.attribute(id);
        let Owner::Entity(EntityRef::Vertex(v)) = attribute.owner else {
            panic!("vertex owner")
        };
        let FieldValue::Text(tag) = &attribute.fields[0] else {
            panic!("tag")
        };
        assert_eq!(out.position(v).z > 0., tag == "top");
    }
    assert_eq!(out.group(out.groups().next().unwrap()).members.len(), 6);
    let before = body.clone();
    assert!(matches!(
        blend_edges(&body, &selected, 9.),
        Err(BlendError::TooLarge(_))
    ));
    openkernel_topo::compare(&body, &before).unwrap();
}

#[test]
fn curved_split_core_uses_temporary_bounds_without_changing_resolution() {
    let mut body = asymmetric_spherical_fan(4);
    // The clipped body fits this box; its untrimmed supports do not.
    body.set_resolution(17., body.res_linear()).unwrap();
    assert!(check(&body).is_empty());
    let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.3).unwrap();
    assert_eq!(out.res_size(), 17.);
    assert_eq!(out.res_linear(), body.res_linear());
    verify(&out, 24);
}

#[test]
fn short_split_edges_and_curved_cut_witnesses_survive_oblique_reflections() {
    // Reduced failures from two spherical fan sweeps, including a tiny side witness.
    for (n, amplitude, phase, radius, scale, angle, reflected) in [
        (
            10,
            0.024780800266741773,
            1.982514570050367,
            0.16685233409077754,
            1.5409849511320692,
            2.8762269893899917,
            true,
        ),
        (
            8,
            0.045428081218666795,
            5.019033273159546,
            0.14031824812882293,
            12.494515610266603,
            1.4733900330590226,
            true,
        ),
        (
            10,
            0.013560319854496426,
            4.195418870549404,
            0.36718774394150877,
            0.6689104004749826,
            3.268981551050205,
            true,
        ),
        (
            4,
            0.1716007746902578,
            5.353076112583999,
            0.205596569774742,
            0.8713517796452936,
            0.8720635969856249,
            false,
        ),
        (
            4,
            0.10799853995681694,
            5.379204845664851,
            0.086432270749651,
            0.0014409753861146235,
            2.9559750769234756,
            false,
        ),
    ] {
        let mut body = spherical_fan(n, amplitude, phase);
        let mut pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), angle).unwrap());
        if reflected {
            pose = pose.then(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap());
        }
        let pose = pose.then(&Transform::translation(Vec3::new(3., -2., 1.) * scale));
        body.transform(&pose);
        body.set_resolution(body.res_size().max(64. * scale), body.res_linear())
            .unwrap();
        let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), radius * scale).unwrap();
        assert_eq!(out.faces().count(), 6 * n - 10);
        verify(&out, 12 * n - 24);
        assert!(mass_properties(&out).unwrap().volume < mass_properties(&body).unwrap().volume);
    }
}
