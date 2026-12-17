//! Original Boolean constructions with non-simple corner fans.
use openkernel_geom::Curve;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_variable, intersect, mass_properties, sphere, tessellate, unite, FacetOptions,
};
use openkernel_topo::{check, Body};

fn mixed_spheres(mode: usize, scale: f64, frame: &Frame) -> Body {
    let balls: Vec<_> = (0..4)
        .map(|i| {
            let a = std::f64::consts::FRAC_PI_2 * i as f64;
            let d = 3. * (1. + 0.15 * (i as f64 * 1.7 + 0.4).sin()) * scale;
            sphere(
                &Frame::at(frame.point(a.cos() * d, a.sin() * d, 0.)),
                (64. * scale * scale + d * d).sqrt(),
            )
            .unwrap()
        })
        .collect();
    if mode == 1 {
        intersect(
            &unite(&balls[0], &balls[1]).unwrap(),
            &unite(&balls[2], &balls[3]).unwrap(),
        )
        .unwrap()
    } else {
        unite(
            &intersect(&balls[0], &balls[1]).unwrap(),
            &intersect(&balls[2], &balls[3]).unwrap(),
        )
        .unwrap()
    }
}

fn verify_strip(b: &Body, scale: f64) {
    assert_eq!(check(b), []);
    assert_eq!(b.regions().filter(|&r| b.region(r).solid).count(), 1);
    assert_eq!(b.faces().count(), 5);
    assert_eq!(b.vertices().count(), 6);
    assert!(tessellate(b, &FacetOptions::new(0.02 * scale, 0.15))
        .unwrap()
        .is_closed());
    // Two longitudinal wall contacts are tangent. The four stopping trims
    // lie on both supports, but are deliberately sharp until later blending.
    let mut rails = 0;
    let mut stops = 0;
    for e in b.edges() {
        let (c, _) = b.edge_curve(e).unwrap();
        let rail = matches!(c, Curve::Nurbs(_));
        if !rail && !matches!(c, Curve::Trimmed(_)) {
            continue;
        }
        if rail {
            rails += 1;
        } else {
            stops += 1;
        }
        let span = b.edge_interval(e).unwrap();
        for i in 0..=16 {
            let p = c.point(span.at(i as f64 / 16.));
            let ns: Vec<_> = b
                .faces_of_edge(e)
                .iter()
                .map(|&f| {
                    let s = b
                        .surface(b.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) < b.res_linear());
                    b.face_normal(f, u, v).unwrap()
                })
                .collect();
            if rail {
                assert!(ns[0].distance(ns[1]) < 2e-5);
            }
        }
    }
    assert_eq!((rails, stops), (2, 4));
}

#[test]
fn single_rolls_split_mixed_four_way_stops_at_all_scales_and_poses() {
    for (scale, frame) in [
        (0.1, Frame::world()),
        (1., Frame::at(Vec3::new(7., -3., 11.))),
        (
            10.,
            Frame::from_z(Vec3::new(12., -4., 8.), Vec3::new(1., 2., 3.)).unwrap(),
        ),
    ] {
        for mode in [1, 2] {
            let b = mixed_spheres(mode, scale, &frame);
            assert_eq!(check(&b), []);
            assert!(b.vertices().all(|v| b.edges_at(v).len() == 4));
            let volume = mass_properties(&b).unwrap().volume;
            for e in b.edges() {
                let rounded = blend_variable(&b, e, [0.2 * scale; 2]).unwrap();
                verify_strip(&rounded, scale);
                let after = mass_properties(&rounded).unwrap().volume;
                assert!((volume - after).abs() / volume < 0.001);
            }
        }
    }
}

#[test]
fn varying_roll_radius_and_corner_metadata_survive_a_split_stop() {
    use openkernel_topo::{AttributeDef, FieldKind, FieldValue, GroupKind, OwnerKind};
    let mut b = mixed_spheres(1, 1., &Frame::world());
    let v = b.vertices().next().unwrap();
    let def = b
        .add_attribute_def(AttributeDef::new(
            "stop",
            1,
            &OwnerKind::ALL,
            vec![FieldKind::Text],
        ))
        .unwrap();
    b.add_attribute(def, v, vec![FieldValue::Text("junction".into())])
        .unwrap();
    let group = b.add_group(GroupKind::Mixed);
    b.add_to_group(group, v).unwrap();
    let e = b.edges().next().unwrap();
    let out = blend_variable(&b, e, [0.15, 0.25]).unwrap();
    verify_strip(&out, 1.);
    let def = out
        .attribute_defs()
        .find(|&d| out.attribute_def(d).name == "stop")
        .unwrap();
    assert_eq!(out.attributes_with(def).len(), 3);
    assert_eq!(out.group(out.groups().next().unwrap()).members.len(), 3);
    assert_eq!(check(&b), []);
}

fn quadric_fan(n: usize, mixed: bool, scale: f64, frame: &Frame) -> Body {
    let bodies: Vec<_> = (0..n)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / n as f64;
            let n = frame.vector(angle.cos(), angle.sin(), 0.);
            let axis = frame.z().cross(n);
            let d = 3. * (1. + 0.15 * (i as f64 * 1.7 + 0.4).sin()) * scale;
            let r = (64. * scale * scale + d * d).sqrt();
            let centre = frame.origin() + n * d;
            if mixed && i % 2 == 0 {
                sphere(&Frame::at(centre), r).unwrap()
            } else {
                openkernel_model::cylinder(
                    &Frame::from_z(centre - axis * (30. * scale), axis).unwrap(),
                    r,
                    60. * scale,
                )
                .unwrap()
            }
        })
        .collect();
    bodies
        .iter()
        .skip(1)
        .fold(bodies[0].clone(), |a, b| intersect(&a, b).unwrap())
}

fn verify_network(b: &Body, scale: f64) {
    assert_eq!(check(b), []);
    assert!(tessellate(b, &FacetOptions::new(0.02 * scale, 0.15))
        .unwrap()
        .is_closed());
    for e in b.edges() {
        let (c, _) = b.edge_curve(e).unwrap();
        let span = b.edge_interval(e).unwrap();
        for i in 0..=12 {
            let p = c.point(span.at(i as f64 / 12.));
            let normals: Vec<_> = b
                .faces_of_edge(e)
                .iter()
                .map(|&f| {
                    let s = b
                        .surface(b.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) < b.res_linear());
                    b.face_normal(f, u, v).unwrap()
                })
                .collect();
            assert!(normals[0].distance(normals[1]) < 2e-5, "edge {e:?}");
        }
    }
}

#[test]
fn non_spherical_offset_cores_split_higher_valence_corners() {
    for (n, mixed) in [
        (4, false),
        (5, false),
        (6, false),
        (4, true),
        (5, true),
        (6, true),
    ] {
        for (scale, frame) in [
            (0.1, Frame::world()),
            (1., Frame::world()),
            (
                10.,
                Frame::from_z(Vec3::new(12., -4., 8.), Vec3::new(1., 2., 3.)).unwrap(),
            ),
        ] {
            let b = quadric_fan(n, mixed, scale, &frame);
            assert_eq!(check(&b), []);
            assert!(b.vertices().all(|v| b.edges_at(v).len() == n));
            let rounded =
                openkernel_model::blend_edges(&b, &b.edges().collect::<Vec<_>>(), 0.2 * scale)
                    .unwrap_or_else(|e| panic!("n={n} mixed={mixed} scale={scale}: {e:?}"));
            assert_eq!(rounded.faces().count(), n + 5 * (n - 2));
            verify_network(&rounded, scale);
            let before = mass_properties(&b).unwrap().volume;
            let after = mass_properties(&rounded).unwrap().volume;
            assert!(after < before && after > before * 0.99);
        }
    }
}

#[test]
fn split_stops_preserve_unrelated_acorns_and_reject_consuming_shared_ones() {
    for shared in [true, false] {
        let mut body = mixed_spheres(1, 1., &Frame::world());
        body.set_kind(openkernel_topo::BodyKind::General);
        let vertex = if shared {
            body.vertices().next().unwrap()
        } else {
            let point = body.add_point(Vec3::new(12., 13., 14.));
            body.add_vertex(point)
        };
        let original = body.position(vertex);
        let shell = body.add_shell(body.exterior());
        body.set_acorn_vertex(shell, Some(vertex));
        assert_eq!(check(&body), []);
        let edge = body.edges().next().unwrap();
        let result = blend_variable(&body, edge, [0.2; 2]);
        if shared {
            assert!(result.is_err());
        } else {
            let result = result.unwrap();
            assert_eq!(check(&result), []);
            let acorns: Vec<_> = result
                .shells()
                .filter_map(|s| result.shell(s).vertex)
                .collect();
            assert_eq!(acorns.len(), 1);
            assert_eq!(result.position(acorns[0]), original);
            assert_eq!(result.faces().count(), 5);
        }
        assert_eq!(body.shell(shell).vertex, Some(vertex));
        assert_eq!(body.position(vertex), original);
        assert_eq!(check(&body), []);
    }
}
