//! Booleans between bodies whose surfaces touch: along a line, along a
//! circle, or at the points where two curves of intersection cross.

use std::f64::consts::PI;

use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, cone, cylinder, intersect, mass_properties, sphere, subtract, tessellate, torus, unite,
    BooleanError, FacetOptions,
};
use openkernel_topo::{check, Body};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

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

/// A rod of radius 1 and length 8 along a direction, its middle at (0, 0, 1).
fn rod_along(way: Vec3) -> Body {
    let frame = Frame::from_z(Vec3::new(0.0, 0.0, 1.0) - way * 4.0, way).unwrap();
    cylinder(&frame, 1.0, 8.0).unwrap()
}

#[test]
fn equal_rods_that_cross_meet_in_two_ellipses_that_cross() {
    // The ellipses pass through each other where the rods touch, at the
    // top and the bottom of the crossing, and each is cut there.
    let (a, b) = (rod_along(X), rod_along(Y));
    let common = intersect(&a, &b).unwrap();
    // Four lunes, two of each rod, round the solid of Steinmetz.
    sound(&common, [4, 4, 2]);
    close(volume(&common), 16.0 / 3.0);
    let both = unite(&a, &b).unwrap();
    sound(&both, [8, 8, 2]);
    close(volume(&both), 16.0 * PI - 16.0 / 3.0);
    // Two material regions share their pinching vertices in a general body.
    let cut = subtract(&a, &b).unwrap();
    assert_eq!(check(&cut), []);
    assert_eq!(cut.kind(), openkernel_topo::BodyKind::General);
    close(volume(&cut), 8. * PI - 16. / 3.);
    // Rods of different radii cross in two separate rings as before.
    let thin = cylinder(
        &Frame::from_z(Vec3::new(0.0, -4.0, 1.0), Y).unwrap(),
        0.5,
        8.0,
    )
    .unwrap();
    let drilled = subtract(&a, &thin).unwrap();
    sound(&drilled, [4, 4, 0]);
    // And equal rods at an angle other than a right angle.
    let slant = rod_along(Vec3::new(1.0, 1.0, 0.0).normalized().unwrap());
    let common = intersect(&a, &slant).unwrap();
    sound(&common, [4, 4, 2]);
    // Two cylinders of radius r at an angle t share 16 r³ / (3 sin t).
    close(volume(&common), 16.0 / 3.0 / (PI / 4.0).sin());
}

#[test]
fn a_rod_on_the_end_of_a_bar_as_wide_as_it() {
    // The sides of the bar touch the rod along two lines.
    let bar = block(&Frame::world(), 4.0, 2.0, 1.0).unwrap();
    let end = cylinder(&Frame::at(Vec3::new(2.0, 0.0, 0.0)), 1.0, 1.0).unwrap();
    let rounded = unite(&bar, &end).unwrap();
    sound(&rounded, [6, 12, 8]);
    close(volume(&rounded), 8.0 + PI / 2.0);
    let notched = subtract(&bar, &end).unwrap();
    sound(&notched, [6, 12, 8]);
    close(volume(&notched), 8.0 - PI / 2.0);
    let half = intersect(&bar, &end).unwrap();
    sound(&half, [4, 6, 4]);
    close(volume(&half), PI / 2.0);
}

#[test]
fn a_ball_on_the_end_of_a_rod_as_wide_as_it() {
    // The ball touches the rod's side along the rim it is centred on.
    let rod = cylinder(&Frame::world(), 1.0, 3.0).unwrap();
    let ball = sphere(&Frame::at(Vec3::new(0.0, 0.0, 3.0)), 1.0).unwrap();
    let capsule = unite(&rod, &ball).unwrap();
    sound(&capsule, [3, 2, 0]);
    close(volume(&capsule), 3.0 * PI + 2.0 * PI / 3.0);
    let dome = subtract(&ball, &rod).unwrap();
    sound(&dome, [2, 1, 0]);
    close(volume(&dome), 2.0 * PI / 3.0);
    let cupped = subtract(&rod, &ball).unwrap();
    sound(&cupped, [3, 2, 0]);
    close(volume(&cupped), 3.0 * PI - 2.0 * PI / 3.0);
}

#[test]
fn round_things_inside_a_slab_they_touch() {
    let slab = block(&Frame::world(), 6.0, 6.0, 2.0).unwrap();
    // A rod through it that touches its top and bottom from inside.
    let rod = rod_along(X);
    let within = intersect(&slab, &rod).unwrap();
    sound(&within, [3, 2, 0]);
    close(volume(&within), 6.0 * PI);
    close(volume(&unite(&slab, &rod).unwrap()), 72.0 + 2.0 * PI);
    // A ball that touches them at two points adds nothing.
    let ball = sphere(&Frame::at(Vec3::new(0.0, 0.0, 1.0)), 1.0).unwrap();
    let same = unite(&slab, &ball).unwrap();
    sound(&same, [6, 12, 8]);
    close(volume(&same), 72.0);
    sound(&intersect(&slab, &ball).unwrap(), [1, 0, 0]);
}

#[test]
fn a_ball_in_a_cone_and_a_plug_in_a_ring() {
    // A cone point down with a ball that touches its side along a circle
    // and stands out of its top.
    let cup = cone(&Frame::world(), 0.0, 1.0, 2.0).unwrap();
    let radius = 2.0 * 0.5_f64.atan().sin();
    let scoop = sphere(&Frame::at(Vec3::new(0.0, 0.0, 2.0)), radius).unwrap();
    let both = unite(&cup, &scoop).unwrap();
    sound(&both, [3, 2, 1]);
    close(
        volume(&both),
        2.0 * PI / 3.0 + 2.0 * PI / 3.0 * radius.powi(3),
    );
    // A rod through the tube of a ring, along the ring's axis.
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    let through = cylinder(&Frame::at(Vec3::new(0.0, 0.0, -2.0)), 3.0, 4.0).unwrap();
    let both = unite(&ring, &through).unwrap();
    sound(&both, [5, 4, 0]);
    // The outer half of the tube, by the theorem of Pappus.
    close(volume(&both), 36.0 * PI + 3.0 * PI * PI + 4.0 * PI / 3.0);
}

#[test]
fn a_bore_that_pinches_the_slab_has_general_edges() {
    let slab = block(&Frame::world(), 6.0, 6.0, 2.0).unwrap();
    let rod = rod_along(X);
    // The top and bottom both meet the bore along four-sheet edges.
    let cut = subtract(&slab, &rod).unwrap();
    assert_eq!(check(&cut), []);
    assert!(tessellate(&cut, &Default::default()).unwrap().is_balanced());
    close(volume(&cut), 72. - 6. * PI);
    // A little material on either side makes a regular through hole.
    let thin = cylinder(&Frame::from_z(Vec3::new(-4., 0., 1.), X).unwrap(), 0.9, 8.).unwrap();
    let cut = subtract(&slab, &thin).unwrap();
    sound(&cut, [7, 14, 8]);
    close(volume(&cut), 72.0 - 6.0 * PI * 0.9 * 0.9);
}

#[test]
fn a_rod_resting_on_a_plate_has_no_solid_joint() {
    let plate = block(&Frame::world(), 6., 6., 2.).unwrap();
    let rod = cylinder(&Frame::from_z(Vec3::new(-4., 0., 3.), X).unwrap(), 1., 8.).unwrap();
    for (a, b) in [(&plate, &rod), (&rod, &plate)] {
        let joined = unite(a, b).unwrap();
        assert_eq!(check(&joined), []);
        close(volume(&joined), volume(a) + volume(b));
        assert_eq!(
            joined.regions().filter(|&r| joined.region(r).solid).count(),
            2
        );
        assert!(matches!(intersect(a, b), Err(BooleanError::Empty)));
        close(volume(&subtract(a, b).unwrap()), volume(a));
    }
}

#[test]
fn tangent_parallel_cylinders_preserve_pinched_results() {
    let large = cylinder(&Frame::world(), 2., 4.).unwrap();
    // The smaller rod extends beyond both caps, with reversed axis.
    let small = |x| {
        cylinder(
            &Frame::from_z(Vec3::new(x, 0., 5.), -Vec3::Z).unwrap(),
            1.,
            6.,
        )
        .unwrap()
    };
    let outside = small(3.);
    let inside = small(1.);
    for (a, b) in [(&large, &outside), (&outside, &large)] {
        let joined = unite(a, b).unwrap();
        assert_eq!(check(&joined), []);
        close(volume(&joined), volume(a) + volume(b));
        assert_eq!(
            joined.regions().filter(|&r| joined.region(r).solid).count(),
            2
        );
        assert!(matches!(intersect(a, b), Err(BooleanError::Empty)));
        close(volume(&subtract(a, b).unwrap()), volume(a));
    }
    let cut = subtract(&large, &inside).unwrap();
    assert_eq!(check(&cut), []);
    close(volume(&cut), 12. * PI);
    close(volume(&intersect(&large, &inside).unwrap()), 4. * PI);
    close(volume(&subtract(&large, &small(0.98)).unwrap()), 12. * PI);
    // Supporting cylinders touch but their trimmed faces are disjoint.
    let above = cylinder(&Frame::at(Vec3::new(3., 0., 5.)), 1., 2.).unwrap();
    close(volume(&unite(&large, &above).unwrap()), 18. * PI);
}

#[test]
fn circular_contacts_on_a_torus_and_a_ball() {
    let ring = torus(&Frame::world(), 3., 1.).unwrap();
    let plug = |r| cylinder(&Frame::from_z(Vec3::Z * 2., -Vec3::Z).unwrap(), r, 4.).unwrap();
    let slab = block(&Frame::at(-Vec3::Z * 3.), 10., 10., 2.).unwrap();
    let inner = plug(2.);
    let upper = torus(&Frame::at(Vec3::Z * 1.5), 3., 0.5).unwrap();
    let core = sphere(&Frame::world(), 2.).unwrap();
    let nested = torus(&Frame::at(Vec3::Z * 0.4), 3.3, 0.5).unwrap();
    let cut = subtract(&ring, &nested).unwrap();
    assert_eq!(check(&cut), []);
    close(volume(&cut), volume(&ring) - volume(&nested));
    close(volume(&intersect(&ring, &nested).unwrap()), volume(&nested));
    for other in [&inner, &slab, &upper, &core] {
        for (a, b) in [(&ring, other), (other, &ring)] {
            let joined = unite(a, b).unwrap();
            assert_eq!(check(&joined), []);
            close(volume(&joined), volume(a) + volume(b));
            assert_eq!(
                joined.regions().filter(|&r| joined.region(r).solid).count(),
                2
            );
            assert!(matches!(intersect(a, b), Err(BooleanError::Empty)));
            close(volume(&subtract(a, b).unwrap()), volume(a));
        }
    }
    let ball = sphere(&Frame::world(), 1.).unwrap();
    for (tool, r) in [(&ball, 1.), (&ring, 4.)] {
        let outside = plug(r);
        let cut = subtract(&outside, tool).unwrap();
        assert_eq!(check(&cut), []);
        close(volume(&cut), volume(&outside) - volume(tool));
        assert!(tessellate(&cut, &Default::default()).unwrap().is_balanced());
        close(volume(&intersect(tool, &outside).unwrap()), volume(tool));
        close(volume(&unite(&outside, tool).unwrap()), volume(&outside));
        close(
            volume(&subtract(&plug(r + 0.1), tool).unwrap()),
            4. * PI * (r + 0.1).powi(2) - volume(tool),
        );
    }
}
