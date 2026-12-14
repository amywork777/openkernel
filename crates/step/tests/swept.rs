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
