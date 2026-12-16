use openkernel_math::Frame;
use openkernel_model::{block, heal_body, mass_properties, HealOptions};
use openkernel_step::{read_for_healing, read_text, write_text, Schema};
use openkernel_topo::{check, FaultCode};

#[test]
fn repair_decode_preserves_faults_until_explicit_native_healing() {
    let source = write_text(&block(&Frame::world(), 2., 3., 4.).unwrap(), Schema::Ap242).unwrap();
    let face = source
        .lines()
        .find(|s| s.contains("ADVANCED_FACE("))
        .unwrap();
    let altered = if face.ends_with(",.T.);") {
        face.replace(",.T.);", ",.F.);")
    } else {
        face.replace(",.F.);", ",.T.);")
    };
    assert_ne!(face, altered);
    let broken = source.replace(face, &altered);
    assert!(read_text(&broken).is_err());
    let raw = read_for_healing(&broken, 1e-7).unwrap().remove(0);
    assert!(check(&raw)
        .iter()
        .any(|f| f.code == FaultCode::LoopOrientation));
    let repaired = heal_body(
        &raw,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(repaired.report.repaired_orientations, 1);
    assert!(repaired.report.after_faults.is_empty());
    assert!((mass_properties(&repaired.body).unwrap().volume - 24.).abs() < 1e-10);
    for t in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(read_for_healing(&source, t).is_err());
    }
    assert!(read_for_healing("not STEP", 1e-7).is_err());
}

#[test]
fn complex_presentation_views_do_not_instantiate_mapped_geometry() {
    let source = write_text(&block(&Frame::world(), 2., 3., 4.).unwrap(), Schema::Ap242).unwrap();
    let repr = source
        .lines()
        .find(|s| s.contains("ADVANCED_BREP_SHAPE_REPRESENTATION("))
        .unwrap();
    let (left, args) = repr
        .split_once("ADVANCED_BREP_SHAPE_REPRESENTATION")
        .unwrap();
    let complex = format!(
        "{left}(ADVANCED_BREP_SHAPE_REPRESENTATION() REPRESENTATION{} SHAPE_REPRESENTATION());",
        args.trim_end_matches(';')
    );
    let source = source.replace(repr, &complex);
    assert!(
        (mass_properties(&read_text(&source).unwrap()[0])
            .unwrap()
            .volume
            - 24.)
            .abs()
            < 1e-10
    );
    let extra="\n#90001=MAPPED_ITEM('drawing',#90002,#90003);\n#90002=REPRESENTATION_MAP(#90003,#90004);\n#90003=AXIS2_PLACEMENT_3D('',#90005,$,$);\n#90005=CARTESIAN_POINT('',(0.,0.,0.));\n#90004=SHAPE_REPRESENTATION('',(),#90006);\n#90006=(GEOMETRIC_REPRESENTATION_CONTEXT(3) REPRESENTATION_CONTEXT('',''));\n#90007=(DRAUGHTING_MODEL() REPRESENTATION('',(#90001),#90006) SHAPE_REPRESENTATION() TESSELLATED_SHAPE_REPRESENTATION());\n";
    let (head, tail) = source.rsplit_once("ENDSEC;").unwrap();
    let drawing = format!("{head}{extra}ENDSEC;{tail}");
    assert_eq!(read_text(&drawing).unwrap().len(), 1);
    let geometry = drawing.replace(
        "#90004=SHAPE_REPRESENTATION('',(),",
        "#90004=SHAPE_REPRESENTATION('',(#90001),",
    );
    assert!(
        matches!(read_text(&geometry),Err(openkernel_step::Error::Unsupported(s)) if s=="MAPPED_ITEM")
    );
}

#[test]
fn identified_feature_maps_do_not_create_physical_occurrences() {
    let source = write_text(&block(&Frame::world(), 2., 3., 4.).unwrap(), Schema::Ap242).unwrap();
    let extra="\n#90001=MAPPED_ITEM('',#90002,#90003);\n#90002=REPRESENTATION_MAP(#90003,#90004);\n#90003=AXIS2_PLACEMENT_3D('',#90005,$,$);\n#90005=CARTESIAN_POINT('',(0.,0.,0.));\n#90004=SHAPE_REPRESENTATION('',(#90003),#90006);\n#90006=(GEOMETRIC_REPRESENTATION_CONTEXT(3) REPRESENTATION_CONTEXT('',''));\n#90007=ITEM_IDENTIFIED_REPRESENTATION_USAGE('',$,#90008,#90004,SET_REPRESENTATION_ITEM((#90001)));\n#90008=SHAPE_ASPECT('feature',$,#90009,.T.);\n#90009=PRODUCT_DEFINITION_SHAPE('',$,#90010);\n#90010=PRODUCT_DEFINITION('','',#90011,#90012);\n";
    let (head, tail) = source.rsplit_once("ENDSEC;").unwrap();
    let metadata = format!("{head}{extra}ENDSEC;{tail}");
    assert_eq!(read_text(&metadata).unwrap().len(), 1);
    let physical = metadata.replace(
        "#90004=SHAPE_REPRESENTATION('',(#90003),",
        "#90004=SHAPE_REPRESENTATION('',(#90003,#90001),",
    );
    assert!(
        matches!(read_text(&physical),Err(openkernel_step::Error::Unsupported(s)) if s=="MAPPED_ITEM")
    );
}
