//! Imprinting: the faces of a solid cut along where another solid meets
//! them, with no change to its shape.

use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, cylinder, imprint, mass_properties, sphere, tessellate, torus, FacetOptions,
};
use openkernel_topo::{check, Body};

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

/// The same volume and area as another body.
fn same_shape(body: &Body, other: &Body) {
    let (a, b) = (
        mass_properties(body).unwrap(),
        mass_properties(other).unwrap(),
    );
    assert!(
        (a.volume - b.volume).abs() < 1e-9,
        "{} {}",
        a.volume,
        b.volume
    );
    assert!((a.area - b.area).abs() < 1e-9, "{} {}", a.area, b.area);
    assert!(a.centre.distance(b.centre) < 1e-9);
}

/// A block from (0, 0, 0) to (2, 4, 6).
fn brick() -> Body {
    block(&Frame::at(Vec3::new(1.0, 2.0, 0.0)), 2.0, 4.0, 6.0).unwrap()
}

#[test]
fn a_ball_draws_a_circle_on_a_face() {
    let brick = brick();
    // Through the top only: a disc on the top face.
    let ball = sphere(&Frame::at(Vec3::new(1.0, 2.0, 6.2)), 0.5).unwrap();
    let marked = imprint(&brick, &ball).unwrap();
    sound(&marked, [7, 13, 8]);
    same_shape(&marked, &brick);
    let ring = (marked.edges())
        .find(|&e| marked.edge(e).ends.is_none())
        .unwrap();
    assert_eq!(marked.faces_of_edge(ring).len(), 2);
    // The ball itself is marked with the same circle.
    let marked = imprint(&ball, &brick).unwrap();
    sound(&marked, [2, 1, 0]);
    same_shape(&marked, &ball);
}

#[test]
fn a_rod_through_a_block_marks_both_sides() {
    let brick = brick();
    let across = Frame::from_z(Vec3::new(-1.0, 2.0, 3.0), Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let rod = cylinder(&across, 0.5, 4.0).unwrap();
    let marked = imprint(&brick, &rod).unwrap();
    sound(&marked, [8, 14, 8]);
    same_shape(&marked, &brick);
    // And the rod has a band where it is inside the block.
    let banded = imprint(&rod, &brick).unwrap();
    sound(&banded, [5, 4, 0]);
    same_shape(&banded, &rod);
}

#[test]
fn a_block_over_a_corner_marks_three_faces() {
    let brick = brick();
    let other = block(&Frame::at(Vec3::new(2.0, 4.0, 5.0)), 2.0, 2.0, 2.0).unwrap();
    let marked = imprint(&brick, &other).unwrap();
    assert_eq!(check(&marked), vec![]);
    same_shape(&marked, &brick);
    // Each of the three faces at the corner is cut in two by an L.
    assert_eq!(marked.faces().count(), 9);
    let (v, e, f) = (
        marked.vertices().count() as i64,
        marked.edges().count() as i64,
        marked.faces().count() as i64,
    );
    assert_eq!(v - e + f, 2);
    // Six new corners: two on each of the three edges at the brick's
    // corner, and one in the middle of each face's L.
    assert_eq!(marked.vertices().count(), 8 + 6);
}

#[test]
fn a_body_standing_on_a_face_leaves_its_footprint() {
    let brick = brick();
    // A block on the top face, well inside it.
    let on_top = block(&Frame::at(Vec3::new(1.0, 2.0, 6.0)), 1.0, 1.0, 1.0).unwrap();
    let marked = imprint(&brick, &on_top).unwrap();
    sound(&marked, [7, 16, 12]);
    same_shape(&marked, &brick);
    // A rod on it.
    let rod = cylinder(&Frame::at(Vec3::new(1.0, 2.0, 6.0)), 0.5, 1.0).unwrap();
    let marked = imprint(&brick, &rod).unwrap();
    sound(&marked, [7, 13, 8]);
    same_shape(&marked, &brick);
    let disc = (marked.faces())
        .map(|face| marked.face(face).loops.len())
        .filter(|&loops| loops == 2)
        .count();
    assert_eq!(disc, 1);
}

#[test]
fn a_body_that_misses_leaves_no_mark() {
    let brick = brick();
    let far = sphere(&Frame::at(Vec3::new(9.0, 9.0, 9.0)), 1.0).unwrap();
    let same = imprint(&brick, &far).unwrap();
    sound(&same, [6, 12, 8]);
    same_shape(&same, &brick);
    // Wholly inside: no face is reached.
    let inside = sphere(&Frame::at(Vec3::new(1.0, 2.0, 3.0)), 0.5).unwrap();
    sound(&imprint(&brick, &inside).unwrap(), [6, 12, 8]);
    // A ring round the block that touches nothing.
    let ring = torus(&Frame::at(Vec3::new(1.0, 2.0, 3.0)), 6.0, 1.0).unwrap();
    sound(&imprint(&brick, &ring).unwrap(), [6, 12, 8]);
}
