//! Solids swept from flat profiles of lines and arcs.

use openkernel_math::{Point3, Vec3};
use openkernel_model::{
    extrude, mass_properties, revolve, revolve_through, tessellate, FacetOptions, ModelError,
    Profile, ProfileSide,
};
use openkernel_topo::{check, Body};
use std::f64::consts::PI;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn line(x: f64, y: f64, z: f64) -> ProfileSide {
    ProfileSide::Line { to: p(x, y, z) }
}

fn arc(to: Point3, centre: Point3, anticlockwise: bool) -> ProfileSide {
    ProfileSide::Arc {
        to,
        centre,
        anticlockwise,
    }
}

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
    assert!(close(mass.volume, volume), "{name}: volume {}", mass.volume);
    assert!(close(mass.area, area), "{name}: area {}", mass.area);
    assert!(
        tessellate(body, &FacetOptions::default())
            .unwrap()
            .is_closed(),
        "{name}"
    );
}

#[test]
fn a_polygon_pushed_along_a_vector() {
    // A rectangle makes a block, whichever way the corners are listed and
    // whichever way it is pushed.
    let corners = [
        p(0.0, 0.0, 1.0),
        p(3.0, 0.0, 1.0),
        p(3.0, 2.0, 1.0),
        p(0.0, 2.0, 1.0),
    ];
    let mut backwards = corners;
    backwards.reverse();
    for corners in [corners, backwards] {
        for normal in [Vec3::Z, -Vec3::Z] {
            for along in [Vec3::Z * 4.0, Vec3::Z * -4.0] {
                let profile = Profile::polygon(normal, &corners).unwrap();
                let body = extrude(&profile, along).unwrap();
                assert_solid("block", &body, (6, 12, 8), 24.0, 52.0);
                let centre = mass_properties(&body).unwrap().centre;
                let z = if along.z > 0.0 { 3.0 } else { -1.0 };
                assert!(centre.distance(p(1.5, 1.0, z)) < 1e-9);
            }
        }
    }

    // An L, which is not convex.
    let corners = [
        p(0.0, 0.0, 0.0),
        p(3.0, 0.0, 0.0),
        p(3.0, 1.0, 0.0),
        p(1.0, 1.0, 0.0),
        p(1.0, 3.0, 0.0),
        p(0.0, 3.0, 0.0),
    ];
    let profile = Profile::polygon(Vec3::Z, &corners).unwrap();
    let body = extrude(&profile, Vec3::Z * 2.0).unwrap();
    assert_solid("L", &body, (8, 18, 12), 10.0, 2.0 * 5.0 + 12.0 * 2.0);

    // Pushed aslant: the volume is the area times the rise.
    let slanted = extrude(&profile, Vec3::new(1.0, 0.5, 2.0)).unwrap();
    assert_eq!(check(&slanted), []);
    let mass = mass_properties(&slanted).unwrap();
    assert!((mass.volume - 10.0).abs() < 1e-9);
}

#[test]
fn arcs_pushed_square_to_their_plane_make_cylinders() {
    // A slot: two half circles of radius 1 joined by sides 4 long.
    let slot = Profile::new(
        p(0.0, -1.0, 0.0),
        Vec3::Z,
        &[
            line(4.0, -1.0, 0.0),
            arc(p(4.0, 1.0, 0.0), p(4.0, 0.0, 0.0), true),
            line(0.0, 1.0, 0.0),
            arc(p(0.0, -1.0, 0.0), p(0.0, 0.0, 0.0), true),
        ],
    )
    .unwrap();
    let body = extrude(&slot, Vec3::Z * 3.0).unwrap();
    let area = 8.0 + PI;
    assert_solid(
        "slot",
        &body,
        (6, 12, 8),
        3.0 * area,
        2.0 * area + 3.0 * (8.0 + 2.0 * PI),
    );

    // A corner with a hollow quarter round: what a unit fillet removes
    // from a square edge. The arc runs clockwise, so its face looks at
    // its own axis.
    let corner = Profile::new(
        p(0.0, 0.0, 0.0),
        Vec3::Z,
        &[
            line(1.0, 0.0, 0.0),
            arc(p(0.0, 1.0, 0.0), p(1.0, 1.0, 0.0), false),
            line(0.0, 0.0, 0.0),
        ],
    )
    .unwrap();
    let body = extrude(&corner, Vec3::Z * 5.0).unwrap();
    let area = 1.0 - PI / 4.0;
    assert_solid(
        "fillet tool",
        &body,
        (5, 9, 6),
        5.0 * area,
        2.0 * area + 5.0 * (2.0 + PI / 2.0),
    );

    // An arc cannot be pushed aslant yet.
    assert_eq!(
        extrude(&corner, Vec3::new(1.0, 0.0, 1.0)).unwrap_err(),
        ModelError::Unsupported("an arc pushed aslant to its plane")
    );
}

#[test]
fn profiles_turned_about_an_axis() {
    let axis = Vec3::Z;
    let xz = -Vec3::Y;
    // A rectangle away from the axis: a tube.
    let tube = Profile::polygon(
        xz,
        &[
            p(2.0, 0.0, 0.0),
            p(3.0, 0.0, 0.0),
            p(3.0, 0.0, 4.0),
            p(2.0, 0.0, 4.0),
        ],
    )
    .unwrap();
    let body = revolve(&tube, Point3::ZERO, axis).unwrap();
    assert_solid("tube", &body, (4, 4, 0), 20.0 * PI, 10.0 * PI + 40.0 * PI);

    // A rectangle with a side on the axis: a cylinder.
    let rod = Profile::polygon(
        xz,
        &[
            p(0.0, 0.0, 0.0),
            p(3.0, 0.0, 0.0),
            p(3.0, 0.0, 4.0),
            p(0.0, 0.0, 4.0),
        ],
    )
    .unwrap();
    let body = revolve(&rod, Point3::ZERO, axis).unwrap();
    assert_solid("rod", &body, (3, 2, 0), 36.0 * PI, 18.0 * PI + 24.0 * PI);

    // A triangle with a side on the axis: a cone with its apex up.
    let spike =
        Profile::polygon(xz, &[p(0.0, 0.0, 0.0), p(3.0, 0.0, 0.0), p(0.0, 0.0, 4.0)]).unwrap();
    let body = revolve(&spike, Point3::ZERO, axis).unwrap();
    assert_solid("cone", &body, (2, 1, 1), 12.0 * PI, 9.0 * PI + 15.0 * PI);

    // A slanted side away from the axis: a frustum with a bore.
    let collar = Profile::polygon(
        xz,
        &[
            p(1.0, 0.0, 0.0),
            p(3.0, 0.0, 0.0),
            p(2.0, 0.0, 2.0),
            p(1.0, 0.0, 2.0),
        ],
    )
    .unwrap();
    let body = revolve(&collar, Point3::ZERO, axis).unwrap();
    let volume = 2.0 * PI * (9.0 + 6.0 + 4.0) / 3.0 - 2.0 * PI;
    let area = 8.0 * PI + 3.0 * PI + 5.0 * PI * 5f64.sqrt() + 4.0 * PI;
    assert_solid("collar", &body, (4, 4, 0), volume, area);

    // Half a disc on the axis: a ball.
    let half = Profile::new(
        p(0.0, 0.0, -2.0),
        xz,
        &[
            arc(p(0.0, 0.0, 2.0), Point3::ZERO, true),
            line(0.0, 0.0, -2.0),
        ],
    )
    .unwrap();
    let body = revolve(&half, Point3::ZERO, axis).unwrap();
    assert_solid("ball", &body, (1, 0, 0), 32.0 * PI / 3.0, 16.0 * PI);

    // A disc away from the axis: a ring, in two faces.
    let disc = Profile::new(
        p(4.0, 0.0, 0.0),
        xz,
        &[
            arc(p(2.0, 0.0, 0.0), p(3.0, 0.0, 0.0), true),
            arc(p(4.0, 0.0, 0.0), p(3.0, 0.0, 0.0), true),
        ],
    )
    .unwrap();
    let body = revolve(&disc, Point3::ZERO, axis).unwrap();
    assert_solid("ring", &body, (2, 2, 0), 6.0 * PI * PI, 12.0 * PI * PI);

    // A rod of radius 3 and height 4 with its top rim rounded to radius 1.
    let rounded = Profile::new(
        p(0.0, 0.0, 0.0),
        xz,
        &[
            line(3.0, 0.0, 0.0),
            line(3.0, 0.0, 3.0),
            arc(p(2.0, 0.0, 4.0), p(2.0, 0.0, 3.0), true),
            line(0.0, 0.0, 4.0),
            line(0.0, 0.0, 0.0),
        ],
    )
    .unwrap();
    let body = revolve(&rounded, Point3::ZERO, axis).unwrap();
    assert_solid(
        "rounded rod",
        &body,
        (4, 3, 0),
        PI * (95.0 / 3.0 + PI),
        PI * (33.0 + 2.0 * PI),
    );

    // The axis must lie in the profile's plane and to one side of it.
    assert!(revolve(&tube, Point3::ZERO, Vec3::Y).is_err());
    assert!(revolve(&tube, p(2.5, 0.0, 0.0), axis).is_err());
}

#[test]
fn profiles_turned_through_part_of_a_turn() {
    // Profiles in the plane y = 0, turned about the z axis. A point of the
    // profile is (radius, 0, height).
    let about = |profile: &Profile, angle: f64| {
        revolve_through(profile, Point3::ZERO, Vec3::Z, angle).unwrap()
    };
    for normal in [Vec3::Y, -Vec3::Y] {
        for angle in [1.2, -1.2, PI, 5.5] {
            let name = |what: &str| format!("{what} through {angle} about {normal:?}");
            let turn = angle.abs();

            // A rectangle from radius 1 to 3 and height 0 to 2.
            let corners = [
                p(1.0, 0.0, 0.0),
                p(3.0, 0.0, 0.0),
                p(3.0, 0.0, 2.0),
                p(1.0, 0.0, 2.0),
            ];
            let body = about(&Profile::polygon(normal, &corners).unwrap(), angle);
            let (volume, area) = (8.0 * turn, 8.0 + 16.0 * turn);
            assert_solid(&name("a rectangle"), &body, (6, 12, 8), volume, area);

            // A triangle with a side on the axis: part of a cone, which
            // comes to its apex at one vertex.
            let corners = [p(0.0, 0.0, 0.0), p(2.0, 0.0, 0.0), p(0.0, 0.0, 3.0)];
            let body = about(&Profile::polygon(normal, &corners).unwrap(), angle);
            let slant = 13.0_f64.sqrt();
            let (volume, area) = (2.0 * turn, 6.0 + turn * (2.0 + slant));
            assert_solid(&name("a triangle"), &body, (4, 6, 4), volume, area);

            // Half a disc on the axis: a slice of a ball between two
            // meridians, which meet at both poles.
            let (south, north) = (p(0.0, 0.0, -1.5), p(0.0, 0.0, 1.5));
            let towards = normal.cross(Vec3::Z).x > 0.0;
            let sides = [arc(north, Point3::ZERO, !towards), line(0.0, 0.0, -1.5)];
            let profile = Profile::new(south, normal, &sides).unwrap();
            let body = about(&profile, angle);
            let (volume, area) = (turn * 2.25, turn * 4.5 + 2.25 * PI);
            assert_solid(&name("half a disc"), &body, (3, 3, 2), volume, area);

            // A disc of radius 1 about radius 4: part of a torus.
            let (inner, outer, centre) = (p(3.0, 0.0, 0.0), p(5.0, 0.0, 0.0), p(4.0, 0.0, 0.0));
            let sides = [arc(outer, centre, true), arc(inner, centre, true)];
            let body = about(&Profile::new(inner, normal, &sides).unwrap(), angle);
            let (volume, area) = (turn * 4.0 * PI, turn * 8.0 * PI + 2.0 * PI);
            assert_solid(&name("a disc"), &body, (4, 6, 4), volume, area);

            // A slot with rounded ends that touches nothing: planes, a
            // cylinder inside and out, and half tori above and below.
            let sides = [
                arc(p(3.0, 0.0, 0.0), p(2.5, 0.0, 0.0), normal.y < 0.0),
                line(3.0, 0.0, 2.0),
                arc(p(2.0, 0.0, 2.0), p(2.5, 0.0, 2.0), normal.y < 0.0),
                line(2.0, 0.0, 0.0),
            ];
            let body = about(
                &Profile::new(p(2.0, 0.0, 0.0), normal, &sides).unwrap(),
                angle,
            );
            let section = 2.0 + 0.25 * PI;
            let volume = turn * 2.5 * section;
            let area = turn * 2.5 * (4.0 + PI) + 2.0 * section;
            assert_solid(&name("a slot"), &body, (6, 12, 8), volume, area);
        }
    }

    // A whole turn either way is what `revolve` makes, and other angles
    // are refused.
    let corners = [
        p(1.0, 0.0, 0.0),
        p(3.0, 0.0, 0.0),
        p(3.0, 0.0, 2.0),
        p(1.0, 0.0, 2.0),
    ];
    let profile = Profile::polygon(Vec3::Y, &corners).unwrap();
    for angle in [2.0 * PI, -2.0 * PI] {
        let body = about(&profile, angle);
        assert_solid("a whole turn", &body, (4, 4, 0), 16.0 * PI, 32.0 * PI);
    }
    for angle in [0.0, 1e-12, 7.0, -7.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            revolve_through(&profile, Point3::ZERO, Vec3::Z, angle).unwrap_err(),
            ModelError::BadDimension("angle of revolution"),
            "{angle}"
        );
    }
    assert!(matches!(
        revolve_through(&profile, Point3::ZERO, Vec3::Y, 1.0).unwrap_err(),
        ModelError::BadProfile(_)
    ));
}

#[test]
fn outlines_that_are_not_closed_flat_outlines_are_refused() {
    let bad = |sides: &[ProfileSide]| Profile::new(Point3::ZERO, Vec3::Z, sides).is_err();
    // Does not come back to its start.
    assert!(bad(&[line(1.0, 0.0, 0.0), line(1.0, 1.0, 0.0)]));
    // Leaves the plane.
    assert!(bad(&[
        line(1.0, 0.0, 0.0),
        line(1.0, 1.0, 0.5),
        line(0.0, 0.0, 0.0)
    ]));
    // Two straight sides enclose nothing.
    assert!(bad(&[line(1.0, 0.0, 0.0), line(0.0, 0.0, 0.0)]));
    // An arc whose centre is not equally far from its ends.
    assert!(bad(&[
        line(1.0, 0.0, 0.0),
        arc(p(0.0, 1.0, 0.0), p(0.3, 0.0, 0.0), true),
        line(0.0, 0.0, 0.0)
    ]));
    assert!(Profile::polygon(Vec3::Z, &[]).is_err());
}
