//! Solids swept from flat profiles of lines and arcs.

use openkernel_geom::{Circle, NurbsCurve};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{
    extrude, mass_properties, revolve, revolve_through, tessellate, FacetOptions, ModelError,
    Profile, ProfileCurve, ProfileSide,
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

/// The arc of a circle about `centre` in the plane y = 0, from the angle
/// `from` to the angle `to` measured from x towards z, as a spline.
fn spline_arc(centre: Point3, radius: f64, from: f64, to: f64) -> NurbsCurve {
    let circle = Circle::new(centre, -Vec3::Y, Vec3::X, radius).unwrap();
    NurbsCurve::arc(&circle, from, to).unwrap()
}

#[test]
fn spline_sides_sweep_spline_faces() {
    // The slot of the test above with its rounded ends given as splines,
    // one of them backwards: every measure is what the arcs gave.
    let low = spline_arc(p(2.5, 0.0, 0.0), 0.5, PI, 2.0 * PI);
    let high = spline_arc(p(2.5, 0.0, 2.0), 0.5, 0.0, PI);
    let curves: [ProfileCurve; 4] = [
        low.into(),
        line(3.0, 0.0, 2.0).into(),
        high.reversed().into(),
        line(2.0, 0.0, 0.0).into(),
    ];
    let section = 2.0 + 0.25 * PI;
    let around = 4.0 + PI;
    for normal in [Vec3::Y, -Vec3::Y] {
        let slot = Profile::with_curves(p(2.0, 0.0, 0.0), normal, &curves).unwrap();
        for push in [Vec3::Y * 3.0, Vec3::Y * -3.0] {
            let body = extrude(&slot, push).unwrap();
            let area = 2.0 * section + 3.0 * around;
            assert_solid("a slot pushed", &body, (6, 12, 8), 3.0 * section, area);
        }
        let body = revolve(&slot, Point3::ZERO, Vec3::Z).unwrap();
        let (volume, area) = (2.0 * PI * 2.5 * section, 2.0 * PI * 2.5 * around);
        assert_solid("a slot turned", &body, (4, 4, 0), volume, area);
        for angle in [1.2, -2.0, 5.5] {
            let body = revolve_through(&slot, Point3::ZERO, Vec3::Z, angle).unwrap();
            let turn = angle.abs();
            let (volume, area) = (turn * 2.5 * section, turn * 2.5 * around + 2.0 * section);
            let name = format!("a slot turned through {angle}");
            assert_solid(&name, &body, (6, 12, 8), volume, area);
        }
    }

    // A wavy side through given points, which is a polynomial spline: the
    // area under it is found here from a fine polygon.
    let wave: Vec<Point3> = (0..=8)
        .map(|i| {
            let x = 1.0 + 0.5 * i as f64;
            p(x, 0.0, 2.0 + 0.4 * (1.3 * x).sin())
        })
        .collect();
    let wavy = NurbsCurve::interpolate(&wave, 3).unwrap();
    let (first, last) = (wave[0], wave[8]);
    let domain = wavy.domain();
    let steps = 200_000;
    let under: f64 = (0..steps)
        .map(|i| {
            let at = |k: usize| wavy.point(domain.low + domain.length() * k as f64 / steps as f64);
            let (a, b) = (at(i), at(i + 1));
            0.5 * (a.z + b.z) * (b.x - a.x)
        })
        .sum();
    let curves: [ProfileCurve; 4] = [
        line(last.x, 0.0, 0.0).into(),
        line(last.x, last.y, last.z).into(),
        wavy.clone().into(),
        line(first.x, 0.0, 0.0).into(),
    ];
    let panel = Profile::with_curves(p(first.x, 0.0, 0.0), Vec3::Y, &curves).unwrap();
    let body = extrude(&panel, Vec3::new(0.5, 2.0, 0.25)).unwrap();
    assert_eq!(check(&body), []);
    let mass = mass_properties(&body).unwrap();
    assert!(
        (mass.volume - 2.0 * under).abs() < 1e-8,
        "{} {}",
        mass.volume,
        2.0 * under
    );
    assert!(tessellate(&body, &FacetOptions::default())
        .unwrap()
        .is_closed());
    let body = revolve_through(&panel, Point3::ZERO, Vec3::Z, 2.0).unwrap();
    assert_eq!(check(&body), []);
    assert_eq!((body.faces().count(), body.edges().count()), (6, 12));
    assert!(tessellate(&body, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

#[test]
fn a_closed_spline_is_a_whole_profile() {
    // A circle of radius 1 about (4, 0, 0) in the plane y = 0, either way
    // round, as a rational spline.
    for about in [Vec3::Y, -Vec3::Y] {
        let circle = Circle::new(p(4.0, 0.0, 0.0), about, Vec3::X, 1.0).unwrap();
        let ring = NurbsCurve::circle(&circle).unwrap();
        let disc = Profile::with_curves(p(5.0, 0.0, 0.0), Vec3::Y, &[ring.into()]).unwrap();

        // Pushed square to its plane it is a cylinder, and aslant it keeps
        // its volume, with a wall measured here by its rulings.
        let body = extrude(&disc, Vec3::Y * -3.0).unwrap();
        assert_solid("a rod", &body, (3, 2, 0), 3.0 * PI, 8.0 * PI);
        let steps = 4096;
        let wall: f64 = (0..steps)
            .map(|i| {
                let angle = 2.0 * PI * (i as f64 + 0.5) / steps as f64;
                (1.0 + 9.0 - angle.sin().powi(2)).sqrt() * 2.0 * PI / steps as f64
            })
            .sum();
        let body = extrude(&disc, Vec3::new(1.0, 3.0, 0.0)).unwrap();
        assert_solid("a leaning rod", &body, (3, 2, 0), 3.0 * PI, 2.0 * PI + wall);

        // Turned about the z axis it is a torus with no edges, and part
        // of one between two rings.
        let body = revolve(&disc, Point3::ZERO, Vec3::Z).unwrap();
        assert_solid("a ring", &body, (1, 0, 0), 8.0 * PI * PI, 16.0 * PI * PI);
        for angle in [1.2, -1.2, 4.0] {
            let body = revolve_through(&disc, Point3::ZERO, Vec3::Z, angle).unwrap();
            let turn = angle.abs();
            let (volume, area) = (turn * 4.0 * PI, turn * 8.0 * PI + 2.0 * PI);
            let name = format!("part of a ring through {angle}");
            assert_solid(&name, &body, (3, 2, 0), volume, area);
        }
    }

    // An ellipse on conjugate half-diameters, pushed along its normal.
    let oval = NurbsCurve::conic(p(0.0, 0.0, 1.0), Vec3::X * 3.0, Vec3::Y * 2.0).unwrap();
    let start = oval.point(0.0);
    let profile = Profile::with_curves(start, Vec3::Z, &[oval.into()]).unwrap();
    let body = extrude(&profile, Vec3::Z * 2.0).unwrap();
    assert_eq!(check(&body), []);
    let mass = mass_properties(&body).unwrap();
    assert!((mass.volume - 12.0 * PI).abs() < 1e-9, "{}", mass.volume);
}

#[test]
fn spline_sides_that_do_not_fit_are_refused() {
    let bad = |curves: &[ProfileCurve]| {
        Profile::with_curves(p(2.0, 0.0, 0.0), Vec3::Y, curves).unwrap_err()
    };
    let low = spline_arc(p(2.5, 0.0, 0.0), 0.5, PI, 2.0 * PI);
    // Not at the corner before it.
    let away = spline_arc(p(7.5, 0.0, 0.0), 0.5, PI, 2.0 * PI);
    assert_eq!(
        bad(&[away.into(), line(2.0, 0.0, 0.0).into()]),
        ModelError::BadProfile("a spline has no end at the corner before it")
    );
    // Out of the plane.
    let tipped = NurbsCurve::segment(p(2.0, 0.0, 0.0), p(3.0, 1.0, 0.0)).unwrap();
    assert_eq!(
        bad(&[tipped.into(), line(2.0, 0.0, 0.0).into()]),
        ModelError::BadProfile("a spline is off the plane")
    );
    // Closed with a corner, and closed but not alone.
    let corners = [
        p(2.0, 0.0, 0.0),
        p(3.0, 0.0, 0.0),
        p(3.0, 0.0, 1.0),
        p(2.0, 0.0, 0.0),
    ];
    let cornered = NurbsCurve::interpolate(&corners, 2).unwrap();
    let alone = ModelError::BadProfile("a closed spline is not a whole smooth outline by itself");
    assert_eq!(bad(&[cornered.into()]), alone);
    let circle = Circle::new(p(3.0, 0.0, 0.0), Vec3::Y, -Vec3::X, 1.0).unwrap();
    let ring = NurbsCurve::circle(&circle).unwrap();
    assert_eq!(bad(&[ring.into(), line(2.0, 0.0, 0.0).into()]), alone);
    // One open spline closes nothing.
    assert_eq!(
        bad(&[low.clone().into()]),
        ModelError::BadProfile("the outline does not close")
    );

    // A spline that comes to the axis it is turned about.
    let half = spline_arc(Point3::ZERO, 2.0, -PI / 2.0, PI / 2.0);
    let curves: [ProfileCurve; 2] = [half.into(), line(0.0, 0.0, -2.0).into()];
    let bowl = Profile::with_curves(p(0.0, 0.0, -2.0), Vec3::Y, &curves).unwrap();
    assert_eq!(
        revolve(&bowl, Point3::ZERO, Vec3::Z).unwrap_err(),
        ModelError::Unsupported("a spline turned about an axis that it reaches")
    );
    assert!(extrude(&bowl, Vec3::Y).is_ok());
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

#[test]
fn a_revolved_arc_must_stay_clear_between_samples() {
    // All corners and arc midpoints are to the right of the axis, but
    // the arc's leftmost point crosses it between those samples.
    let centre = p(0.9, 0.0, 0.0);
    let at = |degrees: f64| {
        let angle = degrees.to_radians();
        centre + p(angle.cos(), 0.0, angle.sin())
    };
    let start = at(140.0);
    let profile = Profile::new(
        start,
        -Vec3::Y,
        &[
            arc(at(300.0), centre, true),
            ProfileSide::Line { to: start },
        ],
    )
    .unwrap();
    assert!(revolve(&profile, Point3::ZERO, Vec3::Z).is_err());
    assert!(revolve_through(&profile, Point3::ZERO, Vec3::Z, 1.2).is_err());
}
