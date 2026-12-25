//! Every edge of a convex solid with flat faces, rounded at once.
//!
//! What is left is every ball of the radius that fits inside the solid:
//! the solid shrunk by the radius and grown again. Its size follows from
//! the shrunk solid alone, by Steiner's formula: growing a convex solid of
//! volume V and area S by r gives volume V + S r + M r^2 + 4 pi r^3 / 3 and
//! area S + 2 M r + 4 pi r^2, where M is half the sum over its edges of
//! length times the angle between the normals of the two faces there.
//!
//! The shrunk solid is worked out here from the planes alone, corner by
//! corner, and never from the kernel's own solids. Where the radius is
//! large enough a face is rounded away altogether: the shrunk solid no
//! longer reaches it.

use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{blend_edges, block, mass_properties, subtract, tessellate, FacetOptions};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// A half space: the points `p` with `normal . p <= reach`.
#[derive(Clone, Copy)]
struct Side {
    normal: Vec3,
    reach: f64,
}

fn side(normal: Vec3, through: Point3) -> Side {
    let normal = normal.normalized().unwrap();
    Side {
        normal,
        reach: normal.dot(through - Point3::new(0.0, 0.0, 0.0)),
    }
}

/// Where three planes meet, if they meet in a point.
fn meet(a: Side, b: Side, c: Side) -> Option<Vec3> {
    let det = a.normal.dot(b.normal.cross(c.normal));
    if det.abs() < 1e-12 {
        return None;
    }
    Some(
        (b.normal.cross(c.normal) * a.reach
            + c.normal.cross(a.normal) * b.reach
            + a.normal.cross(b.normal) * c.reach)
            / det,
    )
}

/// The volume, the area and Steiner's M of the convex solid the sides
/// bound, each side moved in by `r`. Nothing if no solid is left.
fn shrunk(sides: &[Side], r: f64) -> Option<(f64, f64, f64)> {
    let sides: Vec<Side> = (sides.iter())
        .map(|s| Side {
            reach: s.reach - r,
            ..*s
        })
        .collect();
    let mut corners: Vec<Vec3> = Vec::new();
    for a in 0..sides.len() {
        for b in a + 1..sides.len() {
            for c in b + 1..sides.len() {
                let Some(p) = meet(sides[a], sides[b], sides[c]) else {
                    continue;
                };
                if sides.iter().all(|s| s.normal.dot(p) <= s.reach + 1e-9)
                    && corners.iter().all(|q| (*q - p).norm() > 1e-7)
                {
                    corners.push(p);
                }
            }
        }
    }
    // The corners on each side, in order round it.
    let mut faces: Vec<(Side, Vec<usize>)> = Vec::new();
    for s in &sides {
        let mut on: Vec<usize> = (0..corners.len())
            .filter(|&i| (s.normal.dot(corners[i]) - s.reach).abs() <= 1e-7)
            .collect();
        if on.len() < 3 {
            continue;
        }
        let middle = on.iter().fold(Vec3::ZERO, |sum, &i| sum + corners[i]) / on.len() as f64;
        let x = (corners[on[0]] - middle).normalized()?;
        let y = s.normal.cross(x);
        let angle = |i: usize| {
            let d = corners[i] - middle;
            d.dot(y).atan2(d.dot(x))
        };
        on.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
        faces.push((*s, on));
    }
    if faces.len() < 4 {
        return None;
    }
    let (mut volume, mut area, mut mean) = (0.0, 0.0, 0.0);
    for (n, (s, on)) in faces.iter().enumerate() {
        let mut twice = Vec3::ZERO;
        for i in 1..on.len() - 1 {
            twice += (corners[on[i]] - corners[on[0]]).cross(corners[on[i + 1]] - corners[on[0]]);
        }
        let face = 0.5 * twice.norm();
        area += face;
        volume += s.reach * face / 3.0;
        for i in 0..on.len() {
            let (a, b) = (on[i], on[(i + 1) % on.len()]);
            let other = (faces.iter().enumerate())
                .find(|(m, (_, there))| *m != n && there.contains(&a) && there.contains(&b))
                .map(|(_, (other, _))| other.normal)?;
            let turn = s.normal.dot(other).clamp(-1.0, 1.0).acos();
            // Each edge is met from both its faces.
            mean += 0.25 * (corners[a] - corners[b]).norm() * turn;
        }
    }
    (volume > 1e-9).then_some((volume, area, mean))
}

/// The solid with everything beyond a side cut away.
fn cut(body: &Body, s: Side) -> Body {
    let frame = Frame::from_z(Point3::new(0.0, 0.0, 0.0) + s.normal * s.reach, s.normal).unwrap();
    subtract(body, &block(&frame, 400.0, 400.0, 400.0).unwrap()).unwrap()
}

fn all_edges(body: &Body) -> Vec<EdgeId> {
    body.edges().collect()
}

/// Rounds every edge to `r` and holds the result to Steiner's formula.
fn assert_opened(name: &str, body: &Body, sides: &[Side], r: f64) -> Body {
    let (v, s, m) = shrunk(sides, r).unwrap();
    let volume = v + s * r + m * r * r + 4.0 * PI * r.powi(3) / 3.0;
    let area = s + 2.0 * m * r + 4.0 * PI * r * r;
    let round = blend_edges(body, &all_edges(body), r).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(check(&round), [], "{name}");
    let found = mass_properties(&round).unwrap();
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
    let mesh = tessellate(&round, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}: the facets do not close");
    round
}

fn flat_faces(body: &Body) -> usize {
    (body.faces())
        .filter(|&f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            matches!(
                surface.def.as_basic(),
                Some(openkernel_geom::Surface::Plane(_))
            )
        })
        .count()
}

/// The sides of the box from the origin to (`x`, `y`, `z`).
fn box_sides(x: f64, y: f64, z: f64) -> Vec<Side> {
    let o = Point3::new(0.0, 0.0, 0.0);
    let far = Point3::new(x, y, z);
    vec![
        side(-Vec3::X, o),
        side(Vec3::X, far),
        side(-Vec3::Y, o),
        side(Vec3::Y, far),
        side(-Vec3::Z, o),
        side(Vec3::Z, far),
    ]
}

fn box_from_origin(x: f64, y: f64, z: f64) -> Body {
    block(&Frame::at(Point3::new(0.5 * x, 0.5 * y, 0.0)), x, y, z).unwrap()
}

#[test]
fn the_oracle_knows_a_box() {
    let (v, s, m) = shrunk(&box_sides(20.0, 14.0, 10.0), 1.0).unwrap();
    assert!((v - 18.0 * 12.0 * 8.0).abs() < 1e-9);
    assert!((s - 2.0 * (18.0 * 12.0 + 12.0 * 8.0 + 8.0 * 18.0)).abs() < 1e-9);
    assert!((m - PI * (18.0 + 12.0 + 8.0)).abs() < 1e-9);
    assert!(shrunk(&box_sides(20.0, 14.0, 10.0), 5.0).is_none());
}

#[test]
fn a_box_with_a_corner_cut_off_aslant() {
    // The cut meets the three faces of the box at angles none of them
    // square. Up to radius 3 the slanted face is still there, smaller and
    // smaller; at 3 the ball in that corner touches it at one point; past
    // 3 it is rounded away and the solid is the box rounded everywhere.
    let mut sides = box_sides(20.0, 14.0, 10.0);
    let slant = side(Vec3::new(-2.0, -3.0, -6.0), Point3::new(6.0, 0.0, 0.0));
    sides.push(slant);
    let body = cut(&box_from_origin(20.0, 14.0, 10.0), slant);
    assert_eq!(check(&body), []);
    assert_eq!(body.faces().count(), 7);
    assert_eq!(body.edges().count(), 15);
    for r in [0.25, 1.0, 1.5, 2.5] {
        let round = assert_opened(&format!("radius {r}"), &body, &sides, r);
        assert_eq!(flat_faces(&round), 7, "radius {r}");
        assert_eq!(round.faces().count(), 7 + 15 + 10, "radius {r}");
    }
    for r in [3.0, 3.5, 4.0, 4.75] {
        let round = assert_opened(&format!("radius {r}"), &body, &sides, r);
        assert_eq!(flat_faces(&round), 6, "radius {r}");
        assert_eq!(round.faces().count(), 6 + 12 + 8, "radius {r}");
    }
}

#[test]
fn a_tapered_block_rounded_past_its_top() {
    // A block whose four sides lean in as they rise. With a radius large
    // enough the rounds of the two long sides meet below the top, which
    // is rounded away: what is left of the shrunk block is a hip roof.
    let lean = 15f64.to_radians();
    let (x, y, z) = (12.0, 8.0, 20.0);
    let mut sides = vec![
        side(-Vec3::Z, Point3::new(0.0, 0.0, 0.0)),
        side(Vec3::Z, Point3::new(0.0, 0.0, z)),
    ];
    let mut body = block(&Frame::at(Point3::new(0.0, 0.0, 0.0)), 2.0 * x, 2.0 * y, z).unwrap();
    for (out, through) in [
        (Vec3::X, Point3::new(x, 0.0, 0.0)),
        (-Vec3::X, Point3::new(-x, 0.0, 0.0)),
        (Vec3::Y, Point3::new(0.0, y, 0.0)),
        (-Vec3::Y, Point3::new(0.0, -y, 0.0)),
    ] {
        let wall = side(out * lean.cos() + Vec3::Z * lean.sin(), through);
        sides.push(wall);
        body = cut(&body, wall);
    }
    assert_eq!(check(&body), []);
    assert_eq!(body.faces().count(), 6);
    for r in [0.5, 2.0, 3.0] {
        let round = assert_opened(&format!("radius {r}"), &body, &sides, r);
        assert_eq!(flat_faces(&round), 6, "radius {r}");
    }
    for r in [3.5, 4.0, 5.0] {
        let round = assert_opened(&format!("radius {r}"), &body, &sides, r);
        // The bottom and the four sides; a round along each of the nine
        // edges of the hip roof and a ball at each of its six corners.
        assert_eq!(flat_faces(&round), 5, "radius {r}");
        assert_eq!(round.faces().count(), 5 + 9 + 6, "radius {r}");
    }
}

#[test]
fn a_wedge_whose_thin_end_is_rounded_away() {
    // A block with its top cut aslant down to a thin end face. Shrunk far
    // enough the slanted top and the bottom meet before the end does.
    let mut sides = box_sides(30.0, 12.0, 10.0);
    let slant = side(Vec3::new(8.0, 0.0, 30.0), Point3::new(0.0, 0.0, 10.0));
    sides.push(slant);
    let body = cut(&box_from_origin(30.0, 12.0, 10.0), slant);
    assert_eq!(check(&body), []);
    // The end face is 2 tall.
    for r in [0.25, 0.75, 1.5, 3.0] {
        assert_opened(&format!("radius {r}"), &body, &sides, r);
    }
}

/// Holds a solid rounded to half its thickness to what its flat core
/// gives: a polygon of the given area and length round, grown by `r`.
fn assert_flat(name: &str, body: &Body, area: f64, round: f64, r: f64) {
    let whole = blend_edges(body, &all_edges(body), r).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(check(&whole), [], "{name}");
    let volume = 2.0 * area * r + 0.5 * PI * r * r * round + 4.0 * PI * r.powi(3) / 3.0;
    let skin = 2.0 * area + PI * r * round + 4.0 * PI * r * r;
    let found = mass_properties(&whole).unwrap();
    assert!(
        (found.volume - volume).abs() <= 1e-9 * volume,
        "{name}: volume {} for {volume}",
        found.volume
    );
    assert!(
        (found.area - skin).abs() <= 1e-9 * skin,
        "{name}: area {} for {skin}",
        found.area
    );
    assert_eq!(flat_faces(&whole), 2, "{name}");
    let mesh = tessellate(&whole, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}: the facets do not close");
}

#[test]
fn a_plate_rounded_to_half_its_thickness() {
    // The four sides are rounded away: along each the top round and the
    // bottom round are the two halves of one half cylinder, and each
    // corner is a quarter of a ball.
    let body = box_from_origin(40.0, 30.0, 6.0);
    assert_flat("a plate", &body, 34.0 * 24.0, 2.0 * (34.0 + 24.0), 3.0);
    let whole = blend_edges(&body, &all_edges(&body), 3.0).unwrap();
    assert_eq!(whole.faces().count(), 2 + 4 + 4);
    // A hair thinner or thicker than twice the radius it is as it was:
    // rounded with its sides still there, or too thin for the ball.
    let thicker = box_from_origin(40.0, 30.0, 6.5);
    let sides = box_sides(40.0, 30.0, 6.5);
    let round = assert_opened("thicker", &thicker, &sides, 3.0);
    assert_eq!(flat_faces(&round), 6);
    let thinner = box_from_origin(40.0, 30.0, 5.5);
    assert!(blend_edges(&thinner, &all_edges(&thinner), 3.0).is_err());
}

#[test]
fn a_three_cornered_plate_rounded_to_half_its_thickness() {
    // A right triangle with legs 30 and 40, 4 thick. Its sides stand in
    // by the radius, which leaves the same triangle four fifths the size.
    let corners = [
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(30.0, 0.0, 0.0),
        Point3::new(0.0, 40.0, 0.0),
    ];
    let profile = openkernel_model::Profile::polygon(Vec3::Z, &corners).unwrap();
    let body = openkernel_model::extrude(&profile, Vec3::Z * 4.0).unwrap();
    assert_flat("a triangle", &body, 0.5 * 24.0 * 32.0, 96.0, 2.0);
}
