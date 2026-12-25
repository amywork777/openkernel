//! Rounds of knife edges.
//!
//! A half-round groove as wide as the block it is cut in takes the whole
//! top face, and meets each side wall along a line where the wall is
//! tangent to it: the material between wall and groove thins to nothing
//! there. The two faces have one tangent plane at the edge, as two faces
//! that carry on smoothly into each other have, but lie back to back. The
//! ball rolls under the edge, against the wall and the groove, and takes
//! the edge and the sliver above itself away.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, mass_properties, subtract, tessellate, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

const TALL: f64 = 30.0;
const DEEP: f64 = 10.0;

/// A block from the origin, twice `groove` wide in x, 10 deep in y and 30
/// tall, with a groove of that radius along y cut from the middle of its
/// top.
fn grooved(groove: f64) -> Body {
    let wide = 2.0 * groove;
    let stock = block(
        &Frame::at(Point3::new(groove, 0.5 * DEEP, 0.0)),
        wide,
        DEEP,
        TALL,
    )
    .unwrap();
    let along = Frame::new(Point3::new(groove, -1.0, TALL), Vec3::Y, Vec3::X).unwrap();
    subtract(&stock, &cylinder(&along, groove, DEEP + 2.0).unwrap()).unwrap()
}

/// The knife edges: along y at the top of each wall.
fn knives(body: &Body, groove: f64, placed: &Transform) -> Vec<EdgeId> {
    let mut found = Vec::new();
    for x in [0.0, 2.0 * groove] {
        let ends = [0.0, DEEP].map(|y| placed.point(Point3::new(x, y, TALL)));
        found.extend(body.edges().filter(|&e| {
            body.edge_ends(e).is_some_and(|held| {
                let [a, b] = held.map(|v| body.position(v));
                let tol = 1e-9 * placed.scale();
                (a.distance(ends[0]) < tol && b.distance(ends[1]) < tol)
                    || (a.distance(ends[1]) < tol && b.distance(ends[0]) < tol)
            })
        }));
    }
    found
}

/// The volume and area with `rounded` of the two knife edges rounded to
/// `r`. Across the edge the ball's centre is `r` from the wall and
/// `groove + r` from the groove's axis, so 2√(groove r) below the edge,
/// and the groove has turned θ from the wall where the ball touches it,
/// cos θ = (groove − r)/(groove + r). The sliver taken is the trapezium
/// between the edge, the wall's point of touch, the ball's centre and the
/// groove's axis, less a sector of the groove and one of the ball.
fn exact(groove: f64, r: f64, rounded: usize) -> (f64, f64) {
    let n = rounded as f64;
    let drop = 2.0 * (groove * r).sqrt();
    let turn = ((groove - r) / (groove + r)).acos();
    let sliver =
        0.5 * drop * (groove + r) - 0.5 * groove * groove * turn - 0.5 * r * r * (PI - turn);
    let section = 2.0 * groove * TALL - 0.5 * PI * groove * groove - n * sliver;
    let around =
        2.0 * groove + 2.0 * TALL + PI * groove - n * (drop + groove * turn - r * (PI - turn));
    (DEEP * section, 2.0 * section + DEEP * around)
}

fn assert_rounded(name: &str, body: &Body, expected: (f64, f64), faces: usize, scale: f64) {
    assert_eq!(check(body), [], "{name}");
    assert_eq!(body.faces().count(), faces, "{name}");
    let (volume, area) = (expected.0 * scale.powi(3), expected.1 * scale.powi(2));
    let found = mass_properties(body).unwrap();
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
    let mesh = tessellate(body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}: the facets do not close");
}

#[test]
fn both_knife_edges_of_a_half_round_groove() {
    let body = grooved(5.0);
    // Bottom, two walls, two ends and the groove: the top face is gone.
    assert_eq!(body.faces().count(), 6);
    let edges = knives(&body, 5.0, &Transform::IDENTITY);
    assert_eq!(edges.len(), 2);
    let round = blend_edges(&body, &edges, 3.0).unwrap();
    let expected = exact(5.0, 3.0, 2);
    // 3000 − 160√15 + 160 acos(1/4) − 35π.
    let stated = 3000.0 - 160.0 * 15.0_f64.sqrt() + 160.0 * 0.25_f64.acos() - 35.0 * PI;
    assert!((expected.0 - stated).abs() < 1e-9);
    assert_rounded("both", &round, expected, 8, 1.0);
}

#[test]
fn one_knife_edge_at_a_time() {
    let body = grooved(5.0);
    let edges = knives(&body, 5.0, &Transform::IDENTITY);
    for (k, &edge) in edges.iter().enumerate() {
        let one = blend_edges(&body, &[edge], 3.0).unwrap();
        assert_rounded(&format!("edge {k}"), &one, exact(5.0, 3.0, 1), 7, 1.0);
        // The other is a knife edge still, and rounds as before.
        let left = knives(&one, 5.0, &Transform::IDENTITY);
        assert_eq!(left.len(), 1);
        let both = blend_edges(&one, &left, 3.0).unwrap();
        assert_rounded(
            &format!("edge {k} then the other"),
            &both,
            exact(5.0, 3.0, 2),
            8,
            1.0,
        );
    }
}

#[test]
fn knife_edges_at_other_radii_and_grooves() {
    // Two rounds leave the groove its bottom while the radius is less
    // than the groove's, where they meet in the middle. One alone may be
    // larger, and touches the groove beyond its bottom, as long as it
    // still touches the wall above the block's foot.
    for groove in [5.0, 2.0, 12.0] {
        for part in [0.01, 0.1, 0.2, 0.6, 1.0, 1.8] {
            let r = part * groove;
            let body = grooved(groove);
            let edges = knives(&body, groove, &Transform::IDENTITY);
            assert_eq!(edges.len(), 2);
            let name = format!("groove {groove}, radius {r}");
            if 2.0 * (groove * r).sqrt() >= TALL {
                continue;
            }
            if part < 1.0 {
                let round = blend_edges(&body, &edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_rounded(&name, &round, exact(groove, r, 2), 8, 1.0);
            }
            let one = blend_edges(&body, &edges[..1], r).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_rounded(&format!("{name}, one"), &one, exact(groove, r, 1), 7, 1.0);
        }
    }
}

#[test]
fn knife_edges_turned_and_at_other_sizes() {
    let turn =
        Transform::rotation(Point3::new(1.0, -2.0, 0.5), Vec3::new(0.3, -0.5, 0.8), 0.83).unwrap();
    for scale in [0.01, 1.0, 10.0] {
        let sized = Transform::scaling(Point3::new(0.0, 0.0, 0.0), scale).unwrap();
        for (way, placed) in [("upright", sized), ("turned", turn.then(&sized))] {
            let mut body = grooved(5.0);
            body.transform(&placed);
            let edges = knives(&body, 5.0, &placed);
            let name = format!("{way}, size {scale}");
            assert_eq!(edges.len(), 2, "{name}");
            let round =
                blend_edges(&body, &edges, 3.0 * scale).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_rounded(&name, &round, exact(5.0, 3.0, 2), 8, scale);
        }
    }
}

#[test]
fn rounds_as_large_as_the_groove_make_one_half_round_top() {
    // At the groove's own radius, half the block's width, the two balls
    // are one ball: it touches both walls and the groove's lowest line,
    // and the two rounds are the two halves of one half-round top.
    let body = grooved(5.0);
    let edges = knives(&body, 5.0, &Transform::IDENTITY);
    let round = blend_edges(&body, &edges, 5.0).unwrap();
    assert_rounded("the groove's radius", &round, exact(5.0, 5.0, 2), 6, 1.0);
    // A block 10 by 10 by 20 with half a cylinder of radius 5 on top.
    let stated = 10.0 * (10.0 * 20.0 + 0.5 * PI * 25.0);
    assert!((exact(5.0, 5.0, 2).0 - stated).abs() < 1e-9);
}

#[test]
fn a_ball_with_nowhere_to_rest_is_refused() {
    let too_large = "the radius is too large for an edge";
    // Past the groove's radius each ball would rest on the half of the
    // groove the other round has taken.
    for (groove, r) in [(5.0, 5.05), (5.0, 9.0), (2.0, 3.0), (12.0, 18.0)] {
        let body = grooved(groove);
        let edges = knives(&body, groove, &Transform::IDENTITY);
        let refused = blend_edges(&body, &edges, r).unwrap_err();
        assert_eq!(
            refused.to_string(),
            too_large,
            "groove {groove}, radius {r}"
        );
        // One alone still has its groove to rest on.
        let one = blend_edges(&body, &edges[1..], r).unwrap();
        assert_rounded("one", &one, exact(groove, r, 1), 7, 1.0);
    }
    // A ball that would touch the wall below the block's foot.
    let body = grooved(12.0);
    let edges = knives(&body, 12.0, &Transform::IDENTITY);
    for r in [21.6, 30.0] {
        for set in [&edges[..1], &edges[1..], &edges[..]] {
            let refused = blend_edges(&body, set, r).unwrap_err();
            assert_eq!(refused.to_string(), too_large, "radius {r}");
        }
    }
}

#[test]
fn faces_that_carry_on_smoothly_are_still_refused() {
    // The wall and the round just made meet along a line with one tangent
    // plane and the same way out: nothing to round.
    let body = grooved(5.0);
    let edges = knives(&body, 5.0, &Transform::IDENTITY);
    let round = blend_edges(&body, &edges, 3.0).unwrap();
    let drop = 2.0 * 15.0_f64.sqrt();
    let seam: Vec<EdgeId> = (round.edges())
        .filter(|&e| {
            round.edge_ends(e).is_some_and(|held| {
                held.iter().all(|&v| {
                    let p = round.position(v);
                    p.x.abs() < 1e-9 && (p.z - (TALL - drop)).abs() < 1e-9
                })
            })
        })
        .collect();
    assert_eq!(seam.len(), 1);
    let refused = blend_edges(&round, &seam, 1.0).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the faces at an edge already meet smoothly"
    );
}
