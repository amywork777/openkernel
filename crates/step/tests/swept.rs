//! Replace a known analytic wall with other exact STEP descriptions.
use openkernel_math::Frame;
use openkernel_step::{read_text, write_text, Schema};
fn cylinder_with(wall: &str) -> String {
    let b = openkernel_model::cylinder(&Frame::world(), 2., 5.).unwrap();
    let file = write_text(&b, Schema::Ap214).unwrap();
    let old = file
        .lines()
        .find(|l| l.contains("=CYLINDRICAL_SURFACE("))
        .unwrap();
    let id = old.split_once('=').unwrap().0;
    file.replace(old,&format!("{id}={wall};\n{}",concat!(
        "#900=CARTESIAN_POINT('',(0.,0.,0.));\n",
        "#901=CARTESIAN_POINT('',(2.,0.,0.));\n",
        "#902=CARTESIAN_POINT('',(2.,0.,5.));\n",
        "#903=DIRECTION('',(0.,0.,1.));\n",
        "#904=AXIS1_PLACEMENT('',#900,#903);\n",
        "#905=POLYLINE('',(#901,#902));\n",
        "#906=B_SPLINE_CURVE_WITH_KNOTS('',1,(#901,#902),.UNSPECIFIED.,.F.,.F.,(2,2),(0.,5.),.UNSPECIFIED.);\n",
        "#907=VECTOR('',#903,5.);\n",
        "#908=AXIS2_PLACEMENT_3D('',#900,#903,$);\n",
        "#909=CIRCLE('',#908,2.);"
    )))
}
#[test]
fn revolve_profiles_into_periodic_rational_surfaces() {
    use openkernel_geom::Surface;
    for profile in [905, 906] {
        let text = cylinder_with(&format!("SURFACE_OF_REVOLUTION('',#{profile},#904)"));
        let b = read_text(&text).unwrap().remove(0);
        let wall = b
            .surfaces()
            .find_map(|s| match b.surface(s).def.as_basic()? {
                Surface::Nurbs(n) => Some(n),
                _ => None,
            })
            .unwrap();
        assert_eq!(wall.is_periodic(), (true, false));
        assert!(wall.is_rational());
        for t in [0., 0.51, 2.71, 5.82] {
            let p = wall.point(t, wall.v_domain().at(0.5));
            assert!((p.z - 2.5).abs() < 1e-12);
            assert!((p.x.hypot(p.y) - 2.).abs() < 1e-12);
            assert!(wall.normal(t, wall.v_domain().at(0.5)).unwrap().dot(p) > 1.99);
        }
        let file = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
        openkernel_topo::compare(&b, &copy).unwrap();
    }
}

#[test]
fn circular_extrusions_obey_the_face_and_sweep_senses() {
    use openkernel_math::Vec3;
    let file = cylinder_with("SURFACE_OF_LINEAR_EXTRUSION('',#909,#907)");
    let wall = file
        .lines()
        .find(|l| l.contains("=SURFACE_OF_LINEAR_EXTRUSION("))
        .unwrap()
        .split_once('=')
        .unwrap()
        .0;
    let reversed = file
        .replace(
            "#903=DIRECTION('',(0.,0.,1.))",
            "#903=DIRECTION('',(0.,0.,-1.))",
        )
        .replace(
            "#908=AXIS2_PLACEMENT_3D('',#900,#903,$)",
            "#908=AXIS2_PLACEMENT_3D('',#900,$,$)",
        )
        .replace(&format!(",{wall},.T.);"), &format!(",{wall},.F.);"));
    for text in [&file, &reversed] {
        let b = read_text(text).unwrap().remove(0);
        let f = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
        assert!(b.face_normal(f, 0., 0.).unwrap().distance(Vec3::X) < 1e-12);
        let m = openkernel_model::mass_properties(&b).unwrap();
        assert!((m.volume - 20. * std::f64::consts::PI).abs() < 1e-8);
    }
    for bad in [
        file.replace("VECTOR('',#903,5.)", "VECTOR('',#903,0.)"),
        file.replace(
            "#907=VECTOR('',#903",
            "#910=DIRECTION('',(0.,1.,1.));\n#907=VECTOR('',#910",
        ),
    ] {
        assert!(read_text(&bad).is_err())
    }
}
#[test]
fn oblique_extrusion_of_a_line_is_a_plane() {
    use openkernel_math::Vec3;
    let file = include_str!("corpus/disc.stp").replace(
        "PLANE('',#1);",
        concat!(
            "SURFACE_OF_LINEAR_EXTRUSION('',#90,#91);\n",
            "#90=LINE('',#2,#92);\n#91=VECTOR('',#93,2.);\n#92=VECTOR('',#94,1.);\n",
            "#93=DIRECTION('',(1.,2.,0.));\n#94=DIRECTION('',(1.,0.,0.));"
        ),
    );
    let b = read_text(&file).unwrap().remove(0);
    let n = b.face_normal(b.faces().next().unwrap(), 0., 0.).unwrap();
    assert!(n.distance(Vec3::Z) < 1e-12);
    assert!(read_text(&file.replace("#93,2.", "#94,2.")).is_err());
}

#[test]
fn closed_spline_wall_and_rims_can_return_to_xt() {
    use openkernel_geom::{Curve, NurbsCurve, Surface};
    let text = cylinder_with("SURFACE_OF_REVOLUTION('',#906,#904)");
    let mut b = read_text(&text).unwrap().remove(0);
    for edge in b.edges().collect::<Vec<_>>() {
        let (Curve::Circle(c), sense) = b.edge_curve(edge).unwrap() else {
            panic!("expected circle")
        };
        let curve = b.add_curve(NurbsCurve::circle(c).unwrap(), sense);
        b.set_edge_curve(edge, Some(curve));
    }
    let step = write_text(&b, Schema::Ap214).unwrap();
    let copy = read_text(&step).unwrap().remove(0);
    assert_eq!(copy.census().vertices, 0);
    for e in copy.edges() {
        assert!(copy.edge_curve(e).unwrap().0.range().period().is_some());
    }
    assert!(copy.surfaces().any(|s|matches!(copy.surface(s).def.as_basic(),Some(Surface::Nurbs(n)) if n.is_periodic()==(true,false))));
    let xt = openkernel_xt::write_text(&[&copy], &Default::default()).unwrap();
    openkernel_topo::compare(&copy, &openkernel_xt::read_text(&xt).unwrap()[0]).unwrap();
}

#[test]
fn revolving_parallel_line_profiles_respects_direction() {
    let file = cylinder_with("SURFACE_OF_REVOLUTION('',#910,#904)")
        .replace("#909=CIRCLE", "#910=LINE('',#901,#907);\n#909=CIRCLE");
    let id = file
        .lines()
        .find(|line| line.contains("=SURFACE_OF_REVOLUTION"))
        .unwrap()
        .split_once('=')
        .unwrap()
        .0;
    let reversed = file
        .replace(
            "#907=VECTOR('',#903,",
            "#911=DIRECTION('',(0.,0.,-1.));\n#907=VECTOR('',#911,",
        )
        .replace(&format!(",{id},.T.);"), &format!(",{id},.F.);"));
    for text in [file, reversed] {
        let b = read_text(&text).unwrap().remove(0);
        let m = openkernel_model::mass_properties(&b).unwrap();
        assert!((m.volume - 20. * std::f64::consts::PI).abs() < 1e-9);
    }
}

#[test]
fn revolving_an_offset_meridian_produces_a_ring_torus() {
    use std::f64::consts::PI;
    let b = openkernel_model::torus(&Frame::world(), 3., 1.).unwrap();
    let file = write_text(&b, Schema::Ap214).unwrap();
    let old = file
        .lines()
        .find(|line| line.contains("=TOROIDAL_SURFACE("))
        .unwrap();
    let id = old.split_once('=').unwrap().0;
    let torus = file.replace(
        old,
        &format!(
            "{id}=SURFACE_OF_REVOLUTION('',#910,#904);\n{}",
            concat!(
                "#900=CARTESIAN_POINT('',(0.,0.,2.));\n",
                "#901=CARTESIAN_POINT('',(3.,0.,0.));\n",
                "#902=DIRECTION('',(0.,-1.,0.));\n",
                "#904=AXIS1_PLACEMENT('',#900,$);\n",
                "#905=AXIS2_PLACEMENT_3D('',#901,#902,$);\n",
                "#910=CIRCLE('',#905,1.);"
            )
        ),
    );
    let flipped = torus
        .replace("(0.,-1.,0.)", "(0.,1.,0.)")
        .replace(&format!(",{id},.T.);"), &format!(",{id},.F.);"));
    for text in [&torus, &flipped] {
        let b = read_text(text).unwrap().remove(0);
        let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        let part = openkernel_xt::read_text(&xt).unwrap().remove(0);
        let m = openkernel_model::mass_properties(&part).unwrap();
        assert!((m.volume - 6. * PI * PI).abs() < 1e-9);
        assert!((m.area - 12. * PI * PI).abs() < 1e-9);
    }
    for bad in [
        torus.replace("(0.,-1.,0.)", "(0.,-1.,1.)"),
        torus.replace("#905,1.", "#905,3."),
    ] {
        assert!(read_text(&bad).is_err());
    }
}
