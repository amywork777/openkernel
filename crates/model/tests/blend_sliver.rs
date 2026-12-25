//! Rounds that leave a sliver of the face between them.
//!
//! Round both long edges of a face to a hair under half its width and what
//! is left of the face is a strip far narrower than anything round it,
//! with a round running on from it along each side. Where the second round
//! is cut, its arc and the strip's far edge leave a corner of the strip
//! together, and the strip's own end, a hair long, leaves it the other
//! way: the two that leave together are told apart by where they get to,
//! however short the piece beside them.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{blend_edges, block, mass_properties, tessellate, FacetOptions};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// The edges of a block `x` by `y` by `z` about the z axis, standing on
/// z = 0, that run along `along` in its face y = `y`/2.
fn end_edges(body: &Body, y: f64, along: Vec3) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            (a.y - 0.5 * y).abs() < 1e-9
                && (b.y - 0.5 * y).abs() < 1e-9
                && (b - a).cross(along).norm() < 1e-9
        })
        .collect()
}

/// What is left of a block `x` by `y` by `z` once the two edges `long`
/// long of one face, `wide` apart, are rounded to `r`.
fn rounded(x: f64, y: f64, z: f64, long: f64, wide: f64, r: f64) -> (f64, f64) {
    let corner = r * r * (1.0 - 0.25 * PI);
    let volume = x * y * z - 2.0 * long * corner;
    // The face between the rounds and the two beside it each lose a band,
    // the rounds are two quarter cylinders, and each end loses two corners.
    let area = 2.0 * (x * y + y * z + z * x) - 4.0 * long * r + long * PI * r - 4.0 * corner;
    let _ = wide;
    (volume, area)
}

fn assert_rounded(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    assert_eq!(body.faces().count(), 8, "{name}");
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
fn a_plate_edge_rounded_from_both_sides_to_a_sliver() {
    // A plate 20 by 10 and 2 thick: the strip left of its long side face
    // is 0.0002 tall.
    let (x, y, z, r) = (20.0, 10.0, 2.0, 0.9999);
    let plate = block(&Frame::at(Point3::new(0.0, 0.0, 0.0)), x, y, z).unwrap();
    let edges = end_edges(&plate, y, Vec3::X);
    assert_eq!(edges.len(), 2);
    let (volume, area) = rounded(x, y, z, x, z, r);
    let both = blend_edges(&plate, &edges, r).unwrap();
    assert_rounded("both at once", &both, volume, area);
    for order in [[0, 1], [1, 0]] {
        let first = blend_edges(&plate, &[edges[order[0]]], r).unwrap();
        let rest = end_edges(&first, y, Vec3::X);
        let rest: Vec<EdgeId> = (rest.into_iter())
            .filter(|&e| {
                let [a, b] = first.edge_ends(e).unwrap().map(|v| first.position(v));
                (a.z - b.z).abs() < 1e-9 && (a.z - 0.0).abs().min((a.z - z).abs()) < 1e-9
            })
            .collect();
        assert_eq!(rest.len(), 1, "{order:?}");
        let second = blend_edges(&first, &rest, r).unwrap();
        assert_rounded(
            &format!("one then the other {order:?}"),
            &second,
            volume,
            area,
        );
    }
}

#[test]
fn a_rib_end_rounded_a_hair_under_half_its_width() {
    // A rib 4 wide, 8 long and 5 tall: the strip left of its end is one
    // ten-millionth wide.
    let (x, y, z, r) = (4.0, 8.0, 5.0, 1.99999995);
    let rib = block(&Frame::at(Point3::new(0.0, 0.0, 0.0)), x, y, z).unwrap();
    let edges = end_edges(&rib, y, Vec3::Z);
    assert_eq!(edges.len(), 2);
    let (volume, area) = rounded(x, y, z, z, x, r);
    let round = blend_edges(&rib, &edges, r).unwrap();
    assert_rounded("a rib end", &round, volume, area);
}

#[test]
fn slivers_of_every_width_any_way_up() {
    let turn =
        Transform::rotation(Point3::new(0.3, -0.2, 0.1), Vec3::new(1.0, 2.0, -0.5), 0.83).unwrap();
    let (x, y, z) = (6.0, 9.0, 3.0);
    for left in [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6] {
        let r = 0.5 * (z - left);
        let plate = block(&Frame::at(Point3::new(0.0, 0.0, 0.0)), x, y, z).unwrap();
        let edges = end_edges(&plate, y, Vec3::X);
        let (volume, area) = rounded(x, y, z, x, z, r);
        let name = format!("a strip {left} wide");
        let upright = blend_edges(&plate, &edges, r).unwrap();
        assert_rounded(&name, &upright, volume, area);
        let mut turned = plate.clone();
        turned.transform(&turn);
        let turned = blend_edges(&turned, &edges, r).unwrap();
        assert_rounded(&format!("{name}, turned"), &turned, volume, area);
    }
}
