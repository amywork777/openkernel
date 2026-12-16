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
                Some(Surface::Nurbs(_))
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
