use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, intersect, mass_properties, sphere, subtract, tessellate, FacetOptions,
};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare};

#[test]
fn rolling_strips_and_vertex_caps_survive_native_exchange() {
    let convex = [Vec3::Y, Vec3::Z]
        .into_iter()
        .fold(sphere(&Frame::at(Vec3::X * 3.), 8.).unwrap(), |b, axis| {
            intersect(&b, &sphere(&Frame::at(axis * 3.), 8.).unwrap()).unwrap()
        });
    let bores = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .zip([7., 7.2, 7.4])
        .fold(sphere(&Frame::world(), 18.).unwrap(), |b, (axis, r)| {
            subtract(
                &b,
                &cylinder(&Frame::from_z(-axis * 50., axis).unwrap(), r, 100.).unwrap(),
            )
            .unwrap()
        });
    for source in [convex, bores] {
        let edges: Vec<_> = source
            .edges()
            .filter(|&e| source.edge(e).ends.is_some())
            .collect();
        let body = blend_edges(&source, &edges, 0.4).unwrap();
        let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
        compare(&body, &restored).unwrap();
        let step = write_text(&body, Schema::Ap242).unwrap();
        let restored = read_text(&step).unwrap().remove(0);
        assert_eq!(check(&restored), []);
        assert_eq!(restored.census().faces, body.census().faces);
        assert_eq!(
            restored
                .regions()
                .filter(|&r| restored.region(r).solid)
                .count(),
            1
        );
        assert!(tessellate(&restored, &FacetOptions::new(0.05, 0.15))
            .unwrap()
            .is_closed());
        let a = mass_properties(&body).unwrap();
        let b = mass_properties(&restored).unwrap();
        assert!((a.volume - b.volume).abs() < 5e-8 * a.volume);
        assert!((a.area - b.area).abs() < 5e-8 * a.area);
        assert!(a.centre.distance(b.centre) < 1e-7);
    }
}

#[test]
fn multiple_spherical_holes_keep_surface_parameter_traces() {
    use openkernel_step::part21::{parse, Value};
    let body = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().fold(
        sphere(&Frame::world(), 18.).unwrap(),
        |b, axis| {
            subtract(
                &b,
                &cylinder(&Frame::from_z(-axis * 50., axis).unwrap(), 7., 100.).unwrap(),
            )
            .unwrap()
        },
    );
    let step = write_text(&body, Schema::Ap242).unwrap();
    let document = parse(&step).unwrap();
    let mut holes = 0;
    for edge in document
        .data
        .values()
        .flatten()
        .filter(|r| r.name == "EDGE_CURVE")
    {
        let Value::Ref(curve) = &edge.args[3] else {
            panic!("edge geometry")
        };
        let curve = &document.data[curve][0];
        if curve.name != "SURFACE_CURVE" {
            continue;
        }
        let Value::Ref(master) = &curve.args[1] else {
            panic!("space curve")
        };
        if document.data[master][0].name != "CIRCLE" {
            continue;
        }
        let Value::List(traces) = &curve.args[2] else {
            panic!("associated geometry")
        };
        assert!(traces.iter().any(|trace| {
            let Value::Ref(id) = trace else { return false };
            let pc = &document.data[id][0];
            if pc.name != "PCURVE" {
                return false;
            }
            let Value::Ref(support) = &pc.args[1] else {
                return false;
            };
            document.data[support][0].name == "SPHERICAL_SURFACE"
        }));
        holes += 1;
    }
    // The two aligned latitude circles are exact without added pcurves;
    // the four oblique holes require their checked sphere traces.
    assert_eq!(holes, 4);
}

#[test]
fn variable_and_setback_caps_survive_step_exchange() {
    use openkernel_model::{blend_setback_network, blend_variable_network, block};
    let source = block(&Frame::world(), 10., 13., 16.).unwrap();
    let edges: Vec<_> = source.edges().collect();
    let vertices: std::collections::BTreeMap<_, _> = source
        .vertices()
        .enumerate()
        .map(|(i, v)| (v, 0.3 + 0.05 * (i % 4) as f64))
        .collect();
    let variable: Vec<_> = edges
        .iter()
        .map(|&e| (e, source.edge_ends(e).unwrap().map(|v| vertices[&v])))
        .collect();
    let setback: Vec<_> = edges
        .iter()
        .enumerate()
        .map(|(i, &e)| (e, 0.3 + 0.05 * (i % 3) as f64))
        .collect();
    for body in [
        blend_variable_network(&source, &variable).unwrap(),
        blend_setback_network(&source, &setback, 1.5).unwrap(),
    ] {
        let step = write_text(&body, Schema::Ap242).unwrap();
        let out = read_text(&step).unwrap().remove(0);
        assert_eq!(check(&out), []);
        assert!(tessellate(&out, &FacetOptions::new(0.05, 0.15))
            .unwrap()
            .is_closed());
        assert_eq!(out.census().faces, body.census().faces);
        let a = mass_properties(&body).unwrap();
        let b = mass_properties(&out).unwrap();
        assert!((a.volume - b.volume).abs() < 5e-8 * a.volume);
        assert!((a.area - b.area).abs() < 5e-8 * a.area);
    }
}

#[test]
fn mixed_and_higher_valence_caps_survive_step_exchange() {
    use openkernel_model::{block, unite};
    let balls = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| sphere(&Frame::at(v * 3.), 8.).unwrap());
    let mixed = intersect(&unite(&balls[0], &balls[1]).unwrap(), &balls[2]).unwrap();
    let cavity = subtract(
        &block(&Frame::at(Vec3::new(0., 0., -20.)), 40., 40., 40.).unwrap(),
        &mixed,
    )
    .unwrap();
    let mut higher = sphere(&Frame::at(Vec3::X * 3.), 8.).unwrap();
    for i in 1..5 {
        let a = std::f64::consts::TAU * i as f64 / 5.;
        higher = intersect(
            &higher,
            &sphere(&Frame::at(Vec3::new(a.cos(), a.sin(), 0.) * 3.), 8.).unwrap(),
        )
        .unwrap();
    }
    for source in [mixed, cavity, higher] {
        let edges: Vec<_> = source
            .edges()
            .filter(|&e| {
                source.faces_of_edge(e).iter().all(|&f| {
                    matches!(
                        source
                            .surface(source.face(f).surface.unwrap())
                            .def
                            .as_basic(),
                        Some(openkernel_geom::Surface::Sphere(_))
                    )
                })
            })
            .collect();
        let body = blend_edges(&source, &edges, 0.3).unwrap();
        let out = read_text(&write_text(&body, Schema::Ap242).unwrap())
            .unwrap()
            .remove(0);
        assert_eq!(check(&out), []);
        assert_eq!(out.census().faces, body.census().faces);
        assert!(tessellate(&out, &FacetOptions::new(0.05, 0.15))
            .unwrap()
            .is_closed());
        let a = mass_properties(&body).unwrap();
        let b = mass_properties(&out).unwrap();
        assert!((a.volume - b.volume).abs() < 5e-8 * a.volume);
        assert!((a.area - b.area).abs() < 5e-8 * a.area);
    }
}

#[test]
fn split_curved_offset_corners_keep_caps_through_native_exchange() {
    let n = 5;
    let mut body = None;
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        let d = 3. * (1. + 0.3 * (i as f64 * 1.7 + 0.4).sin());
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
    let body = body.unwrap();
    let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), 0.3).unwrap();
    assert_eq!(out.faces().count(), 20);
    let xt = openkernel_xt::write_text(&[&out], &Default::default()).unwrap();
    compare(&out, &openkernel_xt::read_text(&xt).unwrap().remove(0)).unwrap();
    let restored = read_text(&write_text(&out, Schema::Ap242).unwrap())
        .unwrap()
        .remove(0);
    assert_eq!(check(&restored), []);
    assert_eq!(restored.faces().count(), 20);
    assert!(tessellate(&restored, &FacetOptions::new(0.05, 0.15))
        .unwrap()
        .is_closed());
    let a = mass_properties(&out).unwrap();
    let b = mass_properties(&restored).unwrap();
    assert!((a.volume - b.volume).abs() < a.volume * 1e-9);
    assert!((a.area - b.area).abs() < a.area * 1e-9);
    assert!(a.centre.distance(b.centre) < 1e-8);
}

#[test]
fn bounded_spherical_circle_arcs_keep_parameter_traces() {
    use openkernel_geom::Curve;
    use openkernel_step::part21::{parse, Value};
    for scale in [0.1, 1., 10.] {
        let body = [Vec3::Y, Vec3::Z].into_iter().fold(
            sphere(&Frame::at(Vec3::X * (3. * scale)), 8. * scale).unwrap(),
            |b, axis| {
                intersect(
                    &b,
                    &sphere(&Frame::at(axis * (3. * scale)), 8. * scale).unwrap(),
                )
                .unwrap()
            },
        );
        assert!(body.edges().all(|e| body.edge_ends(e).is_some()
            && matches!(body.edge_curve(e).unwrap().0, Curve::Circle(_))));
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let text = write_text(&body, schema).unwrap();
            let document = parse(&text).unwrap();
            let mut traced = 0;
            for edge in document
                .data
                .values()
                .flatten()
                .filter(|r| r.name == "EDGE_CURVE")
            {
                let Value::Ref(curve) = &edge.args[3] else {
                    panic!("edge geometry")
                };
                let curve = &document.data[curve][0];
                assert_eq!(curve.name, "SURFACE_CURVE");
                let Value::Ref(master) = &curve.args[1] else {
                    panic!("space curve")
                };
                assert_eq!(document.data[master][0].name, "CIRCLE");
                let Value::List(traces) = &curve.args[2] else {
                    panic!("associated geometry")
                };
                assert!(!traces.is_empty());
                for trace in traces {
                    let Value::Ref(id) = trace else {
                        panic!("trace reference")
                    };
                    let pc = &document.data[id][0];
                    assert_eq!(pc.name, "PCURVE");
                    let Value::Ref(support) = &pc.args[1] else {
                        panic!("trace support")
                    };
                    assert_eq!(document.data[support][0].name, "SPHERICAL_SURFACE");
                }
                traced += 1;
            }
            assert_eq!(traced, body.edges().count());
            let restored = read_text(&text).unwrap().remove(0);
            assert!(check(&restored).is_empty());
            let before = mass_properties(&body).unwrap();
            let after = mass_properties(&restored).unwrap();
            assert!((before.volume - after.volume).abs() < 1e-10 * before.volume);
        }
    }
}
