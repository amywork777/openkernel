//! Blends at corners where convex and concave edges meet: the odd edge is
//! blended first, and the other two carry on round its blend on a torus.

use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, extrude, mass_properties, subtract, tessellate, unite, FacetOptions,
    Profile, ProfileSide,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// An L-shaped block: the square `[0, 4]²` less `[2, 4]²`, 3 tall.
fn ell() -> Body {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let sides = [
        (4.0, 0.0),
        (4.0, 2.0),
        (2.0, 2.0),
        (2.0, 4.0),
        (0.0, 4.0),
        (0.0, 0.0),
    ]
    .map(|(x, y)| ProfileSide::Line { to: p(x, y) });
    let profile = Profile::new(p(0.0, 0.0), Vec3::Z, &sides).unwrap();
    extrude(&profile, Vec3::Z * 3.0).unwrap()
}

/// The straight edges with an end at `corner` that lie in the plane
/// `axis = value` (`None` for any).
fn edges_at(body: &Body, corner: Point3, within: Option<(usize, f64)>) -> Vec<EdgeId> {
    let coord = |p: Point3, k: usize| [p.x, p.y, p.z][k];
    (body.edges())
        .filter(|&e| {
            let Some([a, b]) = body.edge(e).ends else {
                return false;
            };
            let (a, b) = (body.position(a), body.position(b));
            let touches = a.distance(corner) < 1e-9 || b.distance(corner) < 1e-9;
            let inside = within.map_or(true, |(k, v)| {
                (coord(a, k) - v).abs() < 1e-9 && (coord(b, k) - v).abs() < 1e-9
            });
            touches && inside
        })
        .collect()
}

/// The area a blend of radius `r` takes from a square edge, per length,
/// and how far its centroid is from either face.
fn spandrel(r: f64) -> (f64, f64) {
    let area = r * r * (1.0 - PI / 4.0);
    let quarter = PI * r * r / 4.0;
    let centroid = (r * r * r / 2.0 - quarter * (r - 4.0 * r / (3.0 * PI))) / area;
    (area, centroid)
}

fn assert_valid(name: &str, body: &Body, volume: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = mass_properties(body).unwrap().volume;
    assert!(
        (found - volume).abs() <= 1e-9 * volume.abs().max(1.0),
        "{name}: volume {found} not {volume}"
    );
    assert!(
        tessellate(body, &FacetOptions::default())
            .unwrap()
            .is_closed(),
        "{name}"
    );
}

/// The integral of a smooth function from `a` to `b`, by Gauss's rule of
/// five points on each of 256 parts.
fn integral(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let inner = (5.0 - 2.0 * (10.0_f64 / 7.0).sqrt()).sqrt() / 3.0;
    let outer = (5.0 + 2.0 * (10.0_f64 / 7.0).sqrt()).sqrt() / 3.0;
    let light = (322.0 - 13.0 * 70.0_f64.sqrt()) / 900.0;
    let heavy = (322.0 + 13.0 * 70.0_f64.sqrt()) / 900.0;
    let rule = [
        (0.0, 128.0 / 225.0),
        (inner, heavy),
        (-inner, heavy),
        (outer, light),
        (-outer, light),
    ];
    let parts = 256;
    let half = (b - a) / (2.0 * f64::from(parts));
    (0..parts)
        .map(|k| {
            let middle = a + half * (2.0 * f64::from(k) + 1.0);
            (rule.iter().map(|&(x, w)| w * f(middle + half * x))).sum::<f64>() * half
        })
        .sum()
}

/// A blend of radius `r` that has gone round an arc of the same radius,
/// the end of another blend, and comes at the arc's end to a wall the arc
/// runs smoothly into. It turns on about the arc's axis until the wall has
/// cut all of it off.
struct RunOut {
    /// What it takes, or adds, beyond the end of the arc.
    volume: f64,
    /// The area of its own surface there, part of a torus.
    blend: f64,
    /// What it covers of the face the arc lies in, and of the wall.
    level: f64,
    wall: f64,
}

/// The section of the blend at the distance `rho` from the arc's axis is
/// `r - sqrt(r^2 - (2 r - rho)^2)` deep, from `rho = r` to `2 r`, and the
/// wall, a plane `r` from the axis, cuts it off at the angle
/// `acos(r / rho)` past the end of the arc. With `rho = r (2 - cos t)`.
fn run_out(r: f64) -> RunOut {
    let rho = |t: f64| r * (2.0 - t.cos());
    let deep = |t: f64| r * (1.0 - t.sin());
    let turn = |t: f64| (r / rho(t)).acos();
    let quarter = PI / 2.0;
    RunOut {
        volume: integral(|t| deep(t) * rho(t) * turn(t) * r * t.sin(), 0.0, quarter),
        blend: integral(|t| r * rho(t) * turn(t), 0.0, quarter),
        // The integral of `rho acos(r / rho)` in `rho`, in closed form.
        level: r * r * (2.0 * PI / 3.0 - 3.0_f64.sqrt() / 2.0),
        // Along the wall the distance from the end of the arc is
        // `sqrt(rho^2 - r^2)`, and `sin t / sqrt((2 - cos t)^2 - 1)` is
        // `cos(t / 2) / sqrt(1 + sin^2(t / 2))`.
        wall: integral(
            |t| {
                let half = t / 2.0;
                deep(t) * rho(t) * half.cos() / (1.0 + half.sin().powi(2)).sqrt()
            },
            0.0,
            quarter,
        ),
    }
}

/// The surface of a blend of radius `r` that turns through `turn` about an
/// axis `2 r` from its ball's centre, and what it covers of the face the
/// arc lies in.
fn turned(r: f64, turn: f64) -> (f64, f64) {
    (turn * r * r * (PI - 1.0), turn * 1.5 * r * r)
}

#[test]
fn two_convex_edges_meet_a_concave_one() {
    let r = 0.5;
    let body = ell();
    let top = Point3::new(2.0, 2.0, 3.0);
    let chosen = edges_at(&body, top, None);
    assert_eq!(chosen.len(), 3);
    let rounded = blend_edges(&body, &chosen, r).unwrap();
    // The fill along the inner edge is taken off again under the rim,
    // except round the torus at the corner.
    let (area, centroid) = spandrel(r);
    assert_valid(
        "one corner",
        &rounded,
        36.0 - area * PI / 2.0 * (r + centroid),
    );
    // The L's 8 faces, the fillet, the two rounds and the torus.
    assert_eq!(rounded.faces().count(), 12);

    // Both ends of the inner edge.
    let mut both = chosen.clone();
    both.extend(edges_at(&body, Point3::new(2.0, 2.0, 0.0), Some((2, 0.0))));
    assert_eq!(both.len(), 5);
    let rounded = blend_edges(&body, &both, r).unwrap();
    // The fill is taken off along both rims now: `3 A` more.
    let torus = area * PI / 2.0 * (r + centroid);
    assert_valid("two corners", &rounded, 36.0 - 3.0 * area - 2.0 * torus);
}

#[test]
fn two_concave_edges_meet_a_convex_one() {
    let r = 0.5;
    let plate = block(&Frame::at(Vec3::new(1.0, 1.0, -1.0)), 8.0, 8.0, 1.0).unwrap();
    let boss = block(&Frame::at(Vec3::new(1.0, 1.0, 0.0)), 2.0, 2.0, 2.0).unwrap();
    let body = unite(&plate, &boss).unwrap();
    assert_valid("boss", &body, 72.0);
    let foot = Point3::new(2.0, 2.0, 0.0);
    let mut chosen = edges_at(&body, foot, Some((2, 0.0)));
    chosen.extend(
        edges_at(&body, foot, Some((0, 2.0)))
            .into_iter()
            .filter(|e| {
                let [a, b] = body.edge(*e).ends.unwrap();
                (body.position(a).y - 2.0).abs() < 1e-9 && (body.position(b).y - 2.0).abs() < 1e-9
            }),
    );
    chosen.sort();
    chosen.dedup();
    assert_eq!(chosen.len(), 3);
    let filled = blend_edges(&body, &chosen, r).unwrap();
    // The vertical round takes `2 A`; the fillets along the foot add `4 A`
    // less the `A` the round's foot leaves out, and the torus round it.
    let (area, centroid) = spandrel(r);
    let expected = 72.0 - 2.0 * area + 3.0 * area + area * PI / 2.0 * (r + centroid);
    assert_valid("boss corner", &filled, expected);
}

#[test]
fn reentrant_primary_accepts_larger_and_smaller_rim_radii() {
    let b = ell();
    let v = b
        .vertices()
        .find(|&v| b.position(v).distance(Point3::new(2., 2., 3.)) < 1e-9)
        .unwrap();
    let e = b
        .edges_at(v)
        .into_iter()
        .find(|&e| {
            b.edge_ends(e)
                .unwrap()
                .iter()
                .any(|&u| b.position(u).z < 1.)
        })
        .unwrap();
    for [first, side] in [[0.75, 0.3], [0.25, 0.55]] {
        let rounded = openkernel_model::blend_vertex(&b, v, e, [first, side]).unwrap();
        let (fill, _) = spandrel(first);
        let (area, centroid) = spandrel(side);
        let path = 2. * (2. - first) + PI / 2. * (first + centroid);
        assert_valid(
            "unequal mixed corner",
            &rounded,
            36. + 3. * fill - area * path,
        );
    }
}

/// The upright edge inside the L is concave and the foot of either wall
/// beside it is convex, and the two turn a corner of that wall. A fill
/// rolled up the one and a round along the other, each as if alone, would
/// leave the fill standing out over what the round has cut, with its
/// underside bare on the wall's plane. Of the three edges at the corner the
/// fill's is the odd one, so the fill is made first, the whole height of
/// the L, and ends flat on the level face in an arc. The level edge then
/// begins at the end of that arc, and its round goes on round the arc, a
/// quarter turn about the fill's axis, and past its end, where the other
/// level edge carries on sharp, until the other wall has cut it off. At the
/// foot and at the top, either wall.
#[test]
fn a_round_goes_round_the_fill_made_before_it_and_out_through_the_wall() {
    let body = ell();
    for z in [0.0, 3.0] {
        let inside = Point3::new(2.0, 2.0, z);
        let upright: Vec<EdgeId> = edges_at(&body, inside, Some((0, 2.0)))
            .into_iter()
            .filter(|e| edges_at(&body, inside, Some((1, 2.0))).contains(e))
            .collect();
        assert_eq!(upright.len(), 1);
        let level = edges_at(&body, inside, Some((2, z)));
        assert_eq!(level.len(), 2);
        for level in level {
            for r in [0.25, 0.6] {
                let name = format!("level {z}, radius {r}");
                assert!(blend_edges(&body, &upright, r).is_ok());
                assert!(blend_edges(&body, &[level], r).is_ok());
                let done = blend_edges(&body, &[upright[0], level], r)
                    .unwrap_or_else(|e| panic!("{name}: {e}"));
                // The fill, the round and the torus between them: no step.
                assert_eq!(done.faces().count(), 11, "{name}");
                let (section, centroid) = spandrel(r);
                let quarter = PI / 2.0;
                let out = run_out(r);
                let (torus, under) = turned(r, quarter);
                // The fill adds its section for the height of 3. The round
                // takes its own from the end of the arc to the outer wall,
                // 2 - r, then turned a quarter about the fill's axis, and
                // what it takes beyond.
                let volume = 36.0 + section * 3.0
                    - section * (2.0 - r)
                    - section * quarter * (r + centroid)
                    - out.volume;
                assert_valid(&name, &done, volume);
                // The fill covers a strip of each wall, its own height less
                // the radius the torus has of it, and widens both level
                // faces. The round takes a strip of the level face and of
                // its wall and its section from the outer wall; round the
                // arc and beyond it the level face loses what lies under
                // the torus, and the other wall what the round came out
                // through.
                let area = 72.0 - 2.0 * 3.0 * r + quarter * r * (3.0 - r) + 2.0 * section
                    - 2.0 * r * (2.0 - r)
                    + quarter * r * (2.0 - r)
                    - section
                    + torus
                    - under
                    + out.blend
                    - out.level
                    - out.wall;
                let found = mass_properties(&done).unwrap().area;
                assert!(
                    (found - area).abs() < 1e-9 * area,
                    "{name}: area {found} for {area}"
                );
            }
        }
    }
}

/// The straight edge of `body` whose middle is at a point.
fn edge_at(body: &Body, x: f64, y: f64, z: f64) -> EdgeId {
    let found: Vec<_> = (body.edges())
        .filter(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                let [a, b] = ends.map(|v| body.position(v));
                a.lerp(b, 0.5).distance(Point3::new(x, y, z)) < 1e-9
            })
        })
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

/// A block 22 x 19 x 15 with a slot cut down through it, from the side
/// y = 19 back as far as y = 9. One wall of the slot stands at x = 5. The
/// other leans: it is at x = 16 at the foot and `lean` further on at the top.
fn slot_with_a_leaning_wall(lean: f64) -> Body {
    let base = block(&Frame::at(Vec3::new(11.0, 9.5, 0.0)), 22.0, 19.0, 15.0).unwrap();
    let wall = |z: f64| 16.0 + lean * z / 15.0;
    let p = |x: f64, z: f64| Point3::new(x, 9.0, z);
    let sides = [
        (5.0, 20.0),
        (wall(20.0), 20.0),
        (wall(-5.0), -5.0),
        (5.0, -5.0),
    ]
    .map(|(x, z)| ProfileSide::Line { to: p(x, z) });
    let profile = Profile::new(p(5.0, -5.0), Vec3::Y, &sides).unwrap();
    subtract(&base, &extrude(&profile, Vec3::Y * 12.0).unwrap()).unwrap()
}

/// The round along the top of the slot's back wall runs from the upright
/// wall to the leaning one. With the upright edge at its first end chosen
/// too, that edge's fill is made first and the round goes round the arc it
/// left, so that the round is the last edge of a run and no longer an edge
/// on its own. How it ends at the leaning wall has nothing to do with that.
///
/// So the fill and the turn round it change the volume by what they do
/// where every wall is square: the fill adds its section for the height of
/// 15; the round begins `r` further on, turns a quarter about the fill's
/// axis and runs out through the upright wall. And the round along the top
/// of the leaning wall, which meets the other round the sharp edge between
/// the two walls, takes the same and leaves one face more whether the
/// other is a lone edge or a run. A run that stopped square at the corner,
/// as it would at the end of a wall that stands square to it, would leave
/// the lone edge's round cut off in the plane the two were to meet in, and
/// stand short of the leaning wall, or cut into it, where it ends alone.
#[test]
fn a_run_ends_at_a_leaning_wall_as_a_lone_edge_does() {
    for lean in [-2.0, -1.0, 0.0, 1.0, 2.0] {
        let body = slot_with_a_leaning_wall(lean);
        let whole = mass_properties(&body).unwrap().volume;
        let slot = 10.0 * 15.0 * (11.0 + lean / 2.0);
        assert!((whole - (22.0 * 19.0 * 15.0 - slot)).abs() < 1e-9 * whole);
        let back = edge_at(&body, (21.0 + lean) / 2.0, 9.0, 15.0);
        let leaning = edge_at(&body, 16.0 + lean, 14.0, 15.0);
        let upright = edge_at(&body, 5.0, 9.0, 7.5);
        for r in [0.4, 0.75] {
            let name = format!("lean {lean}, radius {r}");
            let made = |edges: &[EdgeId]| {
                let done = blend_edges(&body, edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
                let mass = mass_properties(&done).unwrap();
                (done, mass.volume, mass.area)
            };
            let (alone, alone_volume, alone_area) = made(&[back]);
            let (pair, pair_volume, pair_area) = made(&[leaning, back]);
            let (run, run_volume, run_area) = made(&[back, upright]);
            let (all, _, all_area) = made(&[leaning, back, upright]);
            let (section, centroid) = spandrel(r);
            let turn = section * (PI / 2.0) * (r + centroid) + run_out(r).volume;
            assert_valid(
                &format!("{name}, the run"),
                &run,
                alone_volume + section * 15.0 + section * r - turn,
            );
            assert_eq!(run.faces().count(), alone.faces().count() + 2, "{name}");
            assert_valid(
                &format!("{name}, the run and the leaning wall's round"),
                &all,
                run_volume + pair_volume - alone_volume,
            );
            let area = run_area + pair_area - alone_area;
            assert!(
                (all_area - area).abs() < 1e-9 * area,
                "{name}: area {all_area} for {area}"
            );
            assert_eq!(
                all.faces().count() + alone.faces().count(),
                run.faces().count() + pair.faces().count(),
                "{name}"
            );
        }
    }
}

/// A boss 3 tall on a block 10 x 8 x 2. One wall of the boss stands on the
/// line y = 2 from x = 3 to x = 7, and the wall that meets it at x = 3
/// makes the angle `theta` with it inside the boss; its other corners are
/// at (7, 5) and on the line y = 5.
fn boss_on_a_block(theta: f64) -> Body {
    let base = block(&Frame::at(Vec3::new(5.0, 4.0, 0.0)), 10.0, 8.0, 2.0).unwrap();
    let p = |x: f64, y: f64| Point3::new(x, y, 2.0);
    let lean = 3.0 * theta.cos() / theta.sin();
    let sides = [(7.0, 2.0), (7.0, 5.0), (3.0 + lean, 5.0), (3.0, 2.0)]
        .map(|(x, y)| ProfileSide::Line { to: p(x, y) });
    let profile = Profile::new(p(3.0, 2.0), Vec3::Z, &sides).unwrap();
    unite(&base, &extrude(&profile, Vec3::Z * 3.0).unwrap()).unwrap()
}

/// The fill at the foot of one wall of a boss and the round of the upright
/// edge at its end, where the walls meet at any angle.
///
/// Of the three edges at the corner the upright one is the odd one, so its
/// round is made first, the whole height of the boss: that of a corner of
/// the angle, whose section is `r^2 (cot(theta / 2) - (pi - theta) / 2)`.
/// It leaves an arc on the block, which the foot of the wall now runs
/// into `r cot(theta / 2)` short of the corner. The fill goes along what
/// is left of its edge, on round the arc through `pi - theta` about the
/// round's axis, and past its end until it has sunk into the other wall.
/// At its far end it stops in the plane of the wall there.
#[test]
fn a_fill_goes_round_the_round_made_before_it_and_into_the_wall() {
    for degrees in [45.0, 60.0, 75.0, 90.0, 105.0, 120.0_f64] {
        let theta = degrees.to_radians();
        let body = boss_on_a_block(theta);
        let whole = mass_properties(&body).unwrap();
        let foot = edge_at(&body, 5.0, 2.0, 2.0);
        let upright = edge_at(&body, 3.0, 2.0, 3.5);
        for r in [0.3, 0.6] {
            let name = format!("corner of {degrees} degrees, radius {r}");
            let done =
                blend_edges(&body, &[foot, upright], r).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(done.faces().count(), 14, "{name}");
            let (fill, centroid) = spandrel(r);
            let half = 1.0 / (theta / 2.0).tan();
            let round = r * r * (half - (PI - theta) / 2.0);
            let turn = PI - theta;
            let straight = 4.0 - r * half;
            let out = run_out(r);
            let (torus, under) = turned(r, turn);
            let volume = whole.volume - round * 3.0
                + fill * straight
                + fill * turn * (r + centroid)
                + out.volume;
            assert_valid(&name, &done, volume);
            // The round takes a strip of each of its walls and its section
            // from the top of the boss, and bares as much of the block. The
            // fill covers a strip of its wall and of the block and its
            // section widens the wall at its far end; round the arc and
            // beyond it the block loses what lies under the torus, and the
            // other wall what the fill sank into. The torus has the lowest
            // radius of the round's height.
            let area = whole.area - 2.0 * 3.0 * r * half + turn * r * (3.0 - r)
                - 2.0 * r * straight
                + PI / 2.0 * r * straight
                + fill
                + torus
                - under
                + out.blend
                - out.level
                - out.wall;
            let found = mass_properties(&done).unwrap().area;
            assert!(
                (found - area).abs() < 1e-9 * area,
                "{name}: area {found} for {area}"
            );
        }
    }
}

/// Two edges that go first take the third edge of a corner all alike
/// with them.
///
/// A boss with the two upright edges at the ends of one wall rounded, the
/// foot of the wall beyond each filled, and the top of the wall between
/// them and of one of the walls beyond rounded. Each upright edge is the
/// odd one at its foot and goes first. The top of the wall between meets
/// one of them where the third edge is left sharp, and so goes with it;
/// at the other corner of that wall's top it and the upright edge there
/// then both go first, and the third edge of that corner, all three of
/// which are chosen, would be left to a pass in which it has no arc to go
/// round. It goes first as well, and the three meet in a ball.
#[test]
fn two_edges_that_go_first_take_the_third_at_a_corner_all_alike() {
    let body = boss_on_a_block(PI / 2.0);
    let whole = mass_properties(&body).unwrap();
    let chosen = [
        edge_at(&body, 3.0, 2.0, 3.5),
        edge_at(&body, 7.0, 2.0, 3.5),
        edge_at(&body, 3.0, 3.5, 2.0),
        edge_at(&body, 7.0, 3.5, 2.0),
        edge_at(&body, 5.0, 2.0, 5.0),
        edge_at(&body, 3.0, 3.5, 5.0),
    ];
    for r in [0.3, 0.6] {
        let name = format!("radius {r}");
        let done = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (section, centroid) = spandrel(r);
        let cube = r.powi(3);
        // Four rounds 13 long together. Where three meet in a ball they
        // take `2 - 7 pi / 12` of the radius cubed less than their
        // lengths, and where two cross with the third edge left sharp,
        // what the two have in common.
        let rounds =
            section * 13.0 - cube * (2.0 - 7.0 * PI / 12.0) - cube * (5.0 / 3.0 - PI / 2.0);
        // Each fill: what is left of its edge, a quarter turn round the
        // arc the round left, and on into the wall.
        let out = run_out(r);
        let straight = 3.0 - r;
        let fill = section * straight + section * PI / 2.0 * (r + centroid) + out.volume;
        assert_valid(&name, &done, whole.volume - rounds + 2.0 * fill);
        // A round takes a strip of each face beside it and puts a quarter
        // cylinder in their place; at the ball, and where two cross, the
        // faces keep `r^2` of that and `(3 - pi) r^2` is gained in all.
        // One round takes its section from the wall it comes out through
        // and two bare theirs on the block. The fills are as at one
        // corner alone.
        let (torus, under) = turned(r, PI / 2.0);
        let each = -2.0 * r * straight + PI / 2.0 * r * straight + section + torus - under
            + out.blend
            - out.level
            - out.wall
            - PI / 2.0 * r * r;
        let area = whole.area - (2.0 - PI / 2.0) * 13.0 * r
            + section
            + 2.0 * (3.0 - PI) * r * r
            + 2.0 * each;
        let found = mass_properties(&done).unwrap().area;
        assert!(
            (found - area).abs() < 1e-9 * area,
            "{name}: area {found} for {area}"
        );
    }
}

/// A fill between two rounds, the foot of a boss's wall and both upright
/// edges at its ends, and a round between two fills, the rim of a pocket
/// along one wall and both upright edges inside it at the ends of that
/// wall. The upright edges are the odd ones and go first; the edge between
/// goes round the arc each leaves and out into the wall beyond it.
#[test]
fn the_odd_edges_go_first_at_both_ends_of_an_edge() {
    let quarter = PI / 2.0;
    let body = boss_on_a_block(quarter);
    let whole = mass_properties(&body).unwrap();
    let chosen = [
        edge_at(&body, 5.0, 2.0, 2.0),
        edge_at(&body, 3.0, 2.0, 3.5),
        edge_at(&body, 7.0, 2.0, 3.5),
    ];
    for r in [0.3, 0.7] {
        let name = format!("boss, radius {r}");
        let done = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(done.faces().count(), 16, "{name}");
        let (section, centroid) = spandrel(r);
        let out = run_out(r);
        let (torus, under) = turned(r, quarter);
        let ends = section * quarter * (r + centroid) + out.volume;
        assert_valid(
            &name,
            &done,
            whole.volume - 2.0 * section * 3.0 + section * (4.0 - 2.0 * r) + 2.0 * ends,
        );
        // Each round takes a strip of both its walls and is as tall as
        // its edge less the radius the torus has of it; the fill covers a
        // strip of its wall and of the block.
        let area = whole.area
            + 2.0 * (quarter * r * (3.0 - r) - 2.0 * 3.0 * r)
            + (quarter * r - 2.0 * r) * (4.0 - 2.0 * r)
            + 2.0 * (torus - under + out.blend - out.level - out.wall);
        let found = mass_properties(&done).unwrap().area;
        assert!(
            (found - area).abs() < 1e-9 * area,
            "{name}: area {found} for {area}"
        );
    }
    let body = pocket();
    let whole = mass_properties(&body).unwrap();
    let chosen = [
        edge_at(&body, 5.0, 2.0, 4.0),
        edge_at(&body, 3.0, 2.0, 3.25),
        edge_at(&body, 7.0, 2.0, 3.25),
    ];
    for r in [0.3, 0.7] {
        let name = format!("pocket, radius {r}");
        let done = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(done.faces().count(), 16, "{name}");
        let (section, centroid) = spandrel(r);
        let out = run_out(r);
        let (torus, under) = turned(r, quarter);
        let ends = section * quarter * (r + centroid) + out.volume;
        let volume = whole.volume + 2.0 * section * 1.5 - section * (4.0 - 2.0 * r) - 2.0 * ends;
        assert_valid(&name, &done, volume);
        // Each fill covers a strip of both its walls and is as tall as its
        // edge less the radius the torus has of it; its section widens the
        // top of the block and covers as much of the pocket's floor.
        let area = whole.area
            + 2.0 * (quarter * r * (1.5 - r) - 2.0 * 1.5 * r)
            + (quarter * r - 2.0 * r) * (4.0 - 2.0 * r)
            + 2.0 * (torus - under + out.blend - out.level - out.wall);
        let found = mass_properties(&done).unwrap().area;
        assert!(
            (found - area).abs() < 1e-9 * area,
            "{name}: area {found} for {area}"
        );
    }
}

/// A pocket 4 x 3 and 1.5 deep in the top of a block 10 x 8 x 4.
fn pocket() -> Body {
    let base = block(&Frame::at(Vec3::new(5.0, 4.0, 0.0)), 10.0, 8.0, 4.0).unwrap();
    let cut = block(&Frame::at(Vec3::new(5.0, 3.5, 2.5)), 4.0, 3.0, 3.0).unwrap();
    subtract(&base, &cut).unwrap()
}

/// Two fills that meet where a third edge is left sharp are made together,
/// though only one of them goes before a round.
///
/// In a pocket: an upright edge, the edge of the floor along one of its
/// walls, and the rim along the other. The upright edge is the odd one at
/// the rim and its fill goes before the round there, and the fill of the
/// floor goes with it, so the two meet in the mitre they make when no
/// round is asked for: what they share is `r^3 (5/3 - pi/2)`. Made after,
/// the fill of the floor would stop a radius short of the corner.
#[test]
fn a_fill_goes_first_with_the_fill_it_meets() {
    let body = pocket();
    let whole = mass_properties(&body).unwrap();
    let upright = edge_at(&body, 3.0, 2.0, 3.25);
    let floor = edge_at(&body, 5.0, 2.0, 2.5);
    let rim = edge_at(&body, 3.0, 3.5, 4.0);
    let other_rim = edge_at(&body, 5.0, 2.0, 4.0);
    for r in [0.3, 0.7] {
        let (section, _) = spandrel(r);
        let strip = PI * r / 2.0 - 2.0 * r;
        let shared = r * r * r * (5.0 / 3.0 - PI / 2.0);
        let fills = whole.volume + section * 5.5 - shared;
        let fills_area = whole.area + strip * 5.5 + r * r * (3.0 - PI);

        let name = format!("two fills, radius {r}");
        let two =
            blend_edges(&body, &[upright, floor], r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(two.faces().count(), 13, "{name}");
        assert_valid(&name, &two, fills);
        let found = mass_properties(&two).unwrap().area;
        assert!(
            (found - fills_area).abs() < 1e-9 * fills_area,
            "{name}: area {found} for {fills_area}"
        );

        // The round of the rim goes round the upright fill's arc and out
        // through the wall beyond it, and stops at its other end in the
        // plane of the wall there, which its section widens. The torus has
        // the top radius of the fill's height.
        let name = format!("two fills and a round, radius {r}");
        let done =
            blend_edges(&body, &[upright, floor, rim], r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(done.faces().count(), 15, "{name}");
        let (_, centroid) = spandrel(r);
        let out = run_out(r);
        let (torus, under) = turned(r, PI / 2.0);
        let round = section * (3.0 - r) + section * PI / 2.0 * (r + centroid) + out.volume;
        assert_valid(&name, &done, fills - round);
        let area = fills_area + strip * (3.0 - r) + section - PI / 2.0 * r * r + torus - under
            + out.blend
            - out.level
            - out.wall;
        let found = mass_properties(&done).unwrap().area;
        assert!(
            (found - area).abs() < 1e-9 * area,
            "{name}: area {found} for {area}"
        );

        // At a corner whose three edges are all chosen the upright fill is
        // the odd edge and goes first. The fill of the floor adds what it
        // adds to the upright fill alone.
        let name = format!("two fills and both rims, radius {r}");
        let without = blend_edges(&body, &[upright, rim, other_rim], r)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let with = blend_edges(&body, &[upright, floor, rim, other_rim], r)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let alone = blend_edges(&body, &[upright], r).unwrap();
        let [without, with, alone, two] =
            [&without, &with, &alone, &two].map(|b| mass_properties(b).unwrap());
        assert_eq!(
            check(&blend_edges(&body, &[upright, floor, rim, other_rim], r).unwrap()),
            []
        );
        assert!(
            ((with.volume - without.volume) - (two.volume - alone.volume)).abs()
                < 1e-9 * whole.volume,
            "{name}: volume {} more, not {}",
            with.volume - without.volume,
            two.volume - alone.volume
        );
        assert!(
            ((with.area - without.area) - (two.area - alone.area)).abs() < 1e-9 * whole.area,
            "{name}: area {} more, not {}",
            with.area - without.area,
            two.area - alone.area
        );
    }
}

/// The fills at the feet of two walls of a boss swing round the corner
/// between them, a quarter turn of their section about the upright edge
/// there. At the other end of one of them the upright edge is rounded too:
/// it is the odd edge there and goes first, and the fill goes round the
/// arc it leaves and into the wall beyond.
#[test]
fn fills_that_swing_round_a_corner_and_go_round_a_round() {
    let body = boss_on_a_block(PI / 2.0);
    let whole = mass_properties(&body).unwrap();
    let chosen = [
        edge_at(&body, 5.0, 2.0, 2.0),
        edge_at(&body, 3.0, 3.5, 2.0),
        edge_at(&body, 7.0, 2.0, 3.5),
    ];
    for r in [0.3, 0.7] {
        let name = format!("radius {r}");
        let done = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(done.faces().count(), 16, "{name}");
        let (section, centroid) = spandrel(r);
        let strip = PI * r / 2.0 - 2.0 * r;
        let quarter = PI / 2.0;
        let out = run_out(r);
        let (torus, under) = turned(r, quarter);
        // The section turned a quarter about the edge: its first moment
        // about the edge is r^3 (5/6 - pi/4), and its arc's is
        // r^2 (pi/2 - 1); it covers a quarter disc of the block.
        let swing = quarter * r * r * r * (5.0 / 6.0 - PI / 4.0);
        let volume = whole.volume - section * 3.0
            + section * (7.0 - r)
            + swing
            + section * quarter * (r + centroid)
            + out.volume;
        assert_valid(&name, &done, volume);
        // The round is as tall as its edge less the radius the torus has
        // of it. One fill is the radius short of its edge and the other
        // whole, and that one's section widens the wall at its far end.
        let area = whole.area + quarter * r * (3.0 - r) - 2.0 * 3.0 * r
            + strip * (7.0 - r)
            + section
            + quarter * r * r * (quarter - 1.0)
            - PI * r * r / 4.0
            + torus
            - under
            + out.blend
            - out.level
            - out.wall;
        let found = mass_properties(&done).unwrap().area;
        assert!(
            (found - area).abs() < 1e-9 * area,
            "{name}: area {found} for {area}"
        );
    }
}
