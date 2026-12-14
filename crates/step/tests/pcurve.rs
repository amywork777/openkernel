use openkernel_geom::Curve;
use openkernel_math::Vec3;
use openkernel_step::{read_text, write_text, Schema};

fn disc() -> String {
    // A disc in the YZ plane, with the local +X along +Y. The secondary
    // 3D circle uses a different reference direction in the same plane.
    include_str!("corpus/disc.stp")
        .replace("#12,#12,#13","#12,#12,#30")
        .replace("#1,2.","#29,2.")
        .replace("#2,$,$","#2,#15,#16")
        .replace("(0.,0.,0.)","(10.,20.,30.)")
        .replace("(0.,2.,0.)","(10.,20.,32.)")
        .replace("SI_UNIT($,", "SI_UNIT(.MILLI.,")
        .replace("#100=",concat!(
          "#15=DIRECTION('',(1.,0.,0.));\n#16=DIRECTION('',(0.,1.,0.));\n",
          "#17=DIRECTION('',(0.,0.,1.));\n#29=AXIS2_PLACEMENT_3D('',#2,#15,#17);\n",
          "#30=SURFACE_CURVE('',#13,(#31),.PCURVE_S1.);\n",
          "#31=PCURVE('',#8,#32);\n#32=DEFINITIONAL_REPRESENTATION('',(#33),#34);\n",
          "#33=CIRCLE('',#35,2.);\n",
          "#34=(GEOMETRIC_REPRESENTATION_CONTEXT(2) PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('',''));\n",
          "#35=AXIS2_PLACEMENT_2D('',#36,$);\n#36=CARTESIAN_POINT('',(0.,0.));\n#100="))
}
#[test]
fn planar_master_uses_local_axes_and_file_units() {
    for file in [
        disc(),
        disc().replace("(#31),.PCURVE_S1.", "(#8,#31),.PCURVE_S2."),
    ] {
        let body = read_text(&file).unwrap().remove(0);
        let (Curve::Circle(c), _) = body.edge_curve(body.edges().next().unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(c.x_axis, Vec3::Y);
        assert_eq!(c.normal, Vec3::X);
        assert_eq!(c.radius, 0.002);
        assert!(c.centre.distance(Vec3::new(0.01, 0.02, 0.03)) < 1e-12);
        read_text(&write_text(&body, Schema::Ap214).unwrap()).unwrap();
    }
}
#[test]
fn selected_representation_must_identify_one_2d_curve() {
    for bad in [
        disc().replace("PCURVE_S1", "PCURVE_S2"),
        disc().replace("(#33)", "(#33,#33)"),
        disc().replace("CONTEXT(2)", "CONTEXT(3)"),
        disc().replace("#36,$", "#2,$"),
        disc().replace("(#33)", "(#30)"),
        disc().replace("#8,#32", "#8,#31"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn rational_planar_circle_survives_step_and_xt() {
    let file=disc().replace("#33=CIRCLE('',#35,2.);",concat!(
        "#33=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#40,#41,#42,#43,#44,#45,#46,#47,#40),.UNSPECIFIED.,.T.,.F.) ",
        "B_SPLINE_CURVE_WITH_KNOTS((3,2,2,2,3),(0.,1.,2.,3.,4.),.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() ",
        "RATIONAL_B_SPLINE_CURVE((1.,.7071067811865476,1.,.7071067811865476,1.,.7071067811865476,1.,.7071067811865476,1.)) REPRESENTATION_ITEM(''));\n",
        "#40=CARTESIAN_POINT('',(0.,2.));\n#41=CARTESIAN_POINT('',(-2.,2.));\n",
        "#42=CARTESIAN_POINT('',(-2.,0.));\n#43=CARTESIAN_POINT('',(-2.,-2.));\n",
        "#44=CARTESIAN_POINT('',(0.,-2.));\n#45=CARTESIAN_POINT('',(2.,-2.));\n",
        "#46=CARTESIAN_POINT('',(2.,0.));\n#47=CARTESIAN_POINT('',(2.,2.));"));
    let body = read_text(&file).unwrap().remove(0);
    let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let body = openkernel_xt::read_text(&xt).unwrap().remove(0);
    let body = read_text(&write_text(&body, Schema::Ap203).unwrap())
        .unwrap()
        .remove(0);
    let (Curve::Nurbs(c), _) = body.edge_curve(body.edges().next().unwrap()).unwrap() else {
        panic!()
    };
    assert!(c.is_rational() && c.is_periodic());
    for i in 0..64 {
        let p = c.point(i as f64 / 16.) - Vec3::new(0.01, 0.02, 0.03);
        assert!(p.x.abs() < 1e-12);
        assert!((p.norm() - 0.002).abs() < 1e-12);
    }
}

const QUARTER: &str = include_str!("corpus/quarter-cylinder.stp");

#[test]
fn cylinder_angles_are_radians_and_heights_are_lengths() {
    let expected = read_text(&QUARTER.replace("PCURVE_S1", "CURVE_3D"))
        .unwrap()
        .remove(0);
    let source = read_text(QUARTER).unwrap().remove(0);
    let file = write_text(&source, Schema::Ap214).unwrap();
    let copy = read_text(&file).unwrap().remove(0);
    for b in [&source, &copy] {
        assert_eq!(b.edges().count(), 4);
        for (e, r) in b.edges().zip(expected.edges()) {
            let (c, _) = b.edge_curve(e).unwrap();
            let (control, _) = expected.edge_curve(r).unwrap();
            let range = b.edge_interval(e).unwrap();
            let reference = expected.edge_interval(r).unwrap();
            for k in 0..=16 {
                let f = k as f64 / 16.;
                let p = c.point(range.at(f));
                assert!(p.distance(control.point(reference.at(f))) < 1e-11);
                assert!(((p.y - 0.020).hypot(p.z - 0.030) - 0.002).abs() < 1e-11);
            }
        }
    }
    for bad in [
        QUARTER.replace("#91=DIRECTION('',(1.,0.))", "#91=DIRECTION('',(1.,0.001))"),
        QUARTER.replace("#92=DIRECTION('',(0.,1.))", "#92=DIRECTION('',(0.,0.))"),
        QUARTER.replace("#82=VECTOR('',#92,4.)", "#82=VECTOR('',#92,0.)"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn rational_cylindrical_parameter_spline_keeps_angles_and_scales_axial_poles() {
    let input=QUARTER.replace("#15,#16,#31","#15,#16,#51")
        .replace("#61=LINE('',#71,#81);",concat!(
        "#61=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#71,#75,#72),.UNSPECIFIED.,.F.,.F.) ",
        "B_SPLINE_CURVE_WITH_KNOTS((3,3),(0.,1.),.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() ",
        "RATIONAL_B_SPLINE_CURVE((1.,.75,1.)) REPRESENTATION_ITEM(''));\n",
        "#75=CARTESIAN_POINT('',(.7853981633974483,4.));"));
    let b = read_text(&input).unwrap().remove(0);
    let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
    openkernel_topo::compare(&b, &restored).unwrap();
    let text = write_text(&restored, Schema::Ap214).unwrap();
    let copy = read_text(&text).unwrap().remove(0);
    for part in [&b, &restored, &copy] {
        let c = part
            .edges()
            .find_map(|e| match part.edge_curve(e)?.0 {
                Curve::Sp(sp) => Some(sp),
                _ => None,
            })
            .unwrap();
        for i in 0..=32 {
            let t = i as f64 / 32.;
            let w = 1.5 * t * (1. - t);
            let d = (1. - t).powi(2) + w + t * t;
            let u = std::f64::consts::FRAC_PI_2 * (w * 0.5 + t * t) / d;
            let v = 5. - w / d;
            let want = Vec3::new(10. + v, 20. + 2. * u.cos(), 30. + 2. * u.sin()) * 0.001;
            assert!(c.point(t).distance(want) < 1e-12);
        }
    }
}

#[test]
fn inclined_plane_parameter_spline_is_lifted_in_the_same_frame() {
    use openkernel_geom::{NurbsCurve, SpCurve, Surface};
    use openkernel_math::Frame;
    let frame = Frame::new(Vec3::X, (Vec3::Z + Vec3::Y).normalized().unwrap(), Vec3::X).unwrap();
    let mut b = openkernel_model::block(&frame, 2., 3., 4.).unwrap();
    let e = b.edges().next().unwrap();
    let face = b.faces_of_edge(e)[0];
    let s = b
        .surface(b.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
        .clone();
    let Surface::Plane(_) = &s else { panic!() };
    let [a, z] = b.edge_ends(e).unwrap().map(|v| b.position(v));
    let project = |p| {
        let (u, v) = s.parameters_of(p);
        Vec3::new(u, v, 0.)
    };
    let uv = NurbsCurve::segment(project(a), project(z)).unwrap();
    let curve = SpCurve::new(s, uv).unwrap();
    let id = b.add_curve(Curve::Sp(curve), openkernel_topo::Sense::Positive);
    b.set_edge_curve(e, Some(id));
    let file = write_text(&b, Schema::Ap214).unwrap();
    assert!(file.contains("PCURVE("));
    let part = read_text(&file).unwrap().remove(0);
    assert!((openkernel_model::mass_properties(&part).unwrap().volume - 24.).abs() < 1e-10);
}
