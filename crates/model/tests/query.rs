//! Questions asked of a body: is a point in it, where does a ray pass
//! through it, and which of its points is nearest to another.

use std::f64::consts::PI;

use openkernel_geom::{Circle, Curve, Ellipse};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    block, clash, cone, contains_point, cylinder, distance_between, loft, nearest_point, ray_hits,
    sphere, subtract, tessellate, torus, Clash, Enclosure, FacetOptions, LoftOptions, Probe,
    QueryError,
};
use openkernel_topo::{Body, EntityRef};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

/// A block from (0, 0, 0) to (2, 4, 6).
fn brick() -> Body {
    block(&Frame::at(Vec3::new(1.0, 2.0, 0.0)), 2.0, 4.0, 6.0).unwrap()
}

/// A rod of radius 1 and height 4 cut off square to (1, 0, 1) through
/// (0, 0, 2): its top edge is an ellipse.
fn slanted() -> Body {
    let rod = cylinder(&Frame::world(), 1.0, 4.0).unwrap();
    let slant = Frame::from_z(Vec3::new(0.0, 0.0, 2.0), Vec3::new(1.0, 0.0, 1.0)).unwrap();
    subtract(&rod, &block(&slant, 8.0, 8.0, 4.0).unwrap()).unwrap()
}

/// A wall through a circle, a turned ellipse and a circle, on a spline
/// surface.
fn vase() -> Body {
    let sections: [Curve; 3] = [
        Circle::new(Point3::new(0.0, 0.0, 0.0), Z, X, 1.0)
            .unwrap()
            .into(),
        Ellipse::new(Point3::new(0.3, 0.0, 1.5), Z, Y, 1.6, 0.8)
            .unwrap()
            .into(),
        Circle::new(Point3::new(0.0, 0.2, 3.0), Z, X, 0.7)
            .unwrap()
            .into(),
    ];
    loft(&sections, &LoftOptions::default()).unwrap()
}

#[test]
fn points_in_on_and_out_of_solids() {
    let brick = brick();
    let probe = Probe::new(&brick).unwrap();
    assert_eq!(
        probe.contains(Point3::new(1.0, 2.0, 3.0)),
        Ok(Enclosure::Inside)
    );
    assert_eq!(
        probe.contains(Point3::new(1.0, 2.0, 7.0)),
        Ok(Enclosure::Outside)
    );
    assert_eq!(
        probe.contains(Point3::new(-1e-6, 2.0, 3.0)),
        Ok(Enclosure::Outside)
    );
    assert_eq!(
        probe.contains(Point3::new(1e-6, 2.0, 3.0)),
        Ok(Enclosure::Inside)
    );
    // On a face, on an edge and at a corner.
    for p in [
        Point3::new(1.0, 2.0, 6.0),
        Point3::new(0.0, 2.0, 6.0),
        Point3::new(0.0, 0.0, 6.0),
    ] {
        let Ok(Enclosure::On(face)) = probe.contains(p) else {
            panic!("{p:?} is on the brick");
        };
        assert!(brick.faces().any(|f| f == face));
    }
    // A ball with a hollow in it: the hollow is outside the solid.
    let ball = sphere(&Frame::world(), 2.0).unwrap();
    let shell = subtract(&ball, &sphere(&Frame::world(), 1.0).unwrap()).unwrap();
    assert_eq!(contains_point(&shell, Point3::ZERO), Ok(Enclosure::Outside));
    assert_eq!(
        contains_point(&shell, Point3::new(0.3, 0.4, 0.5)),
        Ok(Enclosure::Outside)
    );
    assert_eq!(
        contains_point(&shell, Point3::new(1.0, 1.0, 0.5)),
        Ok(Enclosure::Inside)
    );
    assert_eq!(
        contains_point(&shell, Point3::new(2.0, 1.0, 1.5)),
        Ok(Enclosure::Outside)
    );
    // Under the point of a cone and round the tube of a ring.
    let spike = cone(&Frame::world(), 1.0, 0.0, 2.0).unwrap();
    assert_eq!(
        contains_point(&spike, Point3::new(0.0, 0.05, 1.8)),
        Ok(Enclosure::Inside)
    );
    assert_eq!(
        contains_point(&spike, Point3::new(0.0, 0.2, 1.8)),
        Ok(Enclosure::Outside)
    );
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    assert_eq!(contains_point(&ring, Point3::ZERO), Ok(Enclosure::Outside));
    assert_eq!(
        contains_point(&ring, Point3::new(0.0, -3.2, 0.5)),
        Ok(Enclosure::Inside)
    );
    // And inside a wall on a spline surface.
    let vase = vase();
    assert_eq!(
        contains_point(&vase, Point3::new(0.3, 0.0, 1.5)),
        Ok(Enclosure::Inside)
    );
    assert_eq!(
        contains_point(&vase, Point3::new(1.3, 0.0, 1.5)),
        Ok(Enclosure::Outside)
    );
}

#[test]
fn rays_through_solids() {
    let brick = brick();
    // In at x = 0 and out at x = 2.
    let hits = ray_hits(&brick, Point3::new(-3.0, 2.0, 3.0), X * 5.0).unwrap();
    assert_eq!(hits.len(), 2);
    close(hits[0].distance, 3.0);
    close(hits[1].distance, 5.0);
    assert!(hits[0].normal.unwrap().distance(-X) < 1e-12);
    assert!(hits[1].normal.unwrap().distance(X) < 1e-12);
    assert!(hits[0].point.distance(Point3::new(0.0, 2.0, 3.0)) < 1e-12);
    // From inside, from on a face, and past the brick altogether.
    let from_inside = ray_hits(&brick, Point3::new(1.0, 2.0, 3.0), Z).unwrap();
    assert_eq!(from_inside.len(), 1);
    close(from_inside[0].distance, 3.0);
    let from_face = ray_hits(&brick, Point3::new(1.0, 2.0, 0.0), Z).unwrap();
    assert_eq!(from_face.len(), 2);
    assert_eq!(from_face[0].distance, 0.0);
    assert!(ray_hits(&brick, Point3::new(1.0, 2.0, 7.0), Z)
        .unwrap()
        .is_empty());
    assert!(ray_hits(&brick, Point3::new(5.0, 2.0, 3.0), Z)
        .unwrap()
        .is_empty());
    // Through an edge and through a corner: one hit for each place.
    let through_edge = ray_hits(&brick, Point3::new(-1.0, 2.0, 7.0), X - Z).unwrap();
    assert_eq!(through_edge.len(), 2);
    close(through_edge[0].distance, 2f64.sqrt());
    close(through_edge[1].distance, 3.0 * 2f64.sqrt());
    let at_corner = ray_hits(
        &brick,
        Point3::new(-1.0, -1.0, 7.0),
        Vec3::new(1.0, 1.0, -1.0),
    );
    assert_eq!(at_corner.unwrap().len(), 2);
    assert_eq!(
        ray_hits(&brick, Point3::ZERO, Vec3::ZERO),
        Err(QueryError::NoDirection)
    );
    // Four times through a ring, and once where a ray touches a ball.
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    let hits = ray_hits(&ring, Point3::new(-10.0, 0.0, 0.0), X).unwrap();
    let distances: Vec<f64> = hits.iter().map(|hit| hit.distance).collect();
    assert_eq!(distances.len(), 4);
    for (distance, expected) in distances.iter().zip([6.0, 8.0, 12.0, 14.0]) {
        close(*distance, expected);
    }
    let ins: Vec<bool> = (hits.iter())
        .map(|hit| hit.normal.unwrap().dot(X) < 0.0)
        .collect();
    assert_eq!(ins, [true, false, true, false]);
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    let touch = ray_hits(&ball, Point3::new(-5.0, 1.0, 0.0), X).unwrap();
    assert_eq!(touch.len(), 1);
    close(touch[0].distance, 5.0);
    // Down the axis of a cone: in at the apex, out through the base.
    let spike = cone(&Frame::world(), 1.0, 0.0, 2.0).unwrap();
    let hits = ray_hits(&spike, Point3::new(0.0, 0.0, 5.0), -Z).unwrap();
    assert_eq!(hits.len(), 2);
    close(hits[0].distance, 3.0);
    close(hits[1].distance, 5.0);
    assert!(hits[0].normal.is_none());
}

#[test]
fn nearest_points_of_a_brick() {
    let brick = brick();
    let probe = Probe::new(&brick).unwrap();
    // Over a face, beyond an edge and beyond a corner.
    let over = probe.nearest(Point3::new(1.0, 2.0, 8.0));
    assert!(matches!(over.on, EntityRef::Face(_)));
    close(over.distance, 2.0);
    assert!(over.point.distance(Point3::new(1.0, 2.0, 6.0)) < 1e-12);
    let beyond = probe.nearest(Point3::new(3.0, 2.0, 9.0));
    assert!(matches!(beyond.on, EntityRef::Edge(_)));
    close(beyond.distance, 10f64.sqrt());
    assert!(beyond.point.distance(Point3::new(2.0, 2.0, 6.0)) < 1e-12);
    let corner = probe.nearest(Point3::new(3.0, 5.0, 8.0));
    let EntityRef::Vertex(vertex) = corner.on else {
        panic!("nearest to a corner");
    };
    assert!(brick.position(vertex).distance(Point3::new(2.0, 4.0, 6.0)) < 1e-12);
    close(corner.distance, 6f64.sqrt());
    // From inside, the nearest face.
    let inside = probe.nearest(Point3::new(0.25, 2.0, 3.0));
    assert!(matches!(inside.on, EntityRef::Face(_)));
    close(inside.distance, 0.25);
    // On the brick already.
    close(probe.nearest(Point3::new(2.0, 1.0, 1.0)).distance, 0.0);
}

#[test]
fn nearest_points_of_round_solids() {
    let rod = cylinder(&Frame::world(), 1.0, 4.0).unwrap();
    let side = nearest_point(&rod, Point3::new(3.0, 0.0, 1.0)).unwrap();
    assert!(matches!(side.on, EntityRef::Face(_)));
    close(side.distance, 2.0);
    let rim = nearest_point(&rod, Point3::new(0.0, 4.0, 8.0)).unwrap();
    assert!(matches!(rim.on, EntityRef::Edge(_)));
    close(rim.distance, 5.0);
    assert!(rim.point.distance(Point3::new(0.0, 1.0, 4.0)) < 1e-12);
    // A ball, from outside and from inside.
    let ball = sphere(&Frame::at(Vec3::new(1.0, 1.0, 1.0)), 2.0).unwrap();
    close(
        nearest_point(&ball, Point3::new(1.0, 1.0, 6.0))
            .unwrap()
            .distance,
        3.0,
    );
    close(
        nearest_point(&ball, Point3::new(1.0, 2.5, 1.0))
            .unwrap()
            .distance,
        0.5,
    );
    // A cone: square to its side, and its apex from above.
    let spike = cone(&Frame::world(), 1.0, 0.0, 2.0).unwrap();
    let out = Vec3::new(2.0, 0.0, 1.0).normalized().unwrap();
    let from = Point3::new(0.5, 0.0, 1.0) + out * 0.75;
    let side = nearest_point(&spike, from).unwrap();
    assert!(matches!(side.on, EntityRef::Face(_)));
    close(side.distance, 0.75);
    assert!(side.point.distance(Point3::new(0.5, 0.0, 1.0)) < 1e-12);
    let tip = nearest_point(&spike, Point3::new(0.1, 0.0, 3.0)).unwrap();
    assert!(matches!(tip.on, EntityRef::Vertex(_)));
    close(tip.distance, 1.01f64.sqrt());
    // A ring, from its middle and from beyond it.
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    close(
        nearest_point(&ring, Point3::new(0.5, 0.0, 0.0))
            .unwrap()
            .distance,
        1.5,
    );
    close(
        nearest_point(&ring, Point3::new(0.0, -6.0, 0.0))
            .unwrap()
            .distance,
        2.0,
    );
    close(
        nearest_point(&ring, Point3::new(3.0, 0.0, 5.0))
            .unwrap()
            .distance,
        4.0,
    );
}

/// The distance from a point to a triangle.
fn to_triangle(p: Point3, [a, b, c]: [Point3; 3]) -> f64 {
    let to_side = |a: Point3, b: Point3| {
        let along = b - a;
        let t = ((p - a).dot(along) / along.norm_squared()).clamp(0.0, 1.0);
        (a + along * t).distance(p)
    };
    let normal = (b - a).cross(c - a);
    let foot = p - normal * ((p - a).dot(normal) / normal.norm_squared());
    let within = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|&(from, to)| (to - from).cross(foot - from).dot(normal) >= 0.0);
    if within {
        foot.distance(p)
    } else {
        to_side(a, b).min(to_side(b, c)).min(to_side(c, a))
    }
}

#[test]
fn nearest_points_agree_with_a_fine_mesh() {
    // The nearest point of a fine mesh of the body is no further from the
    // truth than the mesh is from the body.
    let chord = 2e-4;
    for (name, body) in [
        ("brick", brick()),
        ("slanted rod", slanted()),
        ("cone", cone(&Frame::world(), 1.0, 0.4, 2.0).unwrap()),
        ("ring", torus(&Frame::world(), 3.0, 1.0).unwrap()),
        ("vase", vase()),
    ] {
        let mesh = tessellate(&body, &FacetOptions::new(chord, 0.05)).unwrap();
        let probe = Probe::new(&body).unwrap();
        let bounds = probe.bounds();
        let (centre, across) = (
            bounds.min.lerp(bounds.max, 0.5),
            bounds.min.distance(bounds.max),
        );
        // Points spread round the body, inside it and out, by a fixed rule.
        for i in 0..40 {
            let k = i as f64;
            let turn = Vec3::new(
                (1.3 * k).sin(),
                (2.1 * k + 1.0).cos(),
                (0.7 * k + 2.0).sin(),
            );
            let p = centre + turn * (across * (0.1 + 0.02 * k));
            let found = probe.nearest(p);
            let meshed = (mesh.triangles.iter())
                .map(|t| to_triangle(p, t.map(|i| mesh.points[i as usize])))
                .fold(f64::INFINITY, f64::min);
            assert!(
                (found.distance - meshed).abs() <= 4.0 * chord,
                "{name}: from {p:?} found {} but the mesh is {meshed} away",
                found.distance
            );
            close(found.point.distance(p), found.distance);
            // The point found is on the body.
            assert!(
                matches!(probe.contains(found.point), Ok(Enclosure::On(_))),
                "{name} {p:?}"
            );
        }
    }
}

#[test]
fn the_rim_of_a_slanted_cut_is_an_ellipse() {
    // The top of the slanted rod is in the plane x + z = 2, and its rim is
    // the ellipse over the unit circle. From a point straight up from the
    // rim's highest point the nearest point of the body is on the rim.
    let body = slanted();
    let top = Point3::new(-1.0, 0.0, 3.0);
    let found = nearest_point(&body, top + Vec3::new(-0.3, 0.0, 0.4)).unwrap();
    assert!(matches!(found.on, EntityRef::Edge(_)));
    assert!(found.point.distance(top) < 1e-9);
    close(found.distance, 0.5);
    // Brute force round the rim from a point off to one side.
    let from = Point3::new(-0.2, 1.7, 2.9);
    let found = nearest_point(&body, from).unwrap();
    let brute = (0..200_000)
        .map(|i| {
            let angle = 2.0 * PI * i as f64 / 200_000.0;
            let (x, y) = (angle.cos(), angle.sin());
            Point3::new(x, y, 2.0 - x).distance(from)
        })
        .fold(f64::INFINITY, f64::min);
    assert!(matches!(found.on, EntityRef::Edge(_)));
    assert!(
        (found.distance - brute).abs() < 1e-8,
        "{} {brute}",
        found.distance
    );
}

/// A ball about a point.
fn ball_at(x: f64, y: f64, z: f64, radius: f64) -> Body {
    sphere(&Frame::at(Vec3::new(x, y, z)), radius).unwrap()
}

#[test]
fn how_far_apart_two_bodies_are() {
    let brick = brick();
    // Face to face, edge to edge and corner to corner with another block.
    let beside = block(&Frame::at(Vec3::new(5.0, 2.0, 1.0)), 2.0, 1.0, 1.0).unwrap();
    let gap = distance_between(&brick, &beside).unwrap();
    close(gap.distance, 2.0);
    close(gap.first.point.distance(gap.second.point), 2.0);
    close(gap.first.point.x, 2.0);
    close(gap.second.point.x, 4.0);
    let askew = block(&Frame::at(Vec3::new(4.0, 6.0, 8.0)), 2.0, 2.0, 2.0).unwrap();
    close(
        distance_between(&brick, &askew).unwrap().distance,
        6f64.sqrt(),
    );
    // A ball over the top face, and one out beyond an edge.
    let over = distance_between(&brick, &ball_at(1.0, 2.0, 9.0, 1.0)).unwrap();
    close(over.distance, 2.0);
    assert!(matches!(over.first.on, EntityRef::Face(_)));
    assert!(over.second.point.distance(Point3::new(1.0, 2.0, 8.0)) < 1e-9);
    let off = distance_between(&ball_at(5.0, 2.0, 10.0, 1.0), &brick).unwrap();
    close(off.distance, 4.0);
    assert!(matches!(off.second.on, EntityRef::Edge(_)));
    // Two balls, near and far, and one inside the other.
    for gap in [3.0, 1e-3, 1e-6] {
        let other = ball_at(0.6 * (3.0 + gap), 0.0, 0.8 * (3.0 + gap), 2.0);
        let found = distance_between(&ball_at(0.0, 0.0, 0.0, 1.0), &other).unwrap();
        assert!(
            (found.distance - gap).abs() < 1e-11,
            "{} for {gap}",
            found.distance
        );
    }
    let within = distance_between(&ball_at(0.5, 0.0, 0.0, 1.0), &ball_at(0.0, 0.0, 0.0, 3.0));
    close(within.unwrap().distance, 1.5);
    // Rods on skew axes: along x at z = 0 and along y at z = 5.
    let along_x = Frame::from_z(Vec3::new(-4.0, 0.0, 0.0), X).unwrap();
    let along_y = Frame::from_z(Vec3::new(0.3, -4.0, 5.0), Y).unwrap();
    let (low, high) = (
        cylinder(&along_x, 1.0, 8.0).unwrap(),
        cylinder(&along_y, 1.5, 8.0).unwrap(),
    );
    let found = distance_between(&low, &high).unwrap();
    close(found.distance, 2.5);
    assert!(found.first.point.distance(Point3::new(0.3, 0.0, 1.0)) < 1e-7);
    // A ball in the hole of a ring, and a rod's rim beside a ball.
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    close(
        distance_between(&ring, &ball_at(0.0, 0.0, 0.0, 1.0))
            .unwrap()
            .distance,
        1.0,
    );
    let rod = cylinder(&Frame::world(), 1.0, 4.0).unwrap();
    let rim = distance_between(&rod, &ball_at(4.0, 0.0, 8.0, 1.0)).unwrap();
    close(rim.distance, 4.0);
    assert!(matches!(rim.first.on, EntityRef::Edge(_)));
    assert!(rim.first.point.distance(Point3::new(1.0, 0.0, 4.0)) < 1e-7);
    // Bodies that cross are no distance apart.
    let through = block(&Frame::at(Vec3::new(2.0, 2.0, 1.0)), 2.0, 1.0, 1.0).unwrap();
    assert!(distance_between(&brick, &through).unwrap().distance < 1e-9);
}

#[test]
fn distances_agree_with_a_search_over_a_mesh() {
    // From every point of a mesh of one body, the nearest point of the
    // other: the least of those is a little more than the true distance.
    let tilted = Frame::from_z(Vec3::new(2.6, 0.4, 0.3), Vec3::new(0.3, 0.2, 1.0)).unwrap();
    let pairs = [
        (
            "vase and tilted block",
            vase(),
            block(&tilted, 1.0, 2.0, 2.0).unwrap(),
        ),
        ("vase and ball", vase(), ball_at(-1.9, 1.2, 1.4, 0.7)),
        (
            "slanted rod and ring",
            slanted(),
            torus(&Frame::at(Vec3::new(1.0, 0.5, 7.0)), 3.0, 1.0).unwrap(),
        ),
        (
            "cone and vase",
            cone(&Frame::at(Vec3::new(3.0, 0.0, 1.0)), 1.0, 0.0, 2.0).unwrap(),
            vase(),
        ),
    ];
    for (name, a, b) in pairs {
        let found = distance_between(&a, &b).unwrap();
        let mesh = tessellate(&a, &FacetOptions::new(1e-3, 0.05)).unwrap();
        let probe = Probe::new(&b).unwrap();
        let searched = (mesh.points.iter())
            .map(|&p| probe.nearest(p).distance)
            .fold(f64::INFINITY, f64::min);
        assert!(
            found.distance <= searched + 1e-9 && found.distance >= searched - 5e-3,
            "{name}: found {} but a search gives {searched}",
            found.distance
        );
        close(
            found.first.point.distance(found.second.point),
            found.distance,
        );
        // And the other way about is the same.
        let back = distance_between(&b, &a).unwrap();
        assert!(
            (back.distance - found.distance).abs() < 1e-7,
            "{name} back {}",
            back.distance
        );
    }
}

#[test]
fn bodies_apart_touching_overlapping_and_inside() {
    let brick = brick();
    assert_eq!(
        clash(&brick, &ball_at(1.0, 2.0, 9.0, 1.0)),
        Ok(Clash::Apart)
    );
    // Resting on the top face, on an edge and on a corner.
    assert_eq!(
        clash(&brick, &ball_at(1.0, 2.0, 7.0, 1.0)),
        Ok(Clash::Touching)
    );
    let s = 0.5f64.sqrt();
    assert_eq!(
        clash(&brick, &ball_at(2.0 + s, 2.0, 6.0 + s, 1.0)),
        Ok(Clash::Touching)
    );
    // Sunk a little into it.
    assert_eq!(
        clash(&brick, &ball_at(1.0, 2.0, 6.9, 1.0)),
        Ok(Clash::Overlapping)
    );
    // Blocks face to face, and overlapping.
    let beside = block(&Frame::at(Vec3::new(3.0, 2.0, 1.0)), 2.0, 1.0, 1.0).unwrap();
    assert_eq!(clash(&brick, &beside), Ok(Clash::Touching));
    let through = block(&Frame::at(Vec3::new(2.0, 2.0, 1.0)), 2.0, 1.0, 1.0).unwrap();
    assert_eq!(clash(&brick, &through), Ok(Clash::Overlapping));
    // One inside the other, either way round, and inside but touching.
    let small = ball_at(1.0, 2.0, 3.0, 0.5);
    assert_eq!(clash(&small, &brick), Ok(Clash::FirstInside));
    assert_eq!(clash(&brick, &small), Ok(Clash::SecondInside));
    assert_eq!(
        clash(&brick, &ball_at(1.0, 2.0, 3.0, 1.0)),
        Ok(Clash::Overlapping)
    );
    // Two balls that touch at a point, and a ball in the hole of a ring.
    assert_eq!(
        clash(&ball_at(0.0, 0.0, 0.0, 1.0), &ball_at(1.8, 0.0, 2.4, 2.0)),
        Ok(Clash::Touching)
    );
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    assert_eq!(clash(&ring, &ball_at(0.0, 0.0, 0.0, 1.5)), Ok(Clash::Apart));
    assert_eq!(
        clash(&ring, &ball_at(0.0, 0.0, 0.0, 2.0)),
        Ok(Clash::Touching)
    );
}
