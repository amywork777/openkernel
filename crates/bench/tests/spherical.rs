//! Joint acceptance cases for the two exchange crates.
use openkernel_corpus::{boxes::Operation::*, spherical::overlap};
use openkernel_math::Vec3;
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare, Sense};
use std::f64::consts::PI;

#[test]
fn spherical_caps_keep_their_side_across_both_formats() {
    for (op, lower_use, upper_wall) in [
        (Union, Sense::Negative, Sense::Positive),
        (Intersection, Sense::Positive, Sense::Positive),
        (Difference, Sense::Negative, Sense::Negative),
    ] {
        let expected = overlap(op);
        let file = openkernel_xt::write_text(&[&expected.body], &Default::default()).unwrap();
        let body = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(&expected.body, &body).unwrap();
        let step = write_text(&body, Schema::Ap214).unwrap();
        let copy = read_text(&step).unwrap().remove(0);
        assert!(check(&copy).is_empty());
        assert_eq!(copy.census(), body.census());
        assert_eq!(copy.census().faces, 2);
        assert_eq!(copy.census().edges, 1);
        assert_eq!(copy.census().vertices, 0);
        for f in copy.faces() {
            let face = copy.face(f);
            let surface = copy.surface(face.surface.unwrap()).def.as_basic().unwrap();
            let lower = surface.point(0., 0.).z < 0.;
            let fin = copy.fin(copy.loop_(face.loops[0]).fins()[0]);
            assert_eq!(
                fin.sense,
                if lower {
                    lower_use
                } else {
                    lower_use.flipped()
                }
            );
            let normal = copy.face_normal(f, 0., 0.).unwrap();
            let expected = if lower || upper_wall == Sense::Positive {
                Vec3::X
            } else {
                -Vec3::X
            };
            assert!(normal.distance(expected) < 1e-12);
        }
    }
}

#[test]
fn cap_integrals_obey_inclusion_exclusion() {
    let union = overlap(Union);
    let common = overlap(Intersection);
    let cut = overlap(Difference);
    let ball = 32. * PI / 3.;
    assert!((union.volume + common.volume - 2. * ball).abs() < 1e-12);
    assert!((cut.volume + common.volume - ball).abs() < 1e-12);
    assert!((union.area + common.area - 32. * PI).abs() < 1e-12);
    assert!((cut.area - 16. * PI).abs() < 1e-12);
}
