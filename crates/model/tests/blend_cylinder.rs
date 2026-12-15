//! Straight edges beside cylinders whose axes run along them, rounded by a
//! rolling ball: the long edges of a D-shaped bar, and the foot of a rod
//! lying half sunk in a plate.

use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, chamfer_edges, chamfer_edges_at_angle, chamfer_edges_by, cylinder,
    mass_properties, subtract, tessellate, unite, BlendError, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// The straight edges of a body that run along a direction.
fn edges_along(body: &Body, direction: Vec3) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| match body.edge_curve(e) {
            Some((Curve::Line(line), _)) => line.direction.cross(direction).norm() < 1e-12,
            _ => false,
        })
        .collect()
}

fn counts(body: &Body) -> (usize, usize, usize) {
    (
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    )
}

fn cylinders(body: &Body) -> usize {
    (body.faces())
        .filter(|&f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            matches!(surface.def.as_basic(), Some(Surface::Cylinder(_)))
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

/// 2D helpers in the plane across the edges.
type P2 = (f64, f64);

fn sub(a: P2, b: P2) -> P2 {
    (a.0 - b.0, a.1 - b.1)
}

fn cross(a: P2, b: P2) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn dist(a: P2, b: P2) -> f64 {
    let d = sub(a, b);
    d.0.hypot(d.1)
}

/// The area between the chord from `a` to `b` of a circle of radius `r`
/// and the shorter arc.
fn segment(a: P2, b: P2, r: f64) -> f64 {
    let theta = 2.0 * (dist(a, b) / (2.0 * r)).asin();
    r * r / 2.0 * (theta - theta.sin())
}

fn triangle(a: P2, b: P2, c: P2) -> f64 {
    cross(sub(b, a), sub(c, a)).abs() / 2.0
}

#[test]
fn the_long_edges_of_a_d_shaped_bar_are_rounded() {
    let (radius, height, flat, r) = (1.0, 3.0, 0.5, 0.2);
    let rod = cylinder(&Frame::world(), radius, height).unwrap();
    let cutter = block(&Frame::at(Point3::new(1.5, 0.0, -1.0)), 2.0, 4.0, 5.0).unwrap();
    let bar = subtract(&rod, &cutter).unwrap();
    assert_eq!(counts(&bar), (4, 6, 4));
    let long = edges_along(&bar, Vec3::Z);
    assert_eq!(long.len(), 2);

    // Across the bar: the flat x = 0.5 meets the circle at p; the ball,
    // inside both, has its centre c at 0.3 from the axis' plane... found
    // from the two moved faces.
    let p = (flat, (radius * radius - flat * flat).sqrt());
    let c = (flat - r, ((radius - r).powi(2) - (flat - r).powi(2)).sqrt());
    let on_flat = (flat, c.1);
    let on_round = (c.0 * radius / (radius - r), c.1 * radius / (radius - r));
    // Removed: the corner p, on_flat, on_round less the ball's bulge into
    // it, and with the rod's own bulge out of the chord back to p.
    let removed = triangle(p, on_flat, on_round) - segment(on_flat, on_round, r)
        + segment(on_round, p, radius);
    let d_area = PI * radius * radius
        - (radius * radius * (flat / radius).acos()
            - flat * (radius * radius - flat * flat).sqrt());

    let one = blend_edges(&bar, &long[..1], r).unwrap();
    assert_valid("one edge", &one, height * (d_area - removed));
    assert_eq!(counts(&one), (5, 9, 6));
    assert_eq!(cylinders(&one), 2);

    let both = blend_edges(&bar, &long, r).unwrap();
    assert_valid("both edges", &both, height * (d_area - 2.0 * removed));
    assert_eq!(counts(&both), (6, 12, 8));
    assert_eq!(cylinders(&both), 3);

    // The centre must be inside the reduced circle at x = flat - r.
    // For r > (radius + flat)/2 these offsets do not intersect.
    for oversized in [0.76, 1., 2.] {
        assert!(
            matches!(blend_edges(&bar,&long[..1],oversized),Err(BlendError::TooLarge(e)) if e==long[0])
        );
    }

    // A distance on the cylinder is a chord length, measured from p.
    for (df, dr) in [(0.1, 0.1), (0.2, 0.2), (0.12, 0.18)] {
        let theta = (flat / radius).acos() + 2.0 * (0.5 * dr / radius).asin();
        let a = (flat, p.1 - df);
        let b = (radius * theta.cos(), radius * theta.sin());
        let removed = triangle(p, a, b) + segment(b, p, radius);
        let cut = if df == dr {
            chamfer_edges(&bar, &long, df).unwrap()
        } else {
            let flat = bar
                .faces()
                .find(|&f| {
                    long.iter().all(|&e| bar.faces_of_edge(e).contains(&f))
                        && matches!(
                            bar.surface(bar.face(f).surface.unwrap()).def.as_basic(),
                            Some(Surface::Plane(_))
                        )
                })
                .unwrap();
            let round = bar
                .faces_of_edge(long[0])
                .into_iter()
                .find(|&f| f != flat)
                .unwrap();
            let chord = dist(a, b);
            let from_flat = ((b.1 - a.1) / chord).acos();
            let from_round =
                (((a.0 - b.0) * theta.sin() - (a.1 - b.1) * theta.cos()) / chord).acos();
            for (face, d, angle) in [(flat, df, from_flat), (round, dr, from_round)] {
                let angled = chamfer_edges_at_angle(&bar, &[(long[0], face)], d, angle).unwrap();
                assert_valid("angle", &angled, height * (d_area - removed));
            }
            chamfer_edges_by(&bar, &[(long[0], flat), (long[1], flat)], df, dr).unwrap()
        };
        assert_valid("chamfer", &cut, height * (d_area - 2.0 * removed));
        assert_eq!(counts(&cut), (6, 12, 8));
        assert_eq!(cylinders(&cut), 1);
    }
    assert!(matches!(
        chamfer_edges(&bar, &long, 2.0 * radius),
        Err(BlendError::TooLarge(_))
    ));
}

#[test]
fn the_foot_of_a_rod_lying_in_a_plate_is_filled_in() {
    let (radius, sunk, r) = (1.0, 0.4, 0.25);
    let plate = block(&Frame::at(Point3::new(0.0, 0.0, -1.0)), 4.0, 4.0, 1.0).unwrap();
    let along_x = Frame::new(Point3::new(-2.0, 0.0, sunk), Vec3::X, Vec3::Y).unwrap();
    let rod = cylinder(&along_x, radius, 4.0).unwrap();
    let joined = unite(&plate, &rod).unwrap();
    let feet = edges_along(&joined, Vec3::X);
    // The feet are the lines where the rod meets the top of the plate.
    let feet: Vec<EdgeId> = (feet.into_iter())
        .filter(|&e| {
            let [a, _] = joined.edge(e).ends.unwrap();
            let p = joined.position(a);
            p.z.abs() < 1e-9 && p.y.abs() < radius
        })
        .collect();
    assert_eq!(feet.len(), 2);

    let above = PI * radius * radius
        - (radius * radius * (sunk / radius).acos()
            - sunk * (radius * radius - sunk * sunk).sqrt());
    let before = 16.0 + 4.0 * above;
    assert_valid("joined", &joined, before);

    // Across the rod: the foot p, the ball outside both at c.
    let p = ((radius * radius - sunk * sunk).sqrt(), 0.0);
    let c = (((radius + r).powi(2) - (sunk - r).powi(2)).sqrt(), r);
    let on_plate = (c.0, 0.0);
    let axis = (0.0, sunk);
    let k = radius / (radius + r);
    let on_rod = (axis.0 + (c.0 - axis.0) * k, axis.1 + (c.1 - axis.1) * k);
    let added =
        triangle(p, on_plate, on_rod) - segment(on_plate, on_rod, r) - segment(on_rod, p, radius);

    let filled = blend_edges(&joined, &feet, r).unwrap();
    assert_valid("filled", &filled, before + 2.0 * 4.0 * added);
    assert_eq!(filled.faces().count(), joined.faces().count() + 2);
    assert_eq!(cylinders(&filled), cylinders(&joined) + 2);

    let d = 0.15;
    let angle = 2.0 * (0.5 * d / radius).asin() - (sunk / radius).asin();
    let a = (p.0 + d, 0.0);
    let b = (radius * angle.cos(), sunk + radius * angle.sin());
    let fill = triangle(p, a, b) - segment(p, b, radius);
    let cut = chamfer_edges(&joined, &feet, d).unwrap();
    assert_valid("foot chamfer", &cut, before + 8.0 * fill);
    let flat = joined
        .faces_of_edge(feet[0])
        .into_iter()
        .find(|&f| {
            matches!(
                joined
                    .surface(joined.face(f).surface.unwrap())
                    .def
                    .as_basic(),
                Some(Surface::Plane(_))
            )
        })
        .unwrap();
    let angle = b.1.atan2(a.0 - b.0);
    let bevel = chamfer_edges_at_angle(&joined, &[(feet[0], flat)], d, angle).unwrap();
    assert_valid("angled foot", &bevel, before + 4.0 * fill);
    // Straight up from the setback misses the rod entirely.
    assert!(matches!(
        chamfer_edges_at_angle(&joined, &[(feet[0], flat)], d, PI / 2.0),
        Err(BlendError::TooLarge(_))
    ));
    assert_eq!(cylinders(&cut), cylinders(&joined));
}

#[test]
fn unknown_edge_is_refused_before_corner_analysis() {
    let brick = block(&Frame::world(), 1., 1., 1.).unwrap();
    let rod = cylinder(&Frame::world(), 1., 1.).unwrap();
    let edge = brick.edges().find(|&e| !rod.contains(e)).unwrap();
    assert!(matches!(blend_edges(&rod,&[edge],0.1),Err(BlendError::NotAnEdge(e)) if e==edge));
}

#[test]
fn circular_chamfer_runs_through_the_flat_of_a_d_bar() {
    let rod = cylinder(&Frame::world(), 1., 3.).unwrap();
    for x in [0.5, -0.3] {
        let tool = block(&Frame::at(Point3::new(x + 1.5, 0., -1.)), 3., 4., 5.).unwrap();
        let bar = subtract(&rod, &tool).unwrap();
        let rims: Vec<_> = bar
            .edges()
            .filter(|&e| matches!(bar.edge_curve(e), Some((Curve::Circle(_), _))))
            .collect();
        assert_eq!(rims.len(), 2);
        if x > 0. {
            assert!(matches!(
                chamfer_edges(&bar, &rims[..1], 1. - x),
                Err(BlendError::TooLarge(_))
            ));
        }
        // Integrate the circular segment remaining on each horizontal slice.
        let area = |r: f64| r * r * (-x / r).acos() + x * (r * r - x * x).sqrt();
        let d = 0.2;
        let n = 128;
        let step = d / n as f64;
        let bevel = step / 3.
            * (0..=n)
                .map(|i| {
                    let weight = if i == 0 || i == n {
                        1.
                    } else if i % 2 == 0 {
                        2.
                    } else {
                        4.
                    };
                    weight * area(1. - step * i as f64)
                })
                .sum::<f64>();
        let dt = PI / 2. / n as f64;
        let fillet = dt / 3.
            * (0..=n)
                .map(|i| {
                    let weight = if i == 0 || i == n {
                        1.
                    } else if i % 2 == 0 {
                        2.
                    } else {
                        4.
                    };
                    let c = (dt * i as f64).cos();
                    weight * area(1. - d + d * c) * d * c
                })
                .sum::<f64>();
        for count in [1, 2] {
            let rounded = blend_edges(&bar, &rims[..count], d).unwrap();
            assert_valid(
                "clipped fillet",
                &rounded,
                (3. - count as f64 * d) * area(1.) + count as f64 * fillet,
            );
            let cut = chamfer_edges(&bar, &rims[..count], d).unwrap();
            assert_valid(
                "clipped bevel",
                &cut,
                (3. - count as f64 * d) * area(1.) + count as f64 * bevel,
            );
            assert_eq!(cut.faces().count(), 4 + count);
        }
    }
}

#[test]
fn concave_boss_rim_stops_at_the_flat() {
    let plate = block(&Frame::at(-Vec3::Z), 6., 6., 1.).unwrap();
    let boss = cylinder(&Frame::world(), 1., 2.).unwrap();
    let blank = unite(&plate, &boss).unwrap();
    let d = 0.2;
    for x in [0.5, -0.3] {
        let bar = openkernel_model::split_by_plane(&blank, Vec3::X * x, Vec3::X)
            .unwrap()
            .below
            .unwrap();
        let foot = bar.edges().find(|&e| matches!(bar.edge_curve(e),Some((Curve::Circle(c),_)) if c.centre.z.abs()<1e-9)).unwrap();
        let area = |r: f64| r * r * (-x / r).acos() + x * (r * r - x * x).sqrt();
        let before = 6. * (3. + x) + 2. * area(1.);
        let n = 256;
        for round in [false, true] {
            let mut fill = 0.;
            for i in 0..=n {
                let u = i as f64 / n as f64;
                let weight = if i == 0 || i == n {
                    1.
                } else if i % 2 == 0 {
                    2.
                } else {
                    4.
                };
                let (radius, dz) = if round {
                    let theta = u * PI / 2.;
                    (1. + d - d * theta.sin(), d * PI / 2. * theta.sin())
                } else {
                    (1. + d * u, d)
                };
                fill += weight * (area(radius) - area(1.)) * dz / (3. * n as f64);
            }
            let result = if round {
                blend_edges(&bar, &[foot], d)
            } else {
                chamfer_edges(&bar, &[foot], d)
            }
            .unwrap();
            assert_valid("clipped foot", &result, before + fill);
            assert!(result.vertices().all(|v| result.position(v).x <= x + 1e-8));
        }
    }
}
