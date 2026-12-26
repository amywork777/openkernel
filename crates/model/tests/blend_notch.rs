//! Rounds beside a notch that a cylinder leaves in a wall.
//!
//! A block with an upright cylinder taken out of one wall, its axis on the
//! wall's plane or a little to either side. The notch cuts the wall's top
//! edge in two. Each piece is rounded up to the notch, and both together
//! by one tool that runs on across its mouth, where there is nothing to
//! cut. With the upright edge at one side of the notch chosen as well, the
//! round of that edge has to be joined to the round of the piece that ends
//! there, so that piece must end there and not run on.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{blend_edges, block, copy_under, cylinder, mass_properties, subtract};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

const BLOCK: [f64; 3] = [28.92, 16.301, 8.514];
const NOTCH: f64 = 5.804;
const AT: f64 = 16.669;

/// The block with the notch's axis `off` in from the plane of the wall.
fn notched(off: f64) -> Body {
    let [a, b, c] = BLOCK;
    let plain = block(&Frame::at(Vec3::new(a / 2.0, b / 2.0, 0.0)), a, b, c).unwrap();
    let drill = copy_under(
        &cylinder(&Frame::world(), NOTCH, c + 2.0).unwrap(),
        &Transform::translation(Vec3::new(AT, off, -1.0)),
    );
    subtract(&plain, &drill).unwrap()
}

/// The edge of `body` whose middle is at a point.
fn edge_at(body: &Body, x: f64, y: f64, z: f64) -> EdgeId {
    let found: Vec<_> = (body.edges())
        .filter(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                let [a, b] = ends.map(|v| body.position(v));
                a.lerp(b, 0.5).distance(Point3::new(x, y, z)) < 1e-9
            })
        })
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

/// What the round of radius `r` takes from a piece of the top edge that
/// runs from a square wall to the notch, `to` being how far the notch's
/// axis is along the edge from that wall.
///
/// At depth `y` in from the wall the edge lies in, the round takes a
/// height `r - sqrt(r^2 - (r - y)^2)` under the top, for as far as the
/// block goes there: to the cylinder, `sqrt(R^2 - (y - off)^2)` short of
/// its axis. With `y = r (1 - cos t)` that is a smooth integrand, summed
/// here by Simpson's rule.
fn piece(to: f64, off: f64, r: f64) -> f64 {
    let taken = |t: f64| {
        let y = r * (1.0 - t.cos());
        let length = to - (NOTCH * NOTCH - (y - off) * (y - off)).sqrt();
        r * (1.0 - t.sin()) * length * r * t.sin()
    };
    let steps = 4000;
    let h = PI / 2.0 / f64::from(steps);
    let inner: f64 = (1..steps)
        .map(|k| taken(h * f64::from(k)) * if k % 2 == 1 { 4.0 } else { 2.0 })
        .sum();
    (taken(0.0) + inner + taken(PI / 2.0)) * h / 3.0
}

#[test]
fn the_pieces_of_an_edge_a_notch_cuts_and_the_upright_edge_beside_it() {
    let [a, _, c] = BLOCK;
    for off in [-1.0, 0.0, 1.0] {
        let body = notched(off);
        let whole = mass_properties(&body).unwrap().volume;
        let half = (NOTCH * NOTCH - off * off).sqrt();
        let left = edge_at(&body, (AT - half) / 2.0, 0.0, c);
        let right = edge_at(&body, (AT + half + a) / 2.0, 0.0, c);
        let upright = edge_at(&body, AT + half, 0.0, c / 2.0);
        for r in [0.3, 0.5847, 0.785454, 1.0] {
            let name = format!("axis {off} in from the wall, radius {r}");
            let rounded = |edges: &[EdgeId], faces: usize| {
                let done = blend_edges(&body, edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(check(&done).is_empty(), "{name}");
                assert_eq!(done.faces().count(), faces, "{name}: {} edges", edges.len());
                whole - mass_properties(&done).unwrap().volume
            };
            let pieces = [piece(AT, off, r), piece(a - AT, off, r)];
            let alone = [rounded(&[left], 9), rounded(&[right], 9)];
            for k in 0..2 {
                assert!(
                    (alone[k] - pieces[k]).abs() < 1e-9,
                    "{name}: {alone:?} {pieces:?}"
                );
            }
            // Both pieces: one tool across the mouth of the notch.
            let both = rounded(&[left, right], 10);
            assert!(
                (both - pieces[0] - pieces[1]).abs() < 1e-9,
                "{name}: {both} {pieces:?}"
            );
            // The upright edge joins the piece on its side, and the other
            // piece is far from both. Each round runs clean into the
            // notch's wall: a round that stopped short of it would leave a
            // step, one face more.
            let joined = rounded(&[upright, right], 10);
            let all = rounded(&[left, upright, right], 11);
            assert!(
                (all - pieces[0] - joined).abs() < 1e-9,
                "{name}: {all} {joined}"
            );
        }
    }
}

/// No size of round stops short of the notch's wall. How far a tool runs
/// on past the end of its edge is found by trying ends a step apart, so a
/// tool that came a hair short would do so only at sizes that happen to
/// fall beside a step: every size in a fine sweep is tried, each leaving
/// its piece of the edge with one round face and no step.
#[test]
fn a_round_of_any_size_runs_clean_into_the_wall_of_the_notch() {
    let [a, _, c] = BLOCK;
    for off in [-1.0, 0.0, 1.0] {
        let body = notched(off);
        let whole = mass_properties(&body).unwrap().volume;
        let half = (NOTCH * NOTCH - off * off).sqrt();
        let left = edge_at(&body, (AT - half) / 2.0, 0.0, c);
        let right = edge_at(&body, (AT + half + a) / 2.0, 0.0, c);
        for k in 0..120 {
            let r = 0.2 + 0.0083 * f64::from(k);
            let name = format!("axis {off} in from the wall, radius {r}");
            for (edges, faces) in [(vec![right], 9), (vec![left, right], 10)] {
                let done = blend_edges(&body, &edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(check(&done).is_empty(), "{name}");
                assert_eq!(done.faces().count(), faces, "{name}: {} edges", edges.len());
                let took = whole - mass_properties(&done).unwrap().volume;
                let want = piece(a - AT, off, r)
                    + if edges.len() == 2 {
                        piece(AT, off, r)
                    } else {
                        0.0
                    };
                assert!((took - want).abs() < 1e-9, "{name}: {took} for {want}");
            }
        }
    }
}
