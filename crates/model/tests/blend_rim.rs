//! Rims of flat faces with square walls, whatever the rim is made of.
//!
//! A section of a rounded rim is the outline moved sideways by `d`, whose
//! area is `A - L d + K d²`: `L` is the length that is rounded, and `K` half
//! the angle the smooth parts turn through plus `tan(t/2)` for every sharp
//! corner of angle `t`. Over the quarter circle that integrates to
//! `L r² (1 - π/4) - K r³ (5/3 - π/2)`, what the round takes from a convex
//! rim and what it adds to the foot of a wall round a pocket.

use openkernel_geom::{NurbsCurve, Plane};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, chamfer_edges, cylinder, draft_faces, extrude, mass_properties, subtract,
    unite, BlendError, Profile, ProfileCurve, ProfileSide,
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
fn a_spline_is_not_carried_on_round_a_sharp_inward_corner() {
    let sides = [
        line(20., 0.),
        line(20., 9.),
        line(13., 9.),
        line(13., 5.),
        line(0., 5.),
        line(0., 0.),
    ];
    let mut bent = sides.to_vec();
    // A spline elsewhere on the rim is no matter: the lines are carried on.
    let away = |a: Vec3, b: Vec3| (0.5 * a.cross(b).z.atan2(a.dot(b))).tan();
    let points = [p(20., 9.), p(18., 8.5), p(15., 8.5), p(13., 9.)];
    let top = NurbsCurve::interpolate(&points, 3).unwrap();
    bent[2] = top.clone().into();
    let profile = Profile::with_curves(p(0., 0.), Vec3::Z, &bent).unwrap();
    let solid = extrude(&profile, Vec3::Z * 5.).unwrap();
    let rounded = blend_edges(&solid, &flat_at(&solid, 5.), 0.5).unwrap();
    let [start, end] = [0.0, 1.0].map(|t| top.derivs(t).d1);
    let bend = 0.5 * start.cross(end).z.atan2(start.dot(end))
        + away(Vec3::Y, start)
        + away(end, -Vec3::Y)
        + away(-Vec3::Y, -Vec3::X)
        + 3.0;
    let long = 20. + 9. + length(&top) + 4. + 13. + 5.;
    // Good to the third order only, as the spline bends right up to its
    // corners. A notch at the inward one would be four times the bound.
    let taken = volume(&solid) - volume(&rounded);
    assert!((taken / round(long, bend, 0.5) - 1.0).abs() < 1e-3);
    // A spline ends where it ends, and has nothing to be carried on along.
    let points = [p(13., 9.), p(12.6, 8.), p(12.6, 6.), p(13., 5.)];
    bent[3] = NurbsCurve::interpolate(&points, 3).unwrap().into();
    let profile = Profile::with_curves(p(0., 0.), Vec3::Z, &bent).unwrap();
    let solid = extrude(&profile, Vec3::Z * 5.).unwrap();
    assert!(blend_edges(&solid, &flat_at(&solid, 5.), 0.5).is_err());
}

/// What a ball of radius `r` takes from the rim of a flat face, or adds at
/// the foot of a wall, where the wall leans over the face by `k` for every
/// unit of height: the rim's length `long` times the corner between the two
/// and the ball, less or more what the rim loses or gains as it moves by one
/// unit, `turn`, times the moment of that corner about the edge.
fn corner_round(r: f64, k: f64, long: f64, turn: f64) -> f64 {
    let n = k.hypot(1.0);
    let (away, height) = (r * (n + k), r * (1.0 + k / n));
    let start = -k.atan();
    let arc = PI / 2.0 - start;
    let area = away * r - r * r * arc / 2.0;
    let kite = away * r / 2.0 * (k * height + 3.0 * away) / 3.0;
    let sector = away * r * r * arc / 2.0 - r.powi(3) / 3.0 * (1.0 - start.sin());
    long * area + turn * (kite - sector)
}

/// Pads with drafted walls, their corners sharp or rounded.
#[test]
fn drafted_pads_are_rounded_at_the_foot_and_the_top() {
    let (a, c, h) = (36.0, 26.0, 18.0);
    for corner in [0.0, 8.0] {
        for angle in [0.02_f64, 0.05, 0.17, -0.05] {
            let pad = block(&Frame::at(Vec3::Z * 8.0), a, c, h).unwrap();
            let between = |body: &Body, low: f64, high: f64| -> Vec<EdgeId> {
                let is = |z: f64, at: f64| (z - at).abs() < 1e-9;
                (body.edges())
                    .filter(|&e| {
                        let Some(ends) = body.edge_ends(e) else {
                            return false;
                        };
                        let ends = ends.map(|v| body.position(v));
                        ends.iter().all(|p| p.x.abs() < 30.0)
                            && (is(ends[0].z, low) && is(ends[1].z, high)
                                || is(ends[0].z, high) && is(ends[1].z, low))
                    })
                    .collect()
            };
            let pad = if corner > 0.0 {
                blend_edges(&pad, &between(&pad, 8.0, 8.0 + h), corner).unwrap()
            } else {
                pad
            };
            let plate = block(&Frame::world(), 90.0, 70.0, 8.0).unwrap();
            let body = unite(&plate, &pad).unwrap();
            let walls: std::collections::BTreeSet<_> = between(&body, 8.0, 8.0 + h)
                .into_iter()
                .flat_map(|e| body.faces_of_edge(e))
                .collect();
            let walls: Vec<_> = walls.into_iter().collect();
            let neutral = Plane::new(Vec3::Z * 8.0, Vec3::Z, Vec3::X).unwrap();
            let body = draft_faces(&body, &walls, &neutral, Vec3::Z, angle).unwrap();
            let before = mass_properties(&body).unwrap().volume;
            let k = -angle.tan();
            // How much longer the outline gets for every unit it moves out.
            let turn = if corner > 0.0 { 2.0 * PI } else { 8.0 };
            let long = 2.0 * (a + c)
                - if corner > 0.0 {
                    (8.0 - 2.0 * PI) * corner
                } else {
                    0.0
                };
            for r in [1.0, 2.5] {
                let name = format!("corner {corner} angle {angle} radius {r}");
                let foot = between(&body, 8.0, 8.0);
                let rounded =
                    blend_edges(&body, &foot, r).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(check(&rounded), [], "{name}");
                let volume = mass_properties(&rounded).unwrap().volume;
                let more = corner_round(r, k, long, turn);
                assert!(
                    (volume - before - more).abs() < 1e-8 * before,
                    "{name}: foot {} not {more}",
                    volume - before
                );
                let top = between(&rounded, 8.0 + h, 8.0 + h);
                let both = blend_edges(&rounded, &top, r).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(check(&both), [], "{name}");
                let volume = mass_properties(&both).unwrap().volume;
                let less = corner_round(r, k, long + turn * k * h, -turn);
                assert!(
                    (volume - before - more + less).abs() < 1e-8 * before,
                    "{name}: top {} not {less}",
                    before + more - volume
                );
            }
        }
    }
}

/// Holes across a rounded edge, drilled before it is rounded and after.
#[test]
fn an_edge_that_holes_cut_apart_is_rounded_as_one() {
    let plate = block(&Frame::world(), 80.0, 30.0, 12.0).unwrap();
    let rim = |body: &Body| -> Vec<EdgeId> {
        // Not the mouths of the holes, which end on the same line.
        let on = |p: Point3| (p.y + 15.0).abs() < 1e-9 && (p.z - 12.0).abs() < 1e-9;
        (body.edges())
            .filter(|&e| {
                let middle = |e| Some(body.edge_curve(e)?.0.point(body.edge_interval(e)?.at(0.5)));
                body.edge_ends(e)
                    .is_some_and(|ends| ends.iter().all(|&v| on(body.position(v))))
                    && middle(e).is_some_and(on)
            })
            .collect()
    };
    let drilled = |mut body: Body, radius: f64, y: f64| {
        for k in 0..4 {
            let at = Point3::new(-27.0 + 18.0 * k as f64, y - 15.0, -1.0);
            let drill = cylinder(&Frame::at(at), radius, 14.0).unwrap();
            body = subtract(&body, &drill).unwrap();
        }
        body
    };
    for r in [3.0, 6.0] {
        for (radius, y) in [(0.5 * r, 0.0), (0.5 * r, 0.3 * r), (r, 0.0), (1.2 * r, 0.0)] {
            let name = format!("round {r} hole {radius} at {y}");
            let after = drilled(blend_edges(&plate, &rim(&plate), r).unwrap(), radius, y);
            let before = drilled(plate.clone(), radius, y);
            assert_eq!(rim(&before).len(), 5, "{name}");
            let before =
                blend_edges(&before, &rim(&before), r).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(check(&before), [], "{name}");
            let [a, b] = [&after, &before].map(|b| mass_properties(b).unwrap());
            assert!(
                (a.volume - b.volume).abs() < 1e-8 * a.volume,
                "{name}: {} not {}",
                b.volume,
                a.volume
            );
            assert!(
                (a.area - b.area).abs() < 1e-7 * a.area,
                "{name}: {} not {}",
                b.area,
                a.area
            );
        }
    }
}

/// A round that is thin beside the corners it goes round: the tool's face
/// there is a sliver of a torus, whose corners' mean is nearer to the far
/// side of the tube. It was taken inside out, and four stray faces left on
/// a solid that passed its own checks.
#[test]
fn a_thin_round_goes_round_wide_corners() {
    let (a, b, h, corner) = (150.0, 46.0, 16.0, 8.0);
    let plate = block(&Frame::at(Point3::new(0.0, 0.0, 0.0)), a, b, h).unwrap();
    let ends = |body: &Body, e: EdgeId| body.edge_ends(e).unwrap().map(|v| body.position(v));
    let uprights: Vec<EdgeId> = (plate.edges())
        .filter(|&e| {
            let [p, q] = ends(&plate, e);
            (p.z - q.z).abs() > 1.0
        })
        .collect();
    let plate = blend_edges(&plate, &uprights, corner).unwrap();
    let rim: Vec<EdgeId> = (plate.edges())
        .filter(|&e| ends(&plate, e).iter().all(|p| p.z > h - 1e-9))
        .collect();
    assert_eq!(rim.len(), 8);
    let before = mass_properties(&plate).unwrap();
    let length = 2.0 * (a + b) - 8.0 * corner + 2.0 * PI * corner;
    for r in [0.05, 0.5, 1.0, 2.0, 2.3, 2.5, 4.0, 7.9] {
        let round = blend_edges(&plate, &rim, r).unwrap();
        assert_eq!(check(&round), [], "round {r}");
        assert_eq!(round.faces().count(), plate.faces().count() + 8, "{r}");
        let after = mass_properties(&round).unwrap();
        let taken = length * r * r * (1.0 - PI / 4.0) - PI * r.powi(3) * (5.0 / 3.0 - PI / 2.0);
        let lost = length * r * (2.0 - PI / 2.0) - 2.0 * PI * r * r * (1.5 - PI / 2.0);
        assert!(
            (before.volume - after.volume - taken).abs() < 1e-10 * before.volume,
            "round {r}: {} taken, not {taken}",
            before.volume - after.volume
        );
        assert!(
            (before.area - after.area - lost).abs() < 1e-10 * before.area,
            "round {r}: area {} lost, not {lost}",
            before.area - after.area
        );
    }
}

/// The straight sided prism on a plate, or by itself with its top rim.
fn on_a_plate(corners: &[(f64, f64)], plate: bool) -> Body {
    let corners: Vec<Point3> = corners.iter().map(|&(x, y)| p(x, y)).collect();
    let profile = Profile::polygon(Vec3::Z, &corners).unwrap();
    let solid = extrude(&profile, Vec3::Z * 12.0).unwrap();
    if !plate {
        return solid;
    }
    let base = block(&Frame::at(Point3::new(20.0, 15.0, -6.0)), 100.0, 90.0, 6.0).unwrap();
    unite(&base, &solid).unwrap()
}

/// Round an inward corner of a rim, or an outward one of a foot, two
/// chamfers run on until they meet, and two rounds do too or swing about the
/// upright between them. They stopped square at the corner, each at the end of its own
/// edge, and left a notch between them.
#[test]
fn rounds_and_chamfers_meet_round_a_corner_with_a_sharp_upright() {
    let shapes: [&[(f64, f64)]; 3] = [
        &[(0., 0.), (36., 0.), (36., 26.), (0., 26.)],
        &[
            (0., 0.),
            (30., 0.),
            (30., 12.),
            (12., 12.),
            (12., 30.),
            (0., 30.),
        ],
        &[(0., 0.), (40., 15.), (0., 30.), (12., 15.)],
    ];
    for (k, shape) in shapes.iter().enumerate() {
        let n = shape.len();
        // Half the angles the outline turns through, and their tangents.
        let (mut long, mut bend, mut turns) = (0.0, 0.0, Vec::new());
        for i in 0..n {
            let [a, b, c] = [i, i + 1, i + 2].map(|j| p(shape[j % n].0, shape[j % n].1));
            let (u, v) = (b - a, c - b);
            long += u.norm();
            turns.push(0.5 * u.cross(v).z.atan2(u.dot(v)));
            bend += turns[i].tan();
        }
        for foot in [false, true] {
            let body = on_a_plate(shape, foot);
            let height = if foot { 0.0 } else { 12.0 };
            let inside = |q: Point3| (-1.0..41.0).contains(&q.x) && (-1.0..31.0).contains(&q.y);
            let rim: Vec<EdgeId> = (flat_at(&body, height).into_iter())
                .filter(|&e| {
                    let ends = body.edge_ends(e).unwrap().map(|v| body.position(v));
                    ends.into_iter().all(inside)
                })
                .collect();
            assert_eq!(rim.len(), n);
            let sign = if foot { -1.0 } else { 1.0 };
            for d in [0.5, 1.0, 4.0] {
                let name = format!("shape {k} foot {foot} size {d}");
                let before = volume(&body);
                let rounded = blend_edges(&body, &rim, d).unwrap_or_else(|e| panic!("{name}: {e}"));
                // Two shapes are right where the upright bends the other way:
                // the ball swings about it, or the two rounds run on until
                // they meet. An inside corner by itself is swung about. Where
                // several follow one another the rounds meet in a crease.
                let swung: f64 = (turns.iter())
                    .map(|&a| if sign * a < 0.0 { a } else { a.tan() })
                    .sum();
                let taken = sign * (before - volume(&rounded));
                let bent = if k == 1 && !foot { swung } else { bend };
                same(taken, round(long, sign * bent, d));
                let cut = chamfer_edges(&body, &rim, d).unwrap_or_else(|e| panic!("{name}: {e}"));
                let taken = long * d * d / 2.0 - sign * bend * d.powi(3) / 3.0;
                same(sign * (before - volume(&cut)), taken);
            }
        }
    }
}

/// The outline with every side moved out by its own distance.
fn moved(corners: &[(f64, f64)], out: &[f64]) -> f64 {
    let n = corners.len();
    let side = |i: usize| {
        let ((ax, ay), (bx, by)) = (corners[i % n], corners[(i + 1) % n]);
        let long = (bx - ax).hypot(by - ay);
        let (nx, ny) = ((by - ay) / long, (ax - bx) / long);
        (nx, ny, nx * ax + ny * ay + out[i % n])
    };
    let points: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let ((a, b, e), (c, d, f)) = (side(i + n - 1), side(i));
            let det = a * d - b * c;
            ((e * d - b * f) / det, (a * f - e * c) / det)
        })
        .collect();
    let twice = |i: usize| {
        let ((ax, ay), (bx, by)) = (points[i], points[(i + 1) % n]);
        ax * by - ay * bx
    };
    (0..n).map(twice).sum::<f64>() / 2.0
}

/// The same between walls that lean by different angles, whose rounds are of
/// different heights: each runs on until the other's own surface stops it.
/// Every level section is the outline with each side moved by its own amount,
/// but for an arc where the ball swings about an upright between two walls
/// that do not lean.
#[test]
fn walls_that_lean_differently_meet_round_a_corner() {
    let pad: &[(f64, f64)] = &[(0., 0.), (36., 0.), (36., 26.), (0., 26.)];
    let ell: &[(f64, f64)] = &[
        (0., 0.),
        (30., 0.),
        (30., 12.),
        (12., 12.),
        (12., 30.),
        (0., 30.),
    ];
    /// The corners, how far each wall leans out, and whether it stands on a plate.
    type Case<'a> = (&'a [(f64, f64)], &'a [f64], bool);
    let cases: [Case; 5] = [
        (pad, &[0., 10., 0., 0.], true),
        (pad, &[3., 10., 0., -6.], true),
        (ell, &[0., 0., 10., 0., 0., 0.], false),
        (ell, &[0., 0., 8., -5., 0., 0.], false),
        (ell, &[2., 0., 8., 3., 0., 5.], true),
    ];
    let mut refused: Vec<String> = Vec::new();
    for (k, (shape, leans, foot)) in cases.into_iter().enumerate() {
        let n = shape.len();
        let height = if foot { 0.0 } else { 12.0 };
        let mut body = on_a_plate(shape, foot);
        let neutral = Plane::new(Vec3::Z * height, Vec3::Z, Vec3::X).unwrap();
        let middle = |i: usize| {
            let ((ax, ay), (bx, by)) = (shape[i], shape[(i + 1) % n]);
            (0.5 * (ax + bx), 0.5 * (ay + by))
        };
        for (i, lean) in leans.iter().enumerate().filter(|(_, lean)| **lean != 0.0) {
            let (x, y) = middle(i);
            let wall = (body.faces_of_edge(at(&body, x, y, height)).into_iter())
                .find(|&f| {
                    !flat_at(&body, height)
                        .iter()
                        .all(|&e| body.faces_of_edge(e).contains(&f))
                })
                .unwrap();
            body = draft_faces(&body, &[wall], &neutral, Vec3::Z, lean.to_radians()).unwrap();
        }
        let rim: Vec<EdgeId> = (0..n)
            .map(|i| at(&body, middle(i).0, middle(i).1, height))
            .collect();
        let sign = if foot { 1.0 } else { -1.0 };
        let before = volume(&body);
        for d in [0.5, 1.0, 3.0] {
            // How far out a side is at a level `z` from the flat face, bare
            // and with its round or chamfer.
            let bare = |lean: f64, z: f64| -z * lean.to_radians().tan();
            let ball = |lean: f64, z: f64| {
                let (sin, away) = (lean.to_radians().sin(), PI / 4.0 - lean.to_radians() / 2.0);
                if z >= d * (1.0 - sin) {
                    return bare(lean, z);
                }
                d * away.tan() - (d * d - (d - z) * (d - z)).max(0.0).sqrt()
            };
            let slope = |lean: f64, z: f64| {
                let (sin, cos) = lean.to_radians().sin_cos();
                if z >= d * cos {
                    return bare(lean, z);
                }
                d - z * (1.0 + sin) / cos
            };
            // What the arcs leave out of the corners, for the square of how
            // far the sides are moved.
            let arcs: f64 = (0..n)
                .map(|i| {
                    let [a, b, c] = [i, i + 1, i + 2].map(|j| p(shape[j % n].0, shape[j % n].1));
                    let (u, v) = (b - a, c - b);
                    let half = 0.5 * sign * u.cross(v).z.atan2(u.dot(v));
                    let level = leans[i] == 0.0 && leans[(i + 1) % n] == 0.0;
                    if level && half > 0.0 {
                        half.tan() - half
                    } else {
                        0.0
                    }
                })
                .sum();
            let sum =
                |top: &dyn Fn(f64) -> f64, side: &dyn Fn(f64, f64) -> f64, arcs: f64| -> f64 {
                    let mut stops: Vec<f64> = leans.iter().map(|&lean| top(lean).sqrt()).collect();
                    stops.push(0.0);
                    stops.sort_by(f64::total_cmp);
                    stops.dedup();
                    let more = |t: f64| {
                        let at = |f: &dyn Fn(f64, f64) -> f64| -> f64 {
                            let out: Vec<f64> = leans.iter().map(|&l| sign * f(l, t * t)).collect();
                            moved(shape, &out)
                        };
                        (sign * (at(side) - at(&bare)) - arcs * side(0.0, t * t).powi(2)) * 2.0 * t
                    };
                    // Simpson over the root of the height, between the tops.
                    let steps = 2000;
                    (stops.windows(2))
                        .map(|w| {
                            let h = (w[1] - w[0]) / f64::from(steps);
                            let weight = |k| match k {
                                k if k == 0 || k == steps => 1.0,
                                k if k % 2 == 1 => 4.0,
                                _ => 2.0,
                            };
                            (0..=steps)
                                .map(|k| weight(k) * more(w[0] + h * f64::from(k)))
                                .sum::<f64>()
                                * h
                                / 3.0
                        })
                        .sum()
                };
            let name = format!("case {k} size {d}");
            match blend_edges(&body, &rim, d) {
                Ok(rounded) => {
                    let more = sum(&|lean| d * (1.0 - lean.to_radians().sin()), &ball, arcs);
                    same(sign * (volume(&rounded) - before), more);
                }
                Err(e) => refused.push(format!("{name}: {e}")),
            }
            let cut = chamfer_edges(&body, &rim, d).unwrap_or_else(|e| panic!("{name}: {e}"));
            let more = sum(&|lean| d * lean.to_radians().cos(), &slope, 0.0);
            same(sign * (volume(&cut) - before), more);
        }
    }
    // Where two rounds cross, the curve between them runs out smoothly on the
    // lower one's wall, and the Boolean finds that point only to about 1e-7.
    // At these sizes it cannot sort out the ends, and says so.
    let known = [
        "case 2 size 0.5",
        "case 3 size 0.5",
        "case 3 size 1",
        "case 4 size 1",
    ];
    for name in &refused {
        assert!(
            known.iter().any(|k| name.starts_with(&format!("{k}:"))),
            "{name}"
        );
    }
}

/// A round or chamfer that ends at a drafted face ends in its plane. It ended
/// square to its edge: short of a wall that leans away, and out past the open
/// end of a part that does.
#[test]
fn an_edge_ends_in_the_plane_of_a_drafted_face() {
    let at_corner = |x: f64, y: f64, z: f64, size: [f64; 3]| {
        let centre = Point3::new(x + size[0] / 2., y + size[1] / 2., z);
        block(&Frame::at(centre), size[0], size[1], size[2]).unwrap()
    };
    let flat_wall = |body: &Body, x: f64| -> Vec<openkernel_topo::FaceId> {
        (body.faces())
            .filter(|&f| {
                let edges: Vec<EdgeId> = (body.edges())
                    .filter(|&e| body.faces_of_edge(e).contains(&f))
                    .collect();
                edges.iter().all(|&e| {
                    let ends = body.edge_ends(e).unwrap().map(|v| body.position(v));
                    ends.iter().all(|p| (p.x - x).abs() < 1e-9)
                })
            })
            .collect()
    };
    // The body, the wall to draft and the level it turns about, the edge, its
    // length there, how the length changes with the distance from the flat
    // face for a unit of tan(draft), and whether material is added.
    let plate = at_corner(0., 0., 0., [40., 40., 6.]);
    let bracket = unite(&plate, &at_corner(0., 0., 6., [40., 10., 20.])).unwrap();
    let step = unite(
        &at_corner(0., 0., 0., [40., 20., 10.]),
        &at_corner(0., 0., 10., [10., 20., 20.]),
    )
    .unwrap();
    let inside = unite(&bracket, &at_corner(0., 0., 6., [10., 40., 20.])).unwrap();
    let cases = [
        (&bracket, 40., 6., [20., 10.], 40., -1., 1.),
        (&step, 10., 10., [25., 0.], 30., -1., -1.),
        (&inside, 10., 6., [25., 10.], 30., 1., 1.),
    ];
    for (k, (body, x, level, [ex, ey], long, grows, sign)) in cases.into_iter().enumerate() {
        for lean in [8.0_f64, -8.0, 1.0] {
            let slope = lean.to_radians().tan();
            let neutral = Plane::new(Vec3::Z * level, Vec3::Z, Vec3::X).unwrap();
            let walls = flat_wall(body, x);
            let body = draft_faces(body, &walls, &neutral, Vec3::Z, lean.to_radians()).unwrap();
            let edge = at(&body, ex, ey, level);
            let before = volume(&body);
            for d in [1.0, 4.0_f64] {
                let name = format!("case {k} lean {lean} size {d}");
                let rounded =
                    blend_edges(&body, &[edge], d).unwrap_or_else(|e| panic!("{name}: {e}"));
                let more =
                    long * d * d * (1. - PI / 4.) + grows * slope * d.powi(3) * (5. / 6. - PI / 4.);
                same(sign * (volume(&rounded) - before), more);
                let cut =
                    chamfer_edges(&body, &[edge], d).unwrap_or_else(|e| panic!("{name}: {e}"));
                let more = long * d * d / 2. + grows * slope * d.powi(3) / 6.;
                same(sign * (volume(&cut) - before), more);
            }
        }
    }
}

/// The same where an arc meets a line: half a disc standing on a plate, and
/// on the side of a bar.
#[test]
fn an_arc_meets_a_line_round_a_corner_with_a_sharp_upright() {
    let arc = |to: Point3, centre: Point3| -> ProfileCurve {
        ProfileSide::Arc {
            to,
            centre,
            anticlockwise: true,
        }
        .into()
    };
    // What is left of half a disc of radius `r` over a line, moved in by `x`.
    let half = |r: f64, x: f64, side: f64| {
        let q = r - x;
        q * q * (PI / 2.0 - side * (x / q).asin()) - side * x * (q * q - x * x).sqrt()
    };
    let steps = 4000;
    let sum = |d: f64, f: &dyn Fn(f64) -> f64| -> f64 {
        // Simpson over the height.
        let h = d / f64::from(steps);
        (0..=steps)
            .map(|k| {
                let weight = match k {
                    0 => 1.0,
                    k if k == steps => 1.0,
                    k if k % 2 == 1 => 4.0,
                    _ => 2.0,
                };
                weight * f(h * f64::from(k))
            })
            .sum::<f64>()
            * h
            / 3.0
    };
    let dee = [arc(p(8.0, 15.0), p(20.0, 15.0)), line(32.0, 15.0)];
    let dee = Profile::with_curves(p(32.0, 15.0), Vec3::Z, &dee).unwrap();
    let base = block(&Frame::at(Point3::new(20.0, 15.0, -6.0)), 100.0, 90.0, 6.0).unwrap();
    let boss = unite(&base, &extrude(&dee, Vec3::Z * 12.0).unwrap()).unwrap();
    let tab = [
        line(40., 0.),
        line(40., 20.),
        line(26., 20.),
        arc(p(14., 20.), p(20., 20.)),
        line(0., 20.),
        line(0., 0.),
    ];
    let tab = Profile::with_curves(p(0.0, 0.0), Vec3::Z, &tab).unwrap();
    let bar = extrude(&tab, Vec3::Z * 12.0).unwrap();
    let foot: Vec<EdgeId> = (flat_at(&boss, 0.0).into_iter())
        .filter(|&e| {
            let ends = boss.edge_ends(e).unwrap().map(|v| boss.position(v));
            ends.iter().all(|q| (q.y - 15.0).abs() < 1e-9)
        })
        .collect();
    assert_eq!(foot.len(), 2);
    let rim = flat_at(&bar, 12.0);
    assert_eq!(rim.len(), 6);
    let bar_area = |x: f64| (40.0 - 2.0 * x) * (20.0 - 2.0 * x) + half(6.0, x, -1.0);
    for d in [0.5, 1.5, 2.5] {
        let more = sum(d, &|z| half(12.0, z - d, 1.0) - half(12.0, 0.0, 1.0));
        let filled = chamfer_edges(&boss, &foot, d).unwrap();
        assert!((volume(&filled) - volume(&boss) - more).abs() < 1e-7 * more);
        let less = sum(d, &|z| bar_area(0.0) - bar_area(d - z));
        let cut = chamfer_edges(&bar, &rim, d).unwrap();
        assert!((volume(&bar) - volume(&cut) - less).abs() < 1e-7 * less);
        // The quarter circle, by its angle, so that no slope is endless.
        let ball =
            |f: &dyn Fn(f64) -> f64| sum(PI / 2.0, &|a: f64| f(d * (1.0 - a.cos())) * d * a.cos());
        let more = ball(&|x| half(12.0, -x, 1.0) - half(12.0, 0.0, 1.0));
        let filled = blend_edges(&boss, &foot, d).unwrap();
        assert!((volume(&filled) - volume(&boss) - more).abs() < 1e-7 * more);
        let less = ball(&|x| bar_area(0.0) - bar_area(x));
        let cut = blend_edges(&bar, &rim, d).unwrap();
        assert!((volume(&bar) - volume(&cut) - less).abs() < 1e-7 * less);
    }
}

/// A hole in the way of the part of a round that is carried on past the
/// ends of its sides, though no side has it within reach.
#[test]
fn a_hole_beyond_an_inward_corner_is_in_the_way() {
    let tab = [
        line(40., 0.),
        line(40., 20.),
        line(26., 20.),
        ProfileSide::Arc {
            to: p(14., 20.),
            centre: p(20., 20.),
            anticlockwise: true,
        }
        .into(),
        line(0., 20.),
        line(0., 0.),
    ];
    let tab = Profile::with_curves(p(0.0, 0.0), Vec3::Z, &tab).unwrap();
    let bar = extrude(&tab, Vec3::Z * 12.0).unwrap();
    let rim = |body: &Body| -> Vec<EdgeId> {
        (flat_at(body, 12.0).into_iter())
            .filter(|&e| body.edge_ends(e).is_some())
            .collect()
    };
    let drilled = |x: f64, y: f64| {
        let drill = cylinder(&Frame::at(Point3::new(x, y, -1.0)), 0.1, 14.0).unwrap();
        subtract(&bar, &drill).unwrap()
    };
    // From the corner at (26, 20) the rounds take what is less than two in
    // from the line and from the arc both.
    let hit = drilled(24.5, 18.3);
    let refused = blend_edges(&hit, &rim(&hit), 2.0);
    assert!(refused.is_err(), "{:?}", refused.map(|b| b.census()));
    let missed = drilled(22.0, 16.0);
    let made = blend_edges(&missed, &rim(&missed), 2.0).unwrap();
    assert_eq!(check(&made), []);
}
