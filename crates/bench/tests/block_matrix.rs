//! Compare actual boolean remnants with independently subdivided cells.
use openkernel_corpus::boxes::{regularized, Operation::*};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, mass_properties, BooleanError, BooleanOp::*, BooleanOptions,
};
use openkernel_topo::{check, compare, Body};

fn totals(parts: &[Body]) -> (f64, f64) {
    parts.iter().fold((0., 0.), |(v, a), b| {
        let m = mass_properties(b).unwrap();
        (v + m.volume, a + m.area)
    })
}
fn compare_cells(b: &Body, tol: f64, allowance: f64) {
    let a = block(&Frame::world(), 2., 2., 2.).unwrap();
    for (op, truth) in [
        (Unite, Union),
        (Intersect, Intersection),
        (Subtract, Difference),
    ] {
        let expected = regularized(&a, b, truth, tol).unwrap();
        let result = boolean(
            &a,
            b,
            op,
            &BooleanOptions {
                tolerance: tol,
                ..Default::default()
            },
        );
        if expected.is_empty() {
            assert_eq!(result.unwrap_err(), BooleanError::Empty, "{op:?}");
            continue;
        }
        let result = result.unwrap_or_else(|e| panic!("{op:?} {e}"));
        assert!(check(&result).is_empty(), "{op:?} {:?}", check(&result));
        let file = openkernel_xt::write_text(&[&result], &Default::default()).unwrap();
        let xt = openkernel_xt::read_text(&file).unwrap();
        assert_eq!(xt.len(), 1);
        compare(&result, &xt[0]).unwrap();
        let (v, a) = totals(&expected);
        let matches = |actual: &[Body]| {
            let (vol, area) = totals(actual);
            assert!(
                (v - vol).abs() <= allowance && (a - area).abs() <= 2. * allowance,
                "{op:?} expected {v} {a}, got {vol} {area}"
            );
        };
        matches(&xt);
        if !result
            .vertices()
            .any(|v| result.vertex(v).tolerance.is_some())
        {
            let step = openkernel_step::write_text(&xt[0], openkernel_step::Schema::Ap214).unwrap();
            let copy = openkernel_step::read_text(&step).unwrap();
            assert_eq!(copy.len(), expected.len(), "{op:?}");
            matches(&copy)
        }
    }
}
#[test]
fn contact_and_identity() {
    for p in [Vec3::ZERO, 2. * Vec3::Z, 2. * Vec3::Z + Vec3::X] {
        compare_cells(&block(&Frame::at(p), 2., 2., 2.).unwrap(), 1e-8, 1e-9)
    }
}

#[test]
fn separated_and_split() {
    compare_cells(
        &block(&Frame::at(4. * Vec3::X), 2., 2., 2.).unwrap(),
        1e-8,
        1e-9,
    );
    compare_cells(
        &block(&Frame::at(-Vec3::Z), 1., 4., 4.).unwrap(),
        1e-8,
        1e-9,
    );
}

#[test]
fn tolerance_controls_small_gaps_and_overlaps() {
    let tol = 1e-5;
    for scale in [0.25, -0.25, 4., -32.] {
        let b = block(&Frame::at((2. + tol * scale) * Vec3::Z), 2., 2., 2.).unwrap();
        // The cell oracle snaps to the midpoint. Allow a displacement
        // of one tolerance across the common square of area four.
        compare_cells(&b, tol, if scale.abs() < 1. { 4. * tol } else { 1e-9 })
    }
}

#[test]
fn resolved_slivers_keep_both_planar_caps() {
    for tol in [1e-8, 1e-5] {
        for scale in [6., 8., 16., 128.] {
            let b = block(&Frame::at((2. - tol * scale) * Vec3::Z), 2., 2., 2.).unwrap();
            compare_cells(&b, tol, 1e-10);
        }
    }
}
