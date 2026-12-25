//! Rounds and chamfers of straight edges and of runs that end at a round
//! wall: they stop on its surface, carried on under the edge, and take
//! nothing of what the wall belongs to.

use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, chamfer_edges, cylinder, mass_properties, sphere, unite,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// The integral of `f` by Gauss's rule of five points on many strips.
fn integral(f: impl Fn(f64) -> f64, low: f64, high: f64) -> f64 {
    const RULE: [(f64, f64); 3] = [
        (0.0, 128.0 / 225.0),
        (0.538_469_310_105_683, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let strips = 64;
    let half = 0.5 * (high - low) / f64::from(strips);
    (0..strips)
        .map(|i| {
            let middle = low + half * f64::from(2 * i + 1);
            half * (RULE[0].1 * f(middle)
                + RULE[1..]
                    .iter()
                    .map(|&(x, w)| w * (f(middle - half * x) + f(middle + half * x)))
                    .sum::<f64>())
        })
        .sum()
}

fn volume(body: &Body) -> f64 {
    mass_properties(body).unwrap().volume
}

fn sound(body: &Body) {
    assert_eq!(check(body), vec![]);
    assert_eq!(body.kind(), openkernel_topo::BodyKind::Solid);
}

fn close(found: f64, exact: f64) {
    assert!(
        (found - exact).abs() <= 1e-8 * exact.abs(),
        "{found} is not {exact}"
    );
}

/// The edge of a body whose middle is at a point.
fn edge_at(body: &Body, x: f64, y: f64, z: f64) -> EdgeId {
    let p = Vec3::new(x, y, z);
    (body.edges())
        .min_by(|&a, &b| {
            let off = |e: EdgeId| {
                let span = body.edge_interval(e).unwrap();
                body.edge_curve(e)
                    .unwrap()
                    .0
                    .point(span.at(0.5))
                    .distance(p)
            };
            off(a).total_cmp(&off(b))
        })
        .unwrap()
}

const SHOULDER: f64 = 29.372_583_002_030_478;

/// The bearing block of issue #1 with the round at its foot and none at
/// its neck: a plate, a pedestal and a boss of radius 36 across it.
fn housing() -> Body {
    let part = |x, y: f64, z, a, b, c| {
        let foot = Vec3::new(x, y, z);
        block(&Frame::at(foot), a, b, c).unwrap()
    };
    let body = unite(
        &part(0.0, 0.0, 0.0, 150.0, 46.0, 16.0),
        &part(0.0, 0.0, 16.0, 56.0, 46.0, 36.0),
    )
    .unwrap();
    let boss = cylinder(
        &Frame::from_z(Vec3::new(0.0, -23.0, 52.0), Vec3::Y).unwrap(),
        36.0,
        46.0,
    )
    .unwrap();
    let body = unite(&body, &boss).unwrap();
    let foot = [28.0, -28.0].map(|x| edge_at(&body, x, 0.0, 16.0));
    blend_edges(&body, &foot, 5.0).unwrap()
}

/// What a round, or a chamfer, of an edge up the wall takes above `low` when
/// it stops on the boss: a strip of its section at each distance in from the
/// wall, as long as the boss leaves it there.
fn up_the_wall(low: f64, size: f64, round: bool) -> f64 {
    let top = |x: f64| 52.0 - (36.0 * 36.0 - x * x).sqrt();
    // With `s` the sine of the angle round the ball the strip is smooth at
    // the end where the round turns up.
    let deep = |x: f64| {
        if round {
            size - (x * (2.0 * size - x)).max(0.0).sqrt()
        } else {
            size - x
        }
    };
    integral(
        |a: f64| {
            let x = size * (1.0 - a.cos());
            deep(x) * (top(28.0 - x) - low) * size * a.sin()
        },
        0.0,
        FRAC_PI_2,
    )
}

#[test]
fn one_edge_between_a_smooth_join_and_a_boss_is_rounded() {
    let body = housing();
    let whole = volume(&body);
    let middle = 0.5 * (21.0 + SHOULDER);
    for radius in [0.25, 1.0, 3.0] {
        let taken = up_the_wall(21.0, radius, true);
        for (x, y) in [(28.0, -23.0), (28.0, 23.0), (-28.0, -23.0)] {
            let edge = edge_at(&body, x, y, middle);
            let made = blend_edges(&body, &[edge], radius).unwrap();
            sound(&made);
            close(whole - volume(&made), taken);
        }
    }
    let edge = edge_at(&body, 28.0, -23.0, middle);
    let made = chamfer_edges(&body, &[edge], 1.0).unwrap();
    sound(&made);
    close(whole - volume(&made), up_the_wall(21.0, 1.0, false));
}

#[test]
fn one_edge_from_a_sharp_foot_to_a_boss_is_rounded() {
    let part = |x: f64, z, a, c| block(&Frame::at(Vec3::new(x, 0.0, z)), a, 46.0, c).unwrap();
    let boss = Frame::from_z(Vec3::new(0.0, -23.0, 52.0), Vec3::Y).unwrap();
    let body = unite(&part(0.0, 0.0, 150.0, 16.0), &part(0.0, 16.0, 56.0, 36.0)).unwrap();
    let body = unite(&body, &cylinder(&boss, 36.0, 46.0).unwrap()).unwrap();
    let whole = volume(&body);
    for r in [0.5, 1.0, 4.0] {
        let edge = edge_at(&body, 28.0, -23.0, 0.5 * (16.0 + SHOULDER));
        let made = blend_edges(&body, &[edge], r).unwrap();
        sound(&made);
        close(whole - volume(&made), up_the_wall(16.0, r, true));
    }
}

#[test]
fn a_run_that_comes_to_a_boss_stops_on_it_too() {
    let body = housing();
    let whole = volume(&body);
    let run = [
        edge_at(&body, 54.0, -23.0, 16.0),
        edge_at(
            &body,
            33.0 - 5.0 * FRAC_PI_4.cos(),
            -23.0,
            21.0 - 5.0 * FRAC_PI_4.sin(),
        ),
        edge_at(&body, 28.0, -23.0, 0.5 * (21.0 + SHOULDER)),
    ];
    for r in [0.5, 1.0, 2.0] {
        let made = blend_edges(&body, &run, r).unwrap();
        sound(&made);
        let across = (1.0 - FRAC_PI_4) * r * r;
        let moment = (5.0 / 3.0 - FRAC_PI_2) / 2.0 * r * r * r;
        let foot = FRAC_PI_2 * (5.0 * across + moment);
        close(
            whole - volume(&made),
            42.0 * across + foot + up_the_wall(21.0, r, true),
        );
    }
}

#[test]
fn a_dome_stops_the_edges_of_a_bar_set_in_it() {
    // A square bar up into a ball: its four edges end on the ball.
    let ball = sphere(&Frame::at(Vec3::new(0.0, 0.0, 10.0)), 6.0).unwrap();
    let bar = block(&Frame::world(), 4.0, 4.0, 10.0).unwrap();
    let body = unite(&bar, &ball).unwrap();
    let whole = volume(&body);
    let end = 10.0 - (36.0_f64 - 8.0).sqrt();
    let edges = [(2.0, 2.0), (2.0, -2.0), (-2.0, -2.0), (-2.0, 2.0)]
        .map(|(x, y)| edge_at(&body, x, y, 0.5 * end));
    let r = 0.5;
    // What is outside the round at each angle about its axis, out from the
    // ball to the two walls, to the height of the ball there.
    let taken = 2.0
        * integral(
            |angle: f64| {
                let (s, c) = angle.sin_cos();
                integral(
                    |rho| {
                        let (x, y) = (2.0 - r + rho * c, 2.0 - r + rho * s);
                        rho * (10.0 - (36.0 - x * x - y * y).sqrt())
                    },
                    r,
                    r / c,
                )
            },
            0.0,
            FRAC_PI_4,
        );
    let made = blend_edges(&body, &edges, r).unwrap();
    sound(&made);
    close(whole - volume(&made), 4.0 * taken);
    let made = blend_edges(&body, &edges[..1], r).unwrap();
    sound(&made);
    assert!((whole - volume(&made) - taken).abs() < 1e-6 * taken * PI);
}
