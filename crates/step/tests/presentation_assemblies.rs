use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, mass_properties, sphere};
use openkernel_step::{
    part21::{parse, Value},
    read_for_healing, read_graph, read_graph_for_healing, read_text, write_graph, write_text,
    AssemblyGraph, Component, Error, Instance, Schema,
};

fn graph() -> AssemblyGraph {
    AssemblyGraph {
        parts: vec![
            block(&Frame::world(), 0.02, 0.03, 0.04).unwrap(),
            sphere(&Frame::world(), 0.01).unwrap(),
        ],
        assemblies: vec![
            vec![
                Instance {
                    part: Component::Assembly(1),
                    transform: Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                        .unwrap()
                        .then(&Transform::translation(Vec3::new(0.1, -0.2, 0.3))),
                },
                Instance {
                    part: Component::Body(0),
                    transform: Transform::translation(Vec3::new(-0.3, 0.2, 0.1)),
                },
            ],
            vec![
                Instance {
                    part: Component::Body(0),
                    transform: Transform::IDENTITY,
                },
                Instance {
                    part: Component::Body(1),
                    transform: Transform::translation(Vec3::new(0.05, 0.06, 0.07)),
                },
            ],
        ],
    }
}

fn with_view(source: &str, kind: &str, styled: bool, physical: bool) -> String {
    let document = parse(source).unwrap();
    let (representation, record) = document
        .data
        .iter()
        .flat_map(|(id, records)| records.iter().map(move |record| (id, record)))
        .find(|(_, r)| {
            matches!(
                r.name.as_str(),
                "SHAPE_REPRESENTATION" | "ADVANCED_BREP_SHAPE_REPRESENTATION"
            )
        })
        .unwrap();
    let Value::List(items) = &record.args[1] else {
        panic!("representation items")
    };
    let Value::Ref(placement) = items[0] else {
        panic!("representation placement")
    };
    let Value::Ref(context) = record.args[2] else {
        panic!("representation context")
    };
    let base = document.data.keys().next_back().unwrap() + 1;
    let map = base + 1;
    let style = base + 2;
    let view = base + 3;
    let item = if styled { style } else { base };
    let mut extra = format!(
        "\n#{base}=MAPPED_ITEM('view',#{map},#{placement});\n\
         #{map}=REPRESENTATION_MAP(#{placement},#{representation});\n\
         #{view}={kind}('',(#{item}),#{context});\n"
    );
    if styled {
        let ids: Vec<_> = (4..11).map(|i| base + i).collect();
        extra += &format!(
            "#{style}=STYLED_ITEM('',(#{}),#{base});\n\
             #{}=PRESENTATION_STYLE_ASSIGNMENT((#{}));\n\
             #{}=SURFACE_STYLE_USAGE(.BOTH.,#{});\n\
             #{}=SURFACE_SIDE_STYLE('',(#{}));\n\
             #{}=SURFACE_STYLE_FILL_AREA(#{});\n\
             #{}=FILL_AREA_STYLE('',(#{}));\n\
             #{}=FILL_AREA_STYLE_COLOUR('',#{});\n\
             #{}=COLOUR_RGB('',0.3,0.6,0.9);\n",
            ids[0],
            ids[0],
            ids[1],
            ids[1],
            ids[2],
            ids[2],
            ids[3],
            ids[3],
            ids[4],
            ids[4],
            ids[5],
            ids[5],
            ids[6],
            ids[6]
        );
    }
    if physical {
        extra += &format!(
            "#{}=SHAPE_REPRESENTATION('physical',(#{}),#{context});\n",
            base + 20,
            item
        );
    }
    let (head, tail) = source.rsplit_once("ENDSEC;").unwrap();
    format!("{head}{extra}ENDSEC;{tail}")
}

#[test]
fn presentation_views_do_not_add_assembly_occurrences() {
    let original = graph();
    for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
        let source = write_graph(&original, schema).unwrap();
        let baseline = read_graph(&source).unwrap();
        for kind in [
            "DRAUGHTING_MODEL",
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION",
        ] {
            for styled in [false, true] {
                let source = with_view(&source, kind, styled, false);
                assert!(
                    matches!(read_text(&source), Err(Error::Unsupported(feature))
                    if feature == "NEXT_ASSEMBLY_USAGE_OCCURRENCE")
                );
                for actual in [
                    read_graph(&source).unwrap(),
                    read_graph_for_healing(&source, 1e-7).unwrap(),
                ] {
                    assert_eq!(actual.assemblies, baseline.assemblies);
                    assert_eq!(actual.parts.len(), original.parts.len());
                    for (before, after) in original.parts.iter().zip(&actual.parts) {
                        assert!(openkernel_topo::check(after).is_empty());
                        assert_eq!(before.census(), after.census());
                        let a = mass_properties(before).unwrap();
                        let b = mass_properties(after).unwrap();
                        assert!((a.volume - b.volume).abs() < 1e-14);
                        assert!(a.centre.distance(b.centre) < 1e-12);
                    }
                }
            }
        }
    }
}

#[test]
fn physical_ownership_of_a_view_map_still_rejects() {
    let source = write_graph(&graph(), Schema::Ap214).unwrap();
    for styled in [false, true] {
        let source = with_view(
            &source,
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION",
            styled,
            true,
        );
        // The flat reader may encounter an assembly occurrence first.
        assert!(read_text(&source).is_err());
        for result in [read_graph(&source), read_graph_for_healing(&source, 1e-7)] {
            assert!(matches!(result, Err(Error::Unsupported(feature)) if feature=="MAPPED_ITEM"));
        }
    }
}

#[test]
fn physical_styled_map_ownership_still_rejects_independent_import() {
    let body = block(&Frame::world(), 0.02, 0.03, 0.04).unwrap();
    let source = with_view(
        &write_text(&body, Schema::Ap214).unwrap(),
        "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION",
        true,
        true,
    );
    for result in [read_text(&source), read_for_healing(&source, 1e-7)] {
        assert!(matches!(result, Err(Error::Unsupported(feature)) if feature=="MAPPED_ITEM"));
    }
}

#[test]
fn mechanical_presentation_does_not_duplicate_independent_geometry() {
    let body = block(&Frame::world(), 0.02, 0.03, 0.04).unwrap();
    let source = with_view(
        &write_text(&body, Schema::Ap214).unwrap(),
        "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION",
        true,
        false,
    );
    for parts in [
        read_text(&source).unwrap(),
        read_for_healing(&source, 1e-7).unwrap(),
    ] {
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].census(), body.census());
        assert!(openkernel_topo::check(&parts[0]).is_empty());
    }
}
