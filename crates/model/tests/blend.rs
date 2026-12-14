//! Edges rounded by a rolling ball.

use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, mass_properties, revolve, tessellate, unite, BlendError,
    FacetOptions, Profile,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// A valid closed solid with the given counts, volume and area.
fn assert_solid(name: &str, body: &Body, counts: (usize, usize, usize), volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = (
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    );
    assert_eq!(found, counts, "{name}: faces, edges, vertices");
    let mass = mass_properties(body).unwrap();
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    assert!(
        close(mass.volume, volume),
        "{name}: volume {} not {volume}",
        mass.volume
    );
    assert!(
        close(mass.area, area),
        "{name}: area {} not {area}",
        mass.area
    );
    assert!(
        tessellate(body, &FacetOptions::default())
            .unwrap()
            .is_closed(),
        "{name}"
    );
}

/// The straight edges of a body that run along a direction.
fn edges_along(body: &Body, direction: Vec3) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| match body.edge_curve(e) {
            Some((Curve::Line(line), _)) => line.direction.cross(direction).norm() < 1e-12,
            _ => false,
        })
        .collect()
}

/// How many faces lie on each kind of surface: planes, cylinders,
/// spheres, tori.
fn kinds(body: &Body) -> (usize, usize, usize, usize) {
    let mut found = (0, 0, 0, 0);
    for face in body.faces() {
        let surface = body.surface(body.face(face).surface.unwrap());
        match surface.def.as_basic().unwrap() {
            Surface::Plane(_) => found.0 += 1,
            Surface::Cylinder(_) => found.1 += 1,
            Surface::Sphere(_) => found.2 += 1,
            Surface::Torus(_) => found.3 += 1,
            _ => {}
        }
    }
    found
}

/// The area between a square corner of side `r` and the quarter disc
/// that fits in it: what a blend takes from a square edge, per length.
fn spandrel(r: f64) -> f64 {
    r * r * (1.0 - PI / 4.0)
}

#[test]
fn edges_of_a_block() {
    let cube = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    let r = 0.5;

    // One edge: the blend runs out through the faces at both ends.
    let upright = edges_along(&cube, Vec3::Z);
    let one = blend_edges(&cube, &upright[..1], r).unwrap();
    assert_solid(
        "one edge",
        &one,
        (7, 15, 10),
        8.0 - 2.0 * spandrel(r),
        24.0 - 2.0 * (r * 2.0) - 2.0 * spandrel(r) + 2.0 * (PI * r / 2.0),
    );
    assert_eq!(kinds(&one), (6, 1, 0, 0));

    // The four upright edges.
    let four = blend_edges(&cube, &upright, r).unwrap();
    assert_solid(
        "four edges",
        &four,
        (10, 24, 16),
        8.0 - 8.0 * spandrel(r),
        2.0 * (4.0 - 4.0 * spandrel(r)) + 4.0 * 2.0 * 1.0 + 4.0 * 2.0 * (PI * r / 2.0),
    );
    assert_eq!(kinds(&four), (6, 4, 0, 0));

    // Every edge: the corners become eighths of a sphere.
    let brick = block(&Frame::world(), 6.0, 8.0, 10.0).unwrap();
    let all: Vec<EdgeId> = brick.edges().collect();
    let rounded = blend_edges(&brick, &all, 1.0).unwrap();
    // The inner 4 by 6 by 8 block grown by a unit ball.
    assert_solid(
        "rounded box",
        &rounded,
        (26, 48, 24),
        192.0 + 208.0 + 18.0 * PI + 4.0 * PI / 3.0,
        208.0 + 36.0 * PI + 4.0 * PI,
    );
    assert_eq!(kinds(&rounded), (6, 12, 8, 0));
}

#[test]
fn a_concave_edge_is_filled_in() {
    // An L pushed up: the edge in its crook is concave.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let corners = [
        p(0.0, 0.0),
        p(3.0, 0.0),
        p(3.0, 1.0),
        p(1.0, 1.0),
        p(1.0, 3.0),
        p(0.0, 3.0),
    ];
    let angle = extrude(&Profile::polygon(Vec3::Z, &corners).unwrap(), Vec3::Z * 2.0).unwrap();
    let crook = (edges_along(&angle, Vec3::Z).into_iter())
        .find(|&e| {
            let [a, _] = angle.edge_ends(e).unwrap();
            let at = angle.position(a);
            (at.x - 1.0).abs() < 1e-12 && (at.y - 1.0).abs() < 1e-12
        })
        .unwrap();
    let r = 0.5;
    let filled = blend_edges(&angle, &[crook], r).unwrap();
    assert_solid(
        "filled crook",
        &filled,
        (9, 21, 14),
        10.0 + 2.0 * spandrel(r),
        34.0 + 2.0 * spandrel(r) - 2.0 * (r * 2.0) + 2.0 * (PI * r / 2.0),
    );
    assert_eq!(kinds(&filled), (8, 1, 0, 0));
}

#[test]
fn two_blends_meet_in_a_mitre() {
    // Two edges of a cube that share a corner, with the third edge at the
    // corner left sharp: the blends meet along a quarter of an ellipse.
    let cube = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    let (r, length) = (0.5, 2.0);
    let (along_x, along_y) = (edges_along(&cube, Vec3::X), edges_along(&cube, Vec3::Y));
    let pair = (along_x.iter())
        .flat_map(|&a| along_y.iter().map(move |&b| [a, b]))
        .find(|&[a, b]| {
            let (a, b) = (cube.edge_ends(a).unwrap(), cube.edge_ends(b).unwrap());
            a.iter().any(|v| b.contains(v))
        })
        .unwrap();
    let mitred = blend_edges(&cube, &pair, r).unwrap();
    // Both tools take the corner where they overlap, a volume of
    // r³(5/3 - π/2). Each blend is a quarter cylinder cut short on a
    // slant by the other.
    let overlap = r * r * r * (5.0 / 3.0 - PI / 2.0);
    let blend = r * (length * PI / 2.0 - r * PI / 2.0 + r);
    let flats = (4.0 - 2.0 * r * length + r * r)
        + 2.0 * (4.0 - r * length)
        + 2.0 * (4.0 - spandrel(r))
        + 4.0;
    assert_solid(
        "mitre",
        &mitred,
        (8, 17, 11),
        8.0 - 2.0 * length * spandrel(r) + overlap,
        flats + 2.0 * blend,
    );
    assert_eq!(kinds(&mitred), (6, 2, 0, 0));
    let ellipses = (mitred.edges())
        .filter(|&e| matches!(mitred.edge_curve(e), Some((Curve::Ellipse(_), _))))
        .count();
    assert_eq!(ellipses, 1);
}

#[test]
fn a_blend_runs_out_through_slanted_ends() {
    // A trapezium pushed up, and the edge along the top of its short
    // side: the faces at its ends lean away from it.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let corners = [p(0.0, 0.0), p(4.0, 0.0), p(3.0, 2.0), p(1.0, 2.0)];
    let wedge = extrude(&Profile::polygon(Vec3::Z, &corners).unwrap(), Vec3::Z * 2.0).unwrap();
    let ridge = (edges_along(&wedge, Vec3::X).into_iter())
        .find(|&e| {
            let [a, _] = wedge.edge_ends(e).unwrap();
            let at = wedge.position(a);
            (at.y - 2.0).abs() < 1e-12 && (at.z - 2.0).abs() < 1e-12
        })
        .unwrap();
    let r = 0.5;
    let rounded = blend_edges(&wedge, &[ridge], r).unwrap();
    // The body is 2 + a wide at a depth a behind the short side, so the
    // blend takes its section times 2 and the section's moment in a.
    let moment = r * r * r * (5.0 / 6.0 - PI / 4.0);
    let before = mass_properties(&wedge).unwrap();
    let after = mass_properties(&rounded).unwrap();
    assert_eq!(check(&rounded), []);
    let found = (
        rounded.faces().count(),
        rounded.edges().count(),
        rounded.vertices().count(),
    );
    assert_eq!(found, (7, 15, 10));
    assert!((before.volume - after.volume - 2.0 * spandrel(r) - moment).abs() < 1e-9);
    assert_eq!(kinds(&rounded), (6, 1, 0, 0));
    assert!(tessellate(&rounded, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

#[test]
fn the_rim_of_a_cone_is_rounded() {
    // A frustum from radius 3 up to radius 2 at a height of 2.
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let section = [p(0.0, 0.0), p(3.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)];
    let frustum = revolve(
        &Profile::polygon(-Vec3::Y, &section).unwrap(),
        Point3::ZERO,
        Vec3::Z,
    )
    .unwrap();
    let top = (frustum.edges())
        .find(|&e| (frustum.edge_curve(e).unwrap().0.point(0.0).z - 2.0).abs() < 1e-12)
        .unwrap();
    let r = 0.5;
    let rounded = blend_edges(&frustum, &[top], r).unwrap();
    assert_eq!(check(&rounded), []);
    assert_eq!(kinds(&rounded), (2, 0, 0, 1));
    assert_eq!(rounded.faces().count(), 4);
    // The body as discs stacked up the axis: the frustum as far as the
    // ball touches the cone, then the ball's arc up to the top.
    let root5 = 5.0_f64.sqrt();
    // The ball's centre, r below the top and r inside the cone.
    let centre = (2.0 - r * (root5 - 1.0) / 2.0, 2.0 - r);
    let touch = centre.1 + r / root5;
    let radius_at = |z: f64| 3.0 - z / 2.0;
    let cone = PI * touch * (9.0 + 3.0 * radius_at(touch) + radius_at(touch).powi(2)) / 3.0;
    let arc = |s: f64| {
        let root = (r * r - s * s).max(0.0).sqrt();
        PI * (centre.0 * centre.0 * s + centre.0 * (s * root + r * r * (s / r).asin()) + r * r * s
            - s * s * s / 3.0)
    };
    let volume = cone + arc(r) - arc(r / root5);
    let mass = mass_properties(&rounded).unwrap();
    assert!(
        (mass.volume - volume).abs() < 1e-9,
        "volume {} not {volume}",
        mass.volume
    );
    assert!(tessellate(&rounded, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

#[test]
fn rims_are_rounded_with_tori() {
    // The top rim of a rod of radius 3 and height 4.
    let rod = cylinder(&Frame::world(), 3.0, 4.0).unwrap();
    let top = (rod.edges())
        .find(|&e| rod.edge_curve(e).unwrap().0.point(0.0).z == 4.0)
        .unwrap();
    let rounded = blend_edges(&rod, &[top], 1.0).unwrap();
    assert_solid(
        "rounded rod",
        &rounded,
        (4, 3, 0),
        PI * (95.0 / 3.0 + PI),
        PI * (33.0 + 2.0 * PI),
    );
    assert_eq!(kinds(&rounded), (2, 1, 0, 1));

    // Both rims.
    let all: Vec<EdgeId> = rod.edges().collect();
    let puck = blend_edges(&rod, &all, 1.0).unwrap();
    assert_solid(
        "puck",
        &puck,
        (5, 4, 0),
        PI * (82.0 / 3.0 + 2.0 * PI),
        PI * (24.0 + 4.0 * PI),
    );

    // A boss of radius 1 on a plate: the root of the boss is concave.
    let plate = cylinder(&Frame::world(), 3.0, 1.0).unwrap();
    let boss = cylinder(&Frame::at(Point3::new(0.0, 0.0, 1.0)), 1.0, 2.0).unwrap();
    let bossed = unite(&plate, &boss).unwrap();
    let root = (bossed.edges())
        .find(|&e| {
            let (curve, _) = bossed.edge_curve(e).unwrap();
            let at = curve.point(0.0);
            (at.z - 1.0).abs() < 1e-12 && (at.x.hypot(at.y) - 1.0).abs() < 1e-12
        })
        .unwrap();
    let r = 0.5;
    let filled = blend_edges(&bossed, &[root], r).unwrap();
    // The ring between radius 1 and 1.5, r high, less the quarter disc
    // turned about the axis (Pappus).
    let quarter = 2.0 * PI * (1.0 + r - 4.0 * r / (3.0 * PI)) * (PI * r * r / 4.0);
    let added = PI * (1.5 * 1.5 - 1.0) * r - quarter;
    let before = mass_properties(&bossed).unwrap();
    let after = mass_properties(&filled).unwrap();
    assert_eq!(check(&filled), []);
    assert!((after.volume - before.volume - added).abs() < 1e-9);
    assert_eq!(kinds(&filled), (3, 2, 0, 1));
    assert!(tessellate(&filled, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

#[test]
fn blends_that_cannot_be_made_are_refused() {
    let cube = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    let edge = cube.edges().next().unwrap();
    for radius in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            blend_edges(&cube, &[edge], radius).unwrap_err(),
            BlendError::BadRadius
        );
    }
    // No edges: the body comes back as it was.
    let same = blend_edges(&cube, &[], 0.5).unwrap();
    assert_eq!(same.faces().count(), 6);
    // Every edge with a radius of half the side leaves no flat.
    let all: Vec<EdgeId> = cube.edges().collect();
    assert!(matches!(
        blend_edges(&cube, &all, 1.0),
        Err(BlendError::TooLarge(_))
    ));
}
