//! Original bilinear saddle with straight lines in its parameter domain.
use openkernel_geom::Curve;
use openkernel_math::Vec3;
use openkernel_step::{read_text, write_text, Schema};

fn saddle(diagonal: bool) -> String {
    let mut text = include_str!("corpus/quarter-cylinder.stp")
        .replace("#5=CYLINDRICAL_SURFACE('',#7,2.);", concat!(
            "#5=B_SPLINE_SURFACE_WITH_KNOTS('',1,1,((#201,#202),(#203,#204)),.UNSPECIFIED.,.F.,.F.,.F.,(2,2),(2,2),(0.,2.),(5.,9.),.UNSPECIFIED.);\n",
            "#201=CARTESIAN_POINT('',(10.,25.,30.));\n",
            "#202=CARTESIAN_POINT('',(10.,29.,30.));\n",
            "#203=CARTESIAN_POINT('',(12.,25.,40.));\n",
            "#204=CARTESIAN_POINT('',(12.,29.,48.));"))
        .replace("(15.,22.,30.)", "(10.,25.,30.)")
        .replace("(15.,20.,32.)", "(12.,25.,40.)")
        .replace("(19.,20.,32.)", "(12.,29.,48.)")
        .replace("(19.,22.,30.)", "(10.,29.,30.)")
        .replace("1.5707963267948966", "2.")
        .replace("#41=CIRCLE('',#45,2.);", "#41=LINE('',#11,#210);")
        .replace("#42=LINE('',#12,#47);", "#42=LINE('',#12,#211);")
        .replace("#43=CIRCLE('',#46,2.);", "#43=LINE('',#13,#212);")
        .replace("#44=LINE('',#14,#48);", "#44=LINE('',#14,#213);")
        .replace("#99=", concat!(
            "#210=VECTOR('',#220,1.);\n#211=VECTOR('',#221,1.);\n",
            "#212=VECTOR('',#222,1.);\n#213=VECTOR('',#223,1.);\n",
            "#220=DIRECTION('',(2.,0.,10.));\n#221=DIRECTION('',(0.,4.,8.));\n",
            "#222=DIRECTION('',(-2.,0.,-18.));\n#223=DIRECTION('',(0.,-4.,0.));\n#99="));
    if diagonal {
        text = text.replace("#41=LINE('',#11,#210);", concat!(
                "#41=B_SPLINE_CURVE_WITH_KNOTS('',2,(#11,#230,#13),.UNSPECIFIED.,.F.,.F.,(3,3),(0.,1.),.UNSPECIFIED.);\n",
                "#230=CARTESIAN_POINT('',(11.,27.,35.));"))
            .replace("(#21,#22,#23,#24)", "(#21,#23,#24)")
            .replace("#15,#16,#31", "#15,#17,#31")
            .replace("#91=DIRECTION('',(1.,0.));", "#91=DIRECTION('',(2.,4.));");
    }
    text
}

#[test]
fn straight_uv_lines_lift_exactly_on_a_curved_spline() {
    for diagonal in [false, true] {
        for scale in [0.001, 1.] {
            let file = if scale == 1. {
                saddle(diagonal).replace("SI_UNIT(.MILLI.,.METRE.)", "SI_UNIT($,.METRE.)")
            } else {
                saddle(diagonal)
            };
            let control = read_text(&file.replace("PCURVE_S1", "CURVE_3D"))
                .unwrap()
                .remove(0);
            let body = read_text(&file).unwrap().remove(0);
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!(body.census().edges, if diagonal { 3 } else { 4 });
            for edge in body.edges() {
                let (Curve::Sp(curve), _) = body.edge_curve(edge).unwrap() else {
                    panic!()
                };
                let span = body.edge_interval(edge).unwrap();
                for k in 0..=16 {
                    let t = span.at(k as f64 / 16.);
                    let uv = curve.uv_curve().point(t);
                    let expected = Vec3::new(10. + uv.x, 20. + uv.y, 30. + uv.x * uv.y) * scale;
                    assert!(curve.point(t).distance(expected) < 1e-11 * scale);
                }
            }
            let roundtrip = read_text(&write_text(&body, Schema::Ap214).unwrap())
                .unwrap()
                .remove(0);
            assert_eq!(roundtrip.census(), body.census());
            let a = openkernel_model::mass_properties(&body).unwrap();
            let b = openkernel_model::mass_properties(&roundtrip).unwrap();
            let c = openkernel_model::mass_properties(&control).unwrap();
            assert!((a.area / b.area - 1.).abs() < 1e-10);
            assert!((a.area / c.area - 1.).abs() < 1e-10);
            assert!(a.centre.distance(c.centre) < 1e-10 * scale);
        }
    }
}

#[test]
fn uv_lines_must_cross_the_finite_spline_domain() {
    for bad in [
        saddle(false).replace(
            "#71=CARTESIAN_POINT('',(0.,5.));",
            "#71=CARTESIAN_POINT('',(0.,10.));",
        ),
        saddle(false).replace("#91=DIRECTION('',(1.,0.));", "#91=DIRECTION('',(0.,0.));"),
        saddle(false).replace("#81=VECTOR('',#91,1.);", "#81=VECTOR('',#91,0.);"),
        saddle(false).replace("#91=DIRECTION('',(1.,0.));", "#91=DIRECTION('',(1.,-1.));"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn uv_line_offsets_magnitudes_and_edge_sense_preserve_the_trim() {
    for file in [
        saddle(false)
            .replace(
                "#71=CARTESIAN_POINT('',(0.,5.));",
                "#71=CARTESIAN_POINT('',(-2.,5.));",
            )
            .replace("#81=VECTOR('',#91,1.);", "#81=VECTOR('',#91,4.);"),
        saddle(false)
            .replace("#91=DIRECTION('',(1.,0.));", "#91=DIRECTION('',(-3.,0.));")
            .replace("#15,#16,#31,.T.", "#15,#16,#31,.F."),
    ] {
        let b = read_text(&file).unwrap().remove(0);
        let e = b.edges().next().unwrap();
        let (c, _) = b.edge_curve(e).unwrap();
        let interval = b.edge_interval(e).unwrap();
        assert!(
            c.point(interval.start)
                .distance(Vec3::new(0.010, 0.025, 0.030))
                < 1e-12
        );
        assert!(
            c.point(interval.end)
                .distance(Vec3::new(0.012, 0.025, 0.040))
                < 1e-12
        );
        let control = read_text(&saddle(false)).unwrap().remove(0);
        let a = openkernel_model::mass_properties(&b).unwrap();
        let z = openkernel_model::mass_properties(&control).unwrap();
        assert!((a.area / z.area - 1.).abs() < 1e-10);
    }
}
