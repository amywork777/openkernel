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
