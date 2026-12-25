//! Rounds of a ridge that is nearly flat.
//!
//! A block whose top is two faces tilted a little up to a ridge: round the
//! ridge and what is cut away is a sliver, between the two faces and an arc
//! that turns through twice the tilt. On each end of the block the sliver
//! leaves a crescent far thinner than it is long, and the arc's chord
//! passes below most of it. The round is right only if the Boolean finds a
//! point of that crescent which is in it and not merely above the chord.

use openkernel_math::{Point3, Transform, Vec3};
use openkernel_model::{blend_edges, extrude, mass_properties, tessellate, FacetOptions, Profile};
use openkernel_topo::{check, Body, EdgeId};

const WIDE: f64 = 8.0;
const TALL: f64 = 5.0;
const LONG: f64 = 6.0;

/// A block 8 by 5 and 6 long whose top rises by `tilt` from each side to
/// a ridge along its middle.
fn ridged(tilt: f64) -> Body {
    let top = TALL + 0.5 * WIDE * tilt.tan();
    let outline = [
        (0., 0.),
        (WIDE, 0.),
        (WIDE, TALL),
        (0.5 * WIDE, top),
        (0., TALL),
    ];
    let points: Vec<Point3> = outline
        .iter()
        .map(|&(x, y)| Point3::new(x, y, 0.0))
        .collect();
    extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * LONG).unwrap()
}

/// The edge along the ridge.
fn ridge(body: &Body, tilt: f64, placed: &Transform) -> Vec<EdgeId> {
    let top = TALL + 0.5 * WIDE * tilt.tan();
    let ends = [0.0, LONG].map(|z| placed.point(Point3::new(0.5 * WIDE, top, z)));
    (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            (a.distance(ends[0]) < 1e-9 && b.distance(ends[1]) < 1e-9)
                || (a.distance(ends[1]) < 1e-9 && b.distance(ends[0]) < 1e-9)
        })
        .collect()
}

/// The volume and area once the ridge is rounded to `r`: the section
/// loses the corner between the two faces outside the ball.
fn rounded(tilt: f64, r: f64) -> (f64, f64) {
    let section = WIDE * TALL + 0.25 * WIDE * WIDE * tilt.tan() - r * r * (tilt.tan() - tilt);
    let around = WIDE + 2.0 * TALL + WIDE / tilt.cos() - 2.0 * r * tilt.tan() + 2.0 * r * tilt;
    (LONG * section, 2.0 * section + LONG * around)
}

fn assert_rounded(name: &str, body: &Body, tilt: f64, r: f64, scale: f64) {
    assert_eq!(check(body), [], "{name}");
    assert_eq!(body.faces().count(), 8, "{name}");
    let (volume, area) = rounded(tilt, r);
    let (volume, area) = (volume * scale.powi(3), area * scale.powi(2));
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
fn a_ridge_half_a_degree_from_flat() {
    // The round's radius is twenty times the block's size and the corner
    // it replaces is 0.035 high.
    let tilt = 0.5_f64.to_radians();
    let block = ridged(tilt);
    let edges = ridge(&block, tilt, &Transform::IDENTITY);
    assert_eq!(edges.len(), 1);
    let round = blend_edges(&block, &edges, 180.0).unwrap();
    assert_rounded("half a degree", &round, tilt, 180.0, 1.0);
}

#[test]
fn ridges_from_ten_degrees_down_to_a_fiftieth() {
    // At each tilt, a round that takes most of each face, a middling one
    // and a small one.
    for degrees in [10.0_f64, 8.0, 7.0, 6.0, 5.0, 3.0, 2.0, 1.0, 0.5, 0.1, 0.02] {
        let tilt = degrees.to_radians();
        let most = 0.5 * WIDE / tilt.sin();
        let block = ridged(tilt);
        let edges = ridge(&block, tilt, &Transform::IDENTITY);
        assert_eq!(edges.len(), 1);
        for part in [0.9, 0.4, 0.05] {
            let r = part * most;
            let name = format!("{degrees} degrees, radius {r}");
            let round = blend_edges(&block, &edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_rounded(&name, &round, tilt, r, 1.0);
        }
    }
}

#[test]
fn nearly_flat_ridges_turned_and_at_other_sizes() {
    let turn =
        Transform::rotation(Point3::new(1.0, -2.0, 0.5), Vec3::new(0.3, -0.5, 0.8), 0.83).unwrap();
    for degrees in [7.0_f64, 5.0, 0.5] {
        let tilt = degrees.to_radians();
        for scale in [0.01, 1.0, 40.0] {
            let sized = Transform::scaling(Point3::new(0.0, 0.0, 0.0), scale).unwrap();
            for (way, placed) in [("upright", sized), ("turned", turn.then(&sized))] {
                let mut block = ridged(tilt);
                block.transform(&placed);
                let edges = ridge(&block, tilt, &placed);
                let name = format!("{degrees} degrees, {way}, size {scale}");
                assert_eq!(edges.len(), 1, "{name}");
                let r = 0.4 * 0.5 * WIDE / tilt.sin();
                let round = blend_edges(&block, &edges, r * scale)
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_rounded(&name, &round, tilt, r, scale);
            }
        }
    }
}
