//! Two rounds that meet at a corner that is not square in plan.
//!
//! An upright edge of a prism and one edge of its top, rounded alike, at a
//! corner whose two walls stand at some angle other than a right one. The
//! two rounds are cylinders of one radius whose axes cross, so they meet
//! along part of an ellipse, and that ellipse touches what it comes to
//! without crossing it: the top's edge of the upright round where the
//! corner is sharper than square, the edge the level round has on the far
//! wall where it is blunter. A touch is a double root, which rounding
//! leaves open by the square root of itself, and the cut was refused for
//! having two vertices there. At a square corner the touch is at a vertex
//! of the walls and was found there.

use openkernel_math::{Point3, Vec3};
use openkernel_model::{
    blend_edges, extrude, mass_properties, tessellate, FacetOptions, Profile, ProfileSide,
};
use openkernel_topo::{check, Body, EdgeId};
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

/// The outline of a rhombus of side `side` whose corner at the origin
/// turns through `angle` inside, one side along x.
fn rhombus(angle: f64, side: f64) -> [(f64, f64); 4] {
    let (c, s) = (side * angle.cos(), side * angle.sin());
    [(0.0, 0.0), (side, 0.0), (side + c, s), (c, s)]
}

/// The edge of `body` whose middle is at a point.
fn edge_at(body: &Body, x: f64, y: f64, z: f64) -> EdgeId {
    let found: Vec<_> = (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            a.lerp(b, 0.5).distance(Point3::new(x, y, z)) < 1e-9
        })
        .collect();
    assert_eq!(found.len(), 1);
    found[0]
}

/// The volume and the area of the prism on a [`rhombus`] with the upright
/// edge at the origin and the top edge along x rounded to radius `r`.
///
/// The upright round takes the corner of the plan outside a circle that
/// touches both walls, all the way up. The level round takes a spandrel
/// all along its edge, which the two far walls, being parallel, cut to
/// the edge's own length at every depth. What both take is counted once:
/// over the plan's corner, as deep as the level round goes, out to where
/// the level round stops or the far wall is reached, whichever is first.
/// With `y = r (1 - cos t)` the distance in from the level edge, that is
/// at `t` a quarter turn where the corner is no blunter than square, and
/// where the upright round touches the far wall where it is.
fn rounded(angle: f64, side: f64, height: f64, r: f64) -> (f64, f64) {
    let (half, cot) = (1.0 / (angle / 2.0).tan(), 1.0 / angle.tan());
    let q = 1.0 - PI / 4.0;
    let t = (PI - angle).min(PI / 2.0);
    let (s, c) = (t.sin(), t.cos());
    // The integrals of sin² and sin³ up to `t`.
    let squared = t / 2.0 - (2.0 * t).sin() / 4.0;
    let cubed = 2.0 / 3.0 - c + c.powi(3) / 3.0;
    let corner = r * r * (half - (PI - angle) / 2.0);
    let both = (half - cot) * (1.0 - c - squared) - squared + cubed + cot * s * s / 2.0
        - cot * s.powi(3) / 3.0;
    let plan = side * side * angle.sin();
    let volume = plan * height - height * corner - side * q * r * r + both * r.powi(3);
    // The part of the plan's corner within the level round's reach.
    let within = (half - cot) * (1.0 - c) - squared + cot * s * s / 2.0;
    let top = plan - side * r - corner + within * r * r;
    let bottom = plan - corner;
    let beside = (side - r * half) * (height - r);
    // The level round runs out through the far wall beyond the upright
    // round where the corner is blunter than square, and through the wall
    // at its other end, square to neither.
    let far = (side - r * half) * height - r * r / angle.sin() * (q - (1.0 - c - squared));
    let end = side * height - q * r * r / angle.sin();
    let opposite = side * height;
    let upright = r * (PI - angle) * height - r * r * (t - (1.0 - c));
    let level = r * side * PI / 2.0 + r * r * (cot * (t - s) - half * t + 1.0 - c);
    let area = top + bottom + beside + far + end + opposite + upright + level;
    (volume, area)
}

#[test]
fn a_top_edge_and_an_upright_edge_at_a_corner_that_is_not_square() {
    let (side, height) = (12.0, 10.0);
    for degrees in [
        30.0, 45.0, 60.0, 70.0, 80.0, 89.0, 90.0, 91.0, 100.0, 110.0, 120.0, 135.0, 150.0,
    ] {
        let angle = f64::to_radians(degrees);
        let body = prism(&rhombus(angle, side), height);
        assert_eq!(check(&body), []);
        let chosen = [
            edge_at(&body, side / 2.0, 0.0, height),
            edge_at(&body, 0.0, 0.0, height / 2.0),
        ];
        for r in [0.4, 1.0] {
            let name = format!("{degrees} degrees, radius {r}");
            let round = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(check(&round), [], "{name}");
            assert_eq!(round.faces().count(), 8, "{name}");
            let (volume, area) = rounded(angle, side, height, r);
            let found = mass_properties(&round).unwrap();
            assert!(
                (found.volume - volume).abs() < 1e-9 * volume,
                "{name}: volume {} for {volume}",
                found.volume
            );
            assert!(
                (found.area - area).abs() < 1e-9 * area,
                "{name}: area {} for {area}",
                found.area
            );
            assert!(
                tessellate(&round, &FacetOptions::new(r * 0.05, 0.1))
                    .unwrap()
                    .is_closed(),
                "{name}"
            );
        }
    }
}

/// The volume and the area of a prism with the three edges of one corner
/// of its top rounded to radius `r`: the upright one and the two of the
/// top, which are `lengths` long and come at their far ends to walls that
/// stand at the angles `far` to them. The corner turns through `angle`
/// inside; `plan` and `around` are the area and the perimeter of the
/// outline.
///
/// The three rounds meet in a ball whose centre is a radius from the top
/// and from both walls. Each round begins at the plane through that centre
/// square to its edge, `r cot(angle / 2)` along a top edge and `r` down
/// the upright one, and what lies between the three planes and the corner
/// is three pyramids from the centre, one on each face, less the part of
/// the ball that fills the corner: the part of a sphere whose solid angle
/// is that of the corner's outward normals, pi less the angle. A round
/// that runs out through a wall not square to it is longer or shorter by
/// its depth times the cotangent of the wall's angle, all over its
/// section, whose moment about the wall its edge is on is
/// `(5/6 - pi/4) r^3`.
fn ball_corner(
    angle: f64,
    far: [f64; 2],
    lengths: [f64; 2],
    height: f64,
    r: f64,
    plan: f64,
    around: f64,
) -> (f64, f64) {
    let q = 1.0 - PI / 4.0;
    let half = 1.0 / (angle / 2.0).tan();
    let start = r * half;
    let moment = r.powi(3) * (5.0 / 6.0 - PI / 4.0);
    let upright = r * r * (half - (PI - angle) / 2.0);
    let mut taken = upright * (height - r) + r.powi(3) * half - r.powi(3) / 3.0 * (PI - angle);
    // The ball, the upright round, and the top less two strips that share
    // a parallelogram at the corner; the bottom less the upright round's
    // section.
    let mut area = 2.0 * plan + around * height;
    area += r * r * (PI - angle) + r * (PI - angle) * (height - r);
    area += r * r / angle.sin() - upright;
    for (length, far) in lengths.into_iter().zip(far) {
        let cot = 1.0 / far.tan();
        taken += q * r * r * (length - start) - cot * moment;
        // The round itself, the strip of the top, the wall beside the
        // edge cut back to a rectangle, and the section on the far wall.
        area += r * PI / 2.0 * (length - start) - r * r * cot * (PI / 2.0 - 1.0);
        area -= r * length - r * r / 2.0 * (1.0 / angle.tan() + cot);
        area -= length * height - (length - start) * (height - r);
        area -= q * r * r / far.sin();
    }
    (plan * height - taken, area)
}

/// Rounds the three edges at the first corner of an outline and compares
/// the result with [`ball_corner`].
fn three_at_a_corner(name: &str, outline: &[(f64, f64)], height: f64, r: f64) {
    let n = outline.len();
    let at = |i: usize| Vec3::new(outline[i % n].0, outline[i % n].1, 0.0);
    let turn = |i: usize| {
        let (back, on) = (at(i + n - 1) - at(i), at(i + 1) - at(i));
        (back.dot(on) / (back.norm() * on.norm())).acos()
    };
    let lengths = [at(1).distance(at(0)), at(n - 1).distance(at(0))];
    let plan = (0..n).map(|i| at(i).cross(at(i + 1)).z).sum::<f64>() / 2.0;
    let around = (0..n).map(|i| at(i).distance(at(i + 1))).sum::<f64>();
    let body = prism(outline, height);
    assert_eq!(check(&body), [], "{name}");
    let middle = |i: usize| at(0).lerp(at(i), 0.5);
    let chosen = [
        edge_at(&body, middle(1).x, middle(1).y, height),
        edge_at(&body, middle(n - 1).x, middle(n - 1).y, height),
        edge_at(&body, at(0).x, at(0).y, height / 2.0),
    ];
    let round = blend_edges(&body, &chosen, r).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_eq!(check(&round), [], "{name}");
    assert_eq!(round.faces().count(), n + 2 + 4, "{name}");
    let (volume, area) = ball_corner(
        turn(0),
        [turn(1), turn(n - 1)],
        lengths,
        height,
        r,
        plan,
        around,
    );
    let found = mass_properties(&round).unwrap();
    assert!(
        (found.volume - volume).abs() < 1e-9 * volume,
        "{name}: volume {} for {volume}",
        found.volume
    );
    assert!(
        (found.area - area).abs() < 1e-9 * area,
        "{name}: area {} for {area}",
        found.area
    );
    assert!(
        tessellate(&round, &FacetOptions::new(r * 0.05, 0.1))
            .unwrap()
            .is_closed(),
        "{name}"
    );
}

#[test]
fn three_rounds_that_meet_in_a_ball_at_a_corner_that_is_not_square() {
    for degrees in [60.0, 80.0, 86.0, 90.0, 100.0, 120.0] {
        for r in [0.5, 1.0, 2.0] {
            let name = format!("rhombus of {degrees} degrees, radius {r}");
            three_at_a_corner(&name, &rhombus(f64::to_radians(degrees), 12.0), 10.0, r);
        }
    }
}

/// A wall of the trapezoid leans 4 degrees from square to its front. The
/// round of the front's top edge begins at the plane through the ball's
/// centre, and the edge the corner's tool leaves on the front wall runs on
/// from there along the line the round touches that wall in. The middle
/// of that edge is on the round's cylinder, on the line of one side of
/// the round's face and beyond its end, and whether it is in the face was
/// asked by a path whose first leg runs along that side. At some radii the
/// side's two ends are a rounding apart about the axis, each leg of the
/// path took its own view of which side of it the path's corner was on,
/// and the point was found in the face: the cut was refused for not
/// closing, at 2.4, 2.470998 and 3 and not at 2 or 2.5.
#[test]
fn three_rounds_at_a_corner_of_a_trapezoid_at_any_radius() {
    let outline = [(0.0, 0.0), (28.079, 0.0), (24.835, 7.858), (0.546, 7.858)];
    for r in [0.5, 1.0, 2.0, 2.4, 2.470998, 2.5, 3.0] {
        three_at_a_corner(&format!("radius {r}"), &outline, 12.843, r);
    }
}

/// The box on three edges `a` that leave one corner, each face a
/// parallelogram.
fn slanted_box(a: [Vec3; 3]) -> Body {
    let normal = a[0].cross(a[1]).normalized().unwrap();
    let sides = [a[0], a[0] + a[1], a[1], Vec3::ZERO].map(|to| ProfileSide::Line { to });
    let profile = Profile::new(Vec3::ZERO, normal, &sides).unwrap();
    extrude(&profile, a[2]).unwrap()
}

/// The volume and the area of a [`slanted_box`] with the three edges at
/// the corner they leave rounded to radius `r`.
///
/// The ball rests on the three faces, its centre `r` inside each. The
/// plane through the centre square to an edge is where that edge's round
/// begins: `foot` along the edge from the corner, which is behind the
/// corner where it comes out negative. Each round is a spandrel carried
/// along its edge from there to the far face, which is parallel to the
/// face across the corner from the edge and so cuts the spandrel on a
/// slant: its volume is the spandrel's area by its length along the line
/// of its centroid, and the area of the round is its arc by its mean
/// length. What is left at the corner is what the three faces and the
/// three planes across enclose less the ball's share of it: three
/// pyramids from the ball's centre, each `r` high on a kite made of two
/// right triangles, one to each edge of its face, less the ball over the
/// spherical triangle between the three points where it rests. A foot
/// behind the corner makes its triangles count against the rest, as they
/// should: there the round has taken the corner and more.
///
/// A face at the corner loses its kite and a strip beside each of its two
/// edges, as wide as the round reaches and cut at the far end along the
/// face's own slant. The far face loses the spandrel as it is cut there.
fn rounded_slanted_box(a: [Vec3; 3], r: f64) -> (f64, f64) {
    let lengths = a.map(|v| v.norm());
    let e = [0, 1, 2].map(|i| a[i] / lengths[i]);
    // The way out of the material through the face across from each edge.
    let n = [0, 1, 2].map(|k| {
        let m = e[(k + 1) % 3].cross(e[(k + 2) % 3]).normalized().unwrap();
        if m.dot(e[k]) > 0.0 {
            -m
        } else {
            m
        }
    });
    let det = n[0].dot(n[1].cross(n[2]));
    let to_centre = (n[1].cross(n[2]) + n[2].cross(n[0]) + n[0].cross(n[1])) * (-r / det);
    let solid_angle = 2.0
        * (det.abs() / (1.0 + n[0].dot(n[1]) + n[1].dot(n[2]) + n[2].dot(n[0])))
            .atan()
            .rem_euclid(PI);
    let mut taken = -r.powi(3) * solid_angle / 3.0;
    let mut area = r * r * solid_angle;
    for k in 0..3 {
        area += 2.0 * a[(k + 1) % 3].cross(a[(k + 2) % 3]).norm();
    }
    for i in 0..3 {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let foot = e[i].dot(to_centre);
        let turn = n[j].dot(n[k]).acos();
        let inside = PI - turn;
        let cot = 1.0 / (inside / 2.0).tan();
        let (out, reach) = (r / (inside / 2.0).sin(), r * cot);
        let (kite, sector) = (r * r * cot, r * r * turn / 2.0);
        let spandrel = kite - sector;
        // The centroids along the line that halves the edge's angle.
        let of_kite = (out + reach * (inside / 2.0).cos()) / 3.0;
        let of_sector = out - 4.0 * r * (turn / 2.0).sin() / (3.0 * turn);
        let centroid = (kite * of_kite - sector * of_sector) / spandrel;
        let halving = -(n[j] + n[k]).normalized().unwrap();
        let slant = halving.dot(n[i]) / e[i].dot(n[i]);
        let run = lengths[i] - foot;
        taken += r * r * foot * cot / 3.0 + spandrel * (run - centroid * slant);
        area -= spandrel / e[i].dot(n[i]).abs();
        area += r * (turn * run - (turn * out - 2.0 * r * (turn / 2.0).sin()) * slant);
        for other in [j, k] {
            let cos = e[i].dot(e[other]);
            let lean = cos / (1.0 - cos * cos).sqrt();
            area -= r * foot * cot / 2.0 + reach * run + reach * reach * lean / 2.0;
        }
    }
    (a[0].dot(a[1].cross(a[2])).abs() - taken, area)
}

/// Three rounds at a corner of a box none of whose corners is square,
/// from sharp to nearly flat in plan and with the third edge upright,
/// leaning, and leaning so far that the ball rests behind the corner: its
/// centre is then on the far side of the plane across an edge at the
/// corner, and the corner piece reaches back past the corner along that
/// edge.
#[test]
fn three_rounds_at_a_corner_of_a_slanted_box() {
    for plan in [
        30.0, 45.0, 60.0, 90.0, 120.0, 135.0, 147.0, 155.0, 165.0_f64,
    ] {
        for rise in [
            Vec3::new(0.0, 0.0, 9.0),
            Vec3::new(2.0, 1.5, 9.0),
            Vec3::new(9.0, 0.0, -5.0),
            Vec3::new(9.62, 0.0, -2.74),
        ] {
            let name = format!("plan {plan}, rise {rise:?}");
            let (sin, cos) = plan.to_radians().sin_cos();
            let a = [
                Vec3::new(8.0, 0.0, 0.0),
                Vec3::new(8.0 * cos, 8.0 * sin, 0.0),
                rise,
            ];
            let body = slanted_box(a);
            let edges = a.map(|v| edge_at(&body, v.x / 2.0, v.y / 2.0, v.z / 2.0));
            let r = 0.4;
            let (volume, area) = rounded_slanted_box(a, r);
            let done = blend_edges(&body, &edges, r).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(check(&done).is_empty(), "{name}");
            assert_eq!(done.faces().count(), 10, "{name}");
            let found = mass_properties(&done).unwrap();
            assert!(
                (found.volume - volume).abs() < 1e-9 * volume,
                "{name}: volume {} for {volume}",
                found.volume
            );
            assert!(
                (found.area - area).abs() < 1e-9 * area,
                "{name}: area {} for {area}",
                found.area
            );
        }
    }
}
