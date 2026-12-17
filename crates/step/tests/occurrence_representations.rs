use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, mass_properties};
use openkernel_step::{
    part21::{parse, Record, Value},
    read_graph, read_graph_for_healing, write_graph, AssemblyGraph, Component, Instance, Schema,
};
fn link(r: &Record, i: usize) -> u32 {
    let Value::Ref(id) = r.args[i] else {
        panic!("reference")
    };
    id
}
fn annotate(text: &str, physical: bool, associated: bool) -> String {
    let d = parse(text).unwrap();
    let mut extra = String::new();
    let mut next = d.data.keys().next_back().unwrap() + 1;
    let body = *d
        .data
        .iter()
        .find(|(_, rs)| rs[0].name == "MANIFOLD_SOLID_BREP")
        .unwrap()
        .0;
    for records in d.data.values() {
        let r = &records[0];
        if r.name != "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION" {
            continue;
        }
        let relationship = &d.data[&link(r, 0)];
        let pair = relationship
            .iter()
            .find(|r| r.name == "REPRESENTATION_RELATIONSHIP")
            .unwrap();
        let transform = relationship
            .iter()
            .find(|r| r.name == "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")
            .unwrap();
        let frame = link(&d.data[&link(transform, 0)][0], 3);
        let context = link(&d.data[&link(pair, 3)][0], 2);
        let item = if physical && !associated { body } else { frame };
        extra += &format!("#{next}=SHAPE_REPRESENTATION('',(#{item}),#{context});\n#{}=SHAPE_DEFINITION_REPRESENTATION(#{},#{next});\n", next+1,link(r,1));
        if associated {
            extra += &format!("#{}=SHAPE_REPRESENTATION('',(#{body}),#{context});\n#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{next},#{});\n",next+2,next+3,next+2);
        }
        next += 4;
    }
    text.replace("ENDSEC;\nEND-ISO", &(extra + "ENDSEC;\nEND-ISO"))
}
fn fixture(scale: f64) -> AssemblyGraph {
    AssemblyGraph {
        parts: vec![block(&Frame::world(), 0.02 * scale, 0.03 * scale, 0.04 * scale).unwrap()],
        assemblies: vec![
            vec![
                Instance {
                    part: Component::Assembly(1),
                    transform: Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.73)
                        .unwrap()
                        .then(&Transform::translation(Vec3::new(0.1, -0.2, 0.3) * scale)),
                },
                Instance {
                    part: Component::Assembly(1),
                    transform: Transform::translation(Vec3::Y * scale),
                },
            ],
            vec![
                Instance {
                    part: Component::Body(0),
                    transform: Transform::translation(Vec3::X * 0.05 * scale),
                },
                Instance {
                    part: Component::Body(0),
                    transform: Transform::translation(Vec3::Z * 0.06 * scale),
                },
            ],
        ],
    }
}
#[test]
fn occurrence_placement_representations_preserve_shared_instances() {
    for scale in [0.001, 1., 1000.] {
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let source = write_graph(&fixture(scale), schema).unwrap();
            let baseline = read_graph(&source).unwrap();
            let annotated = annotate(&source, false, false);
            assert_ne!(annotated, source);
            for actual in [
                read_graph(&annotated).unwrap(),
                read_graph_for_healing(&annotated, 1e-7).unwrap(),
            ] {
                assert_eq!(actual.assemblies, baseline.assemblies);
                assert_eq!(actual.parts.len(), 1);
                assert_eq!(actual.parts[0].census(), baseline.parts[0].census());
                assert!(openkernel_topo::check(&actual.parts[0]).is_empty());
                let (a, b) = (
                    mass_properties(&actual.parts[0]).unwrap(),
                    mass_properties(&baseline.parts[0]).unwrap(),
                );
                assert_eq!(a.volume, b.volume);
                assert_eq!(a.centre, b.centre);
            }
        }
    }
}
#[test]
fn occurrence_geometry_is_never_silently_discarded() {
    let source = write_graph(&fixture(1.), Schema::Ap242).unwrap();
    for associated in [false, true] {
        let changed = annotate(&source, true, associated);
        assert!(read_graph(&changed).is_err());
        assert!(read_graph_for_healing(&changed, 1e-7).is_err());
    }
}
