use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, mass_properties};
use openkernel_step::{
    read_graph, read_graph_for_healing, write_graph, AssemblyGraph, Component, Instance, Schema,
};
fn instance(part: Component, transform: Transform) -> Instance<Component> {
    Instance { part, transform }
}
#[test]
fn geometry_free_components_preserve_occurrences_and_frames() {
    for scale in [0.001, 1., 1000.] {
        let graph = AssemblyGraph {
            parts: vec![block(&Frame::world(), 0.02 * scale, 0.03 * scale, 0.04 * scale).unwrap()],
            assemblies: vec![
                vec![
                    instance(
                        Component::Assembly(1),
                        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7).unwrap(),
                    ),
                    instance(
                        Component::Assembly(1),
                        Transform::translation(Vec3::Y * 0.3 * scale),
                    ),
                    instance(
                        Component::Assembly(2),
                        Transform::translation(Vec3::Z * 0.2 * scale),
                    ),
                ],
                vec![
                    instance(
                        Component::Body(0),
                        Transform::translation(Vec3::X * 0.1 * scale),
                    ),
                    instance(
                        Component::Assembly(2),
                        Transform::translation(Vec3::Y * 0.2 * scale),
                    ),
                ],
                vec![],
            ],
        };
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let source = write_graph(&graph, schema).unwrap();
            for actual in [
                read_graph(&source).unwrap(),
                read_graph_for_healing(&source, 1e-7).unwrap(),
            ] {
                assert_eq!(actual.parts.len(), 1);
                assert_eq!(actual.assemblies.len(), 3);
                assert_eq!(actual.assemblies[2], vec![]);
                for (a, b) in actual.assemblies.iter().zip(&graph.assemblies) {
                    assert_eq!(a.len(), b.len());
                    for (a, b) in a.iter().zip(b) {
                        assert_eq!(a.part, b.part);
                        for p in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
                            assert!(
                                a.transform.point(p).distance(b.transform.point(p))
                                    < 1e-12 * scale.max(1.)
                            );
                        }
                    }
                }
                assert!(openkernel_topo::check(&actual.parts[0]).is_empty());
                assert!(
                    (mass_properties(&actual.parts[0]).unwrap().volume
                        / mass_properties(&graph.parts[0]).unwrap().volume
                        - 1.)
                        .abs()
                        < 1e-12
                );
                let again = read_graph(&write_graph(&actual, schema).unwrap()).unwrap();
                assert_eq!(again.assemblies.len(), actual.assemblies.len());
                for (a, b) in again.assemblies.iter().zip(&actual.assemblies) {
                    assert_eq!(a.len(), b.len());
                    for (a, b) in a.iter().zip(b) {
                        assert_eq!(a.part, b.part);
                        for point in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
                            assert!(
                                a.transform.point(point).distance(b.transform.point(point))
                                    < 1e-12 * scale.max(1.)
                            );
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn empty_geometry_does_not_hide_orphans_or_cycles() {
    let mut graph = AssemblyGraph {
        parts: vec![block(&Frame::world(), 1., 2., 3.).unwrap()],
        assemblies: vec![
            vec![instance(Component::Body(0), Transform::IDENTITY)],
            vec![],
        ],
    };
    assert!(write_graph(&graph, Schema::Ap242).is_err());
    graph.assemblies[0].push(instance(Component::Assembly(1), Transform::IDENTITY));
    graph.assemblies[1].push(instance(Component::Assembly(1), Transform::IDENTITY));
    assert!(write_graph(&graph, Schema::Ap242).is_err());
    graph.parts.clear();
    graph.assemblies = vec![
        vec![instance(Component::Assembly(1), Transform::IDENTITY)],
        vec![],
    ];
    assert!(write_graph(&graph, Schema::Ap242).is_err());
}
