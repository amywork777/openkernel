//! Rounds as tight as the corners they run through.
//!
//! Round the rim of a pocket's floor to the radius of the pocket's own
//! corners and the ball does not travel round a corner at all: its centre
//! comes to the corner's axis and stays there while the ball turns. What it
//! sweeps is no torus but an eighth of the ball itself, between the two
//! straight rounds, and the floor that is left has sharp corners.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, mass_properties, subtract, tessellate, unite, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// A block standing on the plane z = `z0`, its middle at (`x0`, `y0`).
fn slab(x0: f64, y0: f64, x: f64, y: f64, z: f64, z0: f64) -> Body {
    block(&Frame::at(Point3::new(x0, y0, z0)), x, y, z).unwrap()
}

/// The edges that run upright.
fn uprights(body: &Body) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            (a.z - b.z).abs() > 1e-9
        })
        .collect()
}

/// The edges lying in the plane z = `z` that are not on the outside of a
/// block `x` by `y` about the z axis.
fn floor_rim(body: &Body, z: f64, x: f64, y: f64) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let Some(ends) = body.edge_ends(e) else {
                return false;
            };
            ends.iter().all(|&v| {
                let p = body.position(v);
                (p.z - z).abs() < 1e-9 && p.x.abs() < 0.5 * x - 1e-6 && p.y.abs() < 0.5 * y - 1e-6
            })
        })
        .collect()
}

fn assert_mass(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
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

/// A block 80 by 60 by 16 with a pocket 50 by 30 and 10 deep in its top,
/// the pocket's corners rounded to `rho`.
fn pocketed(rho: f64) -> Body {
    let tool = slab(0.0, 0.0, 50.0, 30.0, 12.0, 6.0);
    let tool = blend_edges(&tool, &uprights(&tool), rho).unwrap();
    subtract(&slab(0.0, 0.0, 80.0, 60.0, 16.0, 0.0), &tool).unwrap()
}

/// What the block with the pocket holds and shows once the floor's rim is
/// rounded to the corners' own radius `r`.
fn tight_pocket(r: f64) -> (f64, f64) {
    let (x, y, z, a, b, h) = (80.0, 60.0, 16.0, 50.0, 30.0, 10.0);
    let plan = a * b - (4.0 - PI) * r * r;
    let run = 2.0 * (a - 2.0 * r) + 2.0 * (b - 2.0 * r);
    let volume = x * y * z - plan * h + (1.0 - PI / 4.0) * r * r * run + PI * r * r * r / 3.0;
    let area = 2.0 * x * y - plan
        + 2.0 * (x + y) * z
        + (run + 2.0 * PI * r) * (h - r)
        + (a - 2.0 * r) * (b - 2.0 * r)
        + PI * r / 2.0 * run
        + 2.0 * PI * r * r;
    (volume, area)
}

#[test]
fn a_pocket_floor_rounded_as_tight_as_its_corners() {
    let body = pocketed(4.0);
    let rim = floor_rim(&body, 6.0, 80.0, 60.0);
    assert_eq!(rim.len(), 8);
    let rounded = blend_edges(&body, &rim, 4.0).unwrap();
    let (volume, area) = tight_pocket(4.0);
    // The case as brep-bench states it: 64488 - 1952 pi / 3 and 14336 + 320 pi.
    assert!((volume - (64488.0 - 1952.0 * PI / 3.0)).abs() < 1e-9);
    assert!((area - (14336.0 + 320.0 * PI)).abs() < 1e-9);
    assert_mass("tight pocket", &rounded, volume, area);
    // Four straight rounds and four eighths of a ball take the place of
    // nothing: the floor and the eight walls are all still there.
    assert_eq!(rounded.faces().count(), body.faces().count() + 8);
}

#[test]
fn at_other_sizes_and_any_way_up() {
    let turn = Transform::rotation(Point3::new(0.3, -1.1, 0.7), Vec3::new(1.0, -2.0, 0.5), 0.83)
        .unwrap()
        .then(&Transform::translation(Vec3::new(-17.0, 4.5, 9.25)));
    for r in [1.0, 2.5, 4.0, 6.0] {
        let body = pocketed(r);
        let rim = floor_rim(&body, 6.0, 80.0, 60.0);
        let (volume, area) = tight_pocket(r);
        let rounded = blend_edges(&body, &rim, r).unwrap();
        assert_mass(&format!("upright, radius {r}"), &rounded, volume, area);
        let mut turned = body.clone();
        turned.transform(&turn);
        let rounded = blend_edges(&turned, &rim, r).unwrap();
        assert_mass(&format!("turned, radius {r}"), &rounded, volume, area);
    }
}

#[test]
fn an_l_shaped_pocket_with_a_corner_that_sticks_in() {
    // Five corners turn the way a pocket's do and are as tight as the
    // round; the sixth sticks into the pocket and the ball rolls round it
    // on a torus, as it always did.
    let rho = 3.0;
    let long = slab(0.0, -8.0, 50.0, 14.0, 12.0, 6.0);
    let short = slab(-15.0, 0.0, 20.0, 30.0, 12.0, 6.0);
    let tool = unite(&long, &short).unwrap();
    let tool = blend_edges(&tool, &uprights(&tool), rho).unwrap();
    let body = subtract(&slab(0.0, 0.0, 80.0, 60.0, 16.0, 0.0), &tool).unwrap();
    let rim = floor_rim(&body, 6.0, 80.0, 60.0);
    assert_eq!(rim.len(), 12);
    let rounded = blend_edges(&body, &rim, rho).unwrap();
    assert_eq!(check(&rounded), []);
    let before = mass_properties(&body).unwrap();
    let after = mass_properties(&rounded).unwrap();
    // Straight runs fill (1 - pi/4) r^2 a unit length, and each of the six
    // corners takes rho off both edges it joins. The five tight corners
    // fill pi r^3 / 12 each, by Pappus. Round the corner that sticks in the
    // section makes a quarter turn about the wall's axis, its centroid
    // r (10 - 3 pi) / (12 - 3 pi) out from the wall.
    let section = (1.0 - PI / 4.0) * rho * rho;
    let straight = (50.0 + 14.0 + 30.0 + 16.0 + 20.0 + 30.0) - 12.0 * rho;
    let from_wall = rho * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    let outer = PI / 2.0 * (rho + from_wall) * section;
    let volume = before.volume + section * straight + 5.0 * PI * rho.powi(3) / 12.0 + outer;
    assert!(
        (after.volume - volume).abs() <= 1e-9 * volume,
        "volume {} for {volume}",
        after.volume
    );
    let mesh = tessellate(&rounded, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed());
}
