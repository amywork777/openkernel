//! End-to-end checks of actual modeling operations against analytic bodies.
use openkernel_corpus::{
    boxes::{self, Operation},
    spherical,
};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{self as model, BooleanOp, BooleanOp::*};
use openkernel_step::Schema;
use openkernel_topo::{check, compare, Body};
fn roundtrip(a: &Body, b: &Body, op: BooleanOp, area: f64, volume: f64) {
    let c = model::boolean(a, b, op, &Default::default()).unwrap();
    assert!(check(&c).is_empty(), "{op:?} {:?}", check(&c));
    let xt = openkernel_xt::write_text(&[&c], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(&c, &copy).unwrap();
    let file = openkernel_step::write_text(&copy, Schema::Ap214).unwrap();
    let step = openkernel_step::read_text(&file).unwrap().remove(0);
    for result in [&c, &copy, &step] {
        let m = model::mass_properties(result).unwrap();
        assert!((m.volume - volume).abs() < 1e-7, "{op:?} {m:?}");
        assert!((m.area - area).abs() < 1e-7, "{op:?} {m:?}");
    }
}

#[test]
fn spherical_caps() {
    let [a, b] = [-Vec3::Z, Vec3::Z].map(|p| model::sphere(&Frame::at(p), 2.).unwrap());
    for (op, truth) in [
        (Intersect, Operation::Intersection),
        (Unite, Operation::Union),
        (Subtract, Operation::Difference),
    ] {
        let expected = spherical::overlap(truth);
        roundtrip(&a, &b, op, expected.area, expected.volume);
    }
}
#[test]
fn enclosed_void() {
    let a = model::block(&Frame::world(), 6., 8., 10.).unwrap();
    let b = model::block(&Frame::at(Vec3::new(0.2, 1., 2.)), 1., 2., 3.).unwrap();
    roundtrip(&a, &b, Subtract, 398., 474.);
}
#[test]
fn through_bore() {
    let a = model::cylinder(&Frame::world(), 3., 4.).unwrap();
    let b = model::cylinder(&Frame::at(-Vec3::Z), 2., 6.).unwrap();
    let tube = openkernel_corpus::turned::tube();
    roundtrip(&a, &b, Subtract, tube.area, tube.volume);
}

#[test]
fn cylinder_contours_match_independent_section_integrals() {
    use std::f64::consts::PI;
    let a = model::cylinder(&Frame::at(-2. * Vec3::Z), 1., 4.).unwrap();
    let f = Frame::new(-2. * Vec3::X, Vec3::X, Vec3::Y).unwrap();
    let r = 0.5;
    let b = model::cylinder(&f, r, 4.).unwrap();
    // y=r sin(t). In each slice the common section is a rectangle
    // of half-width x and half-height z. Integrate one octant.
    let mut volume = 0.;
    let mut on_a = 0.;
    let mut on_b = 0.;
    let dt = PI / (2. * 256.);
    for k in 0..256 {
        let (s, c) = ((k as f64 + 0.5) * dt).sin_cos();
        let x = (1. - r * r * s * s).sqrt();
        let z = r * c;
        volume += 8. * dt * x * z * z;
        on_a += 8. * dt * z * z / x;
        on_b += 8. * dt * r * x;
    }
    for (op, v, area) in [
        (Intersect, volume, on_a + on_b),
        (Unite, 5. * PI - volume, 14.5 * PI - on_a - on_b),
        (Subtract, 4. * PI - volume, 10. * PI - on_a + on_b),
    ] {
        let result = model::boolean(&a, &b, op, &Default::default()).unwrap();
        let file = openkernel_xt::write_text(&[&result], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(&result, &copy).unwrap();
        let m = model::mass_properties(&copy).unwrap();
        // Integration over the charted boundary is approximate. Even
        // there the file exchange should preserve the computed properties.
        let original = model::mass_properties(&result).unwrap();
        assert!((original.volume - m.volume).abs() < 1e-10);
        assert!((original.area - m.area).abs() < 1e-10);
        assert!(
            (m.volume / v - 1.).abs() < 1e-4,
            "{op:?} {m:?} expected {v}"
        );
        assert!(
            (m.area / area - 1.).abs() < 1e-4,
            "{op:?} {m:?} expected {area}"
        );
    }
}
#[test]
fn rotated_common() {
    let a = model::block(&Frame::world(), 2., 2., 2.).unwrap();
    let f = Frame::new(Vec3::Z, Vec3::Z, (Vec3::X + Vec3::Y).normalized().unwrap()).unwrap();
    let b = model::block(&f, 2., 2., 2.).unwrap();
    let common = boxes::octagonal_overlap();
    roundtrip(&a, &b, Intersect, common.area, common.volume);
    roundtrip(&b, &a, Intersect, common.area, common.volume);
    for (l, r) in [(&a, &b), (&b, &a)] {
        roundtrip(l, r, Unite, 48. - common.area, 16. - common.volume);
        roundtrip(l, r, Subtract, 24., 8. - common.volume);
    }
}
