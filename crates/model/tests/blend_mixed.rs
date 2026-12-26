//! Blends at corners where convex and concave edges meet: the odd edge is
//! blended first, and the other two carry on round its blend on a torus.

use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, extrude, mass_properties, tessellate, unite, BlendError, FacetOptions,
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
/// rolled up the one and a round along the other, each as if alone, leave
/// the fill standing out over what the round has cut, with its underside
/// bare on the wall's plane, so the two are refused together, at the foot
/// and at the top, while each is rounded alone.
#[test]
fn a_fill_and_a_round_that_turn_a_corner_of_a_wall_are_refused() {
    let body = ell();
    for z in [0.0, 3.0] {
        let inside = Point3::new(2.0, 2.0, z);
        let upright: Vec<EdgeId> = edges_at(&body, inside, Some((0, 2.0)))
            .into_iter()
            .filter(|e| edges_at(&body, inside, Some((1, 2.0))).contains(e))
            .collect();
        assert_eq!(upright.len(), 1);
        for level in edges_at(&body, inside, Some((2, z))) {
            for r in [0.25, 0.6] {
                assert!(blend_edges(&body, &upright, r).is_ok());
                assert!(blend_edges(&body, &[level], r).is_ok());
                match blend_edges(&body, &[upright[0], level], r) {
                    Err(BlendError::Unsupported(_, what)) => assert_eq!(
                        what,
                        "a round and a fill that turn a corner of the face between them"
                    ),
                    other => panic!("{:?}", other.map(|b| b.faces().count())),
                }
            }
        }
    }
}
