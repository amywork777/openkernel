//! Rims of flat faces with square walls, whatever the rim is made of.
//!
//! A section of a rounded rim is the outline moved sideways by `d`, whose
//! area is `A - L d + K d²`: `L` is the length that is rounded, and `K` half
//! the angle the smooth parts turn through plus `tan(t/2)` for every sharp
//! corner of angle `t`. Over the quarter circle that integrates to
//! `L r² (1 - π/4) - K r³ (5/3 - π/2)`, what the round takes from a convex
//! rim and what it adds to the foot of a wall round a pocket.

use openkernel_geom::NurbsCurve;
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, mass_properties, subtract, unite, BlendError, Profile,
    ProfileCurve, ProfileSide,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

fn p(x: f64, y: f64) -> Point3 {
    Point3::new(x, y, 0.0)
}

fn line(x: f64, y: f64) -> ProfileCurve {
    ProfileSide::Line { to: p(x, y) }.into()
}

/// From (10, 6) up to (30, 14), level at both ends.
fn wave() -> NurbsCurve {
    let points = [p(10., 6.), p(18., 6.), p(22., 14.), p(30., 14.)];
    NurbsCurve::new(
        3,
        openkernel_geom::KnotVector::from_distinct(&[0., 1.], &[4, 4]).unwrap(),
        points.to_vec(),
        None,
    )
    .unwrap()
}

fn length(curve: &NurbsCurve) -> f64 {
    // Simpson's rule on the speed, which is smooth.
    let n = 4000;
    let speed = |k: usize| curve.derivative(k as f64 / n as f64).norm();
    let inner: f64 = (1..n)
        .map(|k| speed(k) * if k % 2 == 1 { 4.0 } else { 2.0 })
        .sum();
    (speed(0) + inner + speed(n)) / (3.0 * n as f64)
}

/// Sides: bottom, right end, lead, wave, lead, left end.
fn outline() -> Profile {
    let sides = [
        line(40., 0.),
        line(40., 14.),
        line(30., 14.),
        wave().reversed().into(),
        line(0., 6.),
        line(0., 0.),
    ];
    Profile::with_curves(p(0., 0.), Vec3::Z, &sides).unwrap()
}

fn outline_length() -> f64 {
    40. + 14. + 10. + length(&wave()) + 10. + 6.
}

const CORNERS: [usize; 4] = [0, 1, 2, 5];

fn flat_at(body: &Body, z: f64) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let line = body.edge_polyline(e, 1e-3, 0.1).unwrap();
            line.points.iter().all(|q| (q.z - z).abs() < 1e-9)
        })
        .collect()
}

/// The flat edge at height `z` that passes nearest to a point.
fn at(body: &Body, x: f64, y: f64, z: f64) -> EdgeId {
    let far = |e: EdgeId| {
        let interval = body.edge_interval(e).unwrap();
        let (curve, _) = body.edge_curve(e).unwrap();
        (0..=200)
            .map(|k| {
                curve
                    .point(interval.at(k as f64 / 200.))
                    .distance(Point3::new(x, y, z))
            })
            .fold(f64::INFINITY, f64::min)
    };
    (flat_at(body, z).into_iter())
        .min_by(|&a, &b| far(a).total_cmp(&far(b)))
        .unwrap()
}

fn volume(body: &Body) -> f64 {
    assert_eq!(check(body), []);
    mass_properties(body).unwrap().volume
}

/// What a round takes from a rim, or adds to one.
fn round(length: f64, k: f64, r: f64) -> f64 {
    length * r * r * (1. - PI / 4.) - k * r.powi(3) * (5. / 3. - PI / 2.)
}

#[track_caller]
fn same(found: f64, expected: f64) {
    assert!(
        (found - expected).abs() <= 1e-8 * expected.abs(),
        "{found} is not {expected}"
    );
}

#[test]
fn a_wavy_plate_keeps_its_sharp_corners_when_its_rims_are_rounded() {
    let plate = extrude(&outline(), Vec3::Z * 5.).unwrap();
    let (whole, around) = (volume(&plate), outline_length());
    for r in [0.05, 1., 2.4] {
        let gone = round(around, 4., r);
        let top = blend_edges(&plate, &flat_at(&plate, 5.), r).unwrap();
        assert_eq!(top.faces().count(), 8 + 6);
        same(whole - volume(&top), gone);
        let both = [flat_at(&plate, 0.), flat_at(&plate, 5.)].concat();
        let both = blend_edges(&plate, &both, r).unwrap();
        assert_eq!(both.faces().count(), 8 + 12);
        same(whole - volume(&both), 2. * gone);
    }
}

#[test]
fn a_wavy_plate_with_round_corners_has_one_smooth_rim() {
    // The rim ball is smaller than the corner's round, larger than half of
    // it, and just as large: there it turns on the spot.
    for r in [0.4, 1.6, 2.] {
        let profile = outline().round_corners(&CORNERS, 2.).unwrap();
        let plate = extrude(&profile, Vec3::Z * 5.).unwrap();
        let top = blend_edges(&plate, &flat_at(&plate, 5.), r).unwrap();
        assert_eq!(top.faces().count(), 12 + 10);
        let around = outline_length() - 4. * 2. * (2. - PI / 2.);
        same(volume(&plate) - volume(&top), round(around, PI, r));
    }
}

#[test]
fn a_run_of_edges_stops_square_against_the_walls_at_its_ends() {
    let plate = extrude(&outline(), Vec3::Z * 5.).unwrap();
    let run = [(35., 14.), (20., 10.), (5., 6.)].map(|(x, y)| at(&plate, x, y, 5.));
    let r = 1.5;
    let rounded = blend_edges(&plate, &run, r).unwrap();
    assert_eq!(rounded.faces().count(), 8 + 3);
    same(
        volume(&plate) - volume(&rounded),
        round(20. + length(&wave()), 0., r),
    );
}

#[test]
fn a_pocket_floor_and_the_foot_of_a_boss_are_filled() {
    let slab = block(&Frame::at(Point3::new(20., 7., -8.)), 60., 40., 8.).unwrap();
    let r = 1.5;
    let round_plan = outline().round_corners(&CORNERS, 2.).unwrap();
    let smooth = outline_length() - 4. * 2. * (2. - PI / 2.);

    // Sharp uprights stand in the corners of this pocket.
    let tool = extrude(&outline(), Vec3::Z * 5.).unwrap();
    let down = openkernel_math::Transform::translation(Vec3::Z * -5.);
    let mut sunk = tool.clone();
    sunk.transform(&down);
    let pocket = subtract(&slab, &sunk).unwrap();
    let filled = blend_edges(&pocket, &flat_at(&pocket, -5.), r).unwrap();
    same(
        volume(&filled) - volume(&pocket),
        round(outline_length(), 4., r),
    );

    // Seen from the slab the foot of a boss turns the other way.
    let boss = unite(&slab, &extrude(&round_plan, Vec3::Z * 5.).unwrap()).unwrap();
    let foot: Vec<EdgeId> = (flat_at(&boss, 0.).into_iter())
        .filter(|&e| {
            let line = boss.edge_polyline(e, 1e-3, 0.1).unwrap();
            line.points
                .iter()
                .all(|q| q.x > -1. && q.x < 41. && q.y > -1. && q.y < 15.)
        })
        .collect();
    assert_eq!(foot.len(), 10);
    let filled = blend_edges(&boss, &foot, r).unwrap();
    same(volume(&filled) - volume(&boss), round(smooth, -PI, r));
}

#[test]
fn a_ball_that_does_not_fit_is_refused() {
    let too_large = |body: &Body, edges: &[EdgeId], r: f64| {
        assert!(
            matches!(blend_edges(body, edges, r), Err(BlendError::TooLarge(_))),
            "a ball of radius {r}"
        );
    };
    let plate = extrude(&outline(), Vec3::Z * 5.).unwrap();
    // Half the width at the narrow end, and more than half the height.
    too_large(&plate, &flat_at(&plate, 5.), 3.01);
    let both = [flat_at(&plate, 0.), flat_at(&plate, 5.)].concat();
    too_large(&plate, &both, 2.51);
    // A hole through the plate in the strip the round would take, one that
    // comes in from the side just under it, and both out of its way.
    let hole = cylinder(&Frame::at(Point3::new(20., 1.5, -1.)), 0.5, 7.).unwrap();
    let holed = subtract(&plate, &hole).unwrap();
    let rim = |body: &Body| -> Vec<EdgeId> {
        let near = |x, y| at(body, x, y, 5.);
        vec![
            near(30., 0.),
            near(40., 7.),
            near(35., 14.),
            near(20., 10.),
            near(5., 6.),
            near(0., 3.),
        ]
    };
    too_large(&holed, &rim(&holed), 1.2);
    let clear = blend_edges(&holed, &rim(&holed), 0.9).unwrap();
    same(
        volume(&holed) - volume(&clear),
        round(outline_length(), 4., 0.9),
    );
}

#[test]
fn a_sharp_inward_corner_is_refused() {
    let sides = [
        line(20., 0.),
        line(20., 9.),
        line(13., 9.),
        line(13., 5.),
        line(0., 5.),
        line(0., 0.),
    ];
    let mut bent = sides.to_vec();
    // The same with one side a spline, so that no other way is tried.
    let points = [p(20., 9.), p(18., 8.5), p(15., 8.5), p(13., 9.)];
    bent[2] = NurbsCurve::interpolate(&points, 3).unwrap().into();
    let profile = Profile::with_curves(p(0., 0.), Vec3::Z, &bent).unwrap();
    let solid = extrude(&profile, Vec3::Z * 5.).unwrap();
    assert!(blend_edges(&solid, &flat_at(&solid, 5.), 0.5).is_err());
}
