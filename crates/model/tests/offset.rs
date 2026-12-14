//! Bodies grown, shrunk and hollowed by moving their faces.

use openkernel_geom::Surface;
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, cone, cylinder, extrude, hollow, mass_properties, offset_body,
    offset_faces, sphere, subtract, tessellate, torus, FacetOptions, OffsetError, Profile,
};
use openkernel_topo::{check, compare, Body, FaceId};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// A valid closed solid with the given volume and area.
#[track_caller]
fn assert_solid(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    let mass = mass_properties(body).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    assert!(
        close(mass.volume, volume),
        "{name}: volume {} not {volume}",
        mass.volume
    );
    assert!(
        close(mass.area, area),
        "{name}: area {} not {area}",
        mass.area
    );
    let mesh = tessellate(body, &FacetOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(mesh.is_closed(), "{name}: the mesh has gaps");
}

fn counts(body: &Body) -> (usize, usize, usize) {
    let census = body.census();
    (census.faces, census.edges, census.vertices)
}

/// The face whose plane has the given outward normal.
fn flat_face(body: &Body, outward: Vec3) -> FaceId {
    (body.faces())
        .find(|&face| {
            let surface = body.surface(body.face(face).surface.unwrap());
            match surface.def.as_basic() {
                Some(Surface::Plane(plane)) => {
                    let sign = body.face_orientation(face).unwrap().sign();
                    (plane.normal * sign).distance(outward) < 1e-12
                }
                _ => false,
            }
        })
        .unwrap()
}

#[test]
fn primitives_grow_and_shrink() {
    for d in [0.25, -0.25] {
        let name = |what: &str| format!("{what} by {d}");
        let brick = block(&Frame::world(), 2.0, 3.0, 4.0).unwrap();
        let grown = offset_body(&brick, d).unwrap();
        let (a, b, c) = (2.0 + 2.0 * d, 3.0 + 2.0 * d, 4.0 + 2.0 * d);
        assert_solid(
            &name("block"),
            &grown,
            a * b * c,
            2.0 * (a * b + b * c + c * a),
        );
        assert_eq!(counts(&grown), counts(&brick));

        let rod = cylinder(&Frame::world(), 1.0, 3.0).unwrap();
        let (r, h) = (1.0 + d, 3.0 + 2.0 * d);
        assert_solid(
            &name("cylinder"),
            &offset_body(&rod, d).unwrap(),
            PI * r * r * h,
            2.0 * PI * r * (r + h),
        );

        let ball = sphere(&Frame::world(), 2.0).unwrap();
        let r = 2.0 + d;
        assert_solid(
            &name("sphere"),
            &offset_body(&ball, d).unwrap(),
            4.0 / 3.0 * PI * r * r * r,
            4.0 * PI * r * r,
        );

        let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
        let r = 1.0 + d;
        assert_solid(
            &name("torus"),
            &offset_body(&ring, d).unwrap(),
            2.0 * PI * PI * 3.0 * r * r,
            4.0 * PI * PI * 3.0 * r,
        );
    }
    // Moving nothing gives the same body.
    let brick = block(&Frame::world(), 2.0, 3.0, 4.0).unwrap();
    let same = offset_body(&brick, 0.0).unwrap();
    assert_solid("unmoved", &same, 24.0, 52.0);
}

#[test]
fn a_cone_keeps_its_angle() {
    // A frustum from radius 2 down to radius 1 over a height of 3, and a
    // whole cone to its apex.
    let (base, top, height) = (2.0_f64, 1.0_f64, 3.0_f64);
    let frustum = cone(&Frame::world(), base, top, height).unwrap();
    let slant = ((base - top).powi(2) + height * height).sqrt();
    for d in [0.2, -0.2] {
        // The side moves out by d, which widens it by d over the cosine
        // of its half angle at every height, and the ends move apart.
        let wider = d * slant / height;
        let slope = (base - top) / height;
        let (low, high) = (base + wider + slope * d, top + wider - slope * d);
        let tall = height + 2.0 * d;
        let grown = offset_body(&frustum, d).unwrap();
        let side = ((low - high).powi(2) + tall * tall).sqrt();
        assert_solid(
            &format!("frustum by {d}"),
            &grown,
            PI * tall * (low * low + low * high + high * high) / 3.0,
            PI * (low * low + high * high + (low + high) * side),
        );
        assert_eq!(counts(&grown), counts(&frustum));
    }
    let pointed = cone(&Frame::world(), 2.0, 0.0, 4.0).unwrap();
    let d = 0.3;
    let slant = (4.0_f64 + 16.0).sqrt();
    // The apex rises by d over the sine of the half angle, and the base
    // drops by d.
    let tall = 4.0 + d * slant / 2.0 + d;
    let low = 2.0 * tall / 4.0;
    let grown = offset_body(&pointed, d).unwrap();
    assert_solid(
        "cone",
        &grown,
        PI * low * low * tall / 3.0,
        PI * low * (low + (low * low + tall * tall).sqrt()),
    );
    assert_eq!(counts(&grown), counts(&pointed));
}

#[test]
fn faces_that_meet_smoothly_stay_smooth() {
    // A brick with every edge rounded is the inner brick grown by a ball,
    // and stays one when its faces move.
    let brick = block(&Frame::world(), 6.0, 8.0, 10.0).unwrap();
    let edges: Vec<_> = brick.edges().collect();
    let rounded = blend_edges(&brick, &edges, 1.0).unwrap();
    let grown_by = |r: f64| {
        (
            192.0 + 208.0 * r + 18.0 * PI * r * r + 4.0 * PI * r * r * r / 3.0,
            208.0 + 36.0 * PI * r + 4.0 * PI * r * r,
        )
    };
    for d in [0.5, -0.5] {
        let moved = offset_body(&rounded, d).unwrap();
        let (volume, area) = grown_by(1.0 + d);
        assert_solid(&format!("rounded brick by {d}"), &moved, volume, area);
        assert_eq!(counts(&moved), (26, 48, 24));
    }
    // Moved in by its whole radius it would be sharp again, with no
    // rounded faces left.
    assert!(matches!(
        offset_body(&rounded, -1.0),
        Err(OffsetError::FaceCollapsed(_))
    ));
}

#[test]
fn sharp_corners_stay_sharp() {
    // An L pushed up: five corners that stick out and one that goes in.
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    let corners = [
        p(0.0, 0.0),
        p(3.0, 0.0),
        p(3.0, 1.0),
        p(1.0, 1.0),
        p(1.0, 3.0),
        p(0.0, 3.0),
    ];
    let angle = extrude(&Profile::polygon(Vec3::Z, &corners).unwrap(), Vec3::Z * 2.0).unwrap();
    for d in [0.25, -0.25] {
        // The outline moves out square, so its area grows by its length
        // times d and by d² at each corner, less at the one that goes in.
        let (area, around) = (5.0 + 12.0 * d + 4.0 * d * d, 12.0 + 8.0 * d);
        let tall = 2.0 + 2.0 * d;
        let moved = offset_body(&angle, d).unwrap();
        assert_solid(
            &format!("angle by {d}"),
            &moved,
            area * tall,
            2.0 * area + around * tall,
        );
        assert_eq!(counts(&moved), counts(&angle));
    }
}

#[test]
fn holes_close_up_as_the_body_grows() {
    // A plate with a hole through it.
    let plate = block(&Frame::world(), 4.0, 4.0, 1.0).unwrap();
    let drill = cylinder(&Frame::at(Vec3::new(0.5, 0.25, -1.0)), 0.5, 3.0).unwrap();
    let holed = subtract(&plate, &drill).unwrap();
    for d in [0.125, -0.125] {
        let (side, tall, r) = (4.0 + 2.0 * d, 1.0 + 2.0 * d, 0.5 - d);
        let moved = offset_body(&holed, d).unwrap();
        assert_solid(
            &format!("holed plate by {d}"),
            &moved,
            (side * side - PI * r * r) * tall,
            2.0 * (side * side - PI * r * r) + 4.0 * side * tall + 2.0 * PI * r * tall,
        );
        assert_eq!(counts(&moved), counts(&holed));
    }
    // The hole cannot close altogether.
    assert!(matches!(
        offset_body(&holed, 0.5),
        Err(OffsetError::FaceCollapsed(_))
    ));
}

#[test]
fn faces_move_by_their_own_distances() {
    let brick = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    let top = flat_face(&brick, Vec3::Z);
    let side = flat_face(&brick, Vec3::X);
    let own = BTreeMap::from([(top, 1.0), (side, -0.5)]);
    let moved = offset_faces(&brick, 0.0, &own).unwrap();
    assert_solid(
        "pulled brick",
        &moved,
        1.5 * 2.0 * 3.0,
        2.0 * (1.5 * 2.0 + 2.0 * 3.0 + 3.0 * 1.5),
    );
    // The faces keep their places in the body.
    assert_eq!(flat_face(&moved, Vec3::Z), top);
    assert_eq!(flat_face(&moved, Vec3::X), side);
}

#[test]
fn offsets_that_cannot_be_made_are_refused() {
    let brick = block(&Frame::world(), 2.0, 3.0, 4.0).unwrap();
    for d in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            offset_body(&brick, d).unwrap_err(),
            OffsetError::BadDistance
        );
    }
    // Moved in by half its least width, the brick has no inside left.
    assert!(matches!(
        offset_body(&brick, -1.0),
        Err(OffsetError::EdgeCollapsed(_))
    ));
    assert!(matches!(
        offset_body(&brick, -1.5),
        Err(OffsetError::EdgeCollapsed(_))
    ));
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    assert!(matches!(
        offset_body(&ball, -1.0),
        Err(OffsetError::FaceCollapsed(_))
    ));
    // The input is never changed.
    let before = brick.clone();
    let _ = offset_body(&brick, 0.5).unwrap();
    compare(&brick, &before).unwrap();
}

#[test]
fn hollow_bodies_have_walls_of_one_thickness() {
    let (t, brick) = (0.25, block(&Frame::world(), 4.0, 3.0, 2.0).unwrap());
    // Closed: a void inside.
    let shell = hollow(&brick, t, &[]).unwrap();
    let inner = (3.5, 2.5, 1.5);
    assert_solid(
        "closed box",
        &shell,
        24.0 - inner.0 * inner.1 * inner.2,
        52.0 + 2.0 * (inner.0 * inner.1 + inner.1 * inner.2 + inner.2 * inner.0),
    );
    assert_eq!(counts(&shell), (12, 24, 16));
    // Outside, the walls, and the void within.
    assert_eq!(shell.census().regions, 3);

    // Open at the top: a box with a rim.
    let top = flat_face(&brick, Vec3::Z);
    let tray = hollow(&brick, t, &[top]).unwrap();
    let deep = 2.0 - t;
    assert_solid(
        "open box",
        &tray,
        24.0 - inner.0 * inner.1 * deep,
        // Outside, the rim, the floor and the walls inside.
        (52.0 - 12.0)
            + (12.0 - inner.0 * inner.1)
            + inner.0 * inner.1
            + 2.0 * (inner.0 + inner.1) * deep,
    );
    assert_eq!(counts(&tray), (11, 24, 16));

    // Open at both ends: a tube.
    let bottom = flat_face(&brick, -Vec3::Z);
    let duct = hollow(&brick, t, &[top, bottom]).unwrap();
    assert_solid(
        "duct",
        &duct,
        (12.0 - inner.0 * inner.1) * 2.0,
        2.0 * (12.0 - inner.0 * inner.1) + 14.0 * 2.0 + 2.0 * (inner.0 + inner.1) * 2.0,
    );
    assert_eq!(counts(&duct), (10, 24, 16));

    // A cup turned from a rod.
    let rod = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let mouth = flat_face(&rod, Vec3::Z);
    let cup = hollow(&rod, t, &[mouth]).unwrap();
    let (r, deep) = (1.0 - t, 2.0 - t);
    assert_solid(
        "cup",
        &cup,
        PI * (2.0 - r * r * deep),
        PI * (1.0 + 4.0 + (1.0 - r * r) + r * r + 2.0 * r * deep),
    );

    // A ball with a ball inside.
    let ball = sphere(&Frame::world(), 2.0).unwrap();
    let hollowed = hollow(&ball, 0.5, &[]).unwrap();
    assert_solid(
        "hollow ball",
        &hollowed,
        4.0 / 3.0 * PI * (8.0 - 1.5_f64.powi(3)),
        4.0 * PI * (4.0 + 2.25),
    );

    // Walls must be thinner than the body.
    assert!(hollow(&brick, 1.0, &[]).is_err());
    for bad in [0.0, -0.1, f64::NAN] {
        assert_eq!(
            hollow(&brick, bad, &[]).unwrap_err(),
            OffsetError::BadDistance
        );
    }
}

#[test]
fn rounded_bodies_are_hollowed() {
    // A brick with every edge rounded, hollowed: the inside is rounded
    // too, about the same centres.
    let brick = block(&Frame::world(), 6.0, 8.0, 10.0).unwrap();
    let edges: Vec<_> = brick.edges().collect();
    let rounded = blend_edges(&brick, &edges, 1.0).unwrap();
    let grown_by = |r: f64| {
        (
            192.0 + 208.0 * r + 18.0 * PI * r * r + 4.0 * PI * r * r * r / 3.0,
            208.0 + 36.0 * PI * r + 4.0 * PI * r * r,
        )
    };
    let shell = hollow(&rounded, 0.5, &[]).unwrap();
    let (outer, inner) = (grown_by(1.0), grown_by(0.5));
    assert_solid(
        "rounded shell",
        &shell,
        outer.0 - inner.0,
        outer.1 + inner.1,
    );
    assert_eq!(counts(&shell), (52, 96, 48));

    // A beaker: a rod with the rim of its base rounded, open at the top.
    // What is taken out is a smaller rod with a smaller rounding.
    let (t, radius, height, round) = (0.25, 2.0, 3.0, 0.75);
    let base_rim = |body: &Body, z: f64| {
        (body.edges())
            .find(|&e| (body.edge_curve(e).unwrap().0.point(0.0).z - z).abs() < 1e-12)
            .unwrap()
    };
    let rod = cylinder(&Frame::world(), radius, height).unwrap();
    let outside = blend_edges(&rod, &[base_rim(&rod, 0.0)], round).unwrap();
    let mouth = flat_face(&outside, Vec3::Z);
    let beaker = hollow(&outside, t, &[mouth]).unwrap();
    let core = cylinder(&Frame::at(Vec3::Z * t), radius - t, height - t).unwrap();
    let inside = blend_edges(&core, &[base_rim(&core, t)], round - t).unwrap();
    let (whole, taken) = (
        mass_properties(&outside).unwrap(),
        mass_properties(&inside).unwrap(),
    );
    let mouth_area = PI * (radius - t) * (radius - t);
    assert_solid(
        "beaker",
        &beaker,
        whole.volume - taken.volume,
        whole.area + taken.area - 2.0 * mouth_area,
    );
    // A rounding as thin as the wall has nothing left inside it.
    assert!(matches!(
        hollow(&outside, round, &[mouth]),
        Err(OffsetError::FaceCollapsed(_))
    ));
}
