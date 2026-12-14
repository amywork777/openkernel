//! Original fixed reference shapes for testing booleans, meshing and mass.
//! No intersection solver is used to construct these bodies.
use crate::boxes::Operation;
use openkernel_geom::{Circle, Sphere};
use openkernel_math::Vec3;
use openkernel_topo::{
    Body, BodyKind,
    Sense::{Negative, Positive},
};
use std::f64::consts::PI;

pub struct Expected {
    pub body: Body,
    pub area: f64,
    pub volume: f64,
}

/// Two balls of radius 2 centred at -Z and +Z, subtracting the latter
/// from the former for difference. The common rim has radius sqrt(3).
pub fn overlap(op: Operation) -> Expected {
    let mut body = Body::new(BodyKind::Solid);
    let air = body.add_shell(body.exterior());
    let material = body.add_region(true);
    let inside = body.add_shell(material);
    let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 3f64.sqrt()).unwrap();
    let c = body.add_curve(circle, Positive);
    let edge = body.add_edge(None, Some(c));

    // Integrating pi*(4-z²) over z=1..2 gives 5*pi/3 per cap.
    // Each cap has area 2*pi*r*h = 4*pi. A reversed wall removes volume.
    let (lower, upper, area, volume) = match op {
        Operation::Intersection => (Positive, Positive, 8., 10. / 3.),
        Operation::Union => (Negative, Positive, 24., 18.),
        Operation::Difference => (Negative, Negative, 16., 22. / 3.),
    };
    for (centre, face_sense, edge_sense) in [
        (-Vec3::Z, Positive, lower),
        (Vec3::Z, upper, lower.flipped()),
    ] {
        let sphere = Sphere::new(centre, 2., Vec3::Z, Vec3::X).unwrap();
        let surface = body.add_surface(sphere, Positive);
        let face = body.add_face(Some(surface), face_sense, air, inside);
        body.add_loop(face, &[(edge, edge_sense)]).unwrap();
    }
    Expected {
        body,
        area: area * PI,
        volume: volume * PI,
    }
}
