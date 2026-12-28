//! Blends along chains of edges that run smoothly into each other: lines
//! and arcs round the rim of a rounded-rectangle plate.

use openkernel_geom::{Curve, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{
    blend_edges, chamfer_edges, chamfer_edges_by, extrude, mass_properties, tessellate, BlendError,
    FacetOptions, Profile, ProfileSide,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// A plate `2 (half_x)` by `2 (half_y)` with corners rounded to `round`,
/// `height` thick, on z = 0.
fn plate(half_x: f64, half_y: f64, round: f64, height: f64) -> Body {
    let (a, b) = (half_x - round, half_y - round);
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let arc = |to, centre| ProfileSide::Arc {
        to,
        centre,
        anticlockwise: true,
    };
    let sides = [
        ProfileSide::Line { to: p(a, -half_y) },
        arc(p(half_x, -b), p(a, -b)),
        ProfileSide::Line { to: p(half_x, b) },
        arc(p(a, half_y), p(a, b)),
        ProfileSide::Line { to: p(-a, half_y) },
        arc(p(-half_x, b), p(-a, b)),
        ProfileSide::Line { to: p(-half_x, -b) },
        arc(p(-a, -half_y), p(-a, -b)),
    ];
    let profile = Profile::new(p(-a, -half_y), Vec3::Z, &sides).unwrap();
    extrude(&profile, Vec3::Z * height).unwrap()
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

fn tori(body: &Body) -> usize {
    (body.faces())
        .filter(|&f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            matches!(surface.def.as_basic(), Some(Surface::Torus(_)))
        })
        .count()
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

/// The area a blend of radius `r` takes from a square edge, per length,
/// and how far its centroid is from either face.
fn spandrel(r: f64) -> (f64, f64) {
    let area = r * r * (1.0 - PI / 4.0);
    let quarter = PI * r * r / 4.0;
    let centroid = (r * r * r / 2.0 - quarter * (r - 4.0 * r / (3.0 * PI))) / area;
    (area, centroid)
}

#[test]
fn the_rim_of_a_rounded_plate_is_rounded_in_one_call() {
    let (hx, hy, round, height, r) = (3.0, 2.0, 1.0, 2.0, 0.3);
    let body = plate(hx, hy, round, height);
    assert_eq!(body.faces().count(), 10);
    let section = 4.0 * hx * hy - (4.0 - PI) * round * round;
    assert_valid("plate", &body, section * height);

    let top = rim(&body, height);
    assert_eq!(top.len(), 8);
    let rounded = blend_edges(&body, &top, r).unwrap();
    // Pappus: the spandrel carried along the straight sides, and round
    // each corner at the radius of its centroid.
    let (area, centroid) = spandrel(r);
    let straight = 4.0 * (hx - round) + 4.0 * (hy - round);
    let removed = area * straight + area * 2.0 * PI * (round - centroid);
    assert_valid("rounded rim", &rounded, section * height - removed);
    assert_eq!(rounded.faces().count(), 18);
    assert_eq!(tori(&rounded), 4);

    // Both rims: the bottom one too.
    let mut both = top.clone();
    both.extend(rim(&body, 0.0));
    let pillow = blend_edges(&body, &both, r).unwrap();
    assert_valid("both rims", &pillow, section * height - 2.0 * removed);
    assert_eq!(pillow.faces().count(), 26);
    assert_eq!(tori(&pillow), 8);
}

#[test]
fn one_corner_of_a_rim_alone() {
    let (hx, hy, round, height, r) = (3.0, 2.0, 1.0, 2.0, 0.3);
    let body = plate(hx, hy, round, height);
    let corners: Vec<EdgeId> = (rim(&body, height).into_iter())
        .filter(|&e| {
            matches!(
                body.edge_curve(e),
                Some((openkernel_geom::Curve::Circle(_), _))
            )
        })
        .collect();
    assert_eq!(corners.len(), 4);
    // The blend of one arc stops square at both ends, where the sides
    // carry on straight.
    let one = blend_edges(&body, &corners[..1], r).unwrap();
    let (area, centroid) = spandrel(r);
    let section = 4.0 * hx * hy - (4.0 - PI) * round * round;
    assert_valid(
        "one corner",
        &one,
        section * height - area * PI / 2.0 * (round - centroid),
    );
    assert_eq!(tori(&one), 1);

    // A triangular section sweeps round one quarter at its centroid.
    let cut = chamfer_edges(&body, &corners[..1], r).unwrap();
    let loss = r * r / 2.0 * PI / 2.0 * (round - r / 3.0);
    assert_valid("one bevel", &cut, section * height - loss);
    let top = body
        .faces_of_edge(corners[0])
        .into_iter()
        .find(|&f| {
            matches!(
                body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Plane(_))
            )
        })
        .unwrap();
    let cut = chamfer_edges_by(&body, &[(corners[0], top)], r, 2. * r).unwrap();
    assert_valid("asymmetric bevel", &cut, section * height - 2. * loss);
    assert!(matches!(
        chamfer_edges(&body, &corners[..1], 1.2),
        Err(BlendError::TooLarge(_))
    ));
    let all = chamfer_edges(&body, &rim(&body, height), r).unwrap();
    let straight = 4. * (hx + hy - 2. * round);
    assert_valid(
        "rim bevel",
        &all,
        section * height - 4. * loss - r * r / 2. * straight,
    );
    assert_eq!(all.faces().count(), 18);
}

#[test]
fn the_foot_of_a_rounded_boss_is_filled_in_one_call() {
    use openkernel_math::Frame;
    use openkernel_model::{block, unite};
    let (hx, hy, round, height, r) = (3.0, 2.0, 1.0, 2.0, 0.3);
    let boss = plate(hx, hy, round, height);
    let base = block(&Frame::at(Point3::new(0.0, 0.0, -1.0)), 10.0, 10.0, 1.0).unwrap();
    let body = unite(&base, &boss).unwrap();
    let section = 4.0 * hx * hy - (4.0 - PI) * round * round;
    let before = 100.0 + section * height;
    assert_valid("boss", &body, before);

    // The edges round the boss, not the plate's own rim.
    let foot: Vec<EdgeId> = (rim(&body, 0.0).into_iter())
        .filter(|&e| {
            let [a, _] = body.edge(e).ends.unwrap();
            let p = body.position(a);
            p.x.abs() <= hx + 1e-9 && p.y.abs() <= hy + 1e-9
        })
        .collect();
    assert_eq!(foot.len(), 8);
    let filled = blend_edges(&body, &foot, r).unwrap();
    let (area, centroid) = spandrel(r);
    let straight = 4.0 * (hx - round) + 4.0 * (hy - round);
    let added = area * straight + area * 2.0 * PI * (round + centroid);
    assert_valid("filled foot", &filled, before + added);
    assert_eq!(filled.faces().count(), body.faces().count() + 8);
    assert_eq!(tori(&filled), 4);
    let beveled = chamfer_edges(&body, &foot, r).unwrap();
    let fill = r * r / 2. * (straight + 2. * PI * (round + r / 3.));
    assert_valid("foot bevel", &beveled, before + fill);
}

#[test]
fn open_rim_chain_with_two_quarter_turns() {
    let (hx, hy, round, height, r) = (3.0, 2.0, 1.0, 2.0, 0.3);
    let body = plate(hx, hy, round, height);
    let section = 4. * hx * hy - (4. - PI) * round * round;
    let (area, centroid) = spandrel(r);
    let length = |shift: f64| 2. * (hx - round) + PI * (round - shift);
    for z in [0., height] {
        // Two arcs and the straight between them. The cuts end on the
        // side walls, where the rest of the rim must stay sharp.
        let edges: Vec<_> = rim(&body, z)
            .into_iter()
            .filter(|&e| {
                body.edge(e)
                    .ends
                    .unwrap()
                    .iter()
                    .all(|&v| body.position(v).y > 0.)
            })
            .collect();
        assert_eq!(edges.len(), 3);
        let rounded = blend_edges(&body, &edges, r).unwrap();
        assert_valid(
            "open fillet",
            &rounded,
            section * height - area * length(centroid),
        );
        assert_eq!(tori(&rounded), 2);
        let cut = chamfer_edges(&body, &edges, r).unwrap();
        assert_valid(
            "open bevel",
            &cut,
            section * height - r * r / 2. * length(r / 3.),
        );
    }
}

#[test]
fn open_both_rounded_rectangle_lids_across_toroidal_lips() {
    use openkernel_model::hollow;
    let (corner, r, t) = (1., 0.35, 0.15);
    let b = plate(3., 2., corner, 2.);
    let mut edges = rim(&b, 0.);
    edges.extend(rim(&b, 2.));
    let rounded = blend_edges(&b, &edges, r).unwrap();
    let lids: Vec<_> = rounded
        .faces()
        .filter(|&f| {
            let surface = rounded.surface(rounded.face(f).surface.unwrap());
            matches!(surface.def.as_basic(), Some(Surface::Plane(p)) if p.normal.z.abs() > 0.99)
        })
        .collect();
    assert_eq!(lids.len(), 2);
    let closed = mass_properties(&hollow(&rounded, t, &[]).unwrap()).unwrap();
    let a = corner - r;
    let area = (6. - 2. * r) * (4. - 2. * r) - (4. - PI) * a * a;
    let perimeter = 12. + 2. * PI * a;
    for count in 1..=2 {
        let open = hollow(&rounded, t, &lids[..count]).unwrap();
        assert_valid("open tray", &open, closed.volume - count as f64 * area * t);
        let expected = closed.area + count as f64 * (perimeter * t - 2. * area);
        assert!((mass_properties(&open).unwrap().area - expected).abs() < 1e-8);
    }
}

/// One edge of a smooth run by itself, where the run goes on round a hollow
/// arc. A straight edge beside the arc has nothing for its round to run out
/// over, so it stops square. The radius was called too large.
///
/// The arc by itself bends towards the wall at either end, where the rim
/// carries on straight and sharp. Its round does not stop at the end of
/// the arc: the ball turns on about the arc's axis until the wall has cut
/// all of it off. At the distance `rho` from the axis its section is
/// `r - sqrt(r^2 - (5 + r - rho)^2)` deep, and the wall, a plane 5 from
/// the axis, cuts it off `acos(5 / rho)` past the end of the arc.
#[test]
fn one_edge_beside_a_hollow_arc() {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let line = |x: f64, y: f64| ProfileSide::Line { to: p(x, y) };
    let bend = ProfileSide::Arc {
        to: p(15.0, 15.0),
        centre: p(20.0, 15.0),
        anticlockwise: false,
    };
    let sides = [
        line(40.0, 0.0),
        line(40.0, 10.0),
        line(20.0, 10.0),
        bend,
        line(15.0, 30.0),
        line(0.0, 30.0),
        line(0.0, 0.0),
    ];
    let bracket = Profile::new(p(0.0, 0.0), Vec3::Z, &sides).unwrap();
    let bracket = extrude(&bracket, Vec3::Z * 12.0).unwrap();
    let before = mass_properties(&bracket).unwrap().volume;
    let top = rim(&bracket, 12.0);
    assert_eq!(top.len(), 7);
    // What the round takes past one end of the arc, with
    // `rho = 5 + r (1 - cos t)`, by the midpoint rule.
    let beyond = |r: f64| -> f64 {
        let steps = 200_000;
        let width = PI / 2.0 / f64::from(steps);
        (0..steps)
            .map(|k| {
                let t = (f64::from(k) + 0.5) * width;
                let rho = 5.0 + r * (1.0 - t.cos());
                r * (1.0 - t.sin()) * rho * (5.0 / rho).acos() * r * t.sin() * width
            })
            .sum()
    };
    for edge in top {
        let [a, b] = (bracket.edge_ends(edge).unwrap()).map(|v| bracket.position(v));
        let straight = matches!(bracket.edge_curve(edge), Some((Curve::Line(_), _)));
        for r in [0.5, 1.0, 3.0] {
            let long = if straight {
                a.distance(b)
            } else {
                PI / 2.0 * 5.0
            };
            // The ball rolls round the outside of the arc, a quarter turn.
            let turn = if straight { 0.0 } else { PI / 4.0 };
            let ends = if straight { 0.0 } else { 2.0 * beyond(r) };
            let taken =
                long * r * r * (1.0 - PI / 4.0) + turn * r.powi(3) * (5.0 / 3.0 - PI / 2.0) + ends;
            let round = blend_edges(&bracket, &[edge], r).unwrap();
            assert_valid("one edge", &round, before - taken);
        }
    }
}
