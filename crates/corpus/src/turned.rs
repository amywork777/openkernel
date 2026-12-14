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
