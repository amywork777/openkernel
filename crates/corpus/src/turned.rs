//! Fixed acceptance solids with circular rims and analytic integrals.
//! These build the expected topology directly, without a modeling operation.
use crate::spherical::Expected;
use openkernel_geom::{Circle, Cylinder, Plane, Torus};
use openkernel_math::Vec3;
use openkernel_topo::{Body, BodyKind, EdgeId, Sense, ShellId, SurfaceDef};
use std::f64::consts::PI;
use Sense::{Negative as N, Positive as P};

struct Sample {
    body: Body,
    outside: ShellId,
    inside: ShellId,
}
impl Sample {
    fn new() -> Self {
        let mut body = Body::new(BodyKind::Solid);
        let outside = body.add_shell(body.exterior());
        let material = body.add_region(true);
        let inside = body.add_shell(material);
        Self {
            body,
            outside,
            inside,
        }
    }
    fn rim(&mut self, r: f64, z: f64) -> EdgeId {
        let circle = Circle::new(Vec3::Z * z, Vec3::Z, Vec3::X, r).unwrap();
        let curve = self.body.add_curve(circle, P);
        self.body.add_edge(None, Some(curve))
    }
    fn face(&mut self, surface: impl Into<SurfaceDef>, sense: Sense, loops: &[(EdgeId, Sense)]) {
        let s = self.body.add_surface(surface, P);
        let face = self
            .body
            .add_face(Some(s), sense, self.outside, self.inside);
        for &rim in loops {
            self.body.add_loop(face, &[rim]).unwrap();
        }
    }
}
fn cap(z: f64) -> Plane {
    Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap()
}
fn wall(r: f64) -> Cylinder {
    Cylinder::new(Vec3::ZERO, Vec3::Z, r, Vec3::X).unwrap()
}

/// Cylinder of radius 3 and height 4, unit round on the top outer edge.
/// The transition is the outer upper quarter of a torus of radii 2 and 1.
pub fn rounded_rim() -> Expected {
    let mut x = Sample::new();
    let low = x.rim(3., 0.);
    let tangent = x.rim(3., 3.);
    let high = x.rim(2., 4.);
    x.face(cap(0.), N, &[(low, N)]);
    x.face(wall(3.), P, &[(low, P), (tangent, N)]);
    let t = Torus::new(Vec3::Z * 3., Vec3::Z, 2., 1., Vec3::X).unwrap();
    x.face(t, P, &[(tangent, P), (high, N)]);
    x.face(cap(4.), P, &[(high, P)]);
    // The last unit of height has radius 2 + sqrt(1-(z-3)^2).
    Expected {
        body: x.body,
        area: PI * (33. + 2. * PI),
        volume: PI * (95. / 3. + PI),
    }
}

/// The same blank shelled inward by one, with both end caps open.
pub fn tube() -> Expected {
    let mut x = Sample::new();
    let low = x.rim(3., 0.);
    let high = x.rim(3., 4.);
    let bore_low = x.rim(2., 0.);
    let bore_high = x.rim(2., 4.);
    x.face(cap(0.), N, &[(low, N), (bore_low, P)]);
    x.face(wall(3.), P, &[(low, P), (high, N)]);
    x.face(wall(2.), N, &[(bore_low, N), (bore_high, P)]);
    x.face(cap(4.), P, &[(high, P), (bore_high, N)]);
    Expected {
        body: x.body,
        area: 50. * PI,
        volume: 20. * PI,
    }
}

/// Intersection of unit cylinders along X and Z. The ends of every
/// half-ellipse coincide at the two tangencies, where four faces meet.
/// Independent of both the boolean and the intersection solver.
pub fn crossed_cylinders() -> Expected {
    use openkernel_geom::Ellipse;
    use std::f64::consts::SQRT_2;
    let mut sample = Sample::new();
    let body = &mut sample.body;
    let ends = [-Vec3::Y, Vec3::Y].map(|p| {
        let point = body.add_point(p);
        body.add_vertex(point)
    });
    let mut branch = |x: f64, z: f64| {
        let major = Vec3::new(x, 0., z) / SQRT_2;
        let arc = Ellipse::new(Vec3::ZERO, major.cross(Vec3::Y), major, SQRT_2, 1.).unwrap();
        let c = body.add_curve(arc, P);
        body.add_edge(Some(ends), Some(c))
    };
    let (pp, pn, np, nn) = (
        branch(1., 1.),
        branch(1., -1.),
        branch(-1., 1.),
        branch(-1., -1.),
    );
    let z = body.add_surface(wall(1.), P);
    let x = body.add_surface(Cylinder::new(Vec3::ZERO, Vec3::X, 1., Vec3::Z).unwrap(), P);
    for (surface, up, down) in [(z, pn, pp), (z, np, nn), (x, pp, np), (x, nn, pn)] {
        let face = body.add_face(Some(surface), P, sample.outside, sample.inside);
        body.add_loop(face, &[(up, P), (down, N)]).unwrap();
    }
    // At fixed y the cross-section is a square with area 4(1-y²).
    // Each cylindrical patch has width 2 cos(u) for |u| <= pi/2.
    Expected {
        body: sample.body,
        volume: 16. / 3.,
        area: 16.,
    }
}

/// A radius-two boss rises from a radius-five flange. The unit root
/// fillet is concave, with its outward normal pointing into the torus.
pub fn filleted_boss() -> Expected {
    let mut x = Sample::new();
    let bottom = x.rim(5., 0.);
    let shoulder = x.rim(5., 2.);
    let on_flange = x.rim(3., 2.);
    let on_boss = x.rim(2., 3.);
    let top = x.rim(2., 6.);
    x.face(cap(0.), N, &[(bottom, N)]);
    x.face(wall(5.), P, &[(bottom, P), (shoulder, N)]);
    x.face(cap(2.), P, &[(shoulder, P), (on_flange, N)]);
    let root = Torus::new(Vec3::Z * 3., Vec3::Z, 3., 1., Vec3::X).unwrap();
    x.face(root, N, &[(on_flange, P), (on_boss, N)]);
    x.face(wall(2.), P, &[(on_boss, P), (top, N)]);
    x.face(cap(6.), P, &[(top, P)]);
    // On 2 <= z <= 3 write r = 3 - sqrt(1 - (z-3)^2).
    // That strip contributes pi * (29/3 - 3*pi/2) to the volume.
    // Its area is 2*pi times the integral of (3 - cos(t)) from 0 to pi/2.
    Expected {
        body: x.body,
        volume: PI * (215. / 3. - 1.5 * PI),
        area: PI * (75. + 3. * PI),
    }
}

/// A cup with one open end and a one-unit wall throughout. The two
/// rounded shoulders have the same centreline, radius 2.5 at z=1.5.
pub fn rounded_cup() -> Expected {
    let mut x = Sample::new();
    let base = x.rim(2.5, 0.);
    let heel = x.rim(4., 1.5);
    let outer = x.rim(4., 5.);
    let inner = x.rim(3., 5.);
    let root = x.rim(3., 1.5);
    let floor = x.rim(2.5, 1.);
    let roll = |r| Torus::new(Vec3::Z * 1.5, Vec3::Z, 2.5, r, Vec3::X).unwrap();
    x.face(cap(0.), N, &[(base, N)]);
    x.face(roll(1.5), P, &[(base, P), (heel, N)]);
    x.face(wall(4.), P, &[(heel, P), (outer, N)]);
    x.face(cap(5.), P, &[(outer, P), (inner, N)]);
    x.face(wall(3.), N, &[(inner, P), (root, N)]);
    x.face(roll(0.5), N, &[(root, P), (floor, N)]);
    x.face(cap(1.), P, &[(floor, P)]);
    // Below the straight wall, each disk radius is 2.5 + sqrt(r²-t²)
    // for -r <= t = z-1.5 <= 0. Integrate its square for each roll.
    let heel_volume = |r: f64| PI * (6.25 * r + 1.25 * PI * r * r + 2. * r.powi(3) / 3.);
    Expected {
        body: x.body,
        volume: 7. * 3.5 * PI + heel_volume(1.5) - heel_volume(0.5),
        area: PI * (73.5 + 5. * PI),
    }
}
