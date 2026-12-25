//! Solids swept by a closed section along a path.

use openkernel_geom::{
    Circle, Curve, Ellipse, KnotVector, Line, NurbsCurve, NurbsSurface, Surface,
};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{
    mass_properties, sweep_along, tessellate, FacetOptions, ModelError, SweepOptions,
};
use openkernel_topo::{check, Body};
use std::f64::consts::PI;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

/// A valid solid of one wall and two ends whose facets close up.
#[track_caller]
fn assert_swept(name: &str, body: &Body) -> (f64, f64) {
    assert_eq!(check(body), [], "{name}");
    let census = body.census();
    assert_eq!(
        (census.faces, census.edges, census.vertices),
        (3, 2, 0),
        "{name}"
    );
    let mass = mass_properties(body).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let mesh = tessellate(body, &FacetOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(mesh.is_closed(), "{name}: the mesh has gaps");
    (mass.volume, mass.area)
}

/// The length of a curve between two parameters, from many chords, with
/// the error of the chords taken off by doing it again with twice as many.
fn length(curve: &Curve, from: f64, to: f64) -> f64 {
    let with = |n: usize| {
        let at = |i: usize| curve.point(from + (to - from) * i as f64 / n as f64);
        (0..n).map(|i| at(i).distance(at(i + 1))).sum::<f64>()
    };
    (4.0 * with(40_000) - with(20_000)) / 3.0
}

/// A path that leaves the origin along `Z` and wanders off in all three
/// directions.
fn wandering() -> Curve {
    let points: Vec<Point3> = (0..9)
        .map(|i| {
            let t = i as f64 / 8.0;
            Point3::new(
                3.0 * t * t,
                2.0 * (1.5 * t).sin() * t,
                6.0 * t - 1.5 * t * t * t,
            )
        })
        .collect();
    Curve::Nurbs(NurbsCurve::interpolate(&points, 3).unwrap())
}

/// The direction a curve leaves a parameter in.
fn heading(curve: &Curve, t: f64) -> Vec3 {
    curve.derivs(t).d1.normalized().unwrap()
}

#[test]
fn a_circle_along_a_line_is_a_cylinder() {
    let path = Curve::Line(Line::new(Point3::new(1.0, 2.0, 3.0), Z).unwrap());
    let section = Curve::Circle(Circle::new(Point3::new(1.0, 2.0, 3.0), Z, X, 0.75).unwrap());
    for (name, to) in [("up", 5.0), ("down", -5.0)] {
        let body = sweep_along(&section, &path, 0.0, to, &SweepOptions::default()).unwrap();
        let (volume, area) = assert_swept(name, &body);
        assert!(
            (volume - PI * 0.75 * 0.75 * 5.0).abs() < 1e-9,
            "{name}: {volume}"
        );
        assert!(
            (area - 2.0 * PI * 0.75 * (0.75 + 5.0)).abs() < 1e-9,
            "{name}: {area}"
        );
    }
}

#[test]
fn a_circle_round_a_quarter_turn_is_a_quarter_of_a_torus() {
    // The path turns about the y axis at a radius of 4, from the x axis
    // towards z.
    let path = Curve::Circle(Circle::new(Point3::ZERO, -Y, X, 4.0).unwrap());
    let start = path.point(0.0);
    let section = Curve::Circle(Circle::new(start, heading(&path, 0.0), Y, 1.0).unwrap());
    for tolerance in [1e-4, 1e-6, 1e-8] {
        let options = SweepOptions { tolerance };
        let body = sweep_along(&section, &path, 0.0, PI / 2.0, &options).unwrap();
        let (volume, area) = assert_swept("quarter", &body);
        // Pappus: the area of the section times how far its centre goes,
        // and its rim times the same for the wall.
        let travelled = 4.0 * PI / 2.0;
        let (true_volume, true_area) = (PI * travelled, 2.0 * PI * travelled + 2.0 * PI);
        let slack = 20.0 * tolerance;
        assert!(
            (volume - true_volume).abs() < slack * true_volume,
            "{tolerance}: {volume}"
        );
        assert!(
            (area - true_area).abs() < slack * true_area,
            "{tolerance}: {area}"
        );
        // Every point of the wall is on the torus to within the tolerance.
        let wall = (body.faces())
            .find_map(
                |face| match body.surface(body.face(face).surface?).def.as_basic()? {
                    Surface::Nurbs(wall) => Some(wall.clone()),
                    _ => None,
                },
            )
            .unwrap();
        let (round, along) = (wall.u_domain(), wall.v_domain());
        let mut worst: f64 = 0.0;
        for i in 0..40 {
            for j in 0..=200 {
                let p = wall.point(round.at(i as f64 / 40.0), along.at(j as f64 / 200.0));
                let from_axis = (p.x * p.x + p.z * p.z).sqrt() - 4.0;
                worst = worst.max(((from_axis * from_axis + p.y * p.y).sqrt() - 1.0).abs());
            }
        }
        assert!(worst <= 1.5 * tolerance, "{tolerance}: {worst}");
    }
}

#[test]
fn sections_carried_square_to_a_wandering_path_sweep_area_times_length() {
    let path = wandering();
    let (from, to) = (0.0, 1.0);
    let travelled = length(&path, from, to);
    let start = path.point(from);
    let along = heading(&path, from);
    let aside = (X - along * along.dot(X)).normalized().unwrap();
    // An ellipse and a lobed spline, both centred on the path.
    let ellipse = Curve::Ellipse(Ellipse::new(start, along, aside, 0.5, 0.3).unwrap());
    let other = along.cross(aside);
    let count = 12;
    let around = |i: usize| {
        let t = 2.0 * PI * ((i + count - 1) % count) as f64 / count as f64;
        let r = 0.4 + 0.08 * (3.0 * t).cos();
        start + aside * (r * t.cos()) + other * (r * t.sin())
    };
    let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
    let points: Vec<Point3> = (0..count + 3).map(around).collect();
    let lobed = NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap();
    // The area inside the lobed outline, by the same chords as the length.
    let lobed_area = {
        let domain = lobed.domain();
        let with = |n: usize| {
            let at = |i: usize| lobed.point(domain.at((i % n) as f64 / n as f64)) - start;
            (0..n)
                .map(|i| 0.5 * at(i).cross(at(i + 1)).dot(along))
                .sum::<f64>()
        };
        (4.0 * with(40_000) - with(20_000)) / 3.0
    };
    for (name, section, area) in [
        ("ellipse", ellipse, PI * 0.5 * 0.3),
        ("lobed", Curve::Nurbs(lobed), lobed_area),
    ] {
        let body = sweep_along(&section, &path, from, to, &SweepOptions::default()).unwrap();
        let (volume, _) = assert_swept(name, &body);
        // A flat shape carried square to the path its centre follows
        // sweeps its area times the length of the path, however the path
        // bends and however the shape turns about it.
        let expected = area * travelled;
        assert!(
            (volume - expected).abs() < 2e-5 * expected,
            "{name}: {volume} not {expected}"
        );
    }
}

/// A valid solid of one face with no edges whose facets close up, and
/// the spline surface of that face.
#[track_caller]
fn assert_ring(name: &str, body: &Body) -> (f64, f64, NurbsSurface) {
    assert_eq!(check(body), [], "{name}");
    let census = body.census();
    assert_eq!(
        (census.faces, census.edges, census.vertices),
        (1, 0, 0),
        "{name}"
    );
    let mass = mass_properties(body).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let mesh = tessellate(body, &FacetOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(mesh.is_closed(), "{name}: the mesh has gaps");
    let face = body.faces().next().unwrap();
    let surface = body.surface(body.face(face).surface.unwrap());
    let Some(Surface::Nurbs(wall)) = surface.def.as_basic() else {
        panic!("{name}: the wall is not a spline surface");
    };
    // It closes both ways, with one normal across both joins.
    assert_eq!(wall.is_periodic(), (true, true), "{name}");
    let (round, along) = (wall.u_domain(), wall.v_domain());
    for i in 0..24 {
        let (u, v) = (round.at(i as f64 / 24.0), along.at(i as f64 / 24.0));
        let across =
            (wall.normal(u, along.low).unwrap()).distance(wall.normal(u, along.high).unwrap());
        let about =
            (wall.normal(round.low, v).unwrap()).distance(wall.normal(round.high, v).unwrap());
        assert!(across < 1e-9 && about < 1e-9, "{name}: {across} {about}");
        assert!(wall.point(u, along.low).distance(wall.point(u, along.high)) < 1e-12);
    }
    (mass.volume, mass.area, wall.clone())
}

#[test]
fn a_circle_carried_round_a_circle_is_a_torus() {
    // The path starts at the origin, where the section is, and goes
    // round the point (5, 0, 0) in the plane of x and z.
    let ring = Curve::Circle(Circle::new(Point3::new(5.0, 0.0, 0.0), -Y, -X, 5.0).unwrap());
    let section = Curve::Circle(Circle::new(Point3::ZERO, Z, X, 1.0).unwrap());
    for (name, from, to, tolerance) in [
        ("forwards", 0.0, 2.0 * PI, 1e-6),
        ("backwards", 2.0 * PI, 0.0, 1e-6),
        ("fine", 0.0, 2.0 * PI, 1e-9),
    ] {
        let body = sweep_along(&section, &ring, from, to, &SweepOptions { tolerance }).unwrap();
        let (volume, area, wall) = assert_ring(name, &body);
        let (exact_volume, exact_area) = (2.0 * PI * PI * 5.0, 4.0 * PI * PI * 5.0);
        assert!(
            (volume - exact_volume).abs() < 4.0 * tolerance * exact_volume,
            "{name}: {volume}"
        );
        assert!(
            (area - exact_area).abs() < 4.0 * tolerance * exact_area,
            "{name}: {area}"
        );
        // Every point of the wall is the section's radius from the path.
        let (round, along) = (wall.u_domain(), wall.v_domain());
        let mut worst: f64 = 0.0;
        for i in 0..90 {
            for j in 0..40 {
                let p = wall.point(round.at(j as f64 / 40.0), along.at(i as f64 / 90.0));
                let from_path = ((p.x - 5.0).hypot(p.z) - 5.0).hypot(p.y);
                worst = worst.max((from_path - 1.0).abs());
            }
        }
        assert!(worst <= 1.5 * tolerance, "{name}: {worst}");
        // Round the section the wall is the circle as it was given.
        assert_eq!(wall.u_degree(), 2);
        assert!(wall.is_rational());
    }
}

#[test]
fn sections_carried_round_a_path_that_leaves_its_plane_come_back_as_they_left() {
    // A closed path that rises and falls twice as it goes round, so that
    // a frame carried round it comes back turned about it.
    let count = 16;
    let on_path = |i: usize| {
        let a = 2.0 * PI * (i % count) as f64 / count as f64;
        Point3::new(
            4.0 * a.cos(),
            4.0 * a.sin(),
            0.8 * (2.0 * a).sin() + 0.5 * a.cos(),
        )
    };
    let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
    let points: Vec<Point3> = (0..count + 3).map(on_path).collect();
    let path = NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap();
    let (from, to) = (path.domain().low, path.domain().high);
    let path = Curve::Nurbs(path);
    let travelled = length(&path, from, to);
    let start = path.point(from);
    let along = heading(&path, from);
    let aside = (Z - along * along.dot(Z)).normalized().unwrap();
    let other = along.cross(aside);
    let ellipse = Curve::Ellipse(Ellipse::new(start, along, aside, 0.6, 0.35).unwrap());
    let lobes = 12;
    let around = |i: usize| {
        let t = 2.0 * PI * ((i + lobes - 1) % lobes) as f64 / lobes as f64;
        let r = 0.4 + 0.08 * (3.0 * t).cos();
        start + aside * (r * t.cos()) + other * (r * t.sin())
    };
    let knots = (0..lobes + 7).map(|i| i as f64 - 3.0).collect();
    let points: Vec<Point3> = (0..lobes + 3).map(around).collect();
    let lobed = NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap();
    let lobed_area = {
        let domain = lobed.domain();
        let with = |n: usize| {
            let at = |i: usize| lobed.point(domain.at((i % n) as f64 / n as f64)) - start;
            (0..n)
                .map(|i| 0.5 * at(i).cross(at(i + 1)).dot(along))
                .sum::<f64>()
        };
        (4.0 * with(40_000) - with(20_000)) / 3.0
    };
    let options = SweepOptions { tolerance: 1e-7 };
    for (name, section, area) in [
        ("ellipse", ellipse, PI * 0.6 * 0.35),
        ("lobed", Curve::Nurbs(lobed), lobed_area),
    ] {
        let body = sweep_along(&section, &path, from, to, &options).unwrap();
        let (volume, _, wall) = assert_ring(name, &body);
        // Area times the length of the path, as for a path that ends.
        let expected = area * travelled;
        assert!(
            (volume - expected).abs() < 1e-6 * expected,
            "{name}: {volume} not {expected}"
        );
        // The section where the sweep starts is the wall's own curve.
        let (round, at) = (wall.u_domain(), wall.v_domain().low);
        for j in 0..40 {
            let p = wall.point(round.at(j as f64 / 40.0), at);
            assert!((p - start).dot(along).abs() < 1e-9, "{name}");
        }
    }
    // A section wider than the path's bends are round folds the wall.
    let fat = Curve::Circle(Circle::new(start, along, aside, 4.5).unwrap());
    assert!(matches!(
        sweep_along(&fat, &path, from, to, &options).unwrap_err(),
        ModelError::BadProfile(_) | ModelError::Unsupported(_)
    ));
}

#[test]
fn sweeps_that_cannot_be_made_are_refused() {
    let options = SweepOptions::default();
    let line = Curve::Line(Line::new(Point3::ZERO, Z).unwrap());
    let section = Curve::Circle(Circle::new(Point3::ZERO, Z, X, 1.0).unwrap());
    let none = SweepOptions { tolerance: 0.0 };
    assert_eq!(
        sweep_along(&section, &line, 0.0, 1.0, &none).unwrap_err(),
        ModelError::BadDimension("sweep tolerance")
    );
    assert_eq!(
        sweep_along(&section, &line, 2.0, 2.0, &options).unwrap_err(),
        ModelError::BadDimension("length of the path of a sweep")
    );
    // A path that comes back to its start going another way.
    let square = [
        Point3::ZERO,
        Point3::new(0.0, 0.0, 3.0),
        Point3::new(3.0, 0.0, 3.0),
        Point3::new(3.0, 0.0, 0.0),
        Point3::ZERO,
    ];
    let square = Curve::Nurbs(NurbsCurve::interpolate(&square, 1).unwrap());
    assert_eq!(
        sweep_along(&section, &square, 0.0, 1.0, &options).unwrap_err(),
        ModelError::Unsupported("sweeps along paths with corners")
    );
    // A path with a corner.
    let bent = [
        Point3::ZERO,
        Point3::new(0.0, 0.0, 3.0),
        Point3::new(3.0, 0.0, 3.0),
    ];
    let bent = Curve::Nurbs(NurbsCurve::interpolate(&bent, 1).unwrap());
    assert_eq!(
        sweep_along(&section, &bent, 0.0, 1.0, &options).unwrap_err(),
        ModelError::Unsupported("sweeps along paths with corners")
    );
    // A section edge on to the path, and one that is not a closed curve.
    let edge_on = Curve::Circle(Circle::new(Point3::ZERO, X, Z, 1.0).unwrap());
    assert!(matches!(
        sweep_along(&edge_on, &line, 0.0, 4.0, &options).unwrap_err(),
        ModelError::BadProfile(_)
    ));
    assert!(matches!(
        sweep_along(&line, &line, 0.0, 4.0, &options).unwrap_err(),
        ModelError::Unsupported(_)
    ));
    // A bend tighter than the section is wide.
    let tight = Curve::Circle(Circle::new(Point3::new(0.5, 0.0, 0.0), -Y, -X, 0.5).unwrap());
    assert!(matches!(
        sweep_along(&section, &tight, 0.0, PI / 2.0, &options).unwrap_err(),
        ModelError::BadProfile(_)
    ));
}

/// A disc carried up a thread's helix for many turns.
#[test]
fn a_long_helix_is_swept_within_its_tolerance() {
    let (radius, pitch, turns) = (10.0_f64, 5.0, 8);
    let points: Vec<Point3> = (0..=48 * turns)
        .map(|k| {
            let t = 2.0 * PI * k as f64 / 48.0;
            Point3::new(radius * t.cos(), radius * t.sin(), pitch * t / (2.0 * PI))
        })
        .collect();
    let helix: Curve = NurbsCurve::interpolate(&points, 5).unwrap().into();
    let along = Vec3::new(0.0, 2.0 * PI * radius, pitch)
        .normalized()
        .unwrap();
    let disc = Circle::new(points[0], along, Vec3::X, 1.5).unwrap();
    let options = SweepOptions { tolerance: 1e-7 };
    let body = sweep_along(&disc.into(), &helix, 0.0, 1.0, &options).unwrap();
    let long = f64::from(turns) * (2.0 * PI * radius).hypot(pitch);
    let mass = mass_properties(&body).unwrap();
    let volume = PI * 1.5 * 1.5 * long;
    assert_eq!(check(&body), []);
    assert!(
        (mass.volume - volume).abs() < 1e-7 * volume,
        "{} not {volume}",
        mass.volume
    );
}
