//! Hand-built band, including an explicit parameter seam.
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::check;

const BAND: &str = "ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('Band'),'2;1');
FILE_NAME('band.step','2026-12-14T00:00:00',('Astra'),('OpenKernel'),'manual','OpenKernel','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));
ENDSEC;
DATA;
#1=AXIS2_PLACEMENT_3D('',#2,$,$);
#2=CARTESIAN_POINT('',(0.,0.,0.));
#3=AXIS2_PLACEMENT_3D('',#4,$,$);
#4=CARTESIAN_POINT('',(0.,0.,2.));
#5=CYLINDRICAL_SURFACE('',#1,1.);
#6=VERTEX_POINT('',#7);
#7=CARTESIAN_POINT('',(1.,0.,0.));
#8=VERTEX_POINT('',#9);
#9=CARTESIAN_POINT('',(1.,0.,2.));
#10=EDGE_CURVE('',#6,#6,#11,.T.);
#11=CIRCLE('',#1,1.);
#12=EDGE_CURVE('',#8,#8,#13,.T.);
#13=CIRCLE('',#3,1.);
#14=EDGE_CURVE('',#6,#8,#15,.T.);
#15=SEAM_CURVE('',#16,(#20,#21),.PCURVE_S1.);
#16=LINE('',#7,#17);
#17=VECTOR('',#18,1.);
#18=DIRECTION('',(0.,0.,1.));
#20=PCURVE('',#5,#22);
#21=PCURVE('',#5,#23);
#22=DEFINITIONAL_REPRESENTATION('',(#24),#30);
#23=DEFINITIONAL_REPRESENTATION('',(#25),#30);
#24=LINE('',#26,#28);
#25=LINE('',#27,#28);
#26=CARTESIAN_POINT('',(0.,0.));
#27=CARTESIAN_POINT('',(6.283185307179586,0.));
#28=VECTOR('',#29,1.);
#29=DIRECTION('',(0.,1.));
#30=(GEOMETRIC_REPRESENTATION_CONTEXT(2) PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('',''));
#31=ORIENTED_EDGE('',*,*,#10,.T.);
#32=ORIENTED_EDGE('',*,*,#14,.T.);
#33=ORIENTED_EDGE('',*,*,#12,.F.);
#34=ORIENTED_EDGE('',*,*,#14,.F.);
#35=EDGE_LOOP('',(#31,#32,#33,#34));
#36=FACE_BOUND('',#35,.T.);
#37=ADVANCED_FACE('',(#36),#5,.T.);
#38=OPEN_SHELL('',(#37));
#39=SHELL_BASED_SURFACE_MODEL('',(#38));
#40=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.));
ENDSEC;
END-ISO-10303-21;";

#[test]
fn seam_pair_becomes_two_rings() {
    let body = read_text(BAND).unwrap().remove(0);
    assert_eq!(check(&body), []);
    let c = body.census();
    assert_eq!((c.faces, c.edges, c.vertices), (1, 2, 0));
    assert_eq!(body.face(body.faces().next().unwrap()).loops.len(), 2);
    let file = write_text(&body, Schema::Ap214).unwrap();
    assert_eq!(read_text(&file).unwrap()[0].census(), c);
}

#[test]
fn malformed_seam_does_not_disappear() {
    for bad in [
        BAND.replace("#14,.F.", "#14,.T."),
        BAND.replace("#20,#21", "#20,#20"),
        BAND.replace("#31,#32,#33", "#32,#31,#33"),
        BAND.replace("#21=PCURVE('',#5", "#21=PCURVE('',#6"),
        BAND.replace("#26=CARTESIAN_POINT('',(0.", "#26=CARTESIAN_POINT('',(1."),
    ] {
        assert_ne!(bad, BAND);
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn closed_edges_keep_vertices_at_physical_junctions() {
    // A full cylinder wall can encode its seam as an ordinary space edge.
    // Its two circles must retain their vertices in the four-fin boundary.
    let text = BAND.replace(
        "#15=SEAM_CURVE('',#16,(#20,#21),.PCURVE_S1.);",
        "#15=LINE('',#7,#17);",
    );
    let body = read_text(&text).unwrap().remove(0);
    assert!(check(&body).is_empty());
    let c = body.census();
    assert_eq!((c.faces, c.edges, c.vertices), (1, 3, 2));
    let copy = read_text(&write_text(&body, Schema::Ap214).unwrap())
        .unwrap()
        .remove(0);
    assert!(check(&copy).is_empty());
}

#[test]
fn explicit_tolerance_repairs_only_bounded_closed_edge_gaps() {
    use openkernel_step::read_with_tolerance;
    let text = BAND.replace("(1.,0.,0.)", "(1.00000005,0.,0.)");
    assert!(read_text(&text).is_err());
    let body = read_with_tolerance(&text, 1e-7).unwrap().remove(0);
    assert!(check(&body).is_empty());
    assert_eq!(body.res_linear(), 1e-7);
    assert!(read_with_tolerance(&text, 1e-9).is_err());
    for invalid in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(read_with_tolerance(&text, invalid).is_err());
    }
    let large = BAND.replace("(1.,0.,0.)", "(1.001,0.,0.)");
    assert!(read_with_tolerance(&large, 1e-7).is_err());
}
