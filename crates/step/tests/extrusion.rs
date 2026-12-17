//! Use an independent XT fixture for the end rims. Replace the explicit
//! STEP net with a swept surface and compare points throughout the wall.
use openkernel_geom::Surface;
use openkernel_math::Vec3;
use openkernel_step::{read_text, write_text, Schema};
use std::f64::consts::PI;

fn file(ellipse: bool) -> String {
    let mut text = include_str!("../../../xt/tests/corpus/oblique-sweep.x_t")
        .replace("-22 -.6 0 -.8 ?", "+22 .6 0 .8 ?");
    if ellipse {
        text = text
            .replace(
                "31 22 17 0 20 23 0 40 +0 0 0 0 0 1 1 0 0 2",
                "32 22 17 0 20 23 0 40 0 0 0 +0 0 1 1 0 0 2 1",
            )
            .replace(
                "31 23 18 0 21 0 22 0 +3 0 4 0 0 1 1 0 0 2",
                "32 23 18 0 21 0 22 0 3 0 4 +0 0 1 1 0 0 2 1",
            );
    }
    let b = openkernel_xt::read_text(&text).unwrap().remove(0);
    let step = write_text(&b, Schema::Ap214).unwrap();
    let old = step
        .lines()
        .find(|l| l.contains("RATIONAL_B_SPLINE_SURFACE("))
        .unwrap();
    let (id, _) = old.split_once('=').unwrap();
    let section = if ellipse {
        "ELLIPSE('',#902,2.,1.)"
    } else {
        "CIRCLE('',#902,2.)"
    };
    step.replace(
        old,
        &format!(
            "{id}=SURFACE_OF_LINEAR_EXTRUSION('',#901,#905);
        #901={section};
        #902=AXIS2_PLACEMENT_3D('',#903,$,$);
        #903=CARTESIAN_POINT('',(0.,0.,0.));
        #904=DIRECTION('',(3.,0.,4.));
        #905=VECTOR('',#904,7.);"
        ),
    )
}

#[test]
fn signed_oblique_walls_keep_the_end_profiles() {
    for ellipse in [false, true] {
        let minor = if ellipse { 1. } else { 2. };
        let text = file(ellipse);
        let b = read_text(&text).unwrap().remove(0);
        let s = b
            .surfaces()
            .find_map(|id| match b.surface(id).def.as_basic()? {
                Surface::Nurbs(s) => Some(s),
                _ => None,
            })
            .unwrap();
        for i in 0..=32 {
            let u = s.u_domain().at(i as f64 / 32.);
            let p = s.point(u, s.v_domain().low);
            assert!((p.z).abs() < 1e-12);
            assert!(((p.x / 2.).powi(2) + (p.y / minor).powi(2) - 1.).abs() < 1e-11);
            for j in 0..=8 {
                let t = j as f64 / 8.;
                assert!(
                    s.point(u, s.v_domain().at(t))
                        .distance(p + Vec3::new(3., 0., 4.) * t)
                        < 1e-10
                );
            }
        }
        let out = write_text(&b, Schema::Ap203).unwrap();
        assert!(out.contains("RATIONAL_B_SPLINE_SURFACE("));
        for part in [&b, &read_text(&out).unwrap()[0]] {
            let m = openkernel_model::mass_properties(part).unwrap();
            assert!((m.volume - 8. * minor * PI).abs() < 1e-8);
            assert!(m.centre.distance(Vec3::new(1.5, 0., 2.)) < 1e-8);
        }
        for bad in [
            text.replace("(3.,0.,4.)", "(3.,0.,0.)"),
            text.replace("#904,7.", "#904,0."),
        ] {
            assert!(read_text(&bad).is_err());
        }
    }
}

#[test]
fn periodic_rational_profile_and_malformed_rims() {
    let text = file(false).replace("#901=CIRCLE('',#902,2.);",
        "#901=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#910,#911,#912,#913,#914,#915,#916,#917,#910),.UNSPECIFIED.,.T.,.F.)
            B_SPLINE_CURVE_WITH_KNOTS((3,2,2,2,3),(0.,1.,2.,3.,4.),.UNSPECIFIED.)
            CURVE() GEOMETRIC_REPRESENTATION_ITEM()
            RATIONAL_B_SPLINE_CURVE((1.,0.7071067811865476,1.,0.7071067811865476,1.,0.7071067811865476,1.,0.7071067811865476,1.))
            REPRESENTATION_ITEM(''));
        #910=CARTESIAN_POINT('',(2.,0.,0.));
        #911=CARTESIAN_POINT('',(2.,2.,0.));
        #912=CARTESIAN_POINT('',(0.,2.,0.));
        #913=CARTESIAN_POINT('',(-2.,2.,0.));
        #914=CARTESIAN_POINT('',(-2.,0.,0.));
        #915=CARTESIAN_POINT('',(-2.,-2.,0.));
        #916=CARTESIAN_POINT('',(0.,-2.,0.));
        #917=CARTESIAN_POINT('',(2.,-2.,0.));");
    let b = read_text(&text).unwrap().remove(0);
    let m = openkernel_model::mass_properties(&b).unwrap();
    assert!((m.volume - 16. * PI).abs() < 1e-8);
    let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    openkernel_topo::compare(&b, &openkernel_xt::read_text(&xt).unwrap()[0]).unwrap();

    for (a, z) in [
        ("(-2.,2.,0.)", "(-2.,2.,1.)"),
        ("(3.,0.,4.)", "(4.,0.,3.)"),
        (
            "SURFACE_OF_LINEAR_EXTRUSION('',#901",
            "SURFACE_OF_LINEAR_EXTRUSION('',#902",
        ),
        (".T.,.F.)", ".F.,.F.)"),
    ] {
        let changed = text.replace(a, z);
        assert_ne!(changed, text);
        assert!(read_text(&changed).is_err(), "{a} => {z}");
    }
}

// Original parabolic sheet, split at z=2. Both faces share one unbounded
// extrusion support, so loading either face first must cover all stations.
fn open_profile_file(scale: f64, shift: Vec3, reverse_faces: bool) -> String {
    use std::fmt::Write;
    let faces = if reverse_faces { "#4,#3" } else { "#3,#4" };
    let mut text = format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('Original parabolic extrusion'),'2;1');\nFILE_NAME('original','','','','','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n#1=SHELL_BASED_SURFACE_MODEL('',(#2));\n#2=OPEN_SHELL('',({faces}));\n#3=ADVANCED_FACE('',(#5),#7,.T.);\n#4=ADVANCED_FACE('',(#6),#7,.T.);\n#5=FACE_OUTER_BOUND('',#8,.T.);\n#6=FACE_OUTER_BOUND('',#9,.T.);\n#7=SURFACE_OF_LINEAR_EXTRUSION('',#30,#41);\n#8=EDGE_LOOP('',(#60,#61,#62,#63));\n#9=EDGE_LOOP('',(#64,#65,#66,#67));\n#40=DIRECTION('',(0.,0.,1.));\n#41=VECTOR('',#40,7.);\n#99=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.));\n#100=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));\n");
    for (j, z) in [0., 2., 6.].into_iter().enumerate() {
        for (i, p) in [
            Vec3::new(0., 0., z),
            Vec3::new(0.5, 0., z),
            Vec3::new(1., 1., z),
        ]
        .into_iter()
        .enumerate()
        {
            let p = p * scale + shift;
            writeln!(
                text,
                "#{}=CARTESIAN_POINT('',({:.17e},{:.17e},{:.17e}));",
                10 + 3 * j + i,
                p.x,
                p.y,
                p.z
            )
            .unwrap();
        }
        writeln!(text, "#{}=B_SPLINE_CURVE_WITH_KNOTS('',2,(#{},#{},#{}),.UNSPECIFIED.,.F.,.F.,(3,3),(0.,1.),.UNSPECIFIED.);", 30+j, 10+3*j, 11+3*j, 12+3*j).unwrap();
        for (i, p) in [10 + 3 * j, 12 + 3 * j].into_iter().enumerate() {
            writeln!(text, "#{}=VERTEX_POINT('',#{p});", 20 + 2 * j + i).unwrap();
        }
    }
    for (i, point) in [12, 10, 15, 13].into_iter().enumerate() {
        writeln!(text, "#{}=LINE('',#{point},#41);", 42 + i).unwrap();
    }
    for (i, (a, b, c)) in [
        (20, 21, 30),
        (21, 23, 42),
        (22, 23, 31),
        (20, 22, 43),
        (23, 25, 44),
        (24, 25, 32),
        (22, 24, 45),
    ]
    .into_iter()
    .enumerate()
    {
        writeln!(text, "#{}=EDGE_CURVE('',#{a},#{b},#{c},.T.);", 50 + i).unwrap();
    }
    for (i, (edge, sense)) in [
        (50, "T"),
        (51, "T"),
        (52, "F"),
        (53, "F"),
        (52, "T"),
        (54, "T"),
        (55, "F"),
        (56, "F"),
    ]
    .into_iter()
    .enumerate()
    {
        writeln!(text, "#{}=ORIENTED_EDGE('',*,*,#{edge},.{sense}.);", 60 + i).unwrap();
    }
    text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    text
}

#[test]
fn open_profile_and_shared_support_preserve_exact_sweep() {
    for scale in [0.001, 1., 10.] {
        for reverse_faces in [false, true] {
            let shift = Vec3::new(4., -3., 7.) * scale;
            let text = open_profile_file(scale, shift, reverse_faces);
            let body = read_text(&text).unwrap().remove(0);
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!(body.census().faces, 2);
            assert_eq!(body.census().edges, 7);
            assert_eq!(body.surfaces().count(), 1);
            let surface = body.surfaces().next().unwrap();
            let Some(Surface::Nurbs(s)) = body.surface(surface).def.as_basic() else {
                panic!()
            };
            for i in 0..=10 {
                let t = i as f64 / 10.;
                for j in 0..=6 {
                    let expected = Vec3::new(t, t * t, j as f64) * scale + shift;
                    assert!(s.point(t, j as f64 * scale).distance(expected) < 1e-10 * scale);
                }
            }
            let expected_area = 3. * (5f64.sqrt() + 2f64.asinh() / 2.) * scale * scale;
            for candidate in [
                &body,
                &read_text(&write_text(&body, Schema::Ap214).unwrap()).unwrap()[0],
            ] {
                let mass = openkernel_model::mass_properties(candidate).unwrap();
                assert!((mass.area / expected_area - 1.).abs() < 1e-8);
                assert_eq!(mass.volume, 0.);
            }
        }
    }
}

#[test]
fn extrusion_station_bounds_include_interior_trim_extrema() {
    let text = open_profile_file(1., Vec3::ZERO, false)
        .replace("OPEN_SHELL('',(#3,#4))", "OPEN_SHELL('',(#3))")
        .replace("#4=ADVANCED_FACE('',(#6),#7,.T.);", "")
        .replace("#14=CARTESIAN_POINT('',(5.00000000000000000e-1,0.00000000000000000e0,2.00000000000000000e0));",
                 "#14=CARTESIAN_POINT('',(0.5,0.,4.));");
    assert!(text.contains("#14=CARTESIAN_POINT('',(0.5,0.,4.));"));
    let body = read_text(&text).unwrap().remove(0);
    assert!(openkernel_topo::check(&body).is_empty());
    let surface = body.surfaces().next().unwrap();
    let Some(Surface::Nurbs(s)) = body.surface(surface).def.as_basic() else {
        panic!()
    };
    // All trim endpoints have z<=2, but the top curve reaches z=3.
    assert!(s.v_domain().high >= 3.);
    assert!(s.point(0.5, 3.).distance(Vec3::new(0.5, 0.25, 3.)) < 1e-12);
    let expected = 37. / 24. * 5f64.sqrt() + 9. / 16. * 2f64.asinh() - 1. / 3.;
    let mass = openkernel_model::mass_properties(&body).unwrap();
    assert!((mass.area / expected - 1.).abs() < 1e-8);
}

#[test]
fn straight_spline_profiles_retain_their_ruled_support() {
    for scale in [0.001, 1., 10.] {
        let mut text = open_profile_file(scale, Vec3::new(2., -1., 3.) * scale, false);
        for j in 0..3 {
            let old = format!(
                "B_SPLINE_CURVE_WITH_KNOTS('',2,(#{},#{},#{}),.UNSPECIFIED.,.F.,.F.,(3,3)",
                10 + 3 * j,
                11 + 3 * j,
                12 + 3 * j
            );
            let new = format!(
                "B_SPLINE_CURVE_WITH_KNOTS('',1,(#{},#{}),.UNSPECIFIED.,.F.,.F.,(2,2)",
                10 + 3 * j,
                12 + 3 * j
            );
            assert!(text.contains(&old));
            text = text.replace(&old, &new);
        }
        let body = read_text(&text).unwrap().remove(0);
        assert!(openkernel_topo::check(&body).is_empty());
        let m = openkernel_model::mass_properties(&body).unwrap();
        assert!((m.area / (6. * 2f64.sqrt() * scale * scale) - 1.).abs() < 1e-10);
        assert_eq!(body.census().faces, 2);
        assert_eq!(body.census().edges, 7);
    }
}
