//! Parameter and Cartesian trims on original analytic sheet fixtures.
use openkernel_geom::Curve;
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare, Sense};
use std::f64::consts::FRAC_PI_2;

fn quarter() -> String {
    include_str!("corpus/quarter-cylinder.stp")
        .replace("#31=SURFACE_CURVE('',#41,(#51),.PCURVE_S1.);",
            "#31=SURFACE_CURVE('',#201,(#51),.CURVE_3D.);
             #201=TRIMMED_CURVE('',#41,(#11,PARAMETER_VALUE(0.)),(PARAMETER_VALUE(1.5707963267948966),#12),.T.,.PARAMETER.);")
        .replace("#32=SURFACE_CURVE('',#42,(#52),.PCURVE_S1.);",
            "#32=TRIMMED_CURVE('',#42,(PARAMETER_VALUE(2.)),(PARAMETER_VALUE(0.)),.F.,.PARAMETER.);")
        .replace("#16,#17,#32,.T.", "#16,#17,#32,.F.")
        .replace("#47=VECTOR('',#9,1.)", "#47=VECTOR('',#9,2.)")
        .replace("#33=SURFACE_CURVE('',#43,(#53),.PCURVE_S1.);",
            "#33=TRIMMED_CURVE('',#43,(#13),(#14),.T.,.CARTESIAN.);")
        .replace("#34=SURFACE_CURVE('',#44,(#54),.PCURVE_S1.);",
            "#34=TRIMMED_CURVE('',#44,(#14),(#11),.T.,.UNSPECIFIED.);")
}

#[test]
fn trims_keep_line_vector_lengths_and_conic_angles() {
    let body = read_text(&quarter()).unwrap().remove(0);
    let mut arcs = 0;
    for e in body.edges() {
        let (Curve::Trimmed(t), sense) = body.edge_curve(e).unwrap() else {
            panic!("expected a trim")
        };
        assert_eq!(sense, Sense::Positive);
        let expected = match t.basis() {
            Curve::Circle(_) => {
                arcs += 1;
                FRAC_PI_2
            }
            Curve::Line(_) => 0.004,
            _ => panic!(),
        };
        assert!((t.interval().length() - expected).abs() < 1e-12);
        let ends = body.edge_ends(e).unwrap();
        for (v, p) in ends.into_iter().zip(t.ends()) {
            assert!(p.distance(body.position(v)) < 1e-12);
        }
    }
    assert_eq!(arcs, 2);
    let file = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&file).unwrap().remove(0);
    compare(&body, &xt).unwrap();
    let step = write_text(&xt, Schema::Ap214).unwrap();
    let parts = read_text(&step).unwrap();
    assert!(check(&parts[0]).is_empty());
    assert_eq!(parts[0].census().edges, 4);
}

#[test]
fn full_turn_with_reversed_basis_sense() {
    let file = include_str!("corpus/disc.stp")
        .replace("#12,#12,#13,.T.", "#12,#12,#1001,.F.")
        .replace(
            "#13=CIRCLE",
            "#1001=TRIMMED_CURVE('',#13,(#14),(#14),.F.,.CARTESIAN.);\n#13=CIRCLE",
        );
    let b = read_text(&file).unwrap().remove(0);
    let e = b.edges().next().unwrap();
    let (Curve::Trimmed(t), sense) = b.edge_curve(e).unwrap() else {
        panic!()
    };
    assert!(t.is_whole());
    assert_eq!(sense, Sense::Positive);
    assert!(b.edge_ends(e).is_none());
}

#[test]
fn reject_cyclic_trims_invalid_limits_and_contradictory_endpoints() {
    let text = quarter();
    for (from, to) in [
        ("#41,(#11,", "#201,(#11,"),
        ("(#11,PARAMETER_VALUE", "(#12,PARAMETER_VALUE"),
        ("(#13),(#14)", "(#12),(#14)"),
        ("(PARAMETER_VALUE(2.))", "(PARAMETER_VALUE(0.))"),
        ("(PARAMETER_VALUE(2.))", "(PARAMETER_VALUE(3.))"),
        ("1.5707963267948966),#12", "7.853981633974483),#12"),
        ("(#14),(#11)", "(#14,#14),(#11)"),
        (".CARTESIAN.", ".INVALID."),
        (".CARTESIAN.", ".PARAMETER."),
    ] {
        let bad = text.replace(from, to);
        assert_ne!(bad, text);
        assert!(read_text(&bad).is_err(), "{from} => {to}");
    }
}

#[test]
fn across_seam_and_inside_polynomial_basis() {
    // The first circle's local x axis bisects the arc. Its endpoints
    // are on either side of the seam. The line is the central half
    // of a longer B-spline whose native parameters run from 0 to 4.
    let file = quarter()
        .replace("#101,#9,#10", "#101,#9,#301")
        .replace("#45=AXIS", "#301=DIRECTION('',(0.,1.,1.));\n#45=AXIS")
        .replace("#11,PARAMETER_VALUE(0.)", "#11,PARAMETER_VALUE(5.497787143782138)")
        .replace("1.5707963267948966),#12", "0.7853981633974483),#12")
        .replace("#42=LINE('',#12,#47);",
            "#302=CARTESIAN_POINT('',(13.,20.,32.));
             #303=CARTESIAN_POINT('',(21.,20.,32.));
             #42=B_SPLINE_CURVE_WITH_KNOTS('',1,(#302,#303),.UNSPECIFIED.,.F.,.F.,(2,2),(0.,4.),.UNSPECIFIED.);")
        .replace("#42,(PARAMETER_VALUE(2.)),(PARAMETER_VALUE(0.))", "#42,(PARAMETER_VALUE(3.)),(PARAMETER_VALUE(1.))");
    let b = read_text(&file).unwrap().remove(0);
    let mut spline = false;
    let mut seam = false;
    for e in b.edges() {
        let (Curve::Trimmed(t), _) = b.edge_curve(e).unwrap() else {
            panic!()
        };
        if matches!(t.basis(), Curve::Nurbs(_)) {
            assert_eq!((t.interval().low, t.interval().high), (1., 3.));
            spline = true;
        }
        if t.interval().high > std::f64::consts::TAU {
            assert!((t.interval().length() - FRAC_PI_2).abs() < 1e-12);
            seam = true;
        }
    }
    assert!(spline && seam);
    let back = read_text(&write_text(&b, Schema::Ap203).unwrap()).unwrap();
    assert!(check(&back[0]).is_empty());
}
