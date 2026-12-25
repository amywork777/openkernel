//! Rounds along a run of edges some of whose faces are drafted.
//!
//! Draft the sides of a block whose upright edges are rounded and each
//! corner round becomes part of a cone. A ball rolled along the block's foot
//! or its top rim then rolls between a plane and a cone at each corner, its
//! centre on a level circle about the cone's axis, and sweeps part of a
//! torus about that axis.

use openkernel_geom::{Plane, Surface};
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, draft_faces, mass_properties, subtract, tessellate, unite, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId, FaceId};
use std::f64::consts::PI;

const DRAFT: f64 = 5.0 * PI / 180.0;

/// A block standing on the plane z = `z0`, its middle on the z axis.
fn centred(x: f64, y: f64, z: f64, z0: f64) -> Body {
    block(&Frame::at(Point3::new(0.0, 0.0, z0)), x, y, z).unwrap()
}

/// The block with its four upright edges rounded to `r`.
fn rounded_plan(x: f64, y: f64, z: f64, z0: f64, r: f64) -> Body {
    let body = centred(x, y, z, z0);
    let uprights: Vec<EdgeId> = (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            (a.z - b.z).abs() > 1e-9
        })
        .collect();
    assert_eq!(uprights.len(), 4);
    blend_edges(&body, &uprights, r).unwrap()
}

/// Every side of an upright prism leant in by `angle` as it rises, hinged
/// where it crosses the plane z = `z`.
fn drafted(body: &Body, angle: f64, z: f64) -> Body {
    let sides: Vec<FaceId> = (body.faces())
        .filter(|&f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            match surface.def.as_basic() {
                Some(Surface::Plane(p)) => p.normal.dot(Vec3::Z).abs() < 0.9,
                _ => true,
            }
        })
        .collect();
    let neutral = Plane::new(Point3::new(0.0, 0.0, z), Vec3::Z, Vec3::X).unwrap();
    draft_faces(body, &sides, &neutral, Vec3::Z, angle).unwrap()
}

/// The edges lying in the plane z = `z` within `reach` of the z axis in x.
fn level(body: &Body, z: f64, reach: f64) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let Some(ends) = body.edge_ends(e) else {
                return false;
            };
            ends.iter().all(|&v| {
                let p = body.position(v);
                (p.z - z).abs() < 1e-9 && p.x.abs() < reach
            })
        })
        .collect()
}

fn assert_mass(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = mass_properties(body).unwrap();
    assert!(
        (found.volume - volume).abs() <= 1e-9 * volume,
        "{name}: volume {} for {volume}",
        found.volume
    );
    assert!(
        (found.area - area).abs() <= 1e-9 * area,
        "{name}: area {} for {area}",
        found.area
    );
    let mesh = tessellate(body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}: the facets do not close");
}

/// The area and the perimeter of a rectangle 2a by 2b grown by `rho`.
fn grown(a: f64, b: f64, rho: f64) -> (f64, f64) {
    (
        4.0 * a * b + 4.0 * (a + b) * rho + PI * rho * rho,
        4.0 * (a + b) + 2.0 * PI * rho,
    )
}

/// The volume and the area of the side of a prism on a rectangle 2a by 2b
/// grown by `rho0`, drafted by [DRAFT] over a height `h`.
fn drafted_prism(a: f64, b: f64, rho0: f64, h: f64) -> (f64, f64, f64) {
    let t = DRAFT.tan();
    let rho1 = rho0 - h * t;
    // A(rho) integrated over the height, rho falling linearly.
    let volume = 4.0 * a * b * h
        + 4.0 * (a + b) * (rho0 + rho1) / 2.0 * h
        + PI * (rho0 * rho0 + rho0 * rho1 + rho1 * rho1) / 3.0 * h;
    let side = (4.0 * (a + b) * h + 2.0 * PI * (rho0 + rho1) / 2.0 * h) / DRAFT.cos();
    (volume, side, rho1)
}

/// The section of a round of radius `r` in a wedge of angle `wedge` between
/// its faces: its area, its first moment along the bisector from the edge,
/// and the same two of its arc less the two flats it takes the place of.
fn section(r: f64, wedge: f64) -> (f64, f64, f64, f64) {
    let h = wedge / 2.0;
    let phi = PI - wedge;
    let t = r / h.tan();
    let area = r * r * (1.0 / h.tan() - phi / 2.0);
    let moment = r.powi(3)
        * (h.cos() * (1.0 + h.cos().powi(2)) / (3.0 * h.sin().powi(2)) - phi / (2.0 * h.sin())
            + 2.0 / 3.0 * h.cos());
    let length = phi * r - 2.0 * t;
    let line_moment = r * r * (phi / h.sin() - 2.0 * h.cos()) - t * t * h.cos();
    (area, moment, length, line_moment)
}

/// A plate with a drafted boss standing on it, as moulded parts have.
fn boss() -> Body {
    let boss = drafted(&rounded_plan(30.0, 20.0, 12.0, 5.0, 5.0), DRAFT, 5.0);
    unite(&centred(60.0, 50.0, 5.0, 0.0), &boss).unwrap()
}

#[test]
fn the_root_of_a_drafted_boss() {
    let body = boss();
    let root = level(&body, 5.0, 29.0);
    assert_eq!(root.len(), 8);
    let rounded = blend_edges(&body, &root, 2.0).unwrap();

    let (a, b, rho0, r) = (10.0, 5.0, 5.0, 2.0);
    let (prism, side, rho1) = drafted_prism(a, b, rho0, 12.0);
    let h = PI / 4.0 + DRAFT / 2.0;
    let (area, moment, length, line_moment) = section(r, PI / 2.0 + DRAFT);
    let run = 4.0 * (a + b) + 2.0 * PI * rho0;
    let volume = 60.0 * 50.0 * 5.0 + prism + area * run + 2.0 * PI * moment * h.cos();
    let plain =
        2.0 * 60.0 * 50.0 + 2.0 * 110.0 * 5.0 - grown(a, b, rho0).0 + grown(a, b, rho1).0 + side;
    let surface = plain + length * run + 2.0 * PI * line_moment * h.cos();
    assert_mass("root", &rounded, volume, surface);
}

#[test]
fn the_top_rim_of_a_drafted_boss() {
    let body = boss();
    let rim = level(&body, 17.0, 29.0);
    assert_eq!(rim.len(), 8);
    let rounded = blend_edges(&body, &rim, 1.5).unwrap();
    assert_eq!(check(&rounded), []);
    let before = mass_properties(&body).unwrap();
    let after = mass_properties(&rounded).unwrap();

    // The round takes its section away along the rim, where the faces meet
    // at 90 degrees and the draft inside the material.
    let (a, b, r) = (10.0, 5.0, 1.5);
    let rho1 = 5.0 - 12.0 * DRAFT.tan();
    let h = PI / 4.0 + DRAFT / 2.0;
    let (area, moment, length, line_moment) = section(r, PI / 2.0 + DRAFT);
    let run = 4.0 * (a + b) + 2.0 * PI * rho1;
    // The section's centroid lies inwards of the rim.
    let volume = before.volume - (area * run - 2.0 * PI * moment * h.cos());
    let surface = before.area + length * run - 2.0 * PI * line_moment * h.cos();
    assert_mass("top rim", &rounded, volume, surface);
    assert!(after.volume < before.volume);
}

#[test]
fn the_floor_of_a_drafted_pocket() {
    // The tool goes on past the block's top, so that the mouth is cut clean.
    let tool = drafted(&rounded_plan(30.0, 20.0, 14.0, 8.0, 5.0), -DRAFT, 8.0);
    let body = subtract(&centred(60.0, 50.0, 20.0, 0.0), &tool).unwrap();
    let floor = level(&body, 8.0, 29.0);
    assert_eq!(floor.len(), 8);
    let rounded = blend_edges(&body, &floor, 2.0).unwrap();
    assert_eq!(check(&rounded), []);
    let before = mass_properties(&body).unwrap();

    // The floor and the walls meet at 90 degrees plus the draft, in the
    // pocket; the round fills its section along the floor's rim, and its
    // centroid lies inwards of the rim.
    let (a, b, rho0, r) = (10.0, 5.0, 5.0, 2.0);
    let h = PI / 4.0 + DRAFT / 2.0;
    let (area, moment, length, line_moment) = section(r, PI / 2.0 + DRAFT);
    let run = 4.0 * (a + b) + 2.0 * PI * rho0;
    let volume = before.volume + area * run - 2.0 * PI * moment * h.cos();
    let surface = before.area + length * run - 2.0 * PI * line_moment * h.cos();
    assert_mass("pocket floor", &rounded, volume, surface);
}

/// A turn about a skew axis and a move, so that nothing lies along an axis
/// of the model.
fn turn() -> Transform {
    Transform::rotation(Point3::new(0.3, -1.1, 0.7), Vec3::new(1.0, -2.0, 0.5), 0.83)
        .unwrap()
        .then(&Transform::translation(Vec3::new(-17.0, 4.5, 9.25)))
}

#[test]
fn any_way_up() {
    // The same three rounds on bodies turned in space: where a straight
    // round ends against a corner's cone the two faces touch at one point,
    // which is to be seen however the body lies.
    let pocket = {
        let tool = drafted(&rounded_plan(30.0, 20.0, 14.0, 8.0, 5.0), -DRAFT, 8.0);
        subtract(&centred(60.0, 50.0, 20.0, 0.0), &tool).unwrap()
    };
    for (name, body, z, r) in [
        ("root", boss(), 5.0, 2.0),
        ("top rim", boss(), 17.0, 1.5),
        ("pocket floor", pocket, 8.0, 2.0),
    ] {
        let edges = level(&body, z, 29.0);
        assert_eq!(edges.len(), 8, "{name}");
        let upright = mass_properties(&blend_edges(&body, &edges, r).unwrap()).unwrap();
        // Entities keep their names through a rigid motion.
        let mut turned = body.clone();
        turned.transform(&turn());
        let rounded = blend_edges(&turned, &edges, r).unwrap();
        assert_mass(
            &format!("{name}, turned"),
            &rounded,
            upright.volume,
            upright.area,
        );
    }
}

#[test]
fn an_upright_block_with_rounded_corners_any_way_up() {
    // Before drafting: the corners are cylinders and the round of the top
    // rim turns about their axes. Turned in space this was refused.
    let body = rounded_plan(30.0, 20.0, 12.0, 0.0, 5.0);
    let rim = level(&body, 12.0, 29.0);
    assert_eq!(rim.len(), 8);
    let before = mass_properties(&body).unwrap();
    let (a, b, rho, r) = (10.0, 5.0, 5.0, 1.5);
    let (area, moment, length, line_moment) = section(r, PI / 2.0);
    let h = PI / 4.0;
    let run = 4.0 * (a + b) + 2.0 * PI * rho;
    let volume = before.volume - (area * run - 2.0 * PI * moment * h.cos());
    let surface = before.area + length * run - 2.0 * PI * line_moment * h.cos();
    assert_mass(
        "upright",
        &blend_edges(&body, &rim, r).unwrap(),
        volume,
        surface,
    );
    let mut turned = body.clone();
    turned.transform(&turn());
    assert_mass(
        "turned",
        &blend_edges(&turned, &rim, r).unwrap(),
        volume,
        surface,
    );
}
