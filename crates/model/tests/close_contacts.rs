//! Resolved material a few tolerances wide, and the transition to contact.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, cylinder, mass_properties, sphere, tessellate, Body, BooleanError, BooleanOp,
    BooleanOptions, FacetOptions,
};
use std::f64::consts::PI;

const DEPTHS: [f64; 5] = [3., 5., 10., 100., 1000.];

fn at(x: f64, z: f64) -> Frame {
    Frame::at(Vec3::new(x, 0., z))
}

fn volume(b: &Body) -> f64 {
    mass_properties(b).unwrap().volume
}

#[track_caller]
fn check_pair(a: &Body, b: &Body, common: f64, tolerance: f64) {
    let opts = BooleanOptions {
        tolerance,
        check: true,
    };
    for (lhs, rhs) in [(a, b), (b, a)] {
        for (op, expected) in [
            (BooleanOp::Intersect, common),
            (BooleanOp::Unite, volume(lhs) + volume(rhs) - common),
            (BooleanOp::Subtract, volume(lhs) - common),
        ] {
            let body =
                boolean(lhs, rhs, op, &opts).unwrap_or_else(|e| panic!("{op:?} {tolerance} {e:?}"));
            let actual = volume(&body);
            assert!(
                actual > 0. && (actual - expected).abs() < 2e-13 + 1e-9 * expected.abs(),
                "{op:?} {tolerance} {actual} vs {expected}"
            );
            if op == BooleanOp::Intersect {
                // The smallest lens is smaller than the absolute
                // allowance used for subtracting two large volumes.
                assert!((actual / common - 1.).abs() < 1e-4, "{actual} vs {common}");

                let mesh = tessellate(&body, &FacetOptions::default()).unwrap();
                assert!(mesh.is_closed());
            }
        }
    }
}

#[test]
fn offset_blocks_and_nearly_coincident_walls() {
    let a = block(&at(0., -1.), 2., 2., 2.).unwrap();
    let outer = cylinder(&at(0., -1.), 1., 2.).unwrap();
    for tol in [1e-8, 1e-5] {
        for k in DEPTHS {
            let d = k * tol;
            let flush = block(&at(2. - d, -1.), 2., 2., 2.).unwrap();
            check_pair(&a, &flush, 4. * d, tol);
            let shifted = block(&at(d, -1.), 2., 2., 2.).unwrap();
            check_pair(&a, &shifted, 8. - 4. * d, tol);
            let b = block(&at(2. - d, -0.5), 2., 2., 2.).unwrap();
            check_pair(&a, &b, 3. * d, tol);
            let inner = cylinder(&at(0., -2.), 1. - d, 4.).unwrap();
            check_pair(&outer, &inner, 2. * PI * (1. - d).powi(2), tol);
        }
    }
}

#[test]
fn shallow_circular_segments_and_lenses() {
    let a = block(&at(0., -1.), 2., 2., 2.).unwrap();
    let c = cylinder(&at(0., -1.), 1., 2.).unwrap();
    // Unit circle segment of depth h, integrated using its half-angle.
    let segment = |h: f64| {
        let angle = 2. * (0.5 * h).sqrt().asin();
        angle - 0.5 * (2. * angle).sin()
    };
    for tol in [1e-8, 1e-5] {
        for k in DEPTHS {
            let d = k * tol;
            let tool = cylinder(&at(2. - d, -2.), 1., 4.).unwrap();
            check_pair(&a, &tool, 2. * segment(d), tol);
            let other = cylinder(&at(2. - d, -1.), 1., 2.).unwrap();
            check_pair(&c, &other, 4. * segment(d * 0.5), tol);
        }
    }
}

#[test]
fn tangency_and_separation_do_not_create_slivers() {
    let a = block(&at(0., -1.), 2., 2., 2.).unwrap();
    let opts = BooleanOptions::default();
    for gap in [0., 3. * opts.tolerance] {
        for b in [
            cylinder(&at(2. + gap, -2.), 1., 4.).unwrap(),
            sphere(&at(2. + gap, 0.), 1.).unwrap(),
        ] {
            for (lhs, rhs) in [(&a, &b), (&b, &a)] {
                assert!(matches!(
                    boolean(lhs, rhs, BooleanOp::Intersect, &opts),
                    Err(BooleanError::Empty)
                ));
                let cut = boolean(lhs, rhs, BooleanOp::Subtract, &opts).unwrap();
                assert!((volume(&cut) - volume(lhs)).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn shallow_caps_have_a_resolved_side_away_from_the_rim() {
    let slab = block(&at(0., -1.), 2., 2., 2.).unwrap();
    let ball = sphere(&at(0., 0.), 1.).unwrap();
    let cap = |h: f64| PI * h * h * (1. - h / 3.);
    for tol in [1e-8, 1e-5] {
        for k in DEPTHS {
            let depth = k * tol;
            let tool = sphere(&at(2. - depth, 0.), 1.).unwrap();
            check_pair(&slab, &tool, cap(depth), tol);
            check_pair(&ball, &tool, 2. * cap(depth / 2.), tol);
            let inside = sphere(&at(depth, 0.), 1.).unwrap();
            check_pair(&slab, &inside, 4. * PI / 3. - cap(depth), tol);
        }
    }
}
