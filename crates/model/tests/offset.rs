//! Bodies grown, shrunk and hollowed by moving their faces.

use openkernel_geom::{Curve, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, block, cone, cylinder, extrude, hollow, hollow_by, loft, mass_properties,
    offset_body, offset_faces, sphere, subtract, tessellate, torus, FacetOptions, LoftOptions,
    OffsetError, Profile,
};
use openkernel_topo::{check, compare, Body, EdgeId, FaceId};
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
    // Moved in by its whole radius or more it is sharp again, with no
    // rounded faces left.
    for d in [1.0, 1.25] {
        let sharp = offset_body(&rounded, -d).unwrap();
        let [x, y, z] = [6.0, 8.0, 10.0].map(|side| side - 2.0 * d);
        let area = 2.0 * (x * y + y * z + z * x);
        assert_solid(&format!("brick in by {d}"), &sharp, x * y * z, area);
        assert_eq!(counts(&sharp), (6, 12, 8));
    }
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

    // Tangent lids must stay with their rounded walls during offset.
    let top = flat_face(&rounded, Vec3::Z);
    let bottom = flat_face(&rounded, -Vec3::Z);
    for open in [vec![top], vec![bottom, top], vec![top, top]] {
        let count = if open.contains(&bottom) { 2. } else { 1. };
        let through = hollow(&rounded, 0.5, &open).unwrap();
        assert_solid(
            "open rounded brick",
            &through,
            outer.0 - inner.0 - count * 24. * 0.5,
            outer.1 + inner.1 + count * (20. * 0.5 - 48.),
        );
    }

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
    let rimmed = blend_edges(&rod, &rod.edges().collect::<Vec<_>>(), round).unwrap();
    let lid = flat_face(&rimmed, Vec3::Z);
    let vessel = hollow(&rimmed, t, &[lid]).unwrap();
    let closed = mass_properties(&hollow(&rimmed, t, &[]).unwrap()).unwrap();
    let a = radius - round;
    assert_solid(
        "rounded mouth",
        &vessel,
        closed.volume - PI * a * a * t,
        closed.area + 2. * PI * a * (t - a),
    );
    // A rounding no thicker than the wall leaves a sharp corner inside it.
    for t in [round, 1.0] {
        let beaker = hollow(&outside, t, &[mouth]).unwrap();
        let (bore, deep) = (radius - t, height - t);
        assert_solid(
            "thick beaker",
            &beaker,
            whole.volume - PI * bore * bore * deep,
            whole.area + 2.0 * PI * bore * deep,
        );
        assert_eq!(counts(&beaker).0, 6);
    }
}

/// A closed smooth outline of three lobes about the z axis at the height
/// `z`: a cubic spline on evenly spaced knots that run on past its range.
fn lobed(z: f64, size: f64) -> NurbsCurve {
    let count = 12;
    let around = |i: usize| {
        let t = 2.0 * PI * ((i + count - 1) % count) as f64 / count as f64;
        let r = size * (2.0 + 0.5 * (3.0 * t).cos());
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let points: Vec<Point3> = (0..count + 3).map(around).collect();
    let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
    NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap()
}

/// The area inside a flat closed curve about `Z` and its length, from
/// many short chords, with the error of the chords taken off by doing it
/// again with twice as many (Richardson).
fn area_and_length(curve: &NurbsCurve) -> (f64, f64) {
    let domain = curve.domain();
    let with = |n: usize| {
        let at = |i: usize| curve.point(domain.at((i % n) as f64 / n as f64));
        (0..n).fold((0.0, 0.0), |(area, length), i| {
            let (a, b) = (at(i), at(i + 1));
            (area + 0.5 * (a.x * b.y - b.x * a.y), length + a.distance(b))
        })
    };
    let (coarse, fine) = (with(20_000), with(40_000));
    (
        (4.0 * fine.0 - coarse.0).abs() / 3.0,
        (4.0 * fine.1 - coarse.1) / 3.0,
    )
}

/// The spline surface of the one face of a body that has one.
fn spline_wall(body: &Body) -> (FaceId, NurbsSurface) {
    (body.faces())
        .find_map(
            |face| match body.surface(body.face(face).surface?).def.as_basic()? {
                Surface::Nurbs(spline) => Some((face, spline.clone())),
                _ => None,
            },
        )
        .unwrap()
}

/// A valid closed solid with the given volume, less exactly than
/// [`assert_solid`] asks: an offset spline is as near the true offset as
/// the body is precise, and no nearer.
#[track_caller]
fn assert_volume(name: &str, body: &Body, volume: f64, area: Option<f64>) {
    assert_eq!(check(body), [], "{name}");
    let mass = mass_properties(body).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-7 * b.abs();
    assert!(
        close(mass.volume, volume),
        "{name}: volume {} not {volume}",
        mass.volume
    );
    if let Some(area) = area {
        assert!(
            close(mass.area, area),
            "{name}: area {} not {area}",
            mass.area
        );
    }
    let mesh = tessellate(body, &FacetOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(mesh.is_closed(), "{name}: the mesh has gaps");
}

#[test]
fn prisms_on_splines_grow_and_shrink() {
    let outline = lobed(0.0, 1.0);
    let (area, length) = area_and_length(&outline);
    let sections = [Curve::Nurbs(outline), Curve::Nurbs(lobed(3.0, 1.0))];
    let prism = loft(&sections, &LoftOptions::default()).unwrap();
    for d in [0.1, -0.1] {
        let moved = offset_body(&prism, d).unwrap();
        assert_eq!(counts(&moved), counts(&prism));
        // A smooth outline moved off by d holds A + L d + pi d squared and
        // is L + 2 pi d long (Steiner), and the prism is 2 d taller.
        let flat = area + length * d + PI * d * d;
        let (round, height) = (length + 2.0 * PI * d, 3.0 + 2.0 * d);
        assert_volume(
            &format!("prism by {d}"),
            &moved,
            flat * height,
            Some(2.0 * flat + round * height),
        );
        // Straight up and down the wall is as it was, and it still goes
        // all the way round.
        let (_, wall) = spline_wall(&moved);
        assert_eq!(wall.v_degree(), 1);
        assert_eq!(wall.counts().1, 2);
        assert_eq!(wall.is_periodic(), (true, false));
    }
    // The lobes curve more tightly than this on the inside.
    assert!(matches!(
        offset_body(&prism, -1.0),
        Err(OffsetError::FaceCollapsed(_))
    ));
}

#[test]
fn a_tapered_wall_moves_off_by_the_distance_everywhere() {
    let sections = [Curve::Nurbs(lobed(0.0, 1.0)), Curve::Nurbs(lobed(2.0, 0.5))];
    let taper = loft(&sections, &LoftOptions::default()).unwrap();
    let (face, old) = spline_wall(&taper);
    let outward = taper.face_orientation(face).unwrap().sign();
    let whole = mass_properties(&taper).unwrap();
    for d in [0.05, -0.05] {
        let moved = offset_body(&taper, d).unwrap();
        assert_eq!(check(&moved), [], "{d}");
        assert_eq!(counts(&moved), counts(&taper));
        // Every point of the new wall is the distance from the old one,
        // on the side it was sent to.
        let (_, new) = spline_wall(&moved);
        let (ud, vd) = (old.u_domain(), old.v_domain());
        for i in 0..40 {
            for j in 0..=8 {
                let (u, v) = (ud.at(i as f64 / 40.0), vd.at(j as f64 / 8.0));
                let from = old.point(u, v) + old.normal(u, v).unwrap() * (d * outward);
                let (nu, nv) = new.parameters_of(from);
                let apart = new.point(nu, nv).distance(from);
                assert!(apart < 1e-7, "{d} at {u} {v}: {apart}");
            }
        }
        // The ends are flat and the distance further out.
        let mesh = tessellate(&moved, &FacetOptions::default()).unwrap();
        assert!(mesh.is_closed());
        let (low, high) = (mesh.points.iter()).fold((f64::MAX, f64::MIN), |(low, high), p| {
            (low.min(p.z), high.max(p.z))
        });
        assert!((low + d).abs() < 1e-9 && (high - 2.0 - d).abs() < 1e-9);
        // And it holds more, or less, by about its area times the distance.
        let volume = mass_properties(&moved).unwrap().volume;
        let gained = (volume - whole.volume) / (whole.area * d);
        assert!((gained - 1.0).abs() < 0.1, "{d}: {gained}");
    }
}

#[test]
fn prisms_on_splines_are_hollowed() {
    let outline = lobed(0.0, 1.0);
    let (area, length) = area_and_length(&outline);
    let sections = [Curve::Nurbs(outline), Curve::Nurbs(lobed(3.0, 1.0))];
    let prism = loft(&sections, &LoftOptions::default()).unwrap();
    let t = 0.1;
    let inner = area - length * t + PI * t * t;
    // Closed: a void inside.
    let shell = hollow(&prism, t, &[]).unwrap();
    assert_volume("closed", &shell, 3.0 * area - inner * (3.0 - 2.0 * t), None);
    assert_eq!(counts(&shell), (6, 4, 0));
    assert_eq!(shell.census().regions, 3);
    // Open at the top: a cup with a rim.
    let top = flat_face(&prism, Vec3::Z);
    let cup = hollow(&prism, t, &[top]).unwrap();
    assert_volume("open", &cup, 3.0 * area - inner * (3.0 - t), None);
    assert_eq!(counts(&cup), (5, 4, 0));
}

#[test]
fn individual_wall_thicknesses_in_an_open_tray() {
    let brick = block(&Frame::world(), 4., 3., 2.).unwrap();
    let top = flat_face(&brick, Vec3::Z);
    let base = flat_face(&brick, -Vec3::Z);
    let side = flat_face(&brick, Vec3::X);
    let walls = BTreeMap::from([(base, 0.6), (side, 0.5)]);
    let tray = hollow_by(&brick, 0.25, &[top], &walls).unwrap();
    let (w, d, h) = (3.25, 2.5, 1.4);
    assert_solid(
        "heavy base and side",
        &tray,
        24. - w * d * h,
        52. + 2. * (w + d) * h,
    );
    assert_eq!(counts(&tray), (11, 24, 16));
    for t in [0., -0.2, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            hollow_by(&brick, 0.25, &[], &BTreeMap::from([(side, t)])),
            Err(OffsetError::BadDistance)
        ));
    }
    assert!(
        matches!(hollow_by(&brick,0.25,&[base],&walls), Err(OffsetError::Unsupported(f,_)) if f==base)
    );
}

#[test]
fn replaced_geometry_cleanup_keeps_free_and_fin_owned_curves() {
    use openkernel_topo::Sense;
    let mut b = block(&Frame::world(), 4., 3., 2.).unwrap();
    let edge = b.edges().next().unwrap();
    let fin = b.edge(edge).fins[0];
    let original = b.edge(edge).curve.unwrap();
    let surface = b.face(b.fin_face(fin)).surface.unwrap();
    let definition = b.curve(original).def.clone();
    let free = b.add_curve(definition.clone(), Sense::Positive);
    let on_fin = b.add_curve(definition.clone(), Sense::Positive);
    let stale = b.add_curve(definition, Sense::Positive);
    let old = b.add_surface(b.surface(surface).def.clone(), Sense::Positive);
    b.set_fin_curve(fin, Some(on_fin));
    b.discard_unused_geometry(&[original, on_fin, stale, stale], &[surface, old, old]);
    assert!(!b.contains(stale) && !b.contains(old));
    assert!(b.contains(surface) && b.contains(original) && b.contains(on_fin) && b.contains(free));
    b.set_fin_curve(fin, None);
    b.discard_unused_geometry(&[on_fin], &[]);
    assert!(!b.contains(on_fin));
    let grown = offset_body(&b, 0.1).unwrap();
    assert!(grown.contains(free));
    assert!(!grown.contains(original) && !grown.contains(surface));
    assert_eq!(grown.curves().count(), b.curves().count());
    assert_eq!(grown.surfaces().count(), b.surfaces().count());
}

#[test]
fn translated_edges_may_pass_the_old_midpoint_but_cannot_reverse() {
    let (w, d, h) = (0.08, 0.04, 0.01);
    let blank = block(&Frame::world(), w, d, h).unwrap();
    let top = flat_face(&blank, Vec3::Z);
    for t in [0.005, 0.007, 0.009999] {
        let tray = hollow(&blank, t, &[top]).unwrap();
        let (a, b, c) = (w - 2. * t, d - 2. * t, h - t);
        let volume = w * d * h - a * b * c;
        let area = 2. * (w * d + h * (w + d) + c * (a + b));
        assert_solid("shallow recess", &tray, volume, area);
        assert!((mass_properties(&tray).unwrap().volume / volume - 1.).abs() < 1e-10);
    }
    let base = flat_face(&blank, -Vec3::Z);
    let shifts = BTreeMap::from([(base, -1.1 * h)]);
    assert!(matches!(
        offset_faces(&blank, 0., &shifts),
        Err(OffsetError::EdgeCollapsed(_))
    ));
}

#[test]
fn close_spline_shell_walls_are_separated_without_exhausting_intersection_search() {
    let (w, h, thickness) = (
        0.05107101556800901,
        0.17410858707991832,
        0.0004070125864743524,
    );
    let section = |z, scale| {
        let points = (0..15)
            .map(|i| {
                let a = 2. * PI * ((i + 11) % 12) as f64 / 12.;
                let r = w * scale * (1. + 0.06965575873203942 * (3. * a).cos());
                Point3::new(r * a.cos(), r * a.sin(), z)
            })
            .collect();
        NurbsCurve::new(
            3,
            KnotVector::new((0..19).map(|i| i as f64 - 3.).collect()).unwrap(),
            points,
            None,
        )
        .unwrap()
    };
    let t = openkernel_math::Transform::rotation(
        Point3::ZERO,
        Vec3::new(1., 2., 3.),
        1.482787936601971,
    )
    .unwrap()
    .then(&openkernel_math::Transform::translation(Vec3::new(
        -0.01204570660246224,
        -0.014_758_362_736_978_46,
        h,
    )));
    for taper in [1., 0.8] {
        let source = loft(
            &[
                Curve::Nurbs(section(0., 1.)),
                Curve::Nurbs(section(h, taper)),
            ],
            &LoftOptions::default(),
        )
        .unwrap();
        let top = source
            .faces()
            .find(|&f| {
                source
                    .face_normal(f, 0., 0.)
                    .is_some_and(|n| n.dot(Vec3::Z) > 1. - 1e-10)
            })
            .unwrap();
        for transform in [openkernel_math::Transform::IDENTITY, t] {
            let body = openkernel_model::copy_under(&source, &transform);
            for open in [vec![], vec![top]] {
                let shell = hollow(&body, thickness, &open).unwrap();
                assert_eq!(check(&shell), []);
                assert!(shell.is_volume_boundary());
                let m = mass_properties(&shell).unwrap();
                assert!(m.volume > 0. && m.volume < mass_properties(&body).unwrap().volume);
                assert!(tessellate(&shell, &FacetOptions::new(w * 0.001, 0.15))
                    .unwrap()
                    .is_closed());
            }
        }
    }
}

/// The top of a rounded block or rod brought down into the round, to its
/// foot, and past it. The round is cut off lower, and then gone.
#[test]
fn a_face_moves_into_and_past_a_round() {
    let r = 5.0_f64;
    // Under the quarter circle, from its foot up to a height.
    let under = |m: f64| (m * (r * r - m * m).max(0.0).sqrt() + r * r * (m / r).asin()) / 2.0;
    let level = |body: &Body, z: f64| -> Vec<EdgeId> {
        (body.edges())
            .filter(|&e| {
                let (curve, _) = body.edge_curve(e).unwrap();
                let span = body.edge_interval(e).unwrap();
                [0.0, 0.3, 0.6]
                    .iter()
                    .all(|&k| (curve.point(span.at(k)).z - z).abs() < 1e-9)
            })
            .collect()
    };
    for down in [1.0, 2.5, 4.9, 5.0, 7.0] {
        let m = (r - down).max(0.0);
        let bar = block(&Frame::world(), 40.0, 30.0, 20.0).unwrap();
        let edge = level(&bar, 20.0)[0];
        let long = {
            let [a, b] = bar.edge_ends(edge).unwrap().map(|v| bar.position(v));
            a.distance(b)
        };
        let bar = blend_edges(&bar, &[edge], r).unwrap();
        let moved = BTreeMap::from([(flat_face(&bar, Vec3::Z), -down)]);
        let cut = offset_faces(&bar, 0.0, &moved).unwrap_or_else(|e| panic!("bar {down}: {e}"));
        let volume = 1200.0 * (20.0 - down) - long * (r * m - under(m));
        assert_volume(&format!("bar {down}"), &cut, volume, None);
        assert_eq!(cut.census().faces, if m > 0.0 { 7 } else { 6 });

        let rod = cylinder(&Frame::world(), 12.0, 20.0).unwrap();
        let rod = blend_edges(&rod, &level(&rod, 20.0), r).unwrap();
        let moved = BTreeMap::from([(flat_face(&rod, Vec3::Z), -down)]);
        let cut = offset_faces(&rod, 0.0, &moved).unwrap_or_else(|e| panic!("rod {down}: {e}"));
        let e = 12.0 - r;
        let round = (e * e + r * r) * m + 2.0 * e * under(m) - m.powi(3) / 3.0;
        let straight = 144.0 * (20.0 - down - m);
        assert_volume(&format!("rod {down}"), &cut, PI * (straight + round), None);
        assert_eq!(cut.census().faces, if m > 0.0 { 4 } else { 3 });
    }
}
