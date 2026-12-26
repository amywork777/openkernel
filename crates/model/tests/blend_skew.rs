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
use openkernel_topo::{check, Body};
use std::f64::consts::PI;

/// A prism `height` tall on a rhombus of side `side` whose corner at the
/// origin turns through `angle` inside, one side along x.
fn rhombus(angle: f64, side: f64, height: f64) -> Body {
    let (c, s) = (side * angle.cos(), side * angle.sin());
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let sides = [(side, 0.0), (side + c, s), (c, s), (0.0, 0.0)]
        .map(|(x, y)| ProfileSide::Line { to: p(x, y) });
    let profile = Profile::new(p(0.0, 0.0), Vec3::Z, &sides).unwrap();
    extrude(&profile, Vec3::Z * height).unwrap()
}

/// The volume and the area of the prism of [`rhombus`] with the upright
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
        let body = rhombus(angle, side, height);
        assert_eq!(check(&body), []);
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
        let chosen = [edge(side / 2.0, 0.0, height), edge(0.0, 0.0, height / 2.0)];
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
