//! Rounds on a solid that has been turned.
//!
//! A block with a hole drilled through it, and five of its edges rounded:
//! the upright edge at one corner and the four level edges that meet it, so
//! that a ball rests in the corner at the top and another at the bottom.
//! None of them comes near the hole. Turned about an axis, the faces of the
//! hole's cylinder have sides whose two ends are a rounding apart about the
//! axis, and whether a point was in such a face was asked on the line of a
//! side: at some turns the cut was refused for edges that do not close.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{blend_edges, block, copy_under, cylinder, mass_properties, subtract};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// The edge of `body` whose middle is at a point.
fn edge_at(body: &Body, p: Point3) -> EdgeId {
    let found: Vec<_> = (body.edges())
        .filter(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                let [a, b] = ends.map(|v| body.position(v));
                a.lerp(b, 0.5).distance(p) < 1e-9
            })
        })
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

#[test]
fn a_holed_block_rounds_alike_however_it_is_turned() {
    let (a, b, c) = (30.0, 18.0, 10.0);
    let (hole, r) = (5.0, 0.5);
    let plain = block(&Frame::at(Vec3::new(a / 2.0, b / 2.0, 0.0)), a, b, c).unwrap();
    let drill = copy_under(
        &cylinder(&Frame::world(), hole, c + 2.0).unwrap(),
        &Transform::translation(Vec3::new(10.0, 9.0, -1.0)),
    );
    let middles = [
        Point3::new(0.0, b / 2.0, c),
        Point3::new(0.0, b / 2.0, 0.0),
        Point3::new(0.0, 0.0, c / 2.0),
        Point3::new(a / 2.0, 0.0, c),
        Point3::new(a / 2.0, 0.0, 0.0),
    ];
    // Each level edge runs from its ball out through the wall at its far
    // end, and the upright one from ball to ball. A ball's corner is a
    // cube of the radius less an eighth of the ball.
    let q = 1.0 - PI / 4.0;
    let run = 2.0 * (a - r) + 2.0 * (b - r) + (c - 2.0 * r);
    let volume =
        a * b * c - PI * hole * hole * c - q * r * r * run - 2.0 * r.powi(3) * (1.0 - PI / 6.0);
    let area = 2.0 * (a * b + b * c + c * a) - 2.0 * PI * hole * hole
        + 2.0 * PI * hole * c
        + (PI / 2.0 - 2.0) * r * run
        + 2.0 * r * r * (PI / 2.0 - 3.0)
        - 4.0 * q * r * r;
    let turns = [
        (Vec3::Z, 0.0),
        (Vec3::Y, 90.0),
        (Vec3::Y, -90.0),
        (Vec3::Y, 180.0),
        (Vec3::Y, 37.0),
        (Vec3::Z, 30.0),
        (Vec3::X, 90.0),
        (Vec3::new(1.0, 2.0, 3.0), 77.0),
    ];
    for (axis, degrees) in turns {
        let turn = Transform::rotation(Point3::ZERO, axis, f64::to_radians(degrees)).unwrap();
        let body = subtract(&copy_under(&plain, &turn), &copy_under(&drill, &turn)).unwrap();
        let edges = middles.map(|p| edge_at(&body, turn.point(p)));
        let done = blend_edges(&body, &edges, r)
            .unwrap_or_else(|e| panic!("about {axis:?} by {degrees}: {e}"));
        assert!(check(&done).is_empty(), "about {axis:?} by {degrees}");
        assert_eq!(done.faces().count(), 14, "about {axis:?} by {degrees}");
        let mass = mass_properties(&done).unwrap();
        assert!(
            (mass.volume - volume).abs() < 1e-9,
            "about {axis:?} by {degrees}: volume {} for {volume}",
            mass.volume
        );
        assert!(
            (mass.area - area).abs() < 1e-9,
            "about {axis:?} by {degrees}: area {} for {area}",
            mass.area
        );
    }
}
