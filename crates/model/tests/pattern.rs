//! Solids cut in two along a plane, and solids united with moved, turned
//! and mirrored copies of themselves.

use std::f64::consts::PI;

use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    block, circular_pattern, cone, contains_point, cylinder, linear_pattern, mass_properties,
    mirror, mirror_image, sphere, split_by_plane, tessellate, torus, unite, Enclosure,
    FacetOptions,
};
use openkernel_topo::{check, Body};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

/// A body that passes the checker and facets to a closed mesh, with the
/// faces, edges and vertices it should have.
fn sound(body: &Body, counts: [usize; 3]) {
    assert_eq!(check(body), vec![]);
    let had = [
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    ];
    assert_eq!(had, counts);
    let mesh = tessellate(body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed());
}

fn volume(body: &Body) -> f64 {
    mass_properties(body).unwrap().volume
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

/// A block from (0, 0, 0) to (2, 4, 6).
fn brick() -> Body {
    block(&Frame::at(Vec3::new(1.0, 2.0, 0.0)), 2.0, 4.0, 6.0).unwrap()
}

#[test]
fn a_plane_cuts_a_solid_in_two() {
    let brick = brick();
    let cut = split_by_plane(&brick, Point3::new(0.0, 0.0, 2.0), Z * 3.0).unwrap();
    let (above, below) = (cut.above.unwrap(), cut.below.unwrap());
    sound(&above, [6, 12, 8]);
    sound(&below, [6, 12, 8]);
    close(volume(&above), 32.0);
    close(volume(&below), 16.0);
    // Corner to corner, each half a prism on a triangle.
    let cut = split_by_plane(&brick, Point3::ZERO, Vec3::new(2.0, -1.0, 0.0)).unwrap();
    let (above, below) = (cut.above.unwrap(), cut.below.unwrap());
    sound(&above, [5, 9, 6]);
    sound(&below, [5, 9, 6]);
    close(volume(&above), 24.0);
    close(volume(&below), 24.0);
    // A plane that misses leaves everything on one side.
    let cut = split_by_plane(&brick, Point3::new(0.0, 0.0, 9.0), Z).unwrap();
    assert!(cut.above.is_none());
    close(volume(&cut.below.unwrap()), 48.0);
    let cut = split_by_plane(&brick, Point3::new(0.0, 0.0, 9.0), -Z).unwrap();
    assert!(cut.below.is_none());
    sound(&cut.above.unwrap(), [6, 12, 8]);
}

#[test]
fn round_solids_cut_in_two() {
    // A cap of a ball and the rest of it.
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    let slant = Vec3::new(1.0, 2.0, 2.0) / 3.0;
    let cut = split_by_plane(&ball, Point3::ZERO + slant * 0.5, slant).unwrap();
    let (cap, rest) = (cut.above.unwrap(), cut.below.unwrap());
    sound(&cap, [2, 1, 0]);
    sound(&rest, [2, 1, 0]);
    let h: f64 = 0.5;
    close(volume(&cap), PI * h * h * (3.0 - h) / 3.0);
    close(volume(&cap) + volume(&rest), 4.0 * PI / 3.0);
    // A ring cut across its axis is two rings, each with a flat side, and
    // cut through its axis two bent rods. Cut off centre, the far side is
    // one bent rod and the near side two pieces of one body.
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    let cut = split_by_plane(&ring, Point3::ZERO, Z).unwrap();
    for half in [cut.above.unwrap(), cut.below.unwrap()] {
        sound(&half, [2, 2, 0]);
        close(volume(&half), 3.0 * PI * PI);
    }
    let cut = split_by_plane(&ring, Point3::ZERO, X).unwrap();
    for half in [cut.above.unwrap(), cut.below.unwrap()] {
        sound(&half, [3, 2, 0]);
        close(volume(&half), 3.0 * PI * PI);
    }
    // A cone through its apex and axis.
    let spike = cone(&Frame::world(), 1.0, 0.0, 2.0).unwrap();
    let cut = split_by_plane(&spike, Point3::new(0.0, 0.0, 5.0), X).unwrap();
    for half in [cut.above.unwrap(), cut.below.unwrap()] {
        sound(&half, [3, 4, 3]);
        close(volume(&half), PI / 3.0);
    }
}

#[test]
fn rows_of_a_solid() {
    let brick = brick();
    // Touching: one long block, its faces joined.
    let row = linear_pattern(&brick, X * 2.0, 3).unwrap();
    sound(&row, [6, 12, 8]);
    close(volume(&row), 144.0);
    // Overlapping.
    let row = linear_pattern(&brick, X, 3).unwrap();
    sound(&row, [6, 12, 8]);
    close(volume(&row), 96.0);
    // Standing clear: three pieces of one body.
    let row = linear_pattern(&brick, X * 3.0, 3).unwrap();
    sound(&row, [18, 36, 24]);
    close(volume(&row), 144.0);
    assert_eq!(
        contains_point(&row, Point3::new(7.0, 2.0, 3.0)),
        Ok(Enclosure::Inside)
    );
    assert_eq!(
        contains_point(&row, Point3::new(5.5, 2.0, 3.0)),
        Ok(Enclosure::Outside)
    );
    // One of a row is the solid itself.
    sound(&linear_pattern(&brick, X, 1).unwrap(), [6, 12, 8]);
}

#[test]
fn rings_of_a_solid() {
    // A spoke from the axis, four times round: a cross.
    let spoke = block(&Frame::at(Vec3::new(1.5, 0.0, 0.0)), 3.0, 1.0, 1.0).unwrap();
    let cross = circular_pattern(&spoke, Point3::ZERO, Z, PI / 2.0, 4).unwrap();
    sound(&cross, [14, 36, 24]);
    close(volume(&cross), 11.0);
    // Pegs round a disc.
    let disc = cylinder(&Frame::world(), 3.0, 1.0).unwrap();
    let peg = cylinder(&Frame::at(Vec3::new(2.0, 0.0, 1.0)), 0.5, 1.0).unwrap();
    let pegs = circular_pattern(&peg, Point3::ZERO, Z, PI / 3.0, 6).unwrap();
    sound(&pegs, [18, 12, 0]);
    let whole = unite(&disc, &pegs).unwrap();
    // The foot of each peg is part of the top of the disc.
    sound(&whole, [3 + 12, 2 + 12, 0]);
    close(volume(&whole), 9.0 * PI + 6.0 * 0.25 * PI);
}

#[test]
fn mirror_images() {
    let brick = brick();
    // In its own face: one block twice as wide.
    let twice = mirror(&brick, Point3::new(2.0, 0.0, 0.0), X).unwrap();
    sound(&twice, [6, 12, 8]);
    close(volume(&twice), 96.0);
    // A body with a handedness: a brick with a peg off centre on top.
    let peg = cylinder(&Frame::at(Vec3::new(0.5, 1.0, 6.0)), 0.25, 1.0).unwrap();
    let pegged = unite(&brick, &peg).unwrap();
    let image = mirror_image(&pegged, Point3::new(3.0, 0.0, 0.0), X).unwrap();
    sound(&image, [8, 14, 8]);
    close(volume(&image), volume(&pegged));
    // The peg is where the mirror puts it and not where it was.
    assert_eq!(
        contains_point(&image, Point3::new(5.5, 1.0, 6.5)),
        Ok(Enclosure::Inside)
    );
    assert_eq!(
        contains_point(&image, Point3::new(4.5, 1.0, 6.5)),
        Ok(Enclosure::Outside)
    );
    // With its image, clear of the mirror, two pieces.
    let pair = mirror(&pegged, Point3::new(3.0, 0.0, 0.0), X).unwrap();
    sound(&pair, [16, 28, 16]);
    close(volume(&pair), 2.0 * volume(&pegged));
}
