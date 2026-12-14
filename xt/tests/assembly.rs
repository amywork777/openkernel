use openkernel_math::Vec3;
use openkernel_xt::{read_assembly, read_text, write_assembly};

// Two occurrences, one reflected, translated, then scaled. The reverse
// list attached to the part has the opposite order to the assembly list.
fn pair() -> String {
    include_str!("corpus/sphere.x_t")
        .replace(
            "12 1 6",
            concat!(
                "10 1 8 0 0 0 0 0 0 0 1000 1e-8 0 0 0 1 0 1 11\n",
                " 11 11 2 0 1 20 0 1 12 0 0 12\n",
                " 11 12 7 0 1 20 13 1 0 11 11 0\n",
                " 100 13 8 12 0 0 -1 0 0 0 1 0 0 0 1 4 5 6 2 15 ?\n",
                "12 20 6"
            ),
        )
        .replace("1e3 1e-8 0", "1e3 1e-8 12")
        .replace("19 2 1 0 1 3", "19 2 1 0 20 3")
        .replace("19 3 2 0 1 0", "19 3 2 0 20 0")
        .replace("13 6 4 0 1 0", "13 6 4 0 20 0")
        .replace("70 9 0 1 0", "70 9 0 20 0")
}
#[test]
fn shared_definition_and_transform_order() {
    assert!(read_text(&pair()).is_err());
    let a = read_assembly(&pair()).unwrap();
    assert_eq!(a.parts.len(), 1);
    assert_eq!(a.instances.len(), 2);
    assert_eq!(a.instances[0].part, 0);
    assert_eq!(a.instances[1].part, 0);
    assert!(a.instances[0].transform.is_none());
    let (id, t) = a.instances[1].transform.unwrap();
    assert_eq!(id, 8);
    assert_eq!(t.point(Vec3::new(1., -2., 3.)), Vec3::new(6., 6., 18.));
    let saved = write_assembly(&a).unwrap();
    let b = read_assembly(&saved).unwrap();
    assert_eq!(a.instances, b.instances);
    openkernel_topo::compare(&a.parts[0], &b.parts[0]).unwrap();
    assert_eq!(saved, write_assembly(&b).unwrap());
}
#[test]
fn reject_broken_occurrences_and_bad_transforms() {
    for (a, b) in [
        ("0 11 11 0", "0 11 12 0"),
        ("1 12 0 0 12", "1 11 0 0 12"),
        ("20 13 1", "20 13 20"),
        ("8 12 0 0", "8 11 0 0"),
        ("8 12 0 0", "7 12 0 0"),
        ("-1 0 0 0 1", "-1 1 0 0 1"),
        ("6 2 15 ?", "6 2 7 ?"),
        ("6 2 15 ?", "6 0 15 ?"),
        ("6 2 15 ?", "6 2 15 0 0 1"),
    ] {
        let bad = pair().replace(a, b);
        assert_ne!(bad, pair());
        assert!(read_assembly(&bad).is_err(), "{a}");
    }
    let mut a = read_assembly(&pair()).unwrap();
    a.instances[1].part = 1;
    assert!(write_assembly(&a).is_err());
    a.instances[1].part = 0;
    a.instances[1].id = a.instances[0].id;
    assert!(write_assembly(&a).is_err());
}

#[test]
fn interleaved_rotated_occurrences_use_part_local_ids() {
    use openkernel_math::Transform;
    use openkernel_xt::Instance;
    let mut a = read_assembly(&pair()).unwrap();
    let block = read_text(include_str!("corpus/block.x_t"))
        .unwrap()
        .remove(0);
    a.parts.push(block);
    let turn = Transform::rotation(Vec3::X, Vec3::Z, 0.4)
        .unwrap()
        .then(&Transform::scaling(Vec3::Y, 3.).unwrap());
    a.instances.insert(
        1,
        Instance {
            id: 4,
            part: 1,
            transform: Some((6, turn)),
        },
    );
    let copy = read_assembly(&write_assembly(&a).unwrap()).unwrap();
    assert_eq!(copy.parts.len(), 2);
    assert_eq!(
        copy.instances.iter().map(|i| i.part).collect::<Vec<_>>(),
        [0, 1, 0]
    );
    let decoded = copy.instances[1].transform.unwrap().1;
    for v in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
        assert!(decoded.point(v).distance(turn.point(v)) < 1e-12);
    }
    for (part, restored) in a.parts.iter().zip(copy.parts.iter()) {
        openkernel_topo::compare(part, restored).unwrap();
    }
}

#[test]
fn shared_subassembly_reuses_an_occurrence_chain_across_levels() {
    use openkernel_xt::{read_graph, write_graph, Component};
    // Top product references a subassembly twice plus the sphere. The
    // subassembly references that same sphere, under a different local ID.
    let source = pair()
        .replace("1 20 0 1 12 0 0 12", "1 30 0 1 12 0 12 0")
        .replace("1 20 13 1 0 11 11 0", "1 30 13 1 14 11 0 11")
        .replace("1e3 1e-8 12", "1e3 1e-8 31")
        .replace(
            "12 20 6",
            concat!(
                "11 14 4 0 1 20 0 1 0 12 0 31\n",
                " 10 30 2 0 0 0 0 0 0 0 1000 1e-8 11 0 0 1 0 1 31\n",
                " 11 31 2 0 1 20 0 30 0 0 14 0\n",
                " 12 20 6"
            ),
        );
    assert!(read_assembly(&source).is_err());
    let mut graph = read_graph(&source).unwrap();
    assert_eq!(graph.parts.len(), 1);
    assert_eq!(graph.assemblies.len(), 2);
    assert_eq!(
        graph.assemblies[0]
            .instances
            .iter()
            .map(|i| i.part)
            .collect::<Vec<_>>(),
        [
            Component::Assembly(1),
            Component::Assembly(1),
            Component::Body(0)
        ]
    );
    assert_eq!(graph.assemblies[1].instances[0].part, Component::Body(0));
    let file = write_graph(&graph).unwrap();
    let restored = read_graph(&file).unwrap();
    assert_eq!(restored.assemblies, graph.assemblies);
    openkernel_topo::compare(&restored.parts[0], &graph.parts[0]).unwrap();
    assert_eq!(write_graph(&restored).unwrap(), file);
    assert!(read_graph(&source.replace("1 20 0 30", "1 1 0 30")).is_err());
    assert!(read_graph(&source.replace("0 12 0 31", "0 12 0 0")).is_err());
    graph.assemblies[1].instances[0].part = Component::Assembly(1);
    assert!(write_graph(&graph).is_err());
    graph.assemblies[1].instances[0].part = Component::Assembly(0);
    assert!(write_graph(&graph).is_err());
}

#[test]
fn deep_dag_does_not_expand_into_individual_leaf_paths() {
    use openkernel_xt::{
        read_graph, write_graph, AssemblyDefinition, AssemblyGraph, Component, Instance,
    };
    let levels = 2048;
    let graph = AssemblyGraph {
        parts: read_text(include_str!("corpus/sphere.x_t")).unwrap(),
        assemblies: (0..levels)
            .map(|i| {
                let part = if i + 1 == levels {
                    Component::Body(0)
                } else {
                    Component::Assembly(i + 1)
                };
                AssemblyDefinition {
                    highest_id: 2,
                    size: 1000.,
                    resolution: 1e-8,
                    instances: (1..=2)
                        .map(|id| Instance {
                            id,
                            part,
                            transform: None,
                        })
                        .collect(),
                }
            })
            .collect(),
    };
    let file = write_graph(&graph).unwrap();
    let restored = read_graph(&file).unwrap();
    assert_eq!(restored.assemblies, graph.assemblies);
    assert_eq!(restored.parts.len(), 1);
}

#[test]
fn rewrite_validates_both_assembly_link_orders() {
    use openkernel_xt::rewrite_text;
    let saved = rewrite_text(&pair()).unwrap();
    assert_eq!(rewrite_text(&saved).unwrap(), saved);
    assert_eq!(
        read_assembly(&saved).unwrap().instances,
        read_assembly(&pair()).unwrap().instances
    );
    for bad in [
        pair().replace("0 11 11 0", "0 11 12 0"),
        pair().replace("1 12 0 0 12", "1 11 0 0 12"),
    ] {
        assert!(rewrite_text(&bad).is_err());
    }
}

#[test]
fn application_words_remain_attached_to_occurrences_and_transform() {
    use openkernel_xt::{read_graph, read_graph_with_user_fields, rewrite_text};
    let tagged = pair()
        .replace("_120060\n", "_120061\n")
        .replace("0 1 11\n", "0 1 11 -1\n")
        .replace("0 0 12\n", "0 0 12 -11\n")
        .replace("0 11 11 0\n", "0 11 11 0 -12\n")
        .replace("?\n12", "?-13\n 12")
        .replace("0 2 0 0\n", "0 2 0 0 -20\n")
        .replace("V19", "V-2 19")
        .replace("S13", "S-3 13")
        .replace("2 7\n", "2 7 -5\n")
        .replace("3 0\n 53", "3 0 -6\n 53")
        .replace("1 0 0\n 14", "1 0 0 -8\n 14")
        .replace("0 5\n 70", "0 5 -7\n 70")
        .replace("T74", "T-9 74");
    assert!(read_graph(&tagged).is_err());
    let plain = read_graph(&pair()).unwrap();
    let saved = rewrite_text(&tagged).unwrap();
    for text in [&tagged, &saved] {
        let (g, words) = read_graph_with_user_fields(text).unwrap();
        assert_eq!(g.assemblies, plain.assemblies);
        openkernel_topo::compare(&g.parts[0], &plain.parts[0]).unwrap();
        assert_eq!(words.len(), 12);
        for i in [1, 2, 3, 5, 6, 7, 8, 9, 11, 12, 13, 20] {
            assert_eq!(words[&i], [-(i as i32)]);
        }
    }
    assert_eq!(rewrite_text(&saved).unwrap(), saved);
}
