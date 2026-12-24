//! Rounds beside faces too narrow for the ball to touch.
//!
//! A strip between two edges that are both rounded is swallowed when the
//! ball that touches the faces beyond it passes clear of it: one round
//! runs from one outer face to the other. Rounding only one of the edges
//! is refused, since no ball touches the strip and the face beyond it.

use openkernel_geom::Surface;
use openkernel_math::{Point3, Transform, Vec3};
use openkernel_model::{blend_edges, extrude, mass_properties, BlendError, Profile};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// The prism 5 high on a polygon in the plane z = 0.
fn prism(outline: &[(f64, f64)]) -> Body {
    let points: Vec<Point3> = outline
        .iter()
        .map(|&(x, y)| Point3::new(x, y, 0.0))
        .collect();
    extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 5.0).unwrap()
}

/// The upright edges through the given corners of the outline.
fn uprights(body: &Body, corners: &[(f64, f64)]) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let Some([a, b]) = body.edge(e).ends.map(|v| v.map(|v| body.position(v))) else {
                return false;
            };
            (a.z - b.z).abs() > 1.0
                && corners
                    .iter()
                    .any(|&(x, y)| (a.x - x).hypot(a.y - y) < 1e-9)
        })
        .collect()
}

fn cylinders(body: &Body) -> usize {
    (body.faces())
        .filter(|&f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            matches!(surface.def.as_basic(), Some(Surface::Cylinder(_)))
        })
        .count()
}

fn assert_mass(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = mass_properties(body).unwrap();
    assert!(
        (found.volume - volume).abs() <= 1e-9 * volume,
        "{name}: volume {}, expected {volume}",
        found.volume
    );
    assert!(
        (found.area - area).abs() <= 1e-9 * area,
        "{name}: area {}, expected {area}",
        found.area
    );
}

/// What a round of radius `r` takes from a square corner, per length.
fn spandrel(r: f64) -> f64 {
    (1.0 - PI / 4.0) * r * r
}

#[test]
fn a_broken_edge_is_rounded_over() {
    // A block 10 by 10 by 5 whose upright edge has been broken by a flat
    // 0.00014 wide. A ball of radius 1 touches the two sides and passes
    // 0.41 clear of the flat, so the block's own edge is rounded.
    let corners = [(10.0, 9.9999), (9.9999, 10.0)];
    let body = prism(&[(0.0, 0.0), (10.0, 0.0), corners[0], corners[1], (0.0, 10.0)]);
    let edges = uprights(&body, &corners);
    assert_eq!(edges.len(), 2);
    let rounded = blend_edges(&body, &edges, 1.0).unwrap();
    let section = 100.0 - spandrel(1.0);
    assert_mass(
        "broken edge",
        &rounded,
        5.0 * section,
        2.0 * section + 5.0 * (40.0 - 2.0 + PI / 2.0),
    );
    assert_eq!((rounded.faces().count(), cylinders(&rounded)), (7, 1));
}

#[test]
fn the_flat_may_be_wide_or_lopsided_so_long_as_the_ball_clears_it() {
    // The ball touches the sides 1 back from the block's own corner, and
    // comes within sqrt 2 - 1 of that corner: any flat cut nearer the
    // corner than that is swallowed whole, however it leans.
    for (name, corners) in [
        ("wide", [(10.0, 9.5), (9.5, 10.0)]),
        ("lopsided", [(10.0, 9.45), (9.9, 10.0)]),
        ("other way", [(10.0, 9.97), (9.5, 10.0)]),
    ] {
        let body = prism(&[(0.0, 0.0), (10.0, 0.0), corners[0], corners[1], (0.0, 10.0)]);
        let rounded = blend_edges(&body, &uprights(&body, &corners), 1.0).unwrap();
        let section = 100.0 - spandrel(1.0);
        assert_mass(
            name,
            &rounded,
            5.0 * section,
            2.0 * section + 5.0 * (40.0 - 2.0 + PI / 2.0),
        );
        assert_eq!(
            (rounded.faces().count(), cylinders(&rounded)),
            (7, 1),
            "{name}"
        );
    }
}

#[test]
fn a_flat_wide_enough_for_the_ball_keeps_its_two_rounds() {
    // Cut 2 back, the flat is 2.83 wide and the ball touches it 0.41 from
    // each end: two rounds, each through 45 degrees, and the flat between.
    let corners = [(10.0, 8.0), (8.0, 10.0)];
    let body = prism(&[(0.0, 0.0), (10.0, 0.0), corners[0], corners[1], (0.0, 10.0)]);
    let rounded = blend_edges(&body, &uprights(&body, &corners), 1.0).unwrap();
    assert_eq!(check(&rounded), []);
    assert_eq!((rounded.faces().count(), cylinders(&rounded)), (9, 2));
    // Each round takes the corner between its two tangents less its
    // sector: tan(22.5 degrees) - pi/8.
    let section = 100.0 - 2.0 - 2.0 * ((PI / 8.0).tan() - PI / 8.0);
    let found = mass_properties(&rounded).unwrap().volume;
    assert!((found - 5.0 * section).abs() <= 1e-9 * found, "{found}");
}

#[test]
fn a_narrow_land_in_an_inside_corner_is_filled_over() {
    // The same the other way out: an L whose inside corner has a narrow
    // land across it, both of whose edges are concave.
    let corners = [(3.0002, 3.0), (3.0, 3.0002)];
    let outline = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        corners[0],
        corners[1],
        (3.0, 10.0),
        (0.0, 10.0),
    ];
    let body = prism(&outline);
    let edges = uprights(&body, &corners);
    assert_eq!(edges.len(), 2);
    let rounded = blend_edges(&body, &edges, 1.0).unwrap();
    let section = 51.0 + spandrel(1.0);
    assert_mass(
        "land",
        &rounded,
        5.0 * section,
        2.0 * section + 5.0 * (40.0 - 2.0 + PI / 2.0),
    );
    assert_eq!((rounded.faces().count(), cylinders(&rounded)), (9, 1));
}

#[test]
fn the_block_may_lie_any_way_and_be_any_size() {
    let corners = [(10.0, 9.99), (9.98, 10.0)];
    let mut body = prism(&[(0.0, 0.0), (10.0, 0.0), corners[0], corners[1], (0.0, 10.0)]);
    let edges = uprights(&body, &corners);
    let turn = Transform::rotation(Point3::new(1.0, 2.0, 3.0), Vec3::new(0.3, -1.0, 0.6), 1.1)
        .unwrap()
        .then(&Transform::scaling(Point3::new(0.0, 0.0, 0.0), 0.004).unwrap())
        .then(&Transform::translation(Vec3::new(0.5, -0.25, 2.0)));
    body.transform(&turn);
    let k = 0.004;
    let rounded = blend_edges(&body, &edges, k).unwrap();
    let section = 100.0 - spandrel(1.0);
    assert_mass(
        "turned",
        &rounded,
        5.0 * section * k.powi(3),
        (2.0 * section + 5.0 * (40.0 - 2.0 + PI / 2.0)) * k * k,
    );
}

#[test]
fn one_edge_of_a_narrow_flat_is_refused() {
    // No ball of radius 1 touches the flat and the side beside it, so
    // rounding one of the flat's edges and leaving the other has no answer
    // of that radius.
    let corners = [(10.0, 9.9999), (9.9999, 10.0)];
    let body = prism(&[(0.0, 0.0), (10.0, 0.0), corners[0], corners[1], (0.0, 10.0)]);
    for corner in corners {
        let edges = uprights(&body, &[corner]);
        assert_eq!(edges.len(), 1);
        assert!(matches!(
            blend_edges(&body, &edges, 1.0),
            Err(BlendError::TooLarge(_))
        ));
    }
    // A radius the flat is wide enough for is still rounded.
    let small = blend_edges(&body, &uprights(&body, &[corners[0]]), 0.0001).unwrap();
    assert_eq!(check(&small), []);
}
