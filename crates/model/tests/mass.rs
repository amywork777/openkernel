//! Mass properties of the primitives match their closed forms.

use openkernel_geom::{Circle, Cylinder, Plane, Torus};
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    block, cone, cylinder, mass_properties, sphere, tessellate, torus, weighted_mass, Densities,
    FacetOptions, MassError, MassProperties, WeightedMass,
};
use openkernel_topo::{
    check, AttributeDef, Body, BodyKind, EdgeId, FieldKind, FieldValue, Owner, Sense, ShellId,
    SurfaceDef,
};
use std::f64::consts::PI;

fn tilted() -> Frame {
    Frame::from_z(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0)).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-10 * a.abs().max(b.abs()).max(1.0)
}

/// The moment of inertia about an axis through the centre of gravity.
fn about(m: &MassProperties, axis: Vec3) -> f64 {
    let a = [axis.x, axis.y, axis.z];
    (0..3)
        .map(|i| (0..3).map(|j| a[i] * m.inertia[i][j] * a[j]).sum::<f64>())
        .sum()
}

/// Checks volume, area, centre and the moments about the frame's axes.
fn assert_mass(
    name: &str,
    m: &MassProperties,
    frame: &Frame,
    volume: f64,
    area: f64,
    height: f64,
    moments: [f64; 3],
) {
    assert!(
        close(m.volume, volume),
        "{name}: volume {} against {volume}",
        m.volume
    );
    assert!(
        close(m.area, area),
        "{name}: area {} against {area}",
        m.area
    );
    let centre = frame.point(0.0, 0.0, height);
    assert!(
        m.centre.distance(centre) < 1e-10,
        "{name}: centre {:?} against {centre:?}",
        m.centre
    );
    for (axis, expected) in [frame.x(), frame.y(), frame.z()].into_iter().zip(moments) {
        let found = about(m, axis);
        assert!(
            close(found, expected),
            "{name}: moment {found} against {expected}"
        );
    }
    // The frame's axes are principal axes of every primitive.
    let cross = |a: Vec3, b: Vec3| {
        let (a, b) = ([a.x, a.y, a.z], [b.x, b.y, b.z]);
        (0..3)
            .map(|i| (0..3).map(|j| a[i] * m.inertia[i][j] * b[j]).sum::<f64>())
            .sum::<f64>()
    };
    assert!(
        cross(frame.x(), frame.z()).abs() < 1e-9 * volume.max(1.0),
        "{name}: products of inertia"
    );
    assert!(
        cross(frame.x(), frame.y()).abs() < 1e-9 * volume.max(1.0),
        "{name}: products of inertia"
    );
}

#[test]
fn primitives_have_their_closed_form_mass_properties() {
    for frame in [Frame::world(), tilted()] {
        let (a, b, c) = (2.0, 3.0, 4.0);
        let m = mass_properties(&block(&frame, a, b, c).unwrap()).unwrap();
        let v = a * b * c;
        assert_mass(
            "block",
            &m,
            &frame,
            v,
            2.0 * (a * b + b * c + c * a),
            c / 2.0,
            [
                v * (b * b + c * c) / 12.0,
                v * (a * a + c * c) / 12.0,
                v * (a * a + b * b) / 12.0,
            ],
        );

        let (r, h) = (1.5, 4.0);
        let m = mass_properties(&cylinder(&frame, r, h).unwrap()).unwrap();
        let v = PI * r * r * h;
        let across = v * (3.0 * r * r + h * h) / 12.0;
        assert_mass(
            "cylinder",
            &m,
            &frame,
            v,
            2.0 * PI * r * (r + h),
            h / 2.0,
            [across, across, v * r * r / 2.0],
        );

        let r = 2.5;
        let m = mass_properties(&sphere(&frame, r).unwrap()).unwrap();
        let v = 4.0 / 3.0 * PI * r.powi(3);
        assert_mass(
            "sphere",
            &m,
            &frame,
            v,
            4.0 * PI * r * r,
            0.0,
            [0.4 * v * r * r; 3],
        );

        let (big, small) = (3.0, 1.0);
        let m = mass_properties(&torus(&frame, big, small).unwrap()).unwrap();
        let v = 2.0 * PI * PI * big * small * small;
        let across = v * (4.0 * big * big + 5.0 * small * small) / 8.0;
        assert_mass(
            "torus",
            &m,
            &frame,
            v,
            4.0 * PI * PI * big * small,
            0.0,
            [across, across, v * (big * big + 0.75 * small * small)],
        );

        // A pointed cone, either way up.
        let (r, h) = (2.0, 3.0);
        let v = PI * r * r * h / 3.0;
        let area = PI * r * (r + r.hypot(h));
        let across = v * (3.0 * r * r / 20.0 + 3.0 * h * h / 80.0);
        let m = mass_properties(&cone(&frame, r, 0.0, h).unwrap()).unwrap();
        assert_mass(
            "cone",
            &m,
            &frame,
            v,
            area,
            h / 4.0,
            [across, across, 0.3 * v * r * r],
        );
        let m = mass_properties(&cone(&frame, 0.0, r, h).unwrap()).unwrap();
        assert_mass(
            "cone on its point",
            &m,
            &frame,
            v,
            area,
            0.75 * h,
            [across, across, 0.3 * v * r * r],
        );

        // A frustum is a big cone less a small one.
        let (r1, r2, h) = (2.0, 1.0, 3.0);
        let m = mass_properties(&cone(&frame, r1, r2, h).unwrap()).unwrap();
        let v = PI * h * (r1 * r1 + r1 * r2 + r2 * r2) / 3.0;
        let area = PI * (r1 * r1 + r2 * r2 + (r1 + r2) * (r1 - r2).hypot(h));
        let height =
            h * (r1 * r1 + 2.0 * r1 * r2 + 3.0 * r2 * r2) / (4.0 * (r1 * r1 + r1 * r2 + r2 * r2));
        let axial = 0.3 * PI * h / 3.0 * (r1.powi(5) - r2.powi(5)) / (r1 - r2);
        assert!(close(m.volume, v) && close(m.area, area), "frustum: {m:?}");
        assert!(m.centre.distance(frame.point(0.0, 0.0, height)) < 1e-10);
        assert!(close(about(&m, frame.z()), axial));
    }
}

#[test]
fn mass_properties_follow_a_transformation() {
    let frame = tilted();
    let mut body = cone(&frame, 2.0, 1.0, 3.0).unwrap();
    let before = mass_properties(&body).unwrap();
    let turn =
        Transform::rotation(Vec3::new(1.0, 0.0, -2.0), Vec3::new(0.3, -1.0, 0.5), 1.1).unwrap();
    let mirror =
        Transform::reflection(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, -0.5)).unwrap();
    let grow = Transform::scaling(Vec3::new(0.5, 0.5, 0.0), 2.0).unwrap();
    let all = turn.then(&mirror).then(&grow);
    body.transform(&all);
    let after = mass_properties(&body).unwrap();
    assert!(close(after.volume, before.volume * 8.0));
    assert!(close(after.area, before.area * 4.0));
    assert!(after.centre.distance(all.point(before.centre)) < 1e-9);
    // Inertia scales with the fifth power of length and turns with the body.
    let axis = Vec3::new(0.2, 0.5, -0.4).normalized().unwrap();
    assert!(close(
        about(&after, all.direction(axis)),
        about(&before, axis) * 32.0
    ));
}

#[test]
fn a_sheet_has_area_and_no_volume() {
    let mut body = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    body.set_kind(openkernel_topo::BodyKind::General);
    assert!(body.is_volume_boundary());
    assert!(close(mass_properties(&body).unwrap().volume, 8.));
    // A shell with void on both sides has area but no material volume.
    let regions: Vec<_> = body.regions().collect();
    for region in regions {
        body.set_region_solid(region, false);
    }
    assert!(!body.is_volume_boundary());
    let m = mass_properties(&body).unwrap();
    assert_eq!(m.volume, 0.0);
    assert!(close(m.area, 24.0));
    assert!(m.centre.distance(Vec3::new(0.0, 0.0, 1.0)) < 1e-12);
}

/// A solid of revolution about z put together face by face: every edge
/// is a ring, and every face lies between the rings it is given.
struct Turned {
    body: Body,
    outside: ShellId,
    inside: ShellId,
}

impl Turned {
    fn new() -> Turned {
        let mut body = Body::new(BodyKind::Solid);
        let outside = body.add_shell(body.exterior());
        let material = body.add_region(true);
        let inside = body.add_shell(material);
        Turned {
            body,
            outside,
            inside,
        }
    }

    fn ring(&mut self, radius: f64, z: f64) -> EdgeId {
        let circle = Circle::new(Vec3::Z * z, Vec3::Z, Vec3::X, radius).unwrap();
        let curve = self.body.add_curve(circle, Sense::Positive);
        self.body.add_edge(None, Some(curve))
    }

    fn face(&mut self, surface: impl Into<SurfaceDef>, sense: Sense, rings: &[(EdgeId, Sense)]) {
        let surface = self.body.add_surface(surface, Sense::Positive);
        let face = (self.body).add_face(Some(surface), sense, self.outside, self.inside);
        for &ring in rings {
            self.body.add_loop(face, &[ring]).unwrap();
        }
    }
}

#[test]
fn bands_of_a_torus_are_measured_whichever_way_round_they_lie() {
    use Sense::{Negative as N, Positive as P};
    let cap = |z: f64| Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap();
    let wall = |r: f64| Cylinder::new(Vec3::ZERO, Vec3::Z, r, Vec3::X).unwrap();
    let roll = |z: f64, major: f64, minor: f64| {
        Torus::new(Vec3::Z * z, Vec3::Z, major, minor, Vec3::X).unwrap()
    };

    // A puck of radius 3 and height 4 with both rims rounded to radius 1.
    // The upper round is the band of its torus from v = 0 up to π/2. The
    // lower is the band from −π/2 up to 0, which starts at 3π/2 in the
    // surface's own range and passes the seam in v.
    let mut puck = Turned::new();
    let foot = puck.ring(2.0, 0.0);
    let low = puck.ring(3.0, 1.0);
    let high = puck.ring(3.0, 3.0);
    let top = puck.ring(2.0, 4.0);
    puck.face(cap(0.0), N, &[(foot, N)]);
    puck.face(roll(1.0, 2.0, 1.0), P, &[(foot, P), (low, N)]);
    puck.face(wall(3.0), P, &[(low, P), (high, N)]);
    puck.face(roll(3.0, 2.0, 1.0), P, &[(high, P), (top, N)]);
    puck.face(cap(4.0), P, &[(top, P)]);
    assert_eq!(check(&puck.body), []);
    let mass = mass_properties(&puck.body).unwrap();
    assert!(
        close(mass.volume, PI * (82.0 / 3.0 + 2.0 * PI)),
        "{}",
        mass.volume
    );
    assert!(close(mass.area, PI * (24.0 + 4.0 * PI)), "{}", mass.area);
    assert!(mass.centre.distance(Point3::new(0.0, 0.0, 2.0)) < 1e-9);

    // A cup with a wall one thick: the outer heel and the inner root are
    // bands of two tori about one circle, the inner one facing its axis.
    let mut cup = Turned::new();
    let base = cup.ring(2.5, 0.0);
    let heel = cup.ring(4.0, 1.5);
    let outer = cup.ring(4.0, 5.0);
    let inner = cup.ring(3.0, 5.0);
    let root = cup.ring(3.0, 1.5);
    let floor = cup.ring(2.5, 1.0);
    cup.face(cap(0.0), N, &[(base, N)]);
    cup.face(roll(1.5, 2.5, 1.5), P, &[(base, P), (heel, N)]);
    cup.face(wall(4.0), P, &[(heel, P), (outer, N)]);
    cup.face(cap(5.0), P, &[(outer, P), (inner, N)]);
    cup.face(wall(3.0), N, &[(inner, P), (root, N)]);
    cup.face(roll(1.5, 2.5, 0.5), N, &[(root, P), (floor, N)]);
    cup.face(cap(1.0), P, &[(floor, P)]);
    assert_eq!(check(&cup.body), []);
    let mass = mass_properties(&cup.body).unwrap();
    // Each heel is a stack of discs of radius 2.5 + √(r² − t²).
    let heel_volume = |r: f64| PI * (6.25 * r + 1.25 * PI * r * r + 2.0 * r.powi(3) / 3.0);
    let volume = 24.5 * PI + heel_volume(1.5) - heel_volume(0.5);
    assert!(close(mass.volume, volume), "{} {volume}", mass.volume);
    assert!(close(mass.area, PI * (73.5 + 5.0 * PI)), "{}", mass.area);
    for body in [&puck.body, &cup.body] {
        assert!(tessellate(body, &FacetOptions::default())
            .unwrap()
            .is_closed());
    }
}

#[test]
fn parts_of_a_torus_between_loops_round_its_tube() {
    use openkernel_model::{intersect, subtract};
    // A quarter of a torus, cut out by a block over one quadrant, and the
    // three quarters left: each has two loops round the tube.
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    let corner = Frame::at(Point3::new(4.0, 4.0, -2.0));
    let quadrant = block(&corner, 8.0, 8.0, 4.0).unwrap();
    let whole = 2.0 * PI * PI * 3.0;
    let skin = 4.0 * PI * PI * 3.0;
    let quarter = intersect(&ring, &quadrant).unwrap();
    assert_eq!(check(&quarter), []);
    let mass = mass_properties(&quarter).unwrap();
    assert!(close(mass.volume, whole / 4.0), "{}", mass.volume);
    assert!(close(mass.area, skin / 4.0 + 2.0 * PI), "{}", mass.area);
    // The centre is on the diagonal, at the distance of the centre of a
    // quarter arc, moved out by the tube's own spread: (R² + r²/4)/R.
    let out = (9.0 + 0.25) / 3.0 * (2.0 * 2.0_f64.sqrt() / PI);
    let centre = Vec3::new(1.0, 1.0, 0.0) * (out / 2.0_f64.sqrt());
    assert!(mass.centre.distance(centre) < 1e-9, "{:?}", mass.centre);

    let rest = subtract(&ring, &quadrant).unwrap();
    assert_eq!(check(&rest), []);
    let mass = mass_properties(&rest).unwrap();
    assert!(close(mass.volume, whole * 0.75), "{}", mass.volume);
    assert!(close(mass.area, skin * 0.75 + 2.0 * PI), "{}", mass.area);
    assert!(
        mass.centre.distance(-centre / 3.0) < 1e-9,
        "{:?}",
        mass.centre
    );
}

#[test]
fn bands_of_a_torus_between_circles_that_go_round_both_ways() {
    // A plane through the centre of a torus that touches it on both sides
    // cuts it in two circles of the major radius, each of which goes once
    // round the axis and once round the tube. Turned about the axis, such
    // a circle sweeps the whole torus evenly.
    let (major, minor) = (3.0_f64, 1.0_f64);
    let roll = Torus::new(Vec3::ZERO, Vec3::Z, major, minor, Vec3::X).unwrap();
    let tilt = (minor / major).asin();
    let normal = Vec3::new(-tilt.sin(), 0.0, tilt.cos());
    let along = Vec3::new(tilt.cos(), 0.0, tilt.sin());
    let circle = |turn: f64| {
        let about = Transform::rotation(Vec3::ZERO, Vec3::Z, turn).unwrap();
        Circle::new(Vec3::Y * minor, normal, along, major)
            .unwrap()
            .transformed(&about)
    };
    let skin = 4.0 * PI * PI * major * minor;
    let turn = 1.0;
    // As it is given, the circle climbs round the axis and comes down
    // over the outside of the tube, so what is further round the axis is
    // on its left.
    for (senses, share) in [
        ([Sense::Positive, Sense::Negative], turn / (2.0 * PI)),
        ([Sense::Negative, Sense::Positive], 1.0 - turn / (2.0 * PI)),
    ] {
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let surface = body.add_surface(roll, Sense::Positive);
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        for (at, sense) in [0.0, turn].into_iter().zip(senses) {
            let curve = body.add_curve(circle(at), Sense::Positive);
            let edge = body.add_edge(None, Some(curve));
            body.add_loop(face, &[(edge, sense)]).unwrap();
        }
        assert_eq!(check(&body), []);
        let mass = mass_properties(&body).unwrap();
        assert!(
            close(mass.area, skin * share),
            "{} {}",
            mass.area,
            skin * share
        );
    }

    // Both bands on one solid torus.
    let mut solid = Turned::new();
    let rims: Vec<EdgeId> = [0.0, turn]
        .into_iter()
        .map(|at| {
            let curve = solid.body.add_curve(circle(at), Sense::Positive);
            solid.body.add_edge(None, Some(curve))
        })
        .collect();
    solid.face(
        roll,
        Sense::Positive,
        &[(rims[0], Sense::Positive), (rims[1], Sense::Negative)],
    );
    solid.face(
        roll,
        Sense::Positive,
        &[(rims[0], Sense::Negative), (rims[1], Sense::Positive)],
    );
    assert_eq!(check(&solid.body), []);
    let mass = mass_properties(&solid.body).unwrap();
    assert!(close(mass.area, skin), "{}", mass.area);
    assert!(
        close(mass.volume, 2.0 * PI * PI * major * minor * minor),
        "{}",
        mass.volume
    );
    assert!(mass.centre.distance(Point3::ZERO) < 1e-9);
}

#[test]
fn a_closed_spline_wall_is_measured_whichever_way_it_faces() {
    use openkernel_geom::{NurbsCurve, NurbsSurface};
    use Sense::{Negative as N, Positive as P};
    // A rod of radius 1.5 and height 4 whose wall is a rational surface
    // through two rings. Rings that run clockwise about the axis make a
    // surface whose own normal points in, so the face is against it, and
    // its outline runs through parameters below the surface's own range.
    let (radius, height) = (1.5, 4.0);
    let cap = |z: f64| Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap();
    for (clockwise, sense) in [(false, P), (true, N)] {
        let turn = if clockwise { -1.0 } else { 1.0 };
        let ring = |z: f64| {
            NurbsCurve::conic(Vec3::Z * z, Vec3::X * radius, Vec3::Y * (radius * turn)).unwrap()
        };
        let wall = NurbsSurface::skin(&[ring(0.0), ring(height)], None, 1).unwrap();
        let mut rod = Turned::new();
        let low = rod.ring(radius, 0.0);
        let high = rod.ring(radius, height);
        rod.face(cap(0.0), N, &[(low, N)]);
        rod.face(wall, sense, &[(low, P), (high, N)]);
        rod.face(cap(height), P, &[(high, P)]);
        assert_eq!(check(&rod.body), []);
        let mass = mass_properties(&rod.body).unwrap();
        let volume = PI * radius * radius * height;
        assert!(close(mass.volume, volume), "{} {volume}", mass.volume);
        let area = 2.0 * PI * radius * (radius + height);
        assert!(close(mass.area, area), "{} {area}", mass.area);
        assert!(mass.centre.distance(Point3::new(0.0, 0.0, 2.0)) < 1e-9);
    }
}

/// A mass, where its centre is, and its inertia about that centre.
type Part = (f64, Vec3, [[f64; 3]; 3]);

/// Parts put together: the mass, the centre and the inertia about the
/// centre, each part moved there by the parallel axis rule.
fn together(parts: &[Part]) -> Part {
    let mass: f64 = parts.iter().map(|part| part.0).sum();
    let centre = parts
        .iter()
        .fold(Vec3::ZERO, |sum, part| sum + part.1 * part.0)
        / mass;
    let mut inertia = [[0.0; 3]; 3];
    for &(m, at, own) in parts {
        let d = at - centre;
        let d = [d.x, d.y, d.z];
        let square: f64 = d.iter().map(|x| x * x).sum();
        for i in 0..3 {
            for j in 0..3 {
                let unit = if i == j { 1.0 } else { 0.0 };
                inertia[i][j] += own[i][j] + m * (square * unit - d[i] * d[j]);
            }
        }
    }
    (mass, centre, inertia)
}

#[track_caller]
fn assert_weighted(name: &str, found: &WeightedMass, expected: Part) {
    assert!(close(found.mass, expected.0), "{name}: mass {}", found.mass);
    assert!(
        found.centre.distance(expected.1) < 1e-10,
        "{name}: centre {:?} not {:?}",
        found.centre,
        expected.1
    );
    for i in 0..3 {
        for j in 0..3 {
            let (got, wanted) = (found.inertia[i][j], expected.2[i][j]);
            assert!(
                (got - wanted).abs() < 1e-9 * expected.0.max(1.0),
                "{name}: inertia[{i}][{j}] {got} not {wanted}"
            );
        }
    }
}

fn diagonal(xx: f64, yy: f64, zz: f64) -> [[f64; 3]; 3] {
    [[xx, 0.0, 0.0], [0.0, yy, 0.0], [0.0, 0.0, zz]]
}

#[test]
fn densities_weigh_regions_faces_edges_and_vertices() {
    // A block 2 by 3 by 4 standing on the xy plane.
    let body = block(&Frame::world(), 2.0, 3.0, 4.0).unwrap();
    let solid = |density: f64| -> Part {
        let m = 24.0 * density;
        (
            m,
            Vec3::new(0.0, 0.0, 2.0),
            diagonal(m * 25.0 / 12.0, m * 20.0 / 12.0, m * 13.0 / 12.0),
        )
    };
    // With nothing said, the mass is the volume.
    let plain = weighted_mass(&body, &Densities::default()).unwrap();
    assert_weighted("plain", &plain, solid(1.0));
    let unit = mass_properties(&body).unwrap();
    assert!(close(plain.mass, unit.volume) && plain.centre.distance(unit.centre) < 1e-12);
    assert!((0..3).all(|i| (0..3).all(|j| close(plain.inertia[i][j], unit.inertia[i][j]))));

    // A density for the body, and one for its region that overrides it.
    let region = body.regions().find(|&r| body.region(r).solid).unwrap();
    let mut densities = Densities {
        body: Some(2.5),
        ..Densities::default()
    };
    assert_weighted(
        "body",
        &weighted_mass(&body, &densities).unwrap(),
        solid(2.5),
    );
    densities.regions.insert(region, 7.0);
    assert_weighted(
        "region",
        &weighted_mass(&body, &densities).unwrap(),
        solid(7.0),
    );

    // A skin on the top face, a wire along one upright edge and a weight
    // at its top corner.
    let corner = Vec3::new(1.0, 1.5, 4.0);
    let top = (body.faces())
        .find(|&face| {
            body.face(face).loops.iter().all(|&ring| {
                (body.loop_(ring).fins().iter()).all(|&fin| {
                    body.edge(body.fin(fin).edge).ends.is_some_and(|ends| {
                        ends.iter()
                            .all(|&v| (body.position(v).z - 4.0).abs() < 1e-12)
                    })
                })
            })
        })
        .unwrap();
    let upright = (body.edges())
        .find(|&edge| {
            let ends = body.edge(edge).ends.unwrap().map(|v| body.position(v));
            ends.iter()
                .all(|p| (p.x - 1.0).abs() < 1e-12 && (p.y - 1.5).abs() < 1e-12)
        })
        .unwrap();
    let vertex = (body.vertices())
        .find(|&v| body.position(v).distance(corner) < 1e-12)
        .unwrap();
    densities.faces.insert(top, 0.5);
    densities.edges.insert(upright, 1.5);
    densities.vertices.insert(vertex, 2.0);
    let skin: Part = (
        3.0,
        Vec3::new(0.0, 0.0, 4.0),
        diagonal(3.0 * 9.0 / 12.0, 3.0 * 4.0 / 12.0, 3.0 * 13.0 / 12.0),
    );
    let wire: Part = (6.0, Vec3::new(1.0, 1.5, 2.0), diagonal(8.0, 8.0, 0.0));
    let weight: Part = (2.0, corner, diagonal(0.0, 0.0, 0.0));
    let all = weighted_mass(&body, &densities).unwrap();
    assert_weighted("all", &all, together(&[solid(7.0), skin, wire, weight]));

    // The same from attributes of the names XT files use.
    let mut marked = body.clone();
    for (name, owner, value) in [
        ("DENSITY", Owner::Body, 2.5),
        ("REGION_DENSITY", region.into(), 7.0),
        ("FACE_DENSITY", top.into(), 0.5),
        ("EDGE_DENSITY", upright.into(), 1.5),
        ("VERTEX_DENSITY", vertex.into(), 2.0),
    ] {
        let def = AttributeDef::new(
            format!("SDL/TYSA_{name}"),
            1,
            &[owner.kind()],
            vec![FieldKind::Real, FieldKind::Text],
        );
        let def = marked.add_attribute_def(def).unwrap();
        let fields = vec![
            FieldValue::Reals(vec![value]),
            FieldValue::Text("any".into()),
        ];
        marked.add_attribute(def, owner, fields).unwrap();
    }
    let read = Densities::of(&marked);
    assert_eq!(read, densities);
    assert_eq!(weighted_mass(&marked, &read).unwrap(), all);
    assert_eq!(Densities::of(&body), Densities::default());

    // A body that is not solid weighs only what its faces, edges and
    // vertices do.
    let mut sheet = body.clone();
    sheet.set_kind(BodyKind::General);
    for region in sheet.regions().collect::<Vec<_>>() {
        sheet.set_region_solid(region, false);
    }
    let light = weighted_mass(&sheet, &densities).unwrap();
    assert_weighted("sheet", &light, together(&[skin, wire, weight]));
    densities.faces.clear();
    densities.edges.clear();
    densities.vertices.clear();
    assert_eq!(weighted_mass(&sheet, &densities).unwrap().mass, 0.0);

    // Densities below nothing are refused.
    densities.body = Some(-1.0);
    assert_eq!(weighted_mass(&body, &densities), Err(MassError::BadDensity));
    densities.body = Some(f64::NAN);
    assert_eq!(weighted_mass(&body, &densities), Err(MassError::BadDensity));
}

#[test]
fn a_face_between_two_regions_serves_both() {
    // A cylinder of radius 2 cut by a disc at height 1 into a lower
    // region and an upper one that reaches height 4.
    let mut body = Body::new(BodyKind::General);
    let outside = body.add_shell(body.exterior());
    let (lower, upper) = (body.add_region(true), body.add_region(true));
    let (below, above) = (body.add_shell(lower), body.add_shell(upper));
    let mut ring = |z: f64| {
        let circle = Circle::new(Vec3::Z * z, Vec3::Z, Vec3::X, 2.0).unwrap();
        let curve = body.add_curve(circle, Sense::Positive);
        body.add_edge(None, Some(curve))
    };
    let rings = [ring(0.0), ring(1.0), ring(4.0)];
    let disc = |z: f64| SurfaceDef::from(Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap());
    let wall = || SurfaceDef::from(Cylinder::new(Vec3::ZERO, Vec3::Z, 2.0, Vec3::X).unwrap());
    // Each face: its surface, its sense on it, the shells in front and
    // behind, and its rings with the sense that keeps the face on the left.
    let faces = [
        (
            disc(0.0),
            Sense::Negative,
            outside,
            below,
            vec![(rings[0], Sense::Negative)],
        ),
        (
            wall(),
            Sense::Positive,
            outside,
            below,
            vec![(rings[0], Sense::Positive), (rings[1], Sense::Negative)],
        ),
        (
            disc(1.0),
            Sense::Positive,
            above,
            below,
            vec![(rings[1], Sense::Positive)],
        ),
        (
            wall(),
            Sense::Positive,
            outside,
            above,
            vec![(rings[1], Sense::Positive), (rings[2], Sense::Negative)],
        ),
        (
            disc(4.0),
            Sense::Positive,
            outside,
            above,
            vec![(rings[2], Sense::Positive)],
        ),
    ];
    for (surface, sense, front, back, loops) in faces {
        let surface = body.add_surface(surface, Sense::Positive);
        let face = body.add_face(Some(surface), sense, front, back);
        for ring in loops {
            body.add_loop(face, &[ring]).unwrap();
        }
    }
    let rod = |density: f64, from: f64, to: f64| -> Part {
        let (m, h) = (density * PI * 4.0 * (to - from), to - from);
        let across = m * (3.0 * 4.0 + h * h) / 12.0;
        (
            m,
            Vec3::new(0.0, 0.0, 0.5 * (from + to)),
            diagonal(across, across, m * 2.0),
        )
    };
    let mut densities = Densities::default();
    let even = weighted_mass(&body, &densities).unwrap();
    assert_weighted("even", &even, rod(1.0, 0.0, 4.0));
    densities.regions.insert(lower, 8.0);
    densities.body = Some(0.5);
    let found = weighted_mass(&body, &densities).unwrap();
    assert_weighted(
        "two",
        &found,
        together(&[rod(8.0, 0.0, 1.0), rod(0.5, 1.0, 4.0)]),
    );
}

#[test]
fn off_centre_spline_peak_integrates_across_both_knot_lines() {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Surface};
    // A tensor product of two linear hats. Each has integral one
    // on [-1,1], and its centroid is one third of its peak coordinate.
    let dir = |t| NurbsDirection {
        degree: 1,
        count: 3,
        knots: KnotVector::new(vec![-1., -1., t, 1., 1.]).unwrap(),
    };
    let (x, y) = (0.3, -0.25);
    let mut points = vec![];
    for u in [-1., x, 1.] {
        for v in [-1., y, 1.] {
            points.push(Vec3::new(u, v, if u == x && v == y { 3. } else { 2. }));
        }
    }
    let patch = NurbsSurface::new(dir(x), dir(y), points, None).unwrap();
    let mut b = block(&Frame::world(), 2., 2., 2.).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let s = b.add_surface(Surface::Nurbs(patch), Sense::Positive);
    b.set_face_surface(top, Some(s), Sense::Positive);
    assert!(check(&b).is_empty());
    let m = mass_properties(&b).unwrap();
    assert!(close(m.volume, 9.), "{m:?}");
    assert!(close(m.centre.x, x / 27.));
    assert!(close(m.centre.y, y / 27.));
}

#[test]
fn weighted_meridian_resolves_mass_near_the_caps() {
    use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
    let (r, h) = (0.014, 0.01);
    let profile = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::X * r, Vec3::new(0.02, 0., 0.004), Vec3::new(r, 0., h)],
        Some(vec![1., 6.3, 1.]),
    )
    .unwrap();
    let mut part = cylinder(&Frame::world(), r, h).unwrap();
    let side = part
        .faces()
        .find(|&f| part.face(f).loops.len() == 2)
        .unwrap();
    let net = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    let surface = part.add_surface(Surface::Nurbs(net), Sense::Positive);
    part.set_face_surface(side, Some(surface), Sense::Positive);
    assert_eq!(check(&part), []);
    // Independent disk and surface-of-revolution integrals by Simpson's rule.
    let (mut volume, mut area, mut moment) = (0., 2. * PI * r * r, 0.);
    let n = 8192;
    for i in 0..=n {
        let d = profile.derivs(i as f64 / n as f64);
        let factor = if i == 0 || i == n {
            1.
        } else if i % 2 == 0 {
            2.
        } else {
            4.
        };
        let scale = PI * factor / (3. * n as f64);
        let dv = scale * d.point.x.powi(2) * d.d1.z;
        volume += dv;
        area += 2. * scale * d.point.x * d.d1.norm();
        moment += d.point.z * dv;
    }
    let m = mass_properties(&part).unwrap();
    assert!((m.volume / volume - 1.).abs() < 1e-9);
    assert!((m.area / area - 1.).abs() < 1e-9);
    assert!(m.centre.distance(Vec3::Z * (moment / volume)) < 1e-11);
}

#[test]
fn tilted_cap_inertia_matches_axial_disk_integrals() {
    let r = 0.02_f64;
    let sphere = sphere(&Frame::world(), r).unwrap();
    // Integrate disks with radius² = r² - z² over r/2 .. r.
    let axial = 53. / 960.;
    let height = 27. / 40.;
    let transverse = axial / 2. + 2. / 15. - (1. / 24. - 1. / 160.) - 5. / 24. * height * height;
    for normal in [Vec3::new(1., 2., 2.) / 3., Vec3::Z] {
        let body = openkernel_model::split_by_plane(&sphere, normal * (0.5 * r), normal)
            .unwrap()
            .above
            .unwrap();
        let m = mass_properties(&body).unwrap();
        assert!(m.centre.distance(normal * (height * r)) < 1e-12);
        for (i, row) in m.inertia.iter().enumerate() {
            for (j, &value) in row.iter().enumerate() {
                let expected = if i == j { transverse } else { 0. }
                    + (axial - transverse) * normal[i] * normal[j];
                assert!((value / (PI * r.powi(5)) - expected).abs() < 1e-11);
            }
        }
    }
}
