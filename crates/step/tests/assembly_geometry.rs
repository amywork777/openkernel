use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, mass_properties, sphere};
use openkernel_step::{
    part21::{parse, Document, Record, Value},
    read_graph, read_graph_for_healing, write_graph, AssemblyGraph, Component, Instance, Schema,
};
use std::collections::BTreeSet;

fn link(record: &Record, index: usize) -> u32 {
    let Value::Ref(id) = record.args[index] else {
        panic!("reference")
    };
    id
}

fn representation_of(doc: &Document, product: u32) -> (u32, u32) {
    doc.data
        .iter()
        .find_map(|(&id, records)| {
            let record = &records[0];
            if record.name != "SHAPE_DEFINITION_REPRESENTATION" {
                return None;
            }
            let definition = &doc.data[&link(record, 0)][0];
            (link(definition, 2) == product).then(|| (id, link(record, 1)))
        })
        .unwrap()
}

// Move the first leaf's identity occurrence into its parent's own shape
// representation. The geometry is unchanged; the product now owns both
// geometry and child occurrences, as allowed by an ordinary representation.
fn inline_first_part(source: &str) -> String {
    let doc = parse(source).unwrap();
    let (&body, _) = doc
        .data
        .iter()
        .find(|(_, records)| records[0].name == "MANIFOLD_SOLID_BREP")
        .unwrap();
    let (&usage, record) = doc
        .data
        .iter()
        .filter(|(_, records)| records[0].name == "NEXT_ASSEMBLY_USAGE_OCCURRENCE")
        .map(|(id, records)| (id, &records[0]))
        .find(|(_, record)| {
            let (_, repr) = representation_of(&doc, link(record, 4));
            matches!(&doc.data[&repr][0].args[1], Value::List(items)
                if items.contains(&Value::Ref(body)))
        })
        .unwrap();
    let (_, parent_repr) = representation_of(&doc, link(record, 3));
    let (child_association, _) = representation_of(&doc, link(record, 4));
    let mut removed = BTreeSet::from([usage, child_association]);
    let (&placement_shape, _) = doc
        .data
        .iter()
        .find(|(_, records)| {
            records[0].name == "PRODUCT_DEFINITION_SHAPE" && link(&records[0], 2) == usage
        })
        .unwrap();
    removed.insert(placement_shape);
    for (&id, records) in &doc.data {
        if records[0].name == "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION"
            && link(&records[0], 1) == placement_shape
        {
            removed.insert(id);
        }
    }
    let parent = &doc.data[&parent_repr][0];
    let Value::List(items) = &parent.args[1] else {
        panic!("representation items")
    };
    let mut items: Vec<_> = items
        .iter()
        .map(|item| {
            let Value::Ref(id) = item else {
                panic!("representation item")
            };
            format!("#{id}")
        })
        .collect();
    items.push(format!("#{body}"));
    source
        .lines()
        .filter_map(|line| {
            let id = line
                .strip_prefix('#')
                .and_then(|s| s.split_once('='))
                .and_then(|(id, _)| id.parse::<u32>().ok());
            if id.is_some_and(|id| removed.contains(&id)) {
                None
            } else if id == Some(parent_repr) {
                Some(format!(
                    "#{parent_repr}=SHAPE_REPRESENTATION('',({}),#{});",
                    items.join(","),
                    link(parent, 2)
                ))
            } else {
                Some(line.to_owned())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn assembly_products_can_own_geometry_and_children() {
    for scale in [0.001, 1., 1000.] {
        for nested in [false, true] {
            let children = vec![
                Instance {
                    part: Component::Body(0),
                    transform: Transform::IDENTITY,
                },
                Instance {
                    part: Component::Body(1),
                    transform: Transform::translation(Vec3::new(0.05, 0.06, 0.07) * scale),
                },
            ];
            let assemblies = if nested {
                vec![
                    vec![
                        Instance {
                            part: Component::Assembly(1),
                            transform: Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                                .unwrap()
                                .then(&Transform::translation(Vec3::X * 0.1 * scale)),
                        },
                        Instance {
                            part: Component::Assembly(1),
                            transform: Transform::translation(Vec3::Y * 0.2 * scale),
                        },
                    ],
                    children,
                ]
            } else {
                vec![children]
            };
            let original = AssemblyGraph {
                parts: vec![
                    block(&Frame::world(), 0.02 * scale, 0.03 * scale, 0.04 * scale).unwrap(),
                    sphere(&Frame::world(), 0.01 * scale).unwrap(),
                ],
                assemblies,
            };
            for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
                let text = write_graph(&original, schema).unwrap();
                let baseline = read_graph(&text).unwrap();
                let source = inline_first_part(&text);
                for actual in [
                    read_graph(&source).unwrap(),
                    read_graph_for_healing(&source, 1e-7).unwrap(),
                ] {
                    assert_eq!(actual.assemblies, baseline.assemblies);
                    assert_eq!(actual.parts.len(), baseline.parts.len());
                    for (a, b) in baseline.parts.iter().zip(&actual.parts) {
                        assert_eq!(a.census(), b.census());
                        assert!(openkernel_topo::check(b).is_empty());
                        let (a, b) = (mass_properties(a).unwrap(), mass_properties(b).unwrap());
                        assert!((a.volume / b.volume - 1.).abs() < 1e-12);
                        assert!(a.centre.distance(b.centre) < 1e-12 * scale);
                    }
                }
            }
        }
    }
}
