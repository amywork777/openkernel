//! Booleans of bodies whose surfaces touch at one point and cross round it,
//! so that the curve where they meet passes through itself.

use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    copy_under, cylinder, intersect, mass_properties, revolve, subtract, tessellate, torus, unite,
    Profile, ProfileSide,
};
use openkernel_topo::{check, Body, BodyKind};
use std::f64::consts::PI;

fn volume(body: &Body) -> f64 {
    let faults = check(body);
    assert_eq!(faults, vec![]);
    mass_properties(body).unwrap().volume
}

/// A rod of radius 36, and a ring beside it whose hole of radius 10 comes
/// within `gap` of touching it from outside.
fn rod_and_ring(gap: f64) -> [Body; 2] {
    let rod = cylinder(&Frame::world(), 36.0, 46.0).unwrap();
    let ring = torus(&Frame::at(Vec3::new(46.0 + gap, 0.0, 23.0)), 12.5, 2.5).unwrap();
    [rod, ring]
}

/// What the two have in common: at each height a lens of the rod and the
/// ring's outer circle, less one of the rod and its inner circle.
fn common(gap: f64) -> f64 {
    let (r, d) = (36.0_f64, 46.0 + gap);
    let lens = |q: f64| {
        let part = |a: f64, b: f64| {
            let turn = ((d * d + a * a - b * b) / (2.0 * d * a))
                .clamp(-1.0, 1.0)
                .acos();
            a * a * (turn - turn.sin() * turn.cos())
        };
        part(r, q) + part(q, r)
    };
    let slab = |u: f64| (lens(12.5 + 2.5 * u.cos()) - lens(12.5 - 2.5 * u.cos())) * 2.5 * u.cos();
    // Finer towards the middle height, where the inner lens closes.
    let n = 400_000;
    let f = |i: i32| {
        let s = f64::from(i) / f64::from(n);
        let u = 0.5 * PI * s * s;
        slab(u) * PI * s
    };
    let inner: f64 = (1..n)
        .map(|i| f(i) * if i % 2 == 1 { 4.0 } else { 2.0 })
        .sum();
    2.0 * (f(0) + inner + f(n)) / (3.0 * f64::from(n))
}

#[test]
fn a_ring_that_touches_a_rod_at_one_point_is_cut_from_it() {
    let shared = common(0.0);
    let near = |a: f64, b: f64| assert!((a - b).abs() <= 1e-8 * b, "{a} is not {b}");
    let turn =
        Transform::rotation(Vec3::new(3.0, -8.0, 5.0), Vec3::new(1.0, 2.0, -0.5), 0.9).unwrap();
    for turned in [false, true] {
        let [rod, ring] = rod_and_ring(0.0).map(|body| {
            if turned {
                copy_under(&body, &turn)
            } else {
                body
            }
        });
        let (r, t) = (volume(&rod), volume(&ring));
        let cut = subtract(&rod, &ring).unwrap();
        near(volume(&cut), r - shared);
        // The groove closes to a point where the two touch, and the rod is
        // pinched there.
        assert_eq!(cut.kind(), BodyKind::General);
        assert_eq!(cut.regions().filter(|&i| cut.region(i).solid).count(), 1);
        assert_eq!(
            [
                cut.faces().count(),
                cut.edges().count(),
                cut.vertices().count()
            ],
            [4, 4, 1]
        );
        assert!(tessellate(&cut, &Default::default()).unwrap().is_balanced());
        near(volume(&subtract(&ring, &rod).unwrap()), t - shared);
        near(volume(&intersect(&rod, &ring).unwrap()), shared);
        near(volume(&unite(&rod, &ring).unwrap()), r + t - shared);
    }
}

/// The ring of `rod_and_ring` turned from two half circles, so that an edge of
/// it passes through the point where it touches the rod.
fn halved_ring() -> Body {
    let (centre, out) = (Vec3::new(46.0, 0.0, 23.0), Vec3::X);
    let arc = |to| ProfileSide::Arc {
        to: centre + out * to,
        centre: centre + out * 12.5,
        anticlockwise: true,
    };
    let sides = [arc(10.0), arc(15.0)];
    let profile = Profile::new(centre + out * 15.0, -Vec3::Y, &sides).unwrap();
    revolve(&profile, centre, Vec3::Z).unwrap()
}

#[test]
fn a_ring_with_an_edge_through_the_point_is_cut_the_same() {
    let [rod, _] = rod_and_ring(0.0);
    let ring = halved_ring();
    assert_eq!(ring.faces().count(), 2);
    let shared = common(0.0);
    let cut = subtract(&rod, &ring).unwrap();
    let exact = 36.0 * 36.0 * PI * 46.0 - shared;
    assert!((volume(&cut) - exact).abs() <= 1e-8 * exact);
    assert!((volume(&intersect(&rod, &ring).unwrap()) - shared).abs() <= 1e-8 * shared);
}

#[test]
fn a_ring_just_clear_of_touching_is_cut_whole() {
    for gap in [1e-3, 1e-5, 1e-6] {
        for gap in [gap, -gap] {
            let [rod, ring] = rod_and_ring(gap);
            let cut = subtract(&rod, &ring).unwrap();
            assert_eq!(cut.kind(), BodyKind::Solid, "{gap}");
            let exact = 36.0 * 36.0 * PI * 46.0 - common(gap);
            assert!((volume(&cut) - exact).abs() <= 1e-8 * exact, "{gap}");
        }
    }
}
