//! Every edge of an upright prism rounded, where its outline turns in as
//! well as out.
//!
//! At a corner of the outline that turns in, the upright edge is concave
//! and the two edges of the top that meet it are convex. The upright edge
//! is filled first, and the round of the top then runs along one edge,
//! round the fill on a torus and along the other: one run of three. At
//! its far ends it comes to corners of the outline that turn out, where
//! three rounds meet in a ball, and stops there as a lone edge does.
//!
//! The edge that goes first may itself come to a corner whose three edges
//! are all alike, as the upright edges of a boss do at its top and those
//! of a pocket at its floor. It leaves an arc there too, and the other two
//! go round it: a round as tight as the corner, which is the ball.

use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, extrude, mass_properties, subtract, tessellate, unite, BlendError,
    FacetOptions, Profile, ProfileSide,
};
use openkernel_topo::{check, compare, Body};
use std::f64::consts::PI;

/// The prism on an outline given anticlockwise, `height` tall.
fn prism(outline: &[(f64, f64)], height: f64) -> Body {
    let p = |&(x, y): &(f64, f64)| Point3::new(x, y, 0.0);
    let sides: Vec<_> = (outline[1..].iter())
        .chain([&outline[0]])
        .map(|corner| ProfileSide::Line { to: p(corner) })
        .collect();
    let profile = Profile::new(p(&outline[0]), Vec3::Z, &sides).unwrap();
    extrude(&profile, Vec3::Z * height).unwrap()
}

/// The area and perimeter of an outline, and how many of its corners turn
/// out and how many in.
fn measure(outline: &[(f64, f64)]) -> (f64, f64, usize, usize) {
    let count = outline.len();
    let (mut area, mut around, mut out, mut inward) = (0.0, 0.0, 0, 0);
    for i in 0..count {
        let (a, b, c) = (
            outline[i],
            outline[(i + 1) % count],
            outline[(i + 2) % count],
        );
        area += 0.5 * (a.0 * b.1 - b.0 * a.1);
        around += (b.0 - a.0).hypot(b.1 - a.1);
        let turn = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if turn > 0.0 {
            out += 1;
        } else {
            inward += 1;
        }
    }
    (area, around, out, inward)
}

/// The volume of a prism with square corners, every edge rounded.
///
/// With `q = 1 - π/4`, a round takes `q r²` from each unit of a convex
/// edge and a fill adds as much to a concave one. Every level edge is
/// plain for its length less `r` at each end, where it gives way to a
/// ball or sets off round a fill; every upright convex edge for the
/// height less `2 r`. Each ball takes `(1 - π/6) r³`. The fill runs the
/// whole height, and round it at top and bottom the round's section, whose
/// centroid is `r + (5/6 - π/4) r / q` from the fill's axis, turns
/// through a right angle: `(π/2)(11/6 - π/2) r³`.
fn rounded(outline: &[(f64, f64)], height: f64, r: f64) -> f64 {
    let (area, around, out, inward) = measure(outline);
    let (out, inward) = (out as f64, inward as f64);
    let q = 1.0 - PI / 4.0;
    let level = 2.0 * (around - 2.0 * r * (out + inward));
    area * height
        - q * r * r * (level + out * (height - 2.0 * r))
        - 2.0 * out * (1.0 - PI / 6.0) * r.powi(3)
        + inward * q * r * r * height
        - inward * PI * (11.0 / 6.0 - PI / 2.0) * r.powi(3)
}

const ELL: &[(f64, f64)] = &[
    (0.0, 0.0),
    (4.0, 0.0),
    (4.0, 2.0),
    (2.0, 2.0),
    (2.0, 4.0),
    (0.0, 4.0),
];
const TEE: &[(f64, f64)] = &[
    (0.0, 0.0),
    (7.0, 0.0),
    (7.0, 2.0),
    (4.5, 2.0),
    (4.5, 6.0),
    (2.5, 6.0),
    (2.5, 2.0),
    (0.0, 2.0),
];
const YOU: &[(f64, f64)] = &[
    (0.0, 0.0),
    (7.0, 0.0),
    (7.0, 5.0),
    (5.0, 5.0),
    (5.0, 2.0),
    (2.0, 2.0),
    (2.0, 5.0),
    (0.0, 5.0),
];
const ZED: &[(f64, f64)] = &[
    (0.0, 0.0),
    (4.0, 0.0),
    (4.0, 3.0),
    (7.0, 3.0),
    (7.0, 5.0),
    (2.0, 5.0),
    (2.0, 2.0),
    (0.0, 2.0),
];
const CROSS: &[(f64, f64)] = &[
    (2.0, 0.0),
    (4.0, 0.0),
    (4.0, 2.0),
    (6.0, 2.0),
    (6.0, 4.0),
    (4.0, 4.0),
    (4.0, 6.0),
    (2.0, 6.0),
    (2.0, 4.0),
    (0.0, 4.0),
    (0.0, 2.0),
    (2.0, 2.0),
];
const STAIR: &[(f64, f64)] = &[
    (0.0, 0.0),
    (6.0, 0.0),
    (6.0, 2.0),
    (4.0, 2.0),
    (4.0, 4.0),
    (2.0, 4.0),
    (2.0, 6.0),
    (0.0, 6.0),
];

fn every_edge(outline: &[(f64, f64)], height: f64, radii: &[f64]) {
    let body = prism(outline, height);
    assert_eq!(check(&body), []);
    let (_, _, out, inward) = measure(outline);
    let saved = body.clone();
    for &r in radii {
        let all: Vec<_> = body.edges().collect();
        let round = blend_edges(&body, &all, r).unwrap_or_else(|e| panic!("radius {r}: {e:?}"));
        compare(&body, &saved).unwrap();
        assert_eq!(check(&round), []);
        assert_eq!(
            round.regions().filter(|&x| round.region(x).solid).count(),
            1
        );
        // The outline's sides, top and bottom; a round or a fill for each
        // edge; a ball at each end of an upright convex edge, and a part
        // of a torus at each end of a concave one.
        let sides = out + inward;
        assert_eq!(round.faces().count(), sides + 2 + 3 * sides + 2 * sides);
        let expected = rounded(outline, height, r);
        let volume = mass_properties(&round).unwrap().volume;
        assert!(
            (volume - expected).abs() < 1e-9 * expected,
            "radius {r}: {volume} for {expected}"
        );
        assert!(tessellate(&round, &FacetOptions::new(r * 0.05, 0.1))
            .unwrap()
            .is_closed());
    }
}

#[test]
fn every_edge_of_an_ell() {
    every_edge(ELL, 3.0, &[0.2, 0.5, 0.9]);
}

#[test]
fn every_edge_of_a_tee() {
    every_edge(TEE, 3.0, &[0.2, 0.5, 0.9]);
}

#[test]
fn every_edge_of_a_channel() {
    every_edge(YOU, 2.5, &[0.2, 0.5, 0.9]);
}

#[test]
fn every_edge_of_a_zed() {
    every_edge(ZED, 3.0, &[0.2, 0.5, 0.9]);
}

#[test]
fn every_edge_of_a_cross() {
    every_edge(CROSS, 3.0, &[0.2, 0.5, 0.9]);
}

#[test]
fn every_edge_of_a_stair() {
    every_edge(STAIR, 4.0, &[0.2, 0.5, 0.9]);
}

/// What rounding every edge of a block takes from it: `q r²` from each
/// unit of its twelve edges, each plain for its length less `2 r`, and
/// `(1 - π/6) r³` at each of its eight corners.
fn off_a_block([a, b, c]: [f64; 3], r: f64) -> f64 {
    let q = 1.0 - PI / 4.0;
    q * r * r * (4.0 * (a + b + c) - 24.0 * r) + 8.0 * (1.0 - PI / 6.0) * r.powi(3)
}

/// `(π/2)(11/6 - π/2)`: what a round or a fill of radius 1 sweeps
/// through a right angle about the axis of a fill or a round it goes
/// round, as in [`rounded`].
fn about() -> f64 {
    0.5 * PI * (11.0 / 6.0 - 0.5 * PI)
}

fn whole(body: &Body, r: f64, faces: usize, expected: f64) {
    assert_eq!(check(body), []);
    let saved = body.clone();
    let all: Vec<_> = body.edges().collect();
    let round = blend_edges(body, &all, r).unwrap_or_else(|e| panic!("radius {r}: {e:?}"));
    compare(body, &saved).unwrap();
    assert_eq!(check(&round), []);
    assert_eq!(
        round.regions().filter(|&x| round.region(x).solid).count(),
        1
    );
    assert_eq!(round.faces().count(), faces);
    let volume = mass_properties(&round).unwrap().volume;
    assert!(
        (volume - expected).abs() < 1e-9 * expected,
        "radius {r}: {volume} for {expected}"
    );
    assert!(tessellate(&round, &FacetOptions::new(r * 0.05, 0.1))
        .unwrap()
        .is_closed());
}

/// A boss 4 by 3 standing 3 high on a plate 10 by 8 by 2, every edge
/// rounded. Each upright edge of the boss is convex between the two
/// concave edges of its foot, so it goes first, and at its top it comes
/// to a corner of three convex edges: the two edges of the top there go
/// round the arc it leaves, which is the ball. The fills of the foot add
/// along its straight edges what the rounds of the top take along
/// theirs; each upright round runs from the plate to a radius short of
/// the top; a ball is taken at each corner of the top, and the foot's
/// fill goes round each upright round.
#[test]
fn every_edge_of_a_boss_on_a_plate() {
    let at = |x: f64, y: f64, z: f64| Frame::at(Point3::new(x, y, z));
    let plate = block(&at(0.0, 0.0, 0.0), 10.0, 8.0, 2.0).unwrap();
    let body = unite(&plate, &block(&at(1.0, 0.5, 1.0), 4.0, 3.0, 4.0).unwrap()).unwrap();
    let q = 1.0 - PI / 4.0;
    for r in [0.3, 0.6] {
        let expected = 160.0 + 36.0
            - off_a_block([10.0, 8.0, 2.0], r)
            - 4.0 * (1.0 - PI / 6.0) * r.powi(3)
            - 4.0 * q * r * r * (3.0 - r)
            + 4.0 * about() * r.powi(3);
        // The plate's 6 faces, 12 rounds and 8 balls; the boss's 5 faces,
        // 12 rounds and fills, 4 balls and 4 parts of a torus.
        whole(&body, r, 26 + 25, expected);
    }
}

/// A pocket 5 by 4 and 3 deep in the top of a block 10 by 8 by 6, every
/// edge rounded. Each upright edge of the pocket is concave between the
/// two convex edges of the rim, so it goes first, and at the floor it
/// comes to a corner of three concave edges, where the two edges of the
/// floor go round the arc it leaves. The rounds of the rim and the
/// fills of the floor cancel along their straight edges; each upright
/// fill runs from the top to a radius short of the floor; a ball is
/// filled in at each corner of the floor, and the rim's round goes
/// round each upright fill.
#[test]
fn every_edge_of_a_pocket() {
    let at = |x: f64, y: f64, z: f64| Frame::at(Point3::new(x, y, z));
    let body = subtract(
        &block(&at(0.0, 0.0, 0.0), 10.0, 8.0, 6.0).unwrap(),
        &block(&at(-1.0, 0.0, 3.0), 5.0, 4.0, 4.0).unwrap(),
    )
    .unwrap();
    let q = 1.0 - PI / 4.0;
    for r in [0.3, 0.6] {
        let expected = 480.0 - 60.0 - off_a_block([10.0, 8.0, 6.0], r)
            + 4.0 * q * r * r * (3.0 - r)
            + 4.0 * (1.0 - PI / 6.0) * r.powi(3)
            - 4.0 * about() * r.powi(3);
        whole(&body, r, 26 + 25, expected);
    }
}

/// The pocket moved to leave a land 1 wide between its rim and one side
/// of the block, and the boss moved as near one side of the plate. Two
/// rounds of 0.45 leave a tenth of the land between them and the volume
/// is what it was. Two of 0.6 reach into each other across it: each would
/// rest where the other has cut, and under the boss the fill of the foot
/// would stand on what the plate's round takes. Before this was asked of
/// the whole blend the pocket came back with its two rounds crossing in a
/// crease along the land, valid and no round of either edge.
#[test]
fn rounds_that_reach_into_each_other_across_a_land_are_refused() {
    let at = |x: f64, y: f64, z: f64| Frame::at(Point3::new(x, y, z));
    let q = 1.0 - PI / 4.0;
    let pocket = subtract(
        &block(&at(0.0, 0.0, 0.0), 10.0, 8.0, 6.0).unwrap(),
        &block(&at(-1.0, -1.0, 3.0), 5.0, 4.0, 4.0).unwrap(),
    )
    .unwrap();
    let plate = block(&at(0.0, 0.0, 0.0), 10.0, 8.0, 2.0).unwrap();
    let boss = unite(&plate, &block(&at(1.0, 1.5, 1.0), 4.0, 3.0, 4.0).unwrap()).unwrap();
    let r = 0.45;
    let turned = 4.0 * q * r * r * (3.0 - r) + 4.0 * (1.0 - PI / 6.0) * r.powi(3)
        - 4.0 * about() * r.powi(3);
    whole(
        &pocket,
        r,
        26 + 25,
        420.0 - off_a_block([10.0, 8.0, 6.0], r) + turned,
    );
    whole(
        &boss,
        r,
        26 + 25,
        196.0 - off_a_block([10.0, 8.0, 2.0], r) - turned,
    );
    // The fill under the boss tangles the union before the question is
    // put; either way no body comes back.
    for (body, tangled) in [(&pocket, false), (&boss, true)] {
        let all: Vec<_> = body.edges().collect();
        let refused = blend_edges(body, &all, 0.6);
        assert!(
            match refused {
                Err(BlendError::TooLarge(_)) => true,
                Err(BlendError::Boolean(_)) => tangled,
                _ => false,
            },
            "{:?}",
            refused.map(|b| b.faces().count())
        );
    }
}

/// Two pockets 3 by 4 and 3 deep, a land of 1 between them, in the top of
/// a block 12 by 8 by 6, and every edge of both rounded but none of the
/// block's. Each rim is one run, round the fills of its pocket's upright
/// edges. At 0.45 the two leave a tenth of the land and each pocket is
/// worth what one alone is. At 0.6 the rims reach into each other along
/// the land, run against run, and are refused.
#[test]
fn the_rims_of_two_pockets_that_reach_into_each_other_are_refused() {
    let at = |x: f64, y: f64, z: f64| Frame::at(Point3::new(x, y, z));
    let mut body = block(&at(0.0, 0.0, 0.0), 12.0, 8.0, 6.0).unwrap();
    for x in [-2.0, 2.0] {
        body = subtract(&body, &block(&at(x, 0.0, 3.0), 3.0, 4.0, 4.0).unwrap()).unwrap();
    }
    let within = |p: Point3| p.x.abs() < 5.0 && p.y.abs() < 3.0;
    let chosen: Vec<_> = (body.edges())
        .filter(|&e| {
            let ends = body.edge(e).ends.unwrap();
            ends.into_iter().all(|v| within(body.position(v)))
        })
        .collect();
    assert_eq!(chosen.len(), 24);
    let q = 1.0 - PI / 4.0;
    let r = 0.45;
    let round = blend_edges(&body, &chosen, r).unwrap();
    assert_eq!(check(&round), []);
    assert_eq!(round.faces().count(), 6 + 2 * 25);
    let turned = 4.0 * q * r * r * (3.0 - r) + 4.0 * (1.0 - PI / 6.0) * r.powi(3)
        - 4.0 * about() * r.powi(3);
    let expected = 576.0 - 72.0 + 2.0 * turned;
    let volume = mass_properties(&round).unwrap().volume;
    assert!(
        (volume - expected).abs() < 1e-9 * expected,
        "{volume} for {expected}"
    );
    assert!(tessellate(&round, &FacetOptions::new(r * 0.05, 0.1))
        .unwrap()
        .is_closed());
    let refused = blend_edges(&body, &chosen, 0.6);
    assert!(
        matches!(refused, Err(BlendError::TooLarge(_))),
        "{:?}",
        refused.map(|b| b.faces().count())
    );
}

/// The slot of a U, 3 wide and 3 deep in plan: the top edges of its two
/// walls and of its end, and the upright edge inside one of its corners.
/// That edge is filled first and the top edges beside it make one run
/// round the fill. At the slot's other corner the upright is left sharp,
/// and the run comes to it straight, where it and the third top edge
/// swing about that upright: the run stops short of the vertex as a lone
/// edge does and the two are joined by the part of a torus the ball
/// sweeps. A run that ended so was refused.
#[test]
fn a_run_that_ends_where_it_swings_about_a_sharp_edge() {
    let height = 4.0;
    let body = prism(YOU, height);
    let edge = |x: f64, y: f64, z: f64| {
        let found: Vec<_> = (body.edges())
            .filter(|&e| {
                let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
                a.lerp(b, 0.5).distance(Point3::new(x, y, z)) < 1e-9
            })
            .collect();
        assert_eq!(found.len(), 1);
        found[0]
    };
    let chosen = [
        edge(2.0, 3.5, height),
        edge(3.5, 2.0, height),
        edge(5.0, 3.5, height),
        edge(2.0, 2.0, height / 2.0),
    ];
    let q = 1.0 - PI / 4.0;
    for r in [0.25, 0.6] {
        let round = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("radius {r}: {e:?}"));
        assert_eq!(check(&round), []);
        // The U's 10 faces, the fill, three rounds, the torus round the
        // fill and the torus about the sharp edge.
        assert_eq!(round.faces().count(), 16);
        let spandrel = q * r * r;
        // The spandrel's centroid, from either of its two faces.
        let centroid = (r.powi(3) / 2.0 - PI * r * r / 4.0 * (r - 4.0 * r / (3.0 * PI))) / spandrel;
        let about_the_fill = spandrel * PI / 2.0 * (r + centroid);
        let about_the_edge = PI / 2.0 * r.powi(3) * (5.0 / 6.0 - PI / 4.0);
        let expected = 26.0 * height + spandrel * height
            - spandrel * (2.0 * (3.0 - r) + 3.0)
            - about_the_fill
            - about_the_edge;
        // The area tells a face laid twice from one laid once, which the
        // volume does not. The fill puts a quarter of a cylinder in place
        // of two strips of wall and a spandrel on the top and the bottom;
        // each round a quarter of a cylinder in place of two strips, and
        // takes a spandrel from the face it runs out through; the torus
        // round the fill takes a strip of it and a quarter ring of the
        // top; and the swing a quarter of a disc of the top.
        let quarter = PI / 2.0;
        let area = 52.0
            + 30.0 * height
            + height * r * (quarter - 2.0)
            + 2.0 * spandrel
            + (quarter - 2.0) * r * (2.0 * (3.0 - r) + 3.0)
            - 2.0 * spandrel
            + quarter * r * r * (PI - 3.5)
            + quarter * r * r * (quarter - 1.5);
        let found = mass_properties(&round).unwrap();
        assert!(
            (found.volume - expected).abs() < 1e-9 * expected,
            "radius {r}: volume {} for {expected}",
            found.volume
        );
        assert!(
            (found.area - area).abs() < 1e-9 * area,
            "radius {r}: area {} for {area}",
            found.area
        );
        assert!(tessellate(&round, &FacetOptions::new(r * 0.05, 0.1))
            .unwrap()
            .is_closed());
    }
}
