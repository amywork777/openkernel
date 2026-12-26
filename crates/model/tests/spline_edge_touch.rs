//! Booleans of bodies with spline faces that touch each other at a point of
//! the edge of one of them.
//!
//! A hollow with a parabola for its section, cut along an edge of a block,
//! leaves each face beside the edge along a straight line, and its face is
//! a spline that ends there in the plane of the block's face. Two such
//! hollows along edges that share a face touch each other where those lines
//! cross, and the curve they meet in ends at that point. A third along the
//! edge the first two meet at touches each of them so, at a point of its
//! own face's edge.
//!
//! A spline's distance is measured, past its own edge, from the plane it
//! has there, and is nothing all over that plane. What is held here is that
//! nothing in that plane past the edge is taken for a point of the surface:
//! not a vertex of the block for where an edge touches the spline, and not
//! the end of a curve followed past the edge for a point where the two
//! surfaces touch.

use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    block, copy_under, extrude, mass_properties, subtract, tessellate, FacetOptions, Profile,
    ProfileCurve, ProfileSide,
};
use openkernel_topo::{check, Body};

const SIDE: f64 = 10.0;
const DEPTH: f64 = 2.0;

/// The bar that cuts a hollow along an edge of the block: from `corner`
/// the edge runs `along`, and the hollow leaves each face beside it
/// `DEPTH` from the edge, measured the way given for that face. The bar
/// runs `past` beyond each end of the edge.
fn bar(corner: Point3, along: Vec3, ways: [Vec3; 2], past: f64) -> Body {
    let corner = corner - along * past;
    let [a, b] = ways.map(|way| corner + way * DEPTH);
    let knots = KnotVector::new(vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]).unwrap();
    let section = NurbsCurve::new(2, knots, vec![a, corner, b], Some(vec![1.0; 3])).unwrap();
    let sides: [ProfileCurve; 3] = [
        ProfileSide::Line { to: a }.into(),
        section.into(),
        ProfileSide::Line { to: corner }.into(),
    ];
    let profile = Profile::with_curves(corner, along, &sides).unwrap();
    extrude(&profile, along * (SIDE + 2.0 * past)).unwrap()
}

/// The block, and the bars along the three edges that meet at one of its
/// corners, as they are and turned out of line with the axes, with bars
/// that end where the edges do and bars that run on past them.
fn blocks_and_bars() -> Vec<(Body, [Body; 3])> {
    let turn =
        Transform::rotation(Vec3::new(3.0, -8.0, 5.0), Vec3::new(1.0, 2.0, -0.5), 0.9).unwrap();
    let half = 0.5 * SIDE;
    let mut made = Vec::new();
    for past in [0.0, 1.0] {
        let cube = block(&Frame::world(), SIDE, SIDE, SIDE).unwrap();
        let bars = [
            bar(
                Point3::new(-half, half, SIDE),
                Vec3::X,
                [-Vec3::Z, -Vec3::Y],
                past,
            ),
            bar(
                Point3::new(half, -half, SIDE),
                Vec3::Y,
                [-Vec3::X, -Vec3::Z],
                past,
            ),
            bar(
                Point3::new(half, half, 0.0),
                Vec3::Z,
                [-Vec3::Y, -Vec3::X],
                past,
            ),
        ];
        made.push((
            copy_under(&cube, &turn),
            [0, 1, 2].map(|k| copy_under(&bars[k], &turn)),
        ));
        made.push((cube, bars));
    }
    made
}

fn volume(body: &Body) -> f64 {
    assert_eq!(check(body), []);
    assert!(tessellate(body, &FacetOptions::default())
        .unwrap()
        .is_closed());
    mass_properties(body).unwrap().volume
}

/// What one hollow takes, and what two that share a face both take. A
/// parabola's corner is a third of the triangle. At a depth z below the
/// face the two share, each is d(1 − √(z/d))² wide, and they share the
/// square of that: d³/15 in all.
fn shares() -> (f64, f64) {
    let d = DEPTH;
    (d * d / 6.0 * SIDE, d * d * d / 15.0)
}

/// Hollows along edges that share a face, and a third along the edge the
/// first two meet at, cut one after another in every order. Each cut is
/// made right or refused: two hollows take twice what one does less what
/// they share, and three take the three less what any two share and more
/// by what all three do, which is less than what two do. A curve followed
/// past the edge of a spline ends at no point of that surface, and a body
/// cut along it up to there had no faults and the wrong volume.
#[test]
fn hollows_that_touch_at_the_edges_of_their_faces_are_cut_right_or_refused() {
    let (one, two) = shares();
    let orders = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [1, 0, 2],
        [0, 2, 1],
    ];
    for (cube, bars) in blocks_and_bars() {
        let whole = volume(&cube);
        for order in orders {
            let Ok(first) = subtract(&cube, &bars[order[0]]) else {
                continue;
            };
            let taken = whole - volume(&first);
            assert!((taken - one).abs() < 1e-8, "{order:?}: {taken}");
            let Ok(second) = subtract(&first, &bars[order[1]]) else {
                continue;
            };
            let taken = whole - volume(&second);
            assert!(
                (taken - (2.0 * one - two)).abs() < 1e-8,
                "{order:?}: {taken}"
            );
            let Ok(third) = subtract(&second, &bars[order[2]]) else {
                continue;
            };
            let taken = whole - volume(&third);
            assert!(
                taken > 3.0 * one - 3.0 * two && taken < 3.0 * one - 2.0 * two,
                "{order:?}: {taken}"
            );
        }
    }
}

/// One hollow alone is cut, whichever way the block lies: its spline only
/// touches the faces beside the edge.
#[test]
fn one_hollow_is_cut_along_an_edge() {
    let (one, _) = shares();
    for (cube, bars) in blocks_and_bars() {
        let whole = volume(&cube);
        for bar in &bars {
            let taken = whole - volume(&subtract(&cube, bar).unwrap());
            assert!((taken - one).abs() < 1e-8, "{taken}");
        }
    }
}
