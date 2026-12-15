//! Cuts through the points where a surface closes to nothing: the apex of
//! a cone and the poles of a sphere. The parameters of the surface mean
//! nothing there, so each stage of a boolean has to take care at them.

use std::f64::consts::PI;

use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, cone, cylinder, intersect, mass_properties, sphere, subtract, tessellate, unite,
    BooleanError, FacetOptions,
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

fn volume(body: &Body) -> f64 {
    mass_properties(body).unwrap().volume
}

fn area(body: &Body) -> f64 {
    mass_properties(body).unwrap().area
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

/// A cone of base radius 1 and height 2, standing on the origin.
fn spike() -> Body {
    cone(&Frame::world(), 1.0, 0.0, 2.0).unwrap()
}

/// A block with `x` from 0 to 3: its face at `x = 0` holds the `z` axis.
fn beside() -> Body {
    block(&Frame::at(Vec3::new(1.5, 0.0, -1.0)), 3.0, 4.0, 4.0).unwrap()
}

#[test]
fn a_plane_through_the_apex_and_axis_halves_a_cone() {
    let whole = 2.0 * PI / 3.0;
    let skin = 0.5 * PI * 5f64.sqrt() + 0.5 * PI + 2.0;
    for half in [
        subtract(&spike(), &beside()).unwrap(),
        intersect(&spike(), &beside()).unwrap(),
    ] {
        // Half the cone, half the base and a triangle, which meet at the apex.
        sound(&half, [3, 4, 3]);
        close(volume(&half), 0.5 * whole);
        close(area(&half), skin);
    }
}

#[test]
fn two_planes_through_the_axis_quarter_a_cone() {
    // The block has x and y from 0 to 3.
    let corner = block(&Frame::at(Vec3::new(1.5, 1.5, -1.0)), 3.0, 3.0, 4.0).unwrap();
    let quarter = intersect(&spike(), &corner).unwrap();
    sound(&quarter, [4, 6, 4]);
    close(volume(&quarter), PI / 6.0);
    close(area(&quarter), 0.25 * PI * 5f64.sqrt() + 0.25 * PI + 2.0);
    let rest = subtract(&spike(), &corner).unwrap();
    sound(&rest, [4, 6, 4]);
    close(volume(&rest), PI / 2.0);
}

#[test]
fn a_slanted_plane_through_the_apex_cuts_along_two_generators() {
    // The plane x + 0.3 (z − 2) = 0 cuts each circle of the cone, of radius
    // r, along the chord x = 0.6 r, and the block takes the part beyond it.
    let frame = Frame::from_z(Vec3::new(0.0, 0.0, 2.0), Vec3::new(1.0, 0.0, 0.3)).unwrap();
    let wedge = block(&frame, 6.0, 6.0, 3.0).unwrap();
    let cut = subtract(&spike(), &wedge).unwrap();
    sound(&cut, [3, 4, 3]);
    let beyond = (0.6f64.acos() - 0.6 * 0.8) / PI;
    close(volume(&cut), (1.0 - beyond) * 2.0 * PI / 3.0);
    let tip = intersect(&spike(), &wedge).unwrap();
    sound(&tip, [3, 4, 3]);
    close(volume(&tip), beyond * 2.0 * PI / 3.0);
}

#[test]
fn curved_surfaces_through_an_apex() {
    // A cylinder along y whose topmost line passes through the apex.
    let along_y = Frame::from_z(Vec3::new(0.0, -3.0, 1.5), Vec3::new(0.0, 1.0, 0.0)).unwrap();
    let rod = cylinder(&along_y, 0.5, 6.0).unwrap();
    let notched = subtract(&spike(), &rod).unwrap();
    let tip = intersect(&spike(), &rod).unwrap();
    sound(&notched, [3, 2, 0]);
    sound(&tip, [2, 1, 1]);
    let (a, b) = (volume(&notched), volume(&tip));
    assert!(a > 1.8 && b > 0.2);
    assert!((a + b - 2.0 * PI / 3.0).abs() < 1e-7, "{a} + {b}");
    // A ball that touches the cone at its apex and nowhere else.
    let ball = sphere(&Frame::at(Vec3::new(0.3, 0.0, 2.4)), 0.5).unwrap();
    let kept = subtract(&spike(), &ball).unwrap();
    sound(&kept, [2, 1, 1]);
    close(volume(&kept), 2.0 * PI / 3.0);
    assert_eq!(intersect(&spike(), &ball).unwrap_err(), BooleanError::Empty);
    // A plane that touches it there.
    let over = block(&Frame::at(Vec3::new(0.0, 0.0, 2.0)), 3.0, 3.0, 3.0).unwrap();
    let kept = subtract(&spike(), &over).unwrap();
    sound(&kept, [2, 1, 1]);
    close(volume(&kept), 2.0 * PI / 3.0);
}

#[test]
fn a_plane_through_both_poles_halves_a_ball() {
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    let half = block(&Frame::at(Vec3::new(1.5, 0.0, -2.0)), 3.0, 4.0, 4.0).unwrap();
    for dome in [
        subtract(&ball, &half).unwrap(),
        intersect(&ball, &half).unwrap(),
    ] {
        // One circular edge, which passes through both poles with no
        // vertex at either.
        sound(&dome, [2, 1, 0]);
        close(volume(&dome), 2.0 * PI / 3.0);
        close(area(&dome), 3.0 * PI);
    }
    let both = unite(&ball, &half).unwrap();
    sound(&both, [7, 13, 8]);
    close(volume(&both), 48.0 + 2.0 * PI / 3.0);
    // Two planes through the axis.
    let corner = block(&Frame::at(Vec3::new(1.5, 1.5, -2.0)), 3.0, 3.0, 4.0).unwrap();
    let quarter = intersect(&ball, &corner).unwrap();
    sound(&quarter, [3, 3, 2]);
    close(volume(&quarter), PI / 3.0);
}

#[test]
fn a_circle_through_one_pole() {
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    // A plane through the north pole, 45° from the axis: it takes a cap
    // of height 1 − 1/√2.
    let frame = Frame::from_z(Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 1.0)).unwrap();
    let wedge = block(&frame, 6.0, 6.0, 3.0).unwrap();
    let cut = subtract(&ball, &wedge).unwrap();
    sound(&cut, [2, 1, 0]);
    let h = 1.0 - 0.5f64.sqrt();
    let cap = PI * h * h * (3.0 - h) / 3.0;
    close(volume(&cut), 4.0 * PI / 3.0 - cap);
    // Another ball whose surface passes through that pole: the lens the
    // two share is two caps of height 1 − d/2, their centres d apart.
    let other = sphere(&Frame::at(Vec3::new(1.0, 0.0, 1.0)), 1.0).unwrap();
    let both = unite(&ball, &other).unwrap();
    sound(&both, [2, 1, 0]);
    let d = 2f64.sqrt();
    let lens = PI * (4.0 + d) * (2.0 - d) * (2.0 - d) / 12.0;
    assert!((volume(&both) - (8.0 * PI / 3.0 - lens)).abs() < 1e-7);
}

#[test]
fn a_face_that_closes_over_a_pole_holds_what_is_under_it() {
    // The side of a pointed cone has one edge, round its base, and the cap
    // of a ball has one round its rim: all of each face lies to one side
    // of its only edge, as far as the apex or the pole.
    let tiny = |x: f64, y: f64, z: f64| block(&Frame::at(Vec3::new(x, y, z)), 0.02, 0.02, 0.02);
    let inside = intersect(&spike(), &tiny(0.3, 0.1, 0.5).unwrap()).unwrap();
    close(volume(&inside), 8e-6);
    let outside = intersect(&spike(), &tiny(0.6, 0.6, 0.5).unwrap());
    assert_eq!(outside.unwrap_err(), BooleanError::Empty);
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    let above = block(&Frame::at(Vec3::new(0.0, 0.0, 0.5)), 4.0, 4.0, 4.0).unwrap();
    let cap = intersect(&ball, &above).unwrap();
    sound(&cap, [2, 1, 0]);
    let inside = intersect(&cap, &tiny(0.1, 0.05, 0.7).unwrap()).unwrap();
    close(volume(&inside), 8e-6);
    let below = intersect(&cap, &tiny(0.1, 0.05, 0.2).unwrap());
    assert_eq!(below.unwrap_err(), BooleanError::Empty);
}
