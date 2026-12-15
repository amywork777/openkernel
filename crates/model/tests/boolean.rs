//! Booleans give valid bodies with the volumes and areas of the exact result.

use openkernel_geom::{Circle, Curve, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    block, boolean, cylinder, intersect, loft, mass_properties, sphere, subtract, tessellate,
    torus, unite, Body, BooleanError, BooleanOp, BooleanOptions, FacetOptions, LoftOptions,
};
use openkernel_topo::{check, Sense};
use std::f64::consts::PI;

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame::at(Vec3::new(x, y, z))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// Checks that a body is valid and has the given volume and area.
#[track_caller]
fn assert_solid(name: &str, body: &Body, volume: f64, area: f64) {
    let faults = check(body);
    assert!(faults.is_empty(), "{name}: {faults:?}");
    let mass = mass_properties(body).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert!(
        close(mass.volume, volume),
        "{name}: volume {} against {volume}",
        mass.volume
    );
    assert!(
        close(mass.area, area),
        "{name}: area {} against {area}",
        mass.area
    );
    // The facets close up too.
    let mesh =
        tessellate(body, &FacetOptions::default()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert!(mesh.is_closed(), "{name}: the mesh has gaps");
}

/// The three results on two bodies, checked against the volume and area
/// of each body and of what they share: `(volume, area of a's boundary
/// inside b, area of b's boundary inside a)`.
#[track_caller]
fn assert_all(name: &str, a: &Body, b: &Body, shared: (f64, f64, f64)) {
    let (ma, mb) = (mass_properties(a).unwrap(), mass_properties(b).unwrap());
    let (volume, a_in_b, b_in_a) = shared;
    let both = intersect(a, b).unwrap_or_else(|e| panic!("{name} intersect: {e:?}"));
    assert_solid(&format!("{name} intersect"), &both, volume, a_in_b + b_in_a);
    let either = unite(a, b).unwrap_or_else(|e| panic!("{name} unite: {e:?}"));
    assert_solid(
        &format!("{name} unite"),
        &either,
        ma.volume + mb.volume - volume,
        ma.area + mb.area - a_in_b - b_in_a,
    );
    let less = subtract(a, b).unwrap_or_else(|e| panic!("{name} subtract: {e:?}"));
    assert_solid(
        &format!("{name} subtract"),
        &less,
        ma.volume - volume,
        ma.area - a_in_b + b_in_a,
    );
}

#[test]
fn two_blocks_that_overlap_at_a_corner() {
    let a = block(&at(0.0, 0.0, 0.0), 2.0, 2.0, 2.0).unwrap();
    let b = block(&at(1.0, 1.0, 1.0), 2.0, 2.0, 2.0).unwrap();
    // They share a unit cube, three of whose faces come from each.
    assert_all("corner blocks", &a, &b, (1.0, 3.0, 3.0));
    let either = unite(&a, &b).unwrap();
    let census = either.census();
    assert_eq!((census.faces, census.edges, census.vertices), (12, 30, 20));
    let both = intersect(&a, &b).unwrap();
    let census = both.census();
    assert_eq!((census.faces, census.edges, census.vertices), (6, 12, 8));
}

#[test]
fn a_block_through_a_block() {
    let a = block(&at(0.0, 0.0, 0.0), 4.0, 4.0, 1.0).unwrap();
    let b = block(&at(0.0, 0.0, -1.0), 1.0, 1.0, 3.0).unwrap();
    // A square bar through a plate: the plate keeps a square hole.
    assert_all("bar through plate", &a, &b, (1.0, 2.0, 4.0));
    let holed = subtract(&a, &b).unwrap();
    let census = holed.census();
    assert_eq!((census.faces, census.loops), (10, 12));
}

#[test]
fn a_block_inside_a_block_leaves_a_hollow() {
    let a = block(&at(0.0, 0.0, 0.0), 4.0, 4.0, 4.0).unwrap();
    let b = block(&at(0.0, 0.0, 1.0), 2.0, 2.0, 2.0).unwrap();
    let hollow = subtract(&a, &b).unwrap();
    assert_solid("hollow block", &hollow, 64.0 - 8.0, 96.0 + 24.0);
    let census = hollow.census();
    assert_eq!((census.regions, census.shells), (3, 4));
    // Uniting with what is inside changes nothing, and so on.
    assert_solid("swallowed", &unite(&a, &b).unwrap(), 64.0, 96.0);
    assert_solid("kernel", &intersect(&a, &b).unwrap(), 8.0, 24.0);
    assert_eq!(subtract(&b, &a).unwrap_err(), BooleanError::Empty);
}

#[test]
fn blocks_apart_unite_into_two_lumps() {
    let a = block(&at(0.0, 0.0, 0.0), 1.0, 1.0, 1.0).unwrap();
    let b = block(&at(5.0, 0.0, 0.0), 1.0, 1.0, 1.0).unwrap();
    let pair = unite(&a, &b).unwrap();
    assert_solid("two lumps", &pair, 2.0, 12.0);
    assert_eq!(pair.census().regions, 3);
    assert_eq!(intersect(&a, &b).unwrap_err(), BooleanError::Empty);
    assert_solid("untouched", &subtract(&a, &b).unwrap(), 1.0, 6.0);
}

#[test]
fn blocks_with_faces_in_one_plane() {
    // The second block sits in a corner of the first, flush with its top
    // and two of its sides, and pokes out of none.
    let a = block(&at(0.0, 0.0, 0.0), 2.0, 2.0, 2.0).unwrap();
    let b = block(&at(0.5, 0.5, 1.0), 1.0, 1.0, 1.0).unwrap();
    let notched = subtract(&a, &b).unwrap();
    assert_solid("notched block", &notched, 8.0 - 1.0, 24.0);
    assert_solid("flush unite", &unite(&a, &b).unwrap(), 8.0, 24.0);
    assert_solid("flush intersect", &intersect(&a, &b).unwrap(), 1.0, 6.0);
    // Stacked: the blocks share a face from opposite sides.
    let c = block(&at(0.0, 0.0, 2.0), 2.0, 2.0, 1.0).unwrap();
    let tower = unite(&a, &c).unwrap();
    assert_solid("tower", &tower, 12.0, 4.0 + 4.0 + 4.0 * 6.0);
    assert_eq!(intersect(&a, &c).unwrap_err(), BooleanError::Empty);
    assert_solid("unstacked", &subtract(&a, &c).unwrap(), 8.0, 24.0);
    // Stacked with an overhang.
    let d = block(&at(1.0, 0.0, 2.0), 2.0, 2.0, 1.0).unwrap();
    let step = unite(&a, &d).unwrap();
    assert_solid("step", &step, 12.0, 24.0 + 16.0 - 2.0 * 2.0);
}

#[test]
fn faces_that_carry_on_from_each_other_become_one() {
    let counts = |body: &Body| {
        let census = body.census();
        (census.faces, census.edges, census.vertices)
    };
    let a = block(&at(0.0, 0.0, 0.0), 2.0, 2.0, 2.0).unwrap();
    // Stacked blocks of one width make one block, with nothing left to
    // show where they met.
    let c = block(&at(0.0, 0.0, 2.0), 2.0, 2.0, 1.0).unwrap();
    let tower = unite(&a, &c).unwrap();
    assert_solid("tower", &tower, 12.0, 4.0 + 4.0 + 4.0 * 6.0);
    assert_eq!(counts(&tower), (6, 12, 8));
    assert_eq!(counts(&unite(&c, &a).unwrap()), (6, 12, 8));
    // With an overhang the sides in one plane become two faces like a Z,
    // and the body is that Z pushed along: eight sides and two ends.
    let d = block(&at(1.0, 0.0, 2.0), 2.0, 2.0, 1.0).unwrap();
    let step = unite(&a, &d).unwrap();
    assert_solid("step", &step, 12.0, 24.0 + 16.0 - 2.0 * 2.0);
    assert_eq!(counts(&step), (10, 24, 16));
    // A block flush in a corner of another disappears into it.
    let b = block(&at(0.5, 0.5, 1.0), 1.0, 1.0, 1.0).unwrap();
    assert_eq!(counts(&unite(&a, &b).unwrap()), (6, 12, 8));
    // A cylinder stood on another of its size: one wall, two ends.
    let lower = cylinder(&at(0.0, 0.0, 0.0), 0.5, 1.0).unwrap();
    let upper = cylinder(&at(0.0, 0.0, 1.0), 0.5, 2.0).unwrap();
    let rod = unite(&lower, &upper).unwrap();
    assert_solid("rod", &rod, PI * 0.25 * 3.0, PI * 3.0 + 2.0 * PI * 0.25);
    assert_eq!(counts(&rod), counts(&lower));
    // What is cut away leaves the faces it does not reach as they were.
    let slot = block(&at(0.0, 0.0, 1.5), 2.0, 1.0, 1.0).unwrap();
    assert_eq!(counts(&subtract(&tower, &slot).unwrap()), (10, 24, 16));
}

#[test]
fn a_torus_cut_through_by_a_plane() {
    // A block whose top is half way up the upper half of a torus. Below
    // it the torus is one face that goes round the tube from one ring of
    // the section to the other, across the seam of the surface.
    let ring = torus(&at(0.0, 0.0, 0.0), 3.0, 1.0).unwrap();
    let under = block(&at(0.0, 0.0, -19.5), 20.0, 20.0, 20.0).unwrap();
    let whole = 2.0 * PI * PI * 3.0;
    // The segment of the tube's disc above the plane, turned about the
    // axis: its centroid is on the tube's centre line.
    let segment = (0.5_f64).acos() - 0.5 * (0.75_f64).sqrt();
    let above = 2.0 * PI * 3.0 * segment;
    let section = PI * ((3.0 + 0.75_f64.sqrt()).powi(2) - (3.0 - 0.75_f64.sqrt()).powi(2));
    let arc = 2.0 * (0.5_f64).acos();
    let skin = 2.0 * PI * 3.0 * arc;
    let lower = intersect(&ring, &under).unwrap();
    assert_solid(
        "torus below",
        &lower,
        whole - above,
        4.0 * PI * PI * 3.0 - skin + section,
    );
    let census = lower.census();
    assert_eq!((census.faces, census.edges, census.vertices), (2, 2, 0));
    let upper = subtract(&ring, &under).unwrap();
    assert_solid("torus above", &upper, above, skin + section);
    let census = upper.census();
    assert_eq!((census.faces, census.edges, census.vertices), (2, 2, 0));
}

#[test]
fn a_cylinder_drilled_through_a_block() {
    let a = block(&at(0.0, 0.0, 0.0), 4.0, 4.0, 1.0).unwrap();
    let b = cylinder(&at(0.5, 0.25, -1.0), 0.5, 3.0).unwrap();
    let disc = PI * 0.25;
    let wall = PI * 1.0;
    assert_all("drilled plate", &a, &b, (disc, 2.0 * disc, wall));
    let holed = subtract(&a, &b).unwrap();
    let census = holed.census();
    assert_eq!((census.faces, census.edges, census.vertices), (7, 14, 8));
}

#[test]
fn a_cylinder_standing_in_a_block() {
    // A blind hole: the cylinder's end is inside the block.
    let a = block(&at(0.0, 0.0, 0.0), 4.0, 4.0, 2.0).unwrap();
    let b = cylinder(&at(0.0, 0.0, 1.0), 0.5, 3.0).unwrap();
    let disc = PI * 0.25;
    assert_all("blind hole", &a, &b, (disc, disc, disc + PI));
}

#[test]
fn a_sphere_and_a_block() {
    // A sphere centred on a corner of a block shares an eighth of itself.
    let a = block(&at(1.0, 1.0, 0.0), 2.0, 2.0, 2.0).unwrap();
    let tilted = Frame::from_z(Vec3::ZERO, Vec3::new(1.0, 2.0, -3.0)).unwrap();
    let b = sphere(&tilted, 1.0).unwrap();
    let eighth = (PI / 6.0, 3.0 * PI / 4.0, PI / 2.0);
    assert_all("sphere on a corner", &a, &b, eighth);
    // With the sphere upright the cuts pass through its pole.
    let upright = sphere(&at(0.0, 0.0, 0.0), 1.0).unwrap();
    let less = subtract(&upright, &a).unwrap();
    assert!(check(&less).is_empty());
    let mass = mass_properties(&less).unwrap();
    assert!(close(mass.volume, 7.0 * PI / 6.0));
    assert!(close(mass.area, 3.5 * PI + 0.75 * PI));
    // A sphere through the middle of a slab shares a zone.
    let slab = block(&at(0.0, 0.0, -0.5), 4.0, 4.0, 1.0).unwrap();
    let zone = PI * (1.0 - 0.25 / 3.0);
    assert_all(
        "sphere through a slab",
        &slab,
        &upright,
        (zone, 2.0 * PI * 0.75, 2.0 * PI),
    );
}

#[test]
fn two_spheres_meet_in_a_lens() {
    let a = sphere(&at(0.0, 0.0, 0.0), 1.0).unwrap();
    let b = sphere(&at(1.0, 0.0, 0.0), 1.0).unwrap();
    // Each cap has height 1/2.
    let cap_volume = PI * 0.25 * (3.0 - 0.5) / 3.0;
    let cap_area = 2.0 * PI * 0.5;
    assert_all("lens", &a, &b, (2.0 * cap_volume, cap_area, cap_area));
}

#[test]
fn cylinders_that_cross() {
    // A thin cylinder, radius r, through a fat one, radius 1, at right
    // angles. Their edges are intersection curves with no closed form.
    let fat = cylinder(&at(0.0, 0.0, -2.0), 1.0, 4.0).unwrap();
    let frame = Frame::new(Vec3::new(-2.0, 0.0, 0.0), Vec3::X, Vec3::Y).unwrap();
    let r = 0.5;
    let thin = cylinder(&frame, r, 4.0).unwrap();
    // Each point (y, z) of the thin cylinder's section is in the fat one
    // for a length 2 √(1 − y²), so the shared volume is
    // 4 ∫ √(1 − y²) √(r² − y²) dy over −r..r, and the area of the thin
    // cylinder's wall inside the fat one is the same length integrated
    // round the section. Both by quadrature rules that are exact here to
    // rounding.
    let n = 200;
    let volume: f64 = (1..=n)
        .map(|k| {
            let angle = PI * k as f64 / (n + 1) as f64;
            let x = angle.cos();
            PI / (n + 1) as f64 * angle.sin().powi(2) * (1.0 - r * r * x * x).sqrt()
        })
        .sum::<f64>()
        * 4.0
        * r
        * r;
    let wall: f64 = (0..n)
        .map(|k| {
            let angle = 2.0 * PI * (k as f64 + 0.5) / n as f64;
            2.0 * (1.0 - (r * angle.cos()).powi(2)).sqrt() * r * 2.0 * PI / n as f64
        })
        .sum();
    // The fat cylinder's wall inside the thin one: over the same section,
    // the two patches have area 2 ∫∫ dy dz / √(1 − y²).
    let patches: f64 = (1..=n)
        .map(|k| {
            let angle = PI * k as f64 / (n + 1) as f64;
            let x = angle.cos();
            PI / (n + 1) as f64 * angle.sin().powi(2) / (1.0 - r * r * x * x).sqrt()
        })
        .sum::<f64>()
        * 4.0
        * r
        * r;
    assert_all("crossed cylinders", &fat, &thin, (volume, patches, wall));
    let both = intersect(&fat, &thin).unwrap();
    let census = both.census();
    assert_eq!((census.faces, census.edges, census.vertices), (3, 2, 0));
}

#[test]
fn a_thin_bore_off_the_axis() {
    // A bore far narrower than anything the search for intersections
    // samples at, through a fat cylinder and off its axis. Every point
    // (y, z) of the bore's section is in the fat cylinder for a length
    // 2 √(1 − y²); with y = c + r sin θ the shared volume is
    // 4 r² ∫ cos² θ √(1 − y²) dθ over −π/2..π/2.
    let fat = cylinder(&at(0.0, 0.0, -2.0), 1.0, 4.0).unwrap();
    let c = 0.2;
    for r in [0.01, 0.001] {
        let frame = Frame::new(Vec3::new(-2.0, c, 0.123), Vec3::X, Vec3::Y).unwrap();
        let bore = cylinder(&frame, r, 4.0).unwrap();
        let n = 2000;
        let volume: f64 = (0..n)
            .map(|k| {
                let angle = PI * ((k as f64 + 0.5) / n as f64 - 0.5);
                let y = c + r * angle.sin();
                4.0 * r * r * angle.cos().powi(2) * (1.0 - y * y).sqrt() * PI / n as f64
            })
            .sum();
        let near = |found: f64, expected: f64| (found - expected).abs() <= 1e-7 * expected;
        let (whole, rod) = (4.0 * PI, PI * r * r * 4.0);
        for (name, result, expected, faces) in [
            ("intersect", intersect(&fat, &bore), volume, 3),
            ("intersect swapped", intersect(&bore, &fat), volume, 3),
            ("subtract", subtract(&fat, &bore), whole - volume, 4),
            ("subtract swapped", subtract(&bore, &fat), rod - volume, 6),
            ("unite", unite(&fat, &bore), whole + rod - volume, 7),
        ] {
            let body = result.unwrap_or_else(|e| panic!("{name} at {r}: {e:?}"));
            let faults = check(&body);
            assert!(faults.is_empty(), "{name} at {r}: {faults:?}");
            assert_eq!(body.census().faces, faces, "{name} at {r}");
            let found = mass_properties(&body).unwrap().volume;
            assert!(
                near(found, expected),
                "{name} at {r}: {found} against {expected}"
            );
        }
    }
}

#[test]
fn thin_overlaps_are_right_or_refused() {
    // Two blocks that overlap by a sliver a few tolerances thick. A
    // sliver too thin to tell from a shared face is refused; one thick
    // enough gives the exact result. Nothing invalid is returned.
    let a = block(&at(0.0, 0.0, 0.0), 2.0, 2.0, 2.0).unwrap();
    for tolerance in [1e-8, 1e-5] {
        let options = BooleanOptions {
            tolerance,
            ..BooleanOptions::default()
        };
        let mut solved = 0;
        for k in [0.25, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 16.0, 32.0, 128.0] {
            let depth = k * tolerance;
            let b = block(&at(0.0, 0.0, 2.0 - depth), 2.0, 2.0, 2.0).unwrap();
            for op in [BooleanOp::Unite, BooleanOp::Intersect, BooleanOp::Subtract] {
                let Ok(body) = boolean(&a, &b, op, &options) else {
                    continue;
                };
                assert!(check(&body).is_empty(), "{op:?} at {k} tolerances");
                let volume = mass_properties(&body).unwrap().volume;
                // Within a tolerance the blocks just touch.
                let shared = if k < 1.0 { 0.0 } else { 4.0 * depth };
                let expected = match op {
                    BooleanOp::Unite => 16.0 - shared,
                    BooleanOp::Intersect => shared,
                    BooleanOp::Subtract => 8.0 - shared,
                };
                assert!(
                    (volume - expected).abs() < 1e-12 + 4.0 * tolerance,
                    "{op:?} at {k} tolerances: {volume} against {expected}"
                );
                solved += 1;
            }
        }
        // Touching blocks and all but the thinnest slivers are solved.
        assert!(solved >= 3 * 5 + 2, "only {solved} solved at {tolerance}");
    }
}

#[test]
fn bodies_that_are_not_solids_are_refused() {
    let a = block(&at(0.0, 0.0, 0.0), 1.0, 1.0, 1.0).unwrap();
    let mut sheet = a.clone();
    sheet.set_kind(openkernel_topo::BodyKind::Sheet);
    assert_eq!(unite(&a, &sheet).unwrap_err(), BooleanError::NotSolid);
}

/// A cylinder of radius 2 and height 4 on the origin, whose wall is a
/// rational spline surface.
fn spline_cylinder() -> Body {
    let mut body = cylinder(&Frame::world(), 2.0, 4.0).unwrap();
    let foot = Point3::new(2.0, 0.0, 0.0);
    let line = NurbsCurve::segment(foot, foot + 4.0 * Vec3::Z).unwrap();
    let net = NurbsSurface::revolve(&line, Point3::ZERO, Vec3::Z).unwrap();
    let wall = (body.faces())
        .find(|&f| body.face(f).loops.len() == 2)
        .unwrap();
    let surface = body.add_surface(Surface::Nurbs(net), Sense::Positive);
    body.set_face_surface(wall, Some(surface), Sense::Positive);
    assert_eq!(check(&body), []);
    body
}

/// How many edges of a body lie on spline curves, and how many on curves
/// that were marched out between two surfaces.
fn spline_edges(body: &Body) -> (usize, usize) {
    let kind = |wanted: fn(&Curve) -> bool| {
        (body.edges())
            .filter(|&e| body.edge_curve(e).is_some_and(|(curve, _)| wanted(curve)))
            .count()
    };
    (
        kind(|curve| matches!(curve, Curve::Nurbs(_))),
        kind(|curve| matches!(curve, Curve::Intersection(_))),
    )
}

#[test]
fn planes_cut_spline_walls_along_their_own_curves() {
    let blank = spline_cylinder();
    // Across the axis one unit up: the cut is a ring of the wall itself.
    let below = block(&at(0.0, 0.0, -19.0), 20.0, 20.0, 20.0).unwrap();
    let low = intersect(&blank, &below).unwrap();
    assert_solid("low part", &low, 4.0 * PI, 12.0 * PI);
    assert_eq!(spline_edges(&low), (1, 0));
    let high = subtract(&blank, &below).unwrap();
    assert_solid("high part", &high, 12.0 * PI, 20.0 * PI);
    assert_eq!(spline_edges(&high), (1, 0));
    let both = unite(&blank, &below).unwrap();
    assert_solid("both", &both, 8000.0 + 12.0 * PI, 2400.0 + 12.0 * PI);

    // Through the axis: the cuts are two rulings of the wall.
    let beside = block(&at(10.0, 0.0, -5.0), 20.0, 20.0, 20.0).unwrap();
    let half = intersect(&blank, &beside).unwrap();
    assert_solid("half", &half, 8.0 * PI, 12.0 * PI + 16.0);
    assert_eq!(spline_edges(&half), (2, 0));
    let rest = subtract(&blank, &beside).unwrap();
    assert_solid("other half", &rest, 8.0 * PI, 12.0 * PI + 16.0);

    // A lofted cone, cut across half way up.
    let ring = |z: f64, radius: f64| {
        Curve::Circle(Circle::new(Point3::new(0.0, 0.0, z), Vec3::Z, Vec3::X, radius).unwrap())
    };
    let cone = loft(&[ring(0.0, 1.0), ring(3.0, 2.0)], &LoftOptions::default()).unwrap();
    let under = block(&at(0.0, 0.0, -18.5), 20.0, 20.0, 20.0).unwrap();
    let frustum = intersect(&cone, &under).unwrap();
    let slant = f64::hypot(1.5, 0.5);
    assert_solid(
        "frustum",
        &frustum,
        2.375 * PI,
        PI * (1.0 + 2.25 + 2.5 * slant),
    );
    assert_eq!(spline_edges(&frustum).1, 0);
}

#[test]
fn thin_wall_boss_retains_the_annular_top() {
    // Stress seed 777, cases 49 and 65. The inner and outer circles
    // previously rounded their angular segment counts differently.
    for (w, d, h, r, x, y, q) in [
        (
            90.95086672328941,
            83.3888292509835,
            18.909401174036045,
            19.960718419291585,
            -17.520605597769876,
            16.77969771650962,
            0.9997016018938131,
        ),
        (
            82.4647731742248,
            91.96862758760841,
            15.762561674546669,
            12.706877331739664,
            15.912155434170485,
            16.345239037450334,
            0.9999539820947777,
        ),
    ] {
        let [w, d, h, r, x, y] = [w, d, h, r, x, y].map(|v| v * 0.001);
        let blank = block(&Frame::world(), w, d, h).unwrap();
        let post = cylinder(&at(x, y, h * 0.9), r, h).unwrap();
        let inner = r * q;
        let bore = cylinder(&at(x, y, -h), inner, 4. * h).unwrap();
        let body = subtract(&unite(&blank, &post).unwrap(), &bore).unwrap();
        let volume = w * d * h + PI * h * (0.9 * r * r - 1.9 * inner * inner);
        let area =
            2. * (w * d + (w + d) * h - PI * inner * inner + PI * h * (0.9 * r + 1.9 * inner));
        assert_solid("thin boss", &body, volume, area);
        assert!((mass_properties(&body).unwrap().volume / volume - 1.).abs() < 1e-10);
        assert!(tessellate(&body, &FacetOptions::new(h * 0.001, 0.16))
            .unwrap()
            .is_closed());
    }
}

#[test]
fn slicing_a_weighted_waist() {
    let (r, h, x, y, q) = (
        20.637517004861582 * 0.001,
        9.288635163106846 * 0.001,
        -8.488736000393981 * 0.001,
        -3.048233670187117 * 0.001,
        2.323732693928222,
    );
    let mut part = cylinder(&Frame::world(), r, h).unwrap();
    let profile = NurbsCurve::new(
        2,
        openkernel_geom::KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![
            Vec3::X * r,
            Vec3::new(r + x, 0., h * 0.5 + y),
            Vec3::new(r, 0., h),
        ],
        Some(vec![1., q, 1.]),
    )
    .unwrap();
    let wall = part
        .faces()
        .find(|&f| part.face(f).loops.len() == 2)
        .unwrap();
    let surface = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    let id = part.add_surface(Surface::Nurbs(surface), Sense::Positive);
    part.set_face_surface(wall, Some(id), Sense::Positive);
    let lower = block(&Frame::at(-Vec3::Z * h), 4. * r, 4. * r, 1.5 * h).unwrap();
    let cut = intersect(&part, &lower).unwrap();
    assert_solid("section", &cut, 3.701686162435442e-6, 0.0031068586812677207);
}

#[test]
fn classify_a_nearly_parallel_wedge_at_its_wide_end() {
    // Seed 9001, stress case 114. Clip the horizontal rectangles
    // and extrude their overlap to get the expected volume and area.
    let (w, d, h) = (
        134.98420139519774 * 0.001,
        47.25174184363598 * 0.001,
        13.888750060236973 * 0.001,
    );
    let blank = block(&Frame::world(), w, d, h).unwrap();
    for angle in [-1.1069717060222632e-6_f64, 1.1069717060222632e-6] {
        let frame = Frame::new(
            Vec3::new(w / 8., d / 10., h * 0.2),
            Vec3::Z,
            Vec3::new(angle.cos(), angle.sin(), 0.),
        )
        .unwrap();
        let tool = block(&frame, w * 0.75, d * 0.8, h * 1.2).unwrap();
        let part = intersect(&blank, &tool).unwrap();
        if angle < 0. {
            assert_solid(
                "thin wedge",
                &part,
                4.252114792937078e-5,
                0.010743619049613854,
            );
            let m = mass_properties(&part).unwrap();
            assert!(
                m.centre.distance(Vec3::new(
                    0.01687303506472134,
                    0.004725166529101592,
                    0.008333250036142183
                )) < 1e-12
            );
        }
        assert_eq!(check(&part), []);
    }
}
