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
/// underside bare on the wall's plane. So the fill is made first, the
/// whole height of the L, and ends flat on the level face in an arc. The
/// level edge then begins at the end of that arc, the radius along from
/// the corner, and its round stops there in a flat step, the section of
/// the round, square to the edge. At the foot and at the top, either wall.
#[test]
fn a_fill_goes_before_a_round_that_turns_a_corner_of_a_wall_with_it() {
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
                // The fill, the round and the step.
                assert_eq!(done.faces().count(), 11, "{name}");
                let (section, _) = spandrel(r);
                let quarter = PI * r / 2.0;
                // The fill adds its section for the height of 3 and the
                // round takes its own from the end of the arc to the
                // outer wall, 2 - r.
                let volume = 36.0 + section * 3.0 - section * (2.0 - r);
                assert_valid(&name, &done, volume);
                // The fill covers a strip of each wall and widens both
                // level faces; the round takes a strip of the level face
                // and of the wall, and its section from the outer wall,
                // which the step gives back.
                let area = 72.0
                    + (quarter - 2.0 * r) * 3.0
                    + 2.0 * section
                    + (quarter - 2.0 * r) * (2.0 - r);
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
/// The fill ends in the plane of the other wall, cut aslant, so it is as
/// long as its edge at the wall and longer or shorter out from it: by its
/// centroid's distance from the wall over the tangent of the angle, taken
/// as a volume. The round is that of a corner of the angle, whose section
/// is `r^2 (cot(theta / 2) - (pi - theta) / 2)`, and stops in that section
/// the radius above the block, level with the top of the fill.
#[test]
fn a_fill_at_the_foot_of_a_boss_goes_before_the_round_of_its_corner() {
    for degrees in [45.0, 60.0, 75.0, 90.0, 105.0, 120.0_f64] {
        let theta = degrees.to_radians();
        let cot = theta.cos() / theta.sin();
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
            let volume = whole.volume + fill * (4.0 + centroid * cot) - round * (3.0 - r);
            assert_valid(&name, &done, volume);
            // The fill covers a strip of its wall and a wider one of the
            // block, both cut aslant with it, and its ends widen the walls
            // beside: one square, one aslant. The round takes a strip of
            // each of its walls and its section from the top of the boss,
            // which the step gives back.
            let area = whole.area - r * 4.0 - (r * 4.0 + r * r * cot / 2.0)
                + PI * r / 2.0 * 4.0
                + r * r * cot * (PI / 2.0 - 1.0)
                + fill
                + fill / theta.sin()
                + (3.0 - r) * ((PI - theta) * r - 2.0 * r * half);
            let found = mass_properties(&done).unwrap().area;
            assert!(
                (found - area).abs() < 1e-9 * area,
                "{name}: area {found} for {area}"
            );
        }
    }
}

/// A fill between two rounds, the foot of a boss's wall and both upright
/// edges at its ends, and a round between two fills, the rim of a pocket
/// along one wall and both upright edges inside it at the ends of that
/// wall. Every fill goes first and every round stops in a step at it.
#[test]
fn fills_go_before_the_rounds_at_both_ends_of_an_edge() {
    let body = boss_on_a_block(PI / 2.0);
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
        let (section, _) = spandrel(r);
        let strip = PI * r / 2.0 - 2.0 * r;
        assert_valid(
            &name,
            &done,
            whole.volume + section * 4.0 - 2.0 * section * (3.0 - r),
        );
        let area = whole.area + strip * 4.0 + 2.0 * section + 2.0 * strip * (3.0 - r);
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
        let (section, _) = spandrel(r);
        let strip = PI * r / 2.0 - 2.0 * r;
        let volume = whole.volume + 2.0 * section * 1.5 - section * (4.0 - 2.0 * r);
        assert_valid(&name, &done, volume);
        // Each fill widens the top by its section and covers as much of
        // the pocket's floor; each step is a section more.
        let area = whole.area + 2.0 * strip * 1.5 + strip * (4.0 - 2.0 * r) + 2.0 * section;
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
/// walls, and the rim along the other. The upright fill goes before the
/// round of the rim, and the fill of the floor goes with it, so the two
/// meet in the mitre they make when no round is asked for: what they share
/// is `r^3 (5/3 - pi/2)`. Made after, the fill of the floor would stop a
/// radius short of the corner.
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

        // The round of the rim stops in a step at the upright fill and
        // runs out at its other end in the plane of the wall there.
        let name = format!("two fills and a round, radius {r}");
        let done =
            blend_edges(&body, &[upright, floor, rim], r).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(done.faces().count(), 15, "{name}");
        assert_valid(&name, &done, fills - section * (3.0 - r));
        let area = fills_area + strip * (3.0 - r) + 2.0 * section;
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
/// there, and are made together though only one of them goes before a
/// round: that of the upright edge at its other end.
#[test]
fn fills_that_swing_round_a_corner_go_first_together() {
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
        let (section, _) = spandrel(r);
        let strip = PI * r / 2.0 - 2.0 * r;
        // The section turned a quarter about the edge: its first moment
        // about the edge is r^3 (5/6 - pi/4), and its arc's is
        // r^2 (pi/2 - 1); it covers a quarter disc of the block.
        let swing = PI / 2.0 * r * r * r * (5.0 / 6.0 - PI / 4.0);
        let volume = whole.volume + section * 7.0 + swing - section * (3.0 - r);
        assert_valid(&name, &done, volume);
        let area = whole.area + strip * 7.0 + PI / 2.0 * r * r * (PI / 2.0 - 1.0)
            - PI * r * r / 4.0
            + 2.0 * section
            + strip * (3.0 - r);
        let found = mass_properties(&done).unwrap().area;
        assert!(
            (found - area).abs() < 1e-9 * area,
            "{name}: area {found} for {area}"
        );
    }
}
