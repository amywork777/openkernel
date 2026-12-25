//! Where the ball of a round has to rest.
//!
//! A ball rolled along a straight edge rests on the two faces beside it.
//! It need not rest on them all the way: where a hole opens in a face
//! nearer the edge than the ball reaches, the round runs on across the
//! hole's mouth and the hole's walls end on it.

use openkernel_math::{Frame, Point3};
use openkernel_model::{blend_edges, block, mass_properties, subtract, tessellate, FacetOptions};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

const WIDE: f64 = 30.0;
const DEEP: f64 = 24.0;
const TALL: f64 = 16.0;

/// A block from the origin with a square hole right through it along z,
/// 8 wide in x about the middle and from `near` to `far` in y.
fn holed(near: f64, far: f64) -> Body {
    let stock = block(
        &Frame::at(Point3::new(0.5 * WIDE, 0.5 * DEEP, 0.0)),
        WIDE,
        DEEP,
        TALL,
    )
    .unwrap();
    let hole = block(
        &Frame::at(Point3::new(0.5 * WIDE, 0.5 * (near + far), -1.0)),
        8.0,
        far - near,
        TALL + 2.0,
    )
    .unwrap();
    subtract(&stock, &hole).unwrap()
}

/// The edge where the front, y = 0, meets the top.
fn front_top(body: &Body) -> Vec<EdgeId> {
    let ends = [0.0, WIDE].map(|x| Point3::new(x, 0.0, TALL));
    (body.edges())
        .filter(|&e| {
            body.edge_ends(e).is_some_and(|held| {
                let [a, b] = held.map(|v| body.position(v));
                (a.distance(ends[0]) < 1e-9 && b.distance(ends[1]) < 1e-9)
                    || (a.distance(ends[1]) < 1e-9 && b.distance(ends[0]) < 1e-9)
            })
        })
        .collect()
}

/// The volume and area with the front top edge rounded to `r`, for a
/// hole that begins nearer the edge than `r` and ends beyond it.
fn exact(near: f64, far: f64, r: f64) -> (f64, f64) {
    let corner = (1.0 - 0.25 * PI) * r * r;
    // Under the round from the hole's near wall to where the round
    // meets the top: the area of the section of a hole wall there.
    let back = r - near;
    let rise = (r * r - back * back).sqrt();
    let turn = (back / r).asin();
    let under = (TALL - r) * back + 0.5 * back * rise + 0.5 * r * r * turn;
    let wall = under + TALL * (far - r);
    let volume = WIDE * DEEP * TALL - corner * WIDE - 8.0 * wall;
    let area = 2.0 * (DEEP * TALL - corner)
        + WIDE * (TALL - r)
        + WIDE * TALL
        + (WIDE * DEEP - 8.0 * (far - near))
        + (WIDE * (DEEP - r) - 8.0 * (far - r))
        + (0.5 * PI * r * WIDE - 8.0 * r * turn)
        + 2.0 * wall
        + 8.0 * (TALL - r + rise)
        + 8.0 * TALL;
    (volume, area)
}

#[test]
fn a_round_runs_on_across_the_mouth_of_a_hole() {
    for (near, far, r) in [
        (1.5, 9.0, 5.0),
        (0.5, 6.0, 5.0),
        (4.0, 20.0, 4.5),
        (2.0, 23.0, 7.0),
    ] {
        let body = holed(near, far);
        let edges = front_top(&body);
        assert_eq!(edges.len(), 1);
        let name = format!("hole from {near} to {far}, radius {r}");
        let round = blend_edges(&body, &edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(check(&round), [], "{name}");
        assert_eq!(round.faces().count(), 11, "{name}");
        let (volume, area) = exact(near, far, r);
        let found = mass_properties(&round).unwrap();
        assert!(
            (found.volume - volume).abs() <= 1e-9 * volume,
            "{name}: volume {} for {volume}",
            found.volume
        );
        assert!(
            (found.area - area).abs() <= 1e-9 * area,
            "{name}: area {} for {area}",
            found.area
        );
        let mesh = tessellate(&round, &FacetOptions::default()).unwrap();
        assert!(mesh.is_closed(), "{name}: the facets do not close");
    }
}
