//! Edges rounded by a rolling ball.

use openkernel_geom::{Curve, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, loft, mass_properties, revolve, tessellate, unite,
    BlendError, FacetOptions, LoftOptions, Profile,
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

/// A closed smooth outline of three lobes about the z axis at the height
/// `z`: a cubic spline on evenly spaced knots that run on past its range.
fn lobed(z: f64) -> NurbsCurve {
    let count = 12;
    let around = |i: usize| {
        let t = 2.0 * PI * ((i + count - 1) % count) as f64 / count as f64;
        let r = 2.0 + 0.5 * (3.0 * t).cos();
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let points: Vec<Point3> = (0..count + 3).map(around).collect();
    let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
    NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap()
}

/// The area inside a flat closed curve about `Z` and its length, from
/// many short chords, with the error of the chords taken off by doing it
/// again with twice as many (Richardson).
fn area_and_length(curve: &NurbsCurve) -> (f64, f64) {
    let domain = curve.domain();
    let with = |n: usize| {
        let at = |i: usize| curve.point(domain.at((i % n) as f64 / n as f64));
        (0..n).fold((0.0, 0.0), |(area, length), i| {
            let (a, b) = (at(i), at(i + 1));
            (area + 0.5 * (a.x * b.y - b.x * a.y), length + a.distance(b))
        })
    };
    let (coarse, fine) = (with(20_000), with(40_000));
    (
        (4.0 * fine.0 - coarse.0).abs() / 3.0,
        (4.0 * fine.1 - coarse.1) / 3.0,
    )
}

/// The ring edge of a body that lies at the height `z`.
fn rim_at(body: &Body, z: f64) -> EdgeId {
    (body.edges())
        .find(|&e| {
            let (curve, _) = body.edge_curve(e).unwrap();
            let interval = body.edge_interval(e).unwrap();
            body.edge(e).ends.is_none()
                && [0.1, 0.4, 0.8]
                    .iter()
                    .all(|&s| (curve.point(interval.at(s)).z - z).abs() < 1e-9)
        })
        .unwrap()
}

/// The faces a ball has left: on spline surfaces that are quadratic with
/// weights across, each with its outward sign.
fn rolled_faces(body: &Body) -> Vec<(NurbsSurface, f64)> {
    (body.faces())
        .filter_map(|face| {
            let sign = body.face_orientation(face)?.sign();
            match body.surface(body.face(face).surface?).def.as_basic()? {
                Surface::Nurbs(s) if s.v_degree() == 2 && s.is_rational() => {
                    Some((s.clone(), sign))
                }
                _ => None,
            }
        })
        .collect()
}

/// What a ball of radius `r` cuts from, or adds to, a square corner
/// along a flat closed edge of the given length: the corner outside a
/// quarter circle, carried round on the path of its centroid, which lies
/// `inset` from the edge on the side the edge turns towards or away from.
fn ring_of_spandrel(r: f64, length: f64, inside: bool) -> f64 {
    let inset = r * (5.0 / 6.0 - PI / 4.0) / (1.0 - PI / 4.0);
    let turn = if inside { -2.0 * PI } else { 2.0 * PI };
    spandrel(r) * (length + turn * inset)
}

#[track_caller]
fn assert_volume(name: &str, body: &Body, counts: (usize, usize, usize), volume: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = (
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    );
    assert_eq!(found, counts, "{name}: faces, edges, vertices");
    let mass = mass_properties(body).unwrap();
    assert!(
        (mass.volume - volume).abs() <= 1e-7 * volume,
        "{name}: volume {} not {volume}",
        mass.volume
    );
    let mesh = tessellate(body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}");
}

#[test]
fn the_rims_of_a_prism_on_a_spline_are_rounded() {
    let outline = lobed(0.0);
    let (area, length) = area_and_length(&outline);
    let sections = [Curve::Nurbs(outline), Curve::Nurbs(lobed(3.0))];
    let prism = loft(&sections, &LoftOptions::default()).unwrap();
    let (top, bottom) = (rim_at(&prism, 3.0), rim_at(&prism, 0.0));
    let r = 0.2;
    // One rim: a face more and an edge more, and still no vertex.
    let rounded = blend_edges(&prism, &[top], r).unwrap();
    assert_volume(
        "top rim",
        &rounded,
        (4, 3, 0),
        3.0 * area - ring_of_spandrel(r, length, true),
    );
    // The new face is an arc of the ball across, and leaves the end and
    // the wall the way they face: flat on top, upright at the side.
    let [(face, sign)] = &rolled_faces(&rounded)[..] else {
        panic!("one rolled face");
    };
    let (round, across) = (face.u_domain(), face.v_domain());
    for i in 0..60 {
        let u = round.at(i as f64 / 60.0);
        let (ends, middle) = (
            [across.low, across.high]
                .map(|v| (face.point(u, v), face.normal(u, v).unwrap() * *sign)),
            face.point(u, across.at(0.5)),
        );
        let [(on_top, up), (on_wall, out)] = ends;
        assert!((on_top.z - 3.0).abs() < 1e-8 && up.distance(Vec3::Z) < 1e-6);
        assert!((on_wall.z - (3.0 - r)).abs() < 1e-7 && out.z.abs() < 1e-6);
        // Each arc is part of a circle of the radius about a centre
        // below the one end and inside the other.
        let centre = on_top - Vec3::Z * r;
        assert!((centre.distance(on_wall) - r).abs() < 1e-7);
        assert!((centre.distance(middle) - r).abs() < 1e-7);
    }
    // Both rims at once.
    let both = blend_edges(&prism, &[top, bottom], r).unwrap();
    assert_volume(
        "both rims",
        &both,
        (5, 4, 0),
        3.0 * area - 2.0 * ring_of_spandrel(r, length, true),
    );
    // A ball that does not fit inside the lobes, or is taller than the
    // prism, cannot be rolled round.
    for r in [1.5, 3.5] {
        assert!(matches!(
            blend_edges(&prism, &[top], r),
            Err(BlendError::TooLarge(_))
        ));
    }
}

#[test]
fn a_spline_boss_on_a_plate_gets_a_fillet_round_its_foot() {
    // The prism stood on a plate: the edge round its foot is concave.
    let outline = lobed(1.0);
    let (area, length) = area_and_length(&outline);
    let sections = [Curve::Nurbs(outline), Curve::Nurbs(lobed(3.0))];
    let boss = loft(&sections, &LoftOptions::default()).unwrap();
    let plate = block(&Frame::world(), 8.0, 8.0, 1.0).unwrap();
    let body = unite(&plate, &boss).unwrap();
    assert_eq!(check(&body), []);
    let foot = rim_at(&body, 1.0);
    let r = 0.25;
    let filleted = blend_edges(&body, &[foot], r).unwrap();
    let before = (
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    );
    assert_volume(
        "foot",
        &filleted,
        (before.0 + 1, before.1 + 1, before.2),
        64.0 + 2.0 * area + ring_of_spandrel(r, length, false),
    );
    let [(face, sign)] = &rolled_faces(&filleted)[..] else {
        panic!("one rolled face");
    };
    // The fillet faces up and out, between the plate and the wall.
    let (round, across) = (face.u_domain(), face.v_domain());
    for i in 0..40 {
        let u = round.at(i as f64 / 40.0);
        let p = face.point(u, across.at(0.5));
        let n = face.normal(u, across.at(0.5)).unwrap() * *sign;
        assert!(p.z > 1.0 && p.z < 1.0 + r);
        assert!(n.z > 0.5 && n.z < 0.9, "{}", n.z);
    }
}

#[test]
fn variable_spline_ring_returns_to_its_seam() {
    let prism = loft(
        &[Curve::Nurbs(lobed(0.)), Curve::Nurbs(lobed(3.))],
        &LoftOptions::default(),
    )
    .unwrap();
    for z in [0., 3.] {
        let edge = rim_at(&prism, z);
        let out = openkernel_model::blend_variable(&prism, edge, [0.09, 0.18]).unwrap();
        assert_eq!(check(&out), []);
        assert_eq!(out.vertices().count(), 0);
        assert!(tessellate(&out, &FacetOptions::default())
            .unwrap()
            .is_closed());
        let rail = out
            .edges()
            .find_map(|e| {
                let (Curve::Nurbs(n), _) = out.edge_curve(e)? else {
                    return None;
                };
                let offset = (n.point(0.).z - z).abs();
                (offset > 0.01 && offset < 0.25).then_some(n)
            })
            .unwrap();
        for (t, r) in [(0., 0.09), (0.5, 0.18), (1., 0.09)] {
            assert!(((rail.point(t).z - z).abs() - r).abs() < 1e-7);
        }
        assert!(rail.derivs(1. - 1e-9).d1.distance(rail.derivs(0.).d1) < 1e-5);
        assert!(openkernel_model::blend_variable(&prism, edge, [0.1, 3.1]).is_err());
    }
}

#[test]
fn subdivided_ring_shares_the_seam_law() {
    let mut b = loft(
        &[Curve::Nurbs(lobed(0.)), Curve::Nurbs(lobed(3.))],
        &LoftOptions::default(),
    )
    .unwrap();
    let e = rim_at(&b, 3.);
    let span = b.edge_interval(e).unwrap();
    let p = [0., 0.37, 0.83].map(|s| b.edge_curve(e).unwrap().0.point(span.at(s)));
    b.split_edge(e, p[0]);
    let marked = openkernel_model::blend_variable(&b, e, [0.1, 0.15]).unwrap();
    assert_eq!(marked.vertices().count(), 0);
    assert_eq!(check(&marked), []);
    let f = b.split_edge(e, p[1]).1.unwrap();
    let g = b.split_edge(f, p[2]).1.unwrap();
    let out = openkernel_model::blend_variable_chain(&b, &[e, f, g], [0.1, 0.15]).unwrap();
    assert_eq!(out.vertices().count(), 0);
    assert_eq!(check(&out), []);
    assert!(tessellate(&out, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

#[test]
fn nearly_consumed_box_rounds_keep_the_flat_strips() {
    for (w, d, h, r, full) in [
        (
            59.119226906579094,
            65.46182287775427,
            21.42965880604415,
            10.710757361152679,
            true,
        ),
        (
            83.05754271743876,
            75.46335302358968,
            21.005509383055568,
            37.7269958655855,
            false,
        ),
    ] {
        let [w, d, h, r] = [w, d, h, r].map(|v| v * 0.001);
        for frame in [
            Frame::world(),
            Frame::from_z(
                Vec3::new(0.1, -0.1, 0.2),
                Vec3::new(1., 2., 3.).normalized().unwrap(),
            )
            .unwrap(),
        ] {
            let blank = block(&frame, w, d, h).unwrap();
            let edges = if full {
                blank.edges().collect()
            } else {
                edges_along(&blank, frame.z())
            };
            let shape = blend_edges(&blank, &edges, r).unwrap();
            let (a, b, c) = (w - 2. * r, d - 2. * r, h - 2. * r);
            let volume = if full {
                assert_eq!(kinds(&shape), (6, 12, 8, 0));
                a * b * c
                    + 2. * r * (a * b + a * c + b * c)
                    + PI * r * r * (a + b + c + 4. * r / 3.)
            } else {
                assert_eq!(kinds(&shape), (6, 4, 0, 0));
                (w * d - (4. - PI) * r * r) * h
            };
            assert_eq!(check(&shape), []);
            assert!((mass_properties(&shape).unwrap().volume / volume - 1.).abs() < 1e-9);
            assert!(tessellate(&shape, &FacetOptions::new(h * 0.001, 0.16))
                .unwrap()
                .is_closed());
        }
    }
}
