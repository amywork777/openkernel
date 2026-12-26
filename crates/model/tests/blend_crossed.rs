//! Edges used up between the balls at their two ends.
//!
//! Where a short edge runs between two corners, the ball that rests at one
//! end can lie beyond the ball that rests at the other: nothing of the edge
//! is left to roll along, and the round there is another shape altogether.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, intersect, mass_properties, sphere, tessellate, unite, FacetOptions,
};
use openkernel_topo::{check, compare, Body};

/// Spherical walls through one point, the first two united and the rest
/// cut from them, with the radius to round every edge by: spent synthetic
/// development fixtures, kept without rounding.
fn fans() -> Vec<(Body, f64)> {
    include_str!("fixtures/crossed-sphere-fans.txt")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let values: Vec<f64> = line
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            assert_eq!(values[1], 1.);
            let origin = Vec3::new(values[3], values[4], values[5]);
            let frame = Frame::from_z(origin, Vec3::new(values[6], values[7], values[8])).unwrap();
            let walls: Vec<_> = values[9..]
                .chunks_exact(9)
                .map(|s| {
                    assert_eq!(s[0], 0.);
                    let normal = frame.vector(s[1], s[2], s[3]);
                    sphere(&Frame::at(origin - normal * s[7]), s[7]).unwrap()
                })
                .collect();
            assert_eq!(walls.len() as f64, values[0]);
            let body = walls[2..]
                .iter()
                .fold(unite(&walls[0], &walls[1]).unwrap(), |b, w| {
                    intersect(&b, w).unwrap()
                });
            (body, values[2])
        })
        .collect()
}

#[test]
fn an_edge_used_up_between_its_end_balls_is_not_taken_the_long_way_round() {
    let fans = fans();
    assert_eq!(fans.len(), 2);
    for (body, radius) in fans {
        assert_eq!(check(&body), []);
        // Each has an edge shorter than the ball is wide, between corners.
        let before = mass_properties(&body).unwrap();
        let saved = body.clone();
        let rounded = blend_edges(&body, &body.edges().collect::<Vec<_>>(), radius);
        compare(&body, &saved).unwrap();
        // To refuse is honest. A result has to be the solid, rounded: whole,
        // closed, and no further from what it was than the ball could reach.
        let Ok(rounded) = rounded else { continue };
        assert_eq!(check(&rounded), []);
        assert_eq!(
            rounded
                .regions()
                .filter(|&r| rounded.region(r).solid)
                .count(),
            1
        );
        assert!(tessellate(&rounded, &FacetOptions::new(radius * 0.1, 0.15))
            .unwrap()
            .is_closed());
        let after = mass_properties(&rounded).unwrap();
        assert!((after.volume - before.volume).abs() < before.area * radius);
        assert!(after.area < before.area * 1.25);
    }
}
