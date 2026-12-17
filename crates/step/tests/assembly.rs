use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, sphere};
use openkernel_step::{read_assembly, write_assembly, Assembly, Instance, Schema};

fn fixture() -> Assembly {
    let parts = vec![
        block(&Frame::world(), 1., 2., 3.).unwrap(),
        sphere(&Frame::world(), 1.).unwrap(),
    ];
    let angle = Transform::rotation(Vec3::ZERO, Vec3::Y, 0.8).unwrap();
    let offset = Transform::translation(Vec3::new(-1., 2., 8.));
    let instances = vec![
        Instance {
            part: 0,
            transform: Transform::IDENTITY,
        },
        Instance {
            part: 1,
            transform: offset,
        },
        Instance {
            part: 0,
            transform: angle.then(&offset),
        },
    ];
    Assembly { parts, instances }
}

#[test]
fn repeated_parts_retain_placements_in_all_protocols() {
    let a = fixture();
    for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
        let file = write_assembly(&a, schema).unwrap();
        assert_eq!(file.matches("=MANIFOLD_SOLID_BREP(").count(), 2);
        assert_eq!(file.matches("=NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(), 3);
        assert!(openkernel_step::read_text(&file).is_err());
        let b = read_assembly(&file).unwrap();
        assert_eq!(b.parts.len(), 2);
        assert_eq!(b.instances.len(), 3);
        for (i, j) in a.instances.iter().zip(&b.instances) {
            assert_eq!(i.part, j.part);
            assert_eq!(a.parts[i.part].census(), b.parts[j.part].census());
            for p in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
                assert!(i.transform.point(p).distance(j.transform.point(p)) < 1e-12);
            }
        }
    }
}
#[test]
fn reject_nonrigid_transforms_and_ambiguous_structure() {
    let mut a = fixture();
    let file = write_assembly(&a, Schema::Ap214).unwrap();
    assert!(
        read_assembly(&file.replacen("ITEM_DEFINED_TRANSFORMATION", "BAD_PLACEMENT", 1)).is_err()
    );
    assert!(read_assembly(&file.replacen(
        "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION",
        "UNRELATED",
        1
    ))
    .is_err());
    a.instances[0].transform = Transform::reflection(Vec3::ZERO, Vec3::Y).unwrap();
    assert!(write_assembly(&a, Schema::Ap214).is_err());
    a.instances[0].transform = Transform::scaling(Vec3::ZERO, 1.01).unwrap();
    assert!(write_assembly(&a, Schema::Ap214).is_err());
}

#[test]
fn thousands_of_placements_share_two_definitions() {
    let mut a = fixture();
    a.instances = (0..2048)
        .map(|i| Instance {
            part: i % 2,
            transform: Transform::translation(Vec3::new((i % 64) as f64, (i / 64) as f64, 1.)),
        })
        .collect();
    let text = write_assembly(&a, Schema::Ap214).unwrap();
    let b = read_assembly(&text).unwrap();
    assert_eq!(b.parts.len(), 2);
    assert_eq!(b.instances, a.instances);
    let mm = text.replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)");
    let converted = read_assembly(&mm).unwrap();
    assert!(
        converted.instances[2047]
            .transform
            .offset()
            .distance(Vec3::new(0.063, 0.031, 0.001))
            < 1e-14
    );
}

#[test]
fn source_frame_is_inverted_before_the_parent_placement() {
    let mut a = fixture();
    a.parts.truncate(1);
    a.instances = vec![Instance {
        part: 0,
        transform: Transform::translation(10. * Vec3::X),
    }];
    let file = write_assembly(&a, Schema::Ap214).unwrap();
    // The child origin is shifted by +2 along X. Its local X points
    // along world Y. A point at (2,1,0) therefore has local coords (1,0,0).
    let transform = file
        .lines()
        .find(|s| s.contains("=ITEM_DEFINED_TRANSFORMATION("))
        .unwrap();
    let from = transform.split(',').nth(2).unwrap();
    let anchor = file
        .lines()
        .find(|s| s.starts_with(&format!("{from}=AXIS2_PLACEMENT_3D(")))
        .unwrap();
    let changed=file.replace(anchor,&format!("{from}=AXIS2_PLACEMENT_3D('',#9997,#9998,#9999);\n#9997=CARTESIAN_POINT('',(2.,0.,0.));\n#9998=DIRECTION('',(0.,0.,1.));\n#9999=DIRECTION('',(0.,1.,0.));"));
    let b = read_assembly(&changed).unwrap();
    let mapped = b.instances[0].transform.point(Vec3::new(2., 1., 0.));
    assert!(mapped.distance(11. * Vec3::X) < 1e-12);
}

#[test]
fn repeated_subassemblies_retain_local_frames_without_flattening() {
    use openkernel_step::{
        read_graph, write_graph, AssemblyGraph,
        Component::{Assembly as Sub, Body},
    };
    let turn = Transform::rotation(Vec3::ZERO, Vec3::Z, std::f64::consts::FRAC_PI_2).unwrap();
    let local = Transform::translation(3. * Vec3::X);
    let inst = |part, transform| Instance { part, transform };
    let mut graph = AssemblyGraph {
        parts: fixture().parts,
        assemblies: vec![
            vec![
                inst(Sub(1), turn),
                inst(Sub(1), Transform::IDENTITY),
                inst(Body(0), local),
            ],
            vec![inst(Body(0), local), inst(Body(1), turn)],
        ],
    };
    for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
        let file = write_graph(&graph, schema).unwrap();
        assert_eq!(file.matches("=NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(), 5);
        assert_eq!(file.matches("=MANIFOLD_SOLID_BREP(").count(), 2);
        assert!(read_assembly(&file).is_err());
        let result = read_graph(&file).unwrap();
        assert_eq!(result.parts.len(), 2);
        assert_eq!(result.assemblies, graph.assemblies);
        let child = result.assemblies[1][0].transform;
        let parent = result.assemblies[0][0].transform;
        assert!(child.then(&parent).point(Vec3::X).distance(Vec3::Y * 4.) < 1e-12);
    }
    graph.assemblies[1].push(inst(Sub(1), Transform::IDENTITY));
    assert!(write_graph(&graph, Schema::Ap214).is_err());
    graph.assemblies[1].pop();
    graph
        .assemblies
        .push(vec![inst(Sub(2), Transform::IDENTITY)]);
    assert!(write_graph(&graph, Schema::Ap214).is_err());
}

#[test]
fn invalid_child_links_and_unplaced_products_are_rejected() {
    use openkernel_step::read_graph;
    let text = write_assembly(&fixture(), Schema::Ap214).unwrap();
    let usage = text
        .lines()
        .find(|line| line.contains("=NEXT_ASSEMBLY_USAGE_OCCURRENCE("))
        .unwrap();
    let fields: Vec<_> = usage.split(',').collect();
    let pair = format!("{},{}", fields[3], fields[4]);
    for child in [fields[3], "#9999999"] {
        let wrong = usage.replace(&pair, &format!("{},{child}", fields[3]));
        let bad = text.replace(usage, &wrong);
        assert_ne!(bad, text);
        assert!(read_graph(&bad).is_err());
    }
    let orphan = text.replace(
        "ENDSEC;\nEND-ISO",
        concat!(
            "#999990=PRODUCT_DEFINITION('spare','',#1,#2);\n",
            "#999991=PRODUCT_DEFINITION_SHAPE('','',#999990);\n",
            "#999992=SHAPE_REPRESENTATION('',(),#2);\n",
            "#999993=SHAPE_DEFINITION_REPRESENTATION(#999991,#999992);\n",
            "ENDSEC;\nEND-ISO"
        ),
    );
    assert_ne!(orphan, text);
    assert!(read_graph(&orphan).is_err());
}

#[test]
fn disconnected_pattern_parts_keep_regions_voids_and_definition_sharing() {
    use openkernel_model::{hollow, linear_pattern, mass_properties};
    use openkernel_step::{read_graph, write_graph, AssemblyGraph, Component};
    for cavity in [false, true] {
        let b = block(&Frame::world(), 1., 2., 3.).unwrap();
        let b = if cavity {
            hollow(&b, 0.1, &[]).unwrap()
        } else {
            b
        };
        let row = linear_pattern(&b, Vec3::X * 2., 3).unwrap();
        let expected = mass_properties(&row).unwrap();
        let graph = AssemblyGraph {
            parts: vec![row],
            assemblies: vec![
                vec![
                    Instance {
                        part: Component::Assembly(1),
                        transform: Transform::translation(Vec3::Y * 5.),
                    },
                    Instance {
                        part: Component::Body(0),
                        transform: Transform::IDENTITY,
                    },
                ],
                vec![
                    Instance {
                        part: Component::Body(0),
                        transform: Transform::translation(Vec3::X * 7.),
                    },
                    Instance {
                        part: Component::Body(0),
                        transform: Transform::rotation(Vec3::ZERO, Vec3::Z, 0.7).unwrap(),
                    },
                ],
            ],
        };
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let mut text = write_graph(&graph, schema).unwrap();
            for _ in 0..2 {
                let decoded = read_graph(&text).unwrap();
                assert_eq!(decoded.parts.len(), 1);
                assert_eq!(decoded.assemblies, graph.assemblies);
                let copy = &decoded.parts[0];
                assert_eq!(openkernel_topo::check(copy), []);
                assert_eq!(copy.census(), graph.parts[0].census());
                let m = mass_properties(copy).unwrap();
                assert!((m.volume / expected.volume - 1.).abs() < 1e-10);
                assert!((m.area / expected.area - 1.).abs() < 1e-10);
                assert!(m.centre.distance(expected.centre) < 1e-10);
                text = write_graph(&decoded, schema).unwrap();
            }
            // Flat import intentionally returns independent solids.
            let text = openkernel_step::write_text(&graph.parts[0], schema).unwrap();
            assert_eq!(openkernel_step::read_text(&text).unwrap().len(), 3);
        }
    }
}

#[test]
fn associated_brep_and_reversed_placement_frames() {
    let original = fixture();
    let mut text = write_assembly(&original, Schema::Ap214).unwrap();
    // Separate each definition's coordinate representation from its geometry.
    let lines: Vec<_> = text
        .lines()
        .filter(|line| line.contains("=ADVANCED_BREP_SHAPE_REPRESENTATION("))
        .map(str::to_owned)
        .collect();
    for (i, line) in lines.iter().enumerate() {
        let (id, definition) = line.split_once('=').unwrap();
        let (_, rest) = definition.split_once(",(").unwrap();
        let (items, context) = rest.split_once("),").unwrap();
        let anchor = items.split(',').next().unwrap();
        let rid = 90000 + i * 2;
        text = text.replace(line, &format!("{id}=SHAPE_REPRESENTATION('',({anchor}),{context}\n#{rid}={definition}\n#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',{id},#{rid});", rid+1));
    }
    // Both orientations of the placement's two reference frames are valid.
    let lines: Vec<_> = text
        .lines()
        .filter(|line| line.contains("=ITEM_DEFINED_TRANSFORMATION("))
        .map(str::to_owned)
        .collect();
    for line in lines {
        let fields: Vec<_> = line.trim_end_matches(");").split(',').collect();
        text = text.replace(
            &line,
            &format!("{},{},{},{});", fields[0], fields[1], fields[3], fields[2]),
        );
    }
    let actual = read_assembly(&text).unwrap();
    assert_eq!(actual.parts.len(), original.parts.len());
    for (a, b) in actual.instances.iter().zip(&original.instances) {
        for point in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
            assert!(a.transform.point(point).distance(b.transform.point(point)) < 1e-12);
        }
    }
}

#[test]
fn assembly_repair_decode_preserves_faults_sharing_and_metric_budget() {
    use openkernel_model::{heal_body, mass_properties, HealOptions};
    use openkernel_step::{read_graph, read_graph_for_healing};
    use openkernel_topo::{check, FaultCode};
    let source = write_assembly(&fixture(), Schema::Ap242).unwrap();
    for (source, scale) in [
        (source.clone(), 1.),
        (
            source.replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)"),
            0.001,
        ),
    ] {
        let baseline = read_graph(&source).unwrap();
        let face = source
            .lines()
            .find(|l| l.contains("ADVANCED_FACE("))
            .unwrap();
        let changed = if face.ends_with(",.T.);") {
            face.replace(",.T.);", ",.F.);")
        } else {
            face.replace(",.F.);", ",.T.);")
        };
        let broken = source.replace(face, &changed);
        assert!(read_graph(&broken).is_err());
        let graph = read_graph_for_healing(&broken, 1e-7).unwrap();
        assert_eq!(graph.parts.len(), 2);
        assert_eq!(graph.assemblies, baseline.assemblies);
        assert!(check(&graph.parts[0])
            .iter()
            .any(|f| f.code == FaultCode::LoopOrientation));
        assert!(graph.parts[0].res_linear() >= 1e-7);
        let healed = heal_body(
            &graph.parts[0],
            &HealOptions {
                rebuild_pcurves: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(healed.report.after_faults.is_empty());
        assert_eq!(healed.report.repaired_orientations, 1);
        assert!(
            (mass_properties(&healed.body).unwrap().volume / (6. * scale * scale * scale) - 1.)
                .abs()
                < 1e-10
        );
        assert!(read_graph_for_healing(
            &source.replace("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION", "BAD_PLACEMENT"),
            1e-7
        )
        .is_err());
        for budget in [0., -1., f64::NAN, f64::INFINITY] {
            assert!(read_graph_for_healing(&source, budget).is_err());
        }
    }
    assert!(read_graph_for_healing("not STEP", 1e-7).is_err());
}
