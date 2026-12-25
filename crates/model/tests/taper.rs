//! Profiles drawn toward a point: pyramids, cones over splines and the
//! frustums of both.

use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{
    mass_properties, taper, tessellate, FacetOptions, ModelError, Profile, ProfileCurve,
    ProfileSide,
};
use openkernel_topo::{check, Body};

fn sizes(name: &str, body: &Body) -> (f64, f64) {
    assert_eq!(check(body), [], "{name}");
    assert!(
        tessellate(body, &FacetOptions::default())
            .unwrap()
            .is_closed(),
        "{name}"
    );
    let mass = mass_properties(body).unwrap();
    (mass.volume, mass.area)
}

fn close(name: &str, found: f64, wanted: f64) {
    assert!(
        (found - wanted).abs() <= 1e-9 * wanted.abs(),
        "{name}: {found} not {wanted}"
    );
}

/// The area of the triangle with these corners.
fn triangle(a: Point3, b: Point3, c: Point3) -> f64 {
    0.5 * (b - a).cross(c - a).norm()
}

/// A rectangle 4 by 6 with a corner at the origin, drawn toward a point
/// that is not over its middle. The cone over a flat base is a third of
/// the base times the height wherever the apex is, a frustum is that less
/// the same cone made smaller, and every side is a triangle or the part of
/// one that the smaller triangle leaves.
#[test]
fn a_rectangle_drawn_toward_a_point() {
    let corners = [
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(4.0, 0.0, 0.0),
        Point3::new(4.0, 6.0, 0.0),
        Point3::new(0.0, 6.0, 0.0),
    ];
    let base = Profile::polygon(Vec3::Z, &corners).unwrap();
    for apex in [
        Point3::new(2.0, 3.0, 5.0),
        Point3::new(5.0, -1.0, 3.0),
        Point3::new(1.0, 2.0, -4.0),
    ] {
        let height = apex.z.abs();
        let slant: f64 = (0..4)
            .map(|k| triangle(corners[k], corners[(k + 1) % 4], apex))
            .sum();
        for share in [0.0, 0.25, 0.5, 2.0, 3.5] {
            let name = format!("{apex:?} {share}");
            let solid = taper(&base, apex, share).unwrap();
            let (volume, area) = sizes(&name, &solid);
            let cube = share * share * share;
            close(&name, volume, 24.0 * height / 3.0 * (1.0 - cube).abs());
            let square = share * share;
            close(
                &name,
                area,
                24.0 * (1.0 + square) + slant * (1.0 - square).abs(),
            );
            let counts = (
                solid.faces().count(),
                solid.edges().count(),
                solid.vertices().count(),
            );
            let wanted = if share == 0.0 { (5, 8, 5) } else { (6, 12, 8) };
            assert_eq!(counts, wanted, "{name}");
            for face in solid.faces() {
                let surface = solid.surface(solid.face(face).surface.unwrap());
                assert!(matches!(surface.def.as_basic(), Some(Surface::Plane(_))));
            }
        }
    }
}

/// A quarter of a disc of radius 3, its arc a rational spline, drawn
/// toward a point over its corner and toward one off to a side. The cone
/// over it holds a third of its area times the height, and the one whose
/// apex is over the corner is a quarter of a round cone: its curved face
/// has half the arc's length times the slant height.
#[test]
fn a_spline_side_drawn_toward_a_point() {
    let o = Point3::new(0.0, 0.0, 0.0);
    let (a, b) = (Point3::new(3.0, 0.0, 0.0), Point3::new(0.0, 3.0, 0.0));
    let arc = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0.0, 1.0).unwrap(),
        vec![a, Point3::new(3.0, 3.0, 0.0), b],
        Some(vec![1.0, 0.5f64.sqrt(), 1.0]),
    )
    .unwrap();
    let base = Profile::with_curves(
        o,
        Vec3::Z,
        &[
            ProfileSide::Line { to: a }.into(),
            ProfileCurve::Spline(arc),
            ProfileSide::Line { to: o }.into(),
        ],
    )
    .unwrap();
    let quarter = std::f64::consts::PI * 9.0 / 4.0;
    for apex in [Point3::new(0.0, 0.0, 4.0), Point3::new(2.0, -1.0, -6.0)] {
        for share in [0.0, 0.5, 1.5] {
            let name = format!("{apex:?} {share}");
            let solid = taper(&base, apex, share).unwrap();
            let (volume, area) = sizes(&name, &solid);
            let cube = share * share * share;
            close(
                &name,
                volume,
                quarter * apex.z.abs() / 3.0 * (1.0 - cube).abs(),
            );
            if apex.x == 0.0 {
                // Slant height 5, the arc 3π/2 long, two upright triangles
                // of legs 3 and 4.
                let square = share * share;
                let slant = 0.5 * (1.5 * std::f64::consts::PI) * 5.0 + 2.0 * 6.0;
                close(
                    &name,
                    area,
                    quarter * (1.0 + square) + slant * (1.0 - square).abs(),
                );
            }
            assert_eq!(
                solid.faces().count(),
                if share == 0.0 { 4 } else { 5 },
                "{name}"
            );
        }
    }
}

#[test]
fn tapers_that_are_not_made() {
    let o = Point3::new(0.0, 0.0, 0.0);
    let (a, b) = (Point3::new(3.0, 0.0, 0.0), Point3::new(0.0, 3.0, 0.0));
    let triangle = Profile::polygon(Vec3::Z, &[o, a, b]).unwrap();
    let over = Point3::new(1.0, 1.0, 2.0);
    for share in [1.0, -0.5, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            taper(&triangle, over, share),
            Err(ModelError::BadDimension(_))
        ));
    }
    // An apex in the profile's plane.
    assert!(matches!(
        taper(&triangle, Point3::new(7.0, 7.0, 0.0), 0.5),
        Err(ModelError::BadDimension(_))
    ));
    let rounded = Profile::new(
        o,
        Vec3::Z,
        &[
            ProfileSide::Line { to: a },
            ProfileSide::Arc {
                to: b,
                centre: o,
                anticlockwise: true,
            },
            ProfileSide::Line { to: o },
        ],
    )
    .unwrap();
    assert!(matches!(
        taper(&rounded, over, 0.5),
        Err(ModelError::Unsupported(_))
    ));
}
