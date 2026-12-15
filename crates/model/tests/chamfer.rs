//! Edges cut off with flats.

use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    block, chamfer_edges, chamfer_edges_at_angle, chamfer_edges_by, cone, cylinder, extrude,
    mass_properties, tessellate, BlendError, FacetOptions, Profile,
};
use openkernel_topo::{check, Body, EdgeId, FaceId};
use std::f64::consts::{PI, SQRT_2};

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

/// The flat face of a body whose way out is `normal`.
fn face_facing(body: &Body, normal: Vec3) -> FaceId {
    (body.faces())
        .find(|&f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            let sign = body.face_orientation(f).unwrap().sign();
            match surface.def.as_basic().unwrap() {
                Surface::Plane(plane) => (plane.normal * sign - normal).norm() < 1e-12,
                _ => false,
            }
        })
        .unwrap()
}

/// How many faces lie on planes, cylinders and cones.
fn kinds(body: &Body) -> (usize, usize, usize) {
    let mut found = (0, 0, 0);
    for face in body.faces() {
        let surface = body.surface(body.face(face).surface.unwrap());
        match surface.def.as_basic().unwrap() {
            Surface::Plane(_) => found.0 += 1,
            Surface::Cylinder(_) => found.1 += 1,
            Surface::Cone(_) => found.2 += 1,
            _ => {}
        }
    }
    found
}

#[test]
fn edges_of_a_block() {
    let cube = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    let d = 0.5;

    // One edge: a prism with a right triangle of legs d across it goes.
    let upright = edges_along(&cube, Vec3::Z);
    let one = chamfer_edges(&cube, &upright[..1], d).unwrap();
    assert_solid(
        "one edge",
        &one,
        (7, 15, 10),
        8.0 - 2.0 * d * d / 2.0,
        24.0 - 2.0 * (d * 2.0) - 2.0 * d * d / 2.0 + 2.0 * d * SQRT_2,
    );

    // The four upright edges.
    let four = chamfer_edges(&cube, &upright, d).unwrap();
    assert_solid(
        "four edges",
        &four,
        (10, 24, 16),
        8.0 - 4.0 * d * d,
        2.0 * (4.0 - 2.0 * d * d) + 4.0 * 2.0 * 1.0 + 4.0 * 2.0 * d * SQRT_2,
    );

    // Every edge of a brick: at each corner three flats come to a point.
    let (a, b, c) = (6.0, 8.0, 10.0);
    let brick = block(&Frame::world(), a, b, c).unwrap();
    let all: Vec<EdgeId> = brick.edges().collect();
    let d = 1.0;
    let cut = chamfer_edges(&brick, &all, d).unwrap();
    // Each edge loses a prism of d²/2 by its length. At a corner two
    // prisms share d³/3 and all three share d³/4.
    let sum = a + b + c;
    let volume = a * b * c - 2.0 * d * d * sum + 6.0 * d * d * d;
    let inset = |x: f64, y: f64| (x - 2.0 * d) * (y - 2.0 * d);
    // A flat is d√2 wide, and each end loses 3d²/(2√2) to its neighbours.
    let flats = 4.0 * SQRT_2 * d * sum - 12.0 * 3.0 * d * d / SQRT_2;
    assert_solid(
        "every edge",
        &cut,
        (18, 48, 32),
        volume,
        2.0 * (inset(a, b) + inset(b, c) + inset(a, c)) + flats,
    );
    assert_eq!(kinds(&cut), (18, 0, 0));
}

#[test]
fn a_concave_edge_is_filled_in() {
    // An L pushed up: the edge in its crook is concave.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let outline = [
        p(0.0, 0.0),
        p(4.0, 0.0),
        p(4.0, 2.0),
        p(2.0, 2.0),
        p(2.0, 4.0),
        p(0.0, 4.0),
    ];
    let ell = extrude(&Profile::polygon(Vec3::Z, &outline).unwrap(), Vec3::Z * 3.0).unwrap();
    let crook: Vec<EdgeId> = edges_along(&ell, Vec3::Z)
        .into_iter()
        .filter(|&e| {
            let [v, _] = ell.edge(e).ends.unwrap();
            let at = ell.position(v);
            (at.x - 2.0).abs() < 1e-12 && (at.y - 2.0).abs() < 1e-12
        })
        .collect();
    assert_eq!(crook.len(), 1);
    let d = 0.5;
    let filled = chamfer_edges(&ell, &crook, d).unwrap();
    let section = 12.0 + d * d / 2.0;
    let around = 16.0 - 2.0 * d + d * SQRT_2;
    assert_solid(
        "filled crook",
        &filled,
        (9, 21, 14),
        3.0 * section,
        2.0 * section + 3.0 * around,
    );
}

#[test]
fn two_distances_and_an_angle() {
    let cube = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    let top = face_facing(&cube, Vec3::Z);
    let front = face_facing(&cube, -Vec3::Y);
    let edge = (cube.edges())
        .find(|&e| {
            let faces = cube.faces_of_edge(e);
            faces.contains(&top) && faces.contains(&front)
        })
        .unwrap();

    // 0.25 across the top and 0.75 down the front.
    let (s, t) = (0.25, 0.75);
    let cut = chamfer_edges_by(&cube, &[(edge, top)], s, t).unwrap();
    let slope = (s * s + t * t).sqrt();
    assert_solid(
        "two distances",
        &cut,
        (7, 15, 10),
        8.0 - 2.0 * s * t / 2.0,
        24.0 - 2.0 * s - 2.0 * t - 2.0 * s * t / 2.0 + 2.0 * slope,
    );
    // The top is narrower by s and the front shorter by t.
    // The outline of a flat face is drawn in lengths, so gives its area.
    let area_of = |body: &Body, normal: Vec3| {
        let outline = body
            .face_outline(face_facing(body, normal), 1e-3, 0.1)
            .unwrap();
        outline.loops.iter().map(|l| l.signed_area()).sum::<f64>()
    };
    assert!((area_of(&cut, Vec3::Z) - 2.0 * (2.0 - s)).abs() < 1e-9);
    assert!((area_of(&cut, -Vec3::Y) - 2.0 * (2.0 - t)).abs() < 1e-9);

    // The same given the other way round.
    let again = chamfer_edges_by(&cube, &[(edge, front)], t, s).unwrap();
    let (m, n) = (
        mass_properties(&cut).unwrap(),
        mass_properties(&again).unwrap(),
    );
    assert!((m.volume - n.volume).abs() < 1e-12 && (m.centre - n.centre).norm() < 1e-12);

    // 0.5 across the top, leaving it at 60 degrees: √3/2 down the front.
    let angled = chamfer_edges_at_angle(&cube, &[(edge, top)], 0.5, PI / 3.0).unwrap();
    let down = 0.5 * 3f64.sqrt();
    assert_solid(
        "distance and angle",
        &angled,
        (7, 15, 10),
        8.0 - 2.0 * 0.5 * down / 2.0,
        24.0 - 2.0 * 0.5 - 2.0 * down - 2.0 * 0.5 * down / 2.0 + 2.0 * 1.0,
    );

    // An angle the faces do not leave room for.
    assert_eq!(
        chamfer_edges_at_angle(&cube, &[(edge, top)], 0.5, PI / 2.0).err(),
        Some(BlendError::TooLarge(edge))
    );
    // A face that is not at the edge.
    let bottom = face_facing(&cube, -Vec3::Z);
    assert!(matches!(
        chamfer_edges_by(&cube, &[(edge, bottom)], s, t),
        Err(BlendError::Unsupported(e, _)) if e == edge
    ));
    assert_eq!(
        chamfer_edges(&cube, &[edge], 0.0).err(),
        Some(BlendError::BadRadius)
    );
}

#[test]
fn rims_are_cut_with_cones() {
    // The top rim of a cylinder of radius 2 and height 3.
    let (r, h, d) = (2.0, 3.0, 0.5);
    let can = cylinder(&Frame::world(), r, h).unwrap();
    let top = (can.edges())
        .find(|&e| match can.edge_curve(e) {
            Some((Curve::Circle(circle), _)) => (circle.centre.z - h).abs() < 1e-12,
            _ => false,
        })
        .unwrap();
    let cut = chamfer_edges(&can, &[top], d).unwrap();
    // Pappus: a triangle of area d²/2 whose centre is d/3 in from the rim.
    let volume = PI * r * r * h - (d * d / 2.0) * 2.0 * PI * (r - d / 3.0);
    let area = PI * r * r
        + 2.0 * PI * r * (h - d)
        + PI * (r + r - d) * d * SQRT_2
        + PI * (r - d) * (r - d);
    assert_solid("cylinder rim", &cut, (4, 3, 0), volume, area);
    assert_eq!(kinds(&cut), (2, 1, 1));

    // Both rims of a frustum, with different distances up the side.
    let (base, crown, height) = (3.0, 2.0, 2.0);
    let frustum = cone(&Frame::world(), base, crown, height).unwrap();
    let rims: Vec<EdgeId> = frustum.edges().collect();
    let cut = chamfer_edges(&frustum, &rims, 0.25).unwrap();
    assert_eq!(check(&cut), []);
    assert_eq!(
        (
            cut.faces().count(),
            cut.edges().count(),
            cut.vertices().count()
        ),
        (5, 4, 0)
    );
    assert_eq!(kinds(&cut), (2, 0, 3));
    let whole = mass_properties(&frustum).unwrap().volume;
    let left = mass_properties(&cut).unwrap().volume;
    // Each rim loses a triangle with sides of 0.25 turned about the axis.
    let slant = (height * height + (base - crown) * (base - crown)).sqrt();
    let (sin, cos) = (height / slant, (base - crown) / slant);
    // At the base the side leans in: the angle between the faces there
    // has cosine `cos`. The triangle's corners, as (radius, height).
    let lost = |corners: [(f64, f64); 3]| {
        let [(r0, z0), (r1, z1), (r2, z2)] = corners;
        let area = ((r1 - r0) * (z2 - z0) - (r2 - r0) * (z1 - z0)).abs() / 2.0;
        area * 2.0 * PI * (r0 + r1 + r2) / 3.0
    };
    let d = 0.25;
    let at_base = lost([(base, 0.0), (base - d, 0.0), (base - d * cos, d * sin)]);
    let at_crown = lost([
        (crown, height),
        (crown - d, height),
        (crown + d * cos, height - d * sin),
    ]);
    assert!(
        (whole - left - at_base - at_crown).abs() < 1e-9,
        "{} against {}",
        whole - left,
        at_base + at_crown
    );
}

#[test]
fn chamfers_run_out_through_slanted_ends() {
    // A wedge-ended bar: the top edge ends on faces that lean back.
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let outline = [p(0.0, 0.0), p(6.0, 0.0), p(5.0, 2.0), p(1.0, 2.0)];
    let bar = extrude(
        &Profile::polygon(-Vec3::Y, &outline).unwrap(),
        Vec3::Y * 2.0,
    )
    .unwrap();
    assert_eq!(check(&bar), []);
    // The top edge at y = 0, from x = 1 to x = 5.
    let edge = (bar.edges())
        .find(|&e| {
            let Some([v, w]) = bar.edge(e).ends else {
                return false;
            };
            let (a, b) = (bar.position(v), bar.position(w));
            a.y.abs() < 1e-12
                && b.y.abs() < 1e-12
                && (a.z - 2.0).abs() < 1e-12
                && (b.z - 2.0).abs() < 1e-12
        })
        .unwrap();
    let d = 0.5;
    let cut = chamfer_edges(&bar, &[edge], d).unwrap();
    assert_eq!(check(&cut), []);
    assert_eq!(
        (
            cut.faces().count(),
            cut.edges().count(),
            cut.vertices().count()
        ),
        (7, 15, 10)
    );
    // The lost prism has the triangle across the edge for its section
    // and slanted ends: its length is 4 on the edge and 4 + 2·d/2 where
    // the ends lean out by 1 in 2, so its three long edges average out.
    let section = d * d / 2.0;
    let lengths = (4.0 + 4.0 + (4.0 + d)) / 3.0;
    let whole = mass_properties(&bar).unwrap().volume;
    let left = mass_properties(&cut).unwrap().volume;
    assert!(
        (whole - left - section * lengths).abs() < 1e-9,
        "{} against {}",
        whole - left,
        section * lengths
    );
}
