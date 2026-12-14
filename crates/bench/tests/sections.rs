//! Exact horizontal sections of the rounded, hollow and loft fixtures.
use openkernel_corpus::{
    profiles::elliptical_loft,
    rounded::rounded_box,
    turned::{filleted_boss, rounded_cup, rounded_rim},
};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, boolean, mass_properties, BooleanOp::*};
use openkernel_topo::{check, compare, Body};
use std::f64::consts::PI;

fn section(b: Body, z: f64, v: f64, lower: f64) {
    let cutter = block(&Frame::at(Vec3::Z * (z - 20.)), 20., 20., 20.).unwrap();
    for (op, want) in [
        (Intersect, lower),
        (Subtract, v - lower),
        (Unite, v + 8000. - lower),
    ] {
        let result = boolean(&b, &cutter, op, &Default::default())
            .unwrap_or_else(|e| panic!("{op:?} at {z} failed {e:?}"));
        assert!(check(&result).is_empty());
        let m = mass_properties(&result).unwrap();
        assert!((m.volume - want).abs() < 1e-7);
        let file = openkernel_xt::write_text(&[&result], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(&result, &copy).unwrap();
        assert!((mass_properties(&copy).unwrap().volume - want).abs() < 1e-7);
        let step = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214)
            .unwrap_or_else(|e| panic!("{op:?} at {z} STEP failed {e:?}"));
        let mut parts = openkernel_step::read_text(&step).unwrap();
        assert_eq!(parts.len(), 1);
        let restored = parts.remove(0);
        let props = mass_properties(&restored).unwrap();
        assert!((props.volume - want).abs() < 1e-7);
        assert!((props.area - m.area).abs() < 1e-7);
    }
}

#[test]
fn flange() {
    let x = filleted_boss();
    section(x.body, 1., x.volume, 25. * PI);
}

#[test]
fn cup() {
    let x = rounded_cup();
    section(x.body, 3., x.volume, x.volume - 14. * PI);
}

#[test]
fn rolled() {
    let x = rounded_box();
    section(x.body, 5., x.volume, 0.5 * x.volume);
}

#[test]
fn loft() {
    let t: f64 = 0.5;
    let lower = 4. * PI * (2. * t + t * t / 2. + 2. * t.powi(3) / 3. + t.powi(4) / 4.);
    section(elliptical_loft(), 4. * t, 41. * PI / 3., lower);
}

#[test]
fn rim() {
    let x = rounded_rim();
    // On the toroidal upper quarter r=2+sqrt(1-t²).
    let t: f64 = 0.5;
    let lower = PI * (27. + 5. * t - t.powi(3) / 3. + 2. * (t * (1. - t * t).sqrt() + t.asin()));
    section(x.body, 3. + t, x.volume, lower);
}
#[test]
fn both_torus_circles() {
    let ring = openkernel_model::torus(&Frame::world(), 3., 1.).unwrap();
    // At z the annular cross-section has area 12π sqrt(1-z²).
    let z: f64 = 0.5;
    let lower = 6. * PI * (PI / 2. + z.asin() + z * (1. - z * z).sqrt());
    section(ring, z, 6. * PI * PI, lower);
}

#[test]
fn rotating_elliptical_sections() {
    for t in [0.25_f64, 0.5, 0.875] {
        let lower = 4. * PI * (2. * t - 2. * t * t + 8. * t.powi(3) / 3.);
        section(
            openkernel_corpus::profiles::twisted_loft(),
            4. * t,
            32. * PI / 3.,
            lower,
        );
    }
}
