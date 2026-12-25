//! Rims rounded all the way round outlines that turn a long way at once,
//! or one way and then the other, and rounds with little room beside them.
//!
//! The round of a rim is swept along the outline: round an arc of the
//! outline it is part of a torus about the arc's axis, however far the arc
//! goes, a half turn or most of a whole one. Where the outline turns out
//! and then in, the tori lie on opposite sides of it and meet in the
//! section of the round at the seam.
//!
//! What the round takes from the solid follows from the outline alone: the
//! section the ball leaves, times the length of the path its centroid
//! travels. For an outline of length L that turns once round, a path a
//! distance c inside it is 2 pi c shorter.

use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, mass_properties, subtract, tessellate, unite,
    BlendError, FacetOptions, Profile, ProfileSide,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

fn p(x: f64, y: f64) -> Point3 {
    Point3::new(x, y, 0.0)
}

fn line(x: f64, y: f64) -> ProfileSide {
    ProfileSide::Line { to: p(x, y) }
}

fn arc(to: Point3, centre: Point3, anticlockwise: bool) -> ProfileSide {
    ProfileSide::Arc {
        to,
        centre,
        anticlockwise,
    }
}

/// The edges all of whose vertices are at height `z`.
fn rim(body: &Body, z: f64) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| match body.edge(e).ends {
            Some(ends) => ends.iter().all(|&v| (body.position(v).z - z).abs() < 1e-9),
            None => false,
        })
        .collect()
}

/// The area a round of radius `r` takes from a square edge, per length,
/// and how far its centroid is from either face.
fn spandrel(r: f64) -> (f64, f64) {
    let area = r * r * (1.0 - PI / 4.0);
    (area, r * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI))
}

/// What rounding one rim of a prism to `r` takes from its volume and adds
/// to its area, for an outline of the given length that turns once round.
fn rim_round(length: f64, r: f64) -> (f64, f64) {
    let (section, centroid) = spandrel(r);
    let volume = section * (length - 2.0 * PI * centroid);
    // The flat face loses a band inside the outline and the wall a band
    // along it; the round is a quarter circle swept along the path of its
    // own centroid.
    let band = r * length - PI * r * r;
    let round = 0.5 * PI * r * (length - 2.0 * PI * (r - 2.0 * r / PI));
    (volume, round - band - r * length)
}

fn assert_round(name: &str, before: &Body, after: &Body, rims: f64, length: f64, r: f64) {
    assert_eq!(check(after), [], "{name}");
    let (was, now) = (
        mass_properties(before).unwrap(),
        mass_properties(after).unwrap(),
    );
    let (volume, area) = rim_round(length, r);
    let (volume, area) = (was.volume - rims * volume, was.area + rims * area);
    assert!(
        (now.volume - volume).abs() <= 1e-9 * volume,
        "{name}: volume {} for {volume}",
        now.volume
    );
    assert!(
        (now.area - area).abs() <= 1e-9 * area,
        "{name}: area {} for {area}",
        now.area
    );
    let mesh = tessellate(after, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}: the facets do not close");
}

/// A prism over every point within `half` of the segment from (-`run`, 0)
/// to (`run`, 0): two straight sides joined by half circles.
fn obround(run: f64, half: f64, height: f64) -> Body {
    let sides = [
        line(run, -half),
        arc(p(run, half), p(run, 0.0), true),
        line(-run, half),
        arc(p(-run, -half), p(-run, 0.0), true),
    ];
    let profile = Profile::new(p(-run, -half), Vec3::Z, &sides).unwrap();
    extrude(&profile, Vec3::Z * height).unwrap()
}

#[test]
fn the_rims_of_an_obround() {
    let (run, half, height) = (10.0, 5.0, 6.0);
    let body = obround(run, half, height);
    let length = 4.0 * run + 2.0 * PI * half;
    for r in [0.5, 1.0, 2.0] {
        let top = blend_edges(&body, &rim(&body, height), r).unwrap();
        assert_round(&format!("top, radius {r}"), &body, &top, 1.0, length, r);
        assert_eq!(top.faces().count(), body.faces().count() + 4);
        let bottom = blend_edges(&body, &rim(&body, 0.0), r).unwrap();
        assert_round(
            &format!("bottom, radius {r}"),
            &body,
            &bottom,
            1.0,
            length,
            r,
        );
        let mut both = rim(&body, height);
        both.extend(rim(&body, 0.0));
        let both = blend_edges(&body, &both, r).unwrap();
        assert_round(&format!("both, radius {r}"), &body, &both, 2.0, length, r);
    }
}

#[test]
fn a_rim_that_goes_most_of_the_way_round_a_boss() {
    // A round head of radius 10 on a neck 6 wide with a round end, the
    // neck run into the head by arcs of radius 2 that turn the other way.
    // The head's own arc goes more than three quarters of the way round.
    let (head, neck, ease, end, height): (f64, f64, f64, f64, f64) = (10.0, 3.0, 2.0, 25.0, 5.0);
    let along = ((head + ease).powi(2) - (neck + ease).powi(2)).sqrt();
    let open = ((neck + ease) / (head + ease)).asin();
    let onto = |sign: f64| p(head * open.cos(), sign * head * open.sin());
    let sides = [
        line(end, -neck),
        arc(p(end, neck), p(end, 0.0), true),
        line(along, neck),
        arc(onto(1.0), p(along, neck + ease), false),
        arc(onto(-1.0), p(0.0, 0.0), true),
        arc(p(along, -neck), p(along, -neck - ease), false),
    ];
    let profile = Profile::new(p(along, -neck), Vec3::Z, &sides).unwrap();
    let body = extrude(&profile, Vec3::Z * height).unwrap();
    let length = PI * neck
        + 2.0 * (end - along)
        + 2.0 * ease * (0.5 * PI - open)
        + head * (2.0 * PI - 2.0 * open);
    for r in [0.5, 1.0] {
        let top = blend_edges(&body, &rim(&body, height), r).unwrap();
        assert_round(&format!("radius {r}"), &body, &top, 1.0, length, r);
    }
}

/// A block 10 tall whose plan has a lobe hanging from its south side: the
/// side dips into the lobe, runs half way round it, rises, and turns back
/// through a reverse arc onto a step. Thirteen pieces, each running on
/// tangent into the next.
fn lobed_frame() -> (Body, f64) {
    let sides = [
        line(30.0, 0.0),
        arc(p(35.0, -5.0), p(30.0, -5.0), false),
        arc(p(55.0, -5.0), p(45.0, -5.0), true),
        line(55.0, 0.0),
        arc(p(60.0, 5.0), p(60.0, 0.0), false),
        line(75.0, 5.0),
        arc(p(80.0, 10.0), p(75.0, 10.0), true),
        line(80.0, 35.0),
        arc(p(75.0, 40.0), p(75.0, 35.0), true),
        line(5.0, 40.0),
        arc(p(0.0, 35.0), p(5.0, 35.0), true),
        line(0.0, 5.0),
        arc(p(5.0, 0.0), p(5.0, 5.0), true),
    ];
    let profile = Profile::new(p(5.0, 0.0), Vec3::Z, &sides).unwrap();
    let body = extrude(&profile, Vec3::Z * 10.0).unwrap();
    (body, 170.0 + 25.0 * PI)
}

#[test]
fn a_rim_round_a_lobe_and_back_through_a_reverse_arc() {
    let (body, length) = lobed_frame();
    let area = 3125.0 + 62.5 * PI;
    let found = mass_properties(&body).unwrap().volume;
    assert!((found - 10.0 * area).abs() <= 1e-9 * found, "{found}");
    for r in [1.0, 2.0] {
        let top = blend_edges(&body, &rim(&body, 10.0), r).unwrap();
        assert_round(&format!("radius {r}"), &body, &top, 1.0, length, r);
        // Thirteen rounds, and nothing lost.
        assert_eq!(top.faces().count(), body.faces().count() + 13);
    }
}

/// A block 80 by 60 by 16 about the z axis with a pocket 50 by 30 in its
/// top down to `floor`, the pocket's corners rounded to `rho`.
fn pocketed(rho: f64, floor: f64) -> Body {
    let slab = |x: f64, y: f64, z: f64, z0: f64| {
        block(&Frame::at(Point3::new(0.0, 0.0, z0)), x, y, z).unwrap()
    };
    let tool = slab(50.0, 30.0, 20.0, floor);
    let uprights: Vec<EdgeId> = (tool.edges())
        .filter(|&e| {
            let [a, b] = tool.edge_ends(e).unwrap().map(|v| tool.position(v));
            (a.z - b.z).abs() > 1e-9
        })
        .collect();
    let tool = blend_edges(&tool, &uprights, rho).unwrap();
    subtract(&slab(80.0, 60.0, 16.0, 0.0), &tool).unwrap()
}

/// The rim of the pocket's floor.
fn floor_rim(body: &Body, floor: f64) -> Vec<EdgeId> {
    (rim(body, floor).into_iter())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            a.x.abs().max(b.x.abs()) < 39.0 && a.y.abs().max(b.y.abs()) < 29.0
        })
        .collect()
}

/// What rounding the rim of the pocket's floor to `r` adds to the solid:
/// the spandrel along the four straight runs, and once round the corners'
/// axes at its centroid's distance from them.
fn floor_round(rho: f64, r: f64) -> f64 {
    let (section, centroid) = spandrel(r);
    let straight = 2.0 * (50.0 - 2.0 * rho) + 2.0 * (30.0 - 2.0 * rho);
    section * (straight + 2.0 * PI * (rho - centroid))
}

#[test]
fn a_pocket_floor_thinner_than_the_round_is_wide() {
    // The floor under the pocket is thinner than twice the radius, and
    // the round is still no more than the fill along the floor's rim:
    // nothing comes out of the underside of the block.
    let (rho, r) = (8.0, 4.0);
    for floor in [9.0, 6.0, 3.0, 1.0] {
        let body = pocketed(rho, floor);
        let round = blend_edges(&body, &floor_rim(&body, floor), r).unwrap();
        assert_eq!(check(&round), [], "floor {floor}");
        let volume = mass_properties(&body).unwrap().volume + floor_round(rho, r);
        let found = mass_properties(&round).unwrap().volume;
        assert!(
            (found - volume).abs() <= 1e-9 * volume,
            "floor {floor}: volume {found} for {volume}"
        );
        assert_eq!(round.faces().count(), body.faces().count() + 8);
    }
}

#[test]
fn a_round_with_a_slot_close_behind_it_is_refused_not_filled() {
    // A slot cut up into the block from underneath comes close under the
    // floor's rim, part of the way along one side of the pocket. A round
    // there has less room behind it than its tool takes, and the tool
    // would fill the slot in. Either the round is made as it should be,
    // the slot left as it was, or it is refused.
    let (rho, r, floor) = (8.0, 4.0, 9.0);
    let slot = block(&Frame::at(Point3::new(8.0, -16.0, -1.0)), 4.0, 12.0, 6.0).unwrap();
    let body = subtract(&pocketed(rho, floor), &slot).unwrap();
    assert_eq!(check(&body), []);
    match blend_edges(&body, &floor_rim(&body, floor), r) {
        Ok(round) => {
            assert_eq!(check(&round), []);
            let volume = mass_properties(&body).unwrap().volume + floor_round(rho, r);
            let found = mass_properties(&round).unwrap().volume;
            assert!(
                (found - volume).abs() <= 1e-9 * volume,
                "volume {found} for {volume}"
            );
        }
        Err(BlendError::Unsupported(_, what)) => {
            assert_eq!(what, "a blend with too little room beside its edge");
        }
        Err(other) => panic!("{other}"),
    }
    // Clear of the slot the same round is made.
    let clear = block(&Frame::at(Point3::new(8.0, -27.0, -1.0)), 4.0, 2.0, 6.0).unwrap();
    let body = subtract(&pocketed(rho, floor), &clear).unwrap();
    let round = blend_edges(&body, &floor_rim(&body, floor), r).unwrap();
    let volume = mass_properties(&body).unwrap().volume + floor_round(rho, r);
    let found = mass_properties(&round).unwrap().volume;
    assert!(
        (found - volume).abs() <= 1e-9 * volume,
        "{found} for {volume}"
    );
}

#[test]
fn a_rim_beside_a_wall_closer_than_its_tool_is_wide() {
    // An obround boss stands in a round well, the gap between them
    // narrower than the tool that rounds the boss's rim would reach. The
    // round takes what it should from the boss and nothing from the well.
    let (run, half, r) = (10.0, 5.0, 2.0);
    for gap in [0.5, 1.5, 3.0, 6.0] {
        let slab = block(&Frame::at(Point3::new(0.0, 0.0, -10.0)), 80.0, 60.0, 30.0).unwrap();
        let well = cylinder(
            &Frame::at(Point3::new(0.0, 0.0, 0.0)),
            run + half + gap,
            30.0,
        );
        let around = subtract(&slab, &well.unwrap()).unwrap();
        // The boss goes down into the floor of the well.
        let mut boss = obround(run, half, 15.0);
        boss.transform(&Transform::translation(Vec3::new(0.0, 0.0, -5.0)));
        let body = unite(&around, &boss).unwrap();
        assert_eq!(check(&body), [], "gap {gap}");
        let top: Vec<EdgeId> = rim(&body, 10.0);
        assert_eq!(top.len(), 4, "gap {gap}");
        let round = blend_edges(&body, &top, r).unwrap();
        let length = 4.0 * run + 2.0 * PI * half;
        assert_round(&format!("gap {gap}"), &body, &round, 1.0, length, r);
    }
}
