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
        torus.replace("#905,1.", "#905,0."),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn revolved_circle_bands_use_the_kept_apple_and_horn_branches() {
    use openkernel_geom::{Circle, Plane, Torus};
    use openkernel_math::Vec3;
    use openkernel_topo::{check, Body, BodyKind, Sense};
    use std::f64::consts::PI;
    for scale in [0.001, 1., 10.] {
        for major in [-0.5_f64, 0.5, 1., 2.] {
            let h = 0.25_f64;
            let shift = Vec3::new(4., -3., 7.) * scale;
            let radius = major + (1. - h * h).sqrt();
            let mut body = Body::new(BodyKind::Solid);
            let front = body.add_shell(body.exterior());
            let region = body.add_region(true);
            let back = body.add_shell(region);
            let support = body.add_surface(
                Torus::new(shift, Vec3::Z, major * scale, scale, Vec3::X).unwrap(),
                Sense::Positive,
            );
            let wall = body.add_face(Some(support), Sense::Positive, front, back);
            for (z, normal, wall_sense, cap_sense) in [
                (-h, -Vec3::Z, Sense::Positive, Sense::Negative),
                (h, Vec3::Z, Sense::Negative, Sense::Positive),
            ] {
                let centre = shift + Vec3::Z * (z * scale);
                let c = body.add_curve(
                    Circle::new(centre, Vec3::Z, Vec3::X, radius * scale).unwrap(),
                    Sense::Positive,
                );
                let edge = body.add_edge(None, Some(c));
                body.add_loop(wall, &[(edge, wall_sense)]).unwrap();
                let plane = body.add_surface(
                    Plane::new(centre, normal, Vec3::X).unwrap(),
                    Sense::Positive,
                );
                let face = body.add_face(Some(plane), Sense::Positive, front, back);
                body.add_loop(face, &[(edge, cap_sense)]).unwrap();
            }
            assert!(check(&body).is_empty(), "{:?}", check(&body));
            let volume = PI
                * (2. * h * (major * major + 1.) - 2. * h.powi(3) / 3.
                    + 2. * major * (h * (1. - h * h).sqrt() + h.asin()))
                * scale.powi(3);
            let area =
                (4. * PI * (h + major * h.asin()) + 2. * PI * radius * radius) * scale * scale;
            let file = write_text(&body, Schema::Ap214).unwrap();
            let old = file
                .lines()
                .find(|l| l.contains("=TOROIDAL_SURFACE("))
                .unwrap();
            let id = old.split_once('=').unwrap().0;
            let centre = shift + Vec3::X * (major.abs() * scale);
            let definition = format!("{id}=SURFACE_OF_REVOLUTION('',#90001,#90006);\n#90001=CIRCLE('',#90002,{scale:.17e});\n#90002=AXIS2_PLACEMENT_3D('',#90003,#90004,#90005);\n#90003=CARTESIAN_POINT('',({:.17e},{:.17e},{:.17e}));\n#90004=DIRECTION('',(0.,-1.,0.));\n#90005=DIRECTION('',(1.,0.,0.));\n#90006=AXIS1_PLACEMENT('',#90007,#90008);\n#90007=CARTESIAN_POINT('',({:.17e},{:.17e},{:.17e}));\n#90008=DIRECTION('',(0.,0.,1.));",centre.x,centre.y,centre.z,shift.x,shift.y,shift.z);
            let text = file.replace(old, &definition);
            let text = if major < 0. {
                text.replace(&format!(",{id},.T.);"), &format!(",{id},.F.);"))
            } else {
                text
            };
            let reversed = text.replace("(0.,-1.,0.)", "(0.,1.,0.)");
            let reversed = if major < 0. {
                reversed.replace(&format!(",{id},.F.);"), &format!(",{id},.T.);"))
            } else {
                reversed.replace(&format!(",{id},.T.);"), &format!(",{id},.F.);"))
            };
            let decoded = read_text(&text).unwrap().remove(0);
            let reversed = read_text(&reversed).unwrap().remove(0);
            for part in [&body, &decoded, &reversed] {
                let m = openkernel_model::mass_properties(part).unwrap();
                assert!((m.volume / volume - 1.).abs() < 1e-9);
                assert!((m.area / area - 1.).abs() < 1e-9);
                assert!(m.centre.distance(shift) < 1e-9 * scale);
            }
        }
    }
}

#[test]
fn clamped_spline_with_a_corner_retains_its_closed_face_boundary() {
    use openkernel_geom::{KnotVector, NurbsCurve, Plane};
    use openkernel_math::Vec3;
    use openkernel_topo::{Body, BodyKind, Sense};
    for scale in [0.001, 1., 10.] {
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let surface = body.add_surface(
            Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
            Sense::Positive,
        );
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        let spline = NurbsCurve::new(
            1,
            KnotVector::new(vec![2., 2., 3., 4., 5., 5.]).unwrap(),
            vec![Vec3::ZERO, Vec3::X * scale, Vec3::Y * scale, Vec3::ZERO],
            None,
        )
        .unwrap();
        let point = body.add_point(Vec3::ZERO);
        let vertex = body.add_vertex(point);
        let curve = body.add_curve(spline, Sense::Positive);
        let edge = body.add_edge(Some([vertex; 2]), Some(curve));
        body.add_loop(face, &[(edge, Sense::Positive)]).unwrap();
        let text = write_text(&body, Schema::Ap214).unwrap();
        let decoded = read_text(&text).unwrap().remove(0);
        let mass = openkernel_model::mass_properties(&decoded).unwrap();
        assert!((mass.area / (scale * scale) - 0.5).abs() < 1e-12);
        assert!(mass.centre.distance(Vec3::new(scale / 3., scale / 3., 0.)) < 1e-12 * scale);
        let edge = decoded.edges().next().unwrap();
        assert_eq!(
            decoded.edge_interval(edge).unwrap().end - decoded.edge_interval(edge).unwrap().start,
            3.
        );
    }
}
