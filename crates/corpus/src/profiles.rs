//! Exact reference sections for sweep and loft acceptance tests.
use openkernel_geom::{Ellipse, KnotVector, NurbsDirection, NurbsSurface, Plane, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{
    Body, BodyKind,
    Sense::{Negative as N, Positive as P},
};
use std::f64::consts::FRAC_1_SQRT_2;

/// At height 4t the centre is (t,2t²) and the radii are (2+t,1+t²).
/// The middle control ring is a Bernstein coefficient, not a section.
pub fn elliptical_loft() -> Body {
    reference(false)
}

/// Two rational ellipses joined by straight rulings. The major axis
/// advances by a quarter turn and the centre shifts by (1, 2, 4).
pub fn twisted_loft() -> Body {
    reference(true)
}

fn reference(twisted: bool) -> Body {
    let u = NurbsDirection {
        degree: 2,
        count: 9,
        knots: KnotVector::from_distinct(&[0., 1., 2., 3., 4.], &[3, 2, 2, 2, 3]).unwrap(),
    };
    let degree = if twisted { 1 } else { 2 };
    let v = NurbsDirection {
        degree,
        count: degree + 1,
        knots: KnotVector::bezier(degree, 0., 1.).unwrap(),
    };
    let mut poles = Vec::new();
    let mut weights = Vec::new();
    for (x, y) in [
        (1., 0.),
        (1., 1.),
        (0., 1.),
        (-1., 1.),
        (-1., 0.),
        (-1., -1.),
        (0., -1.),
        (1., -1.),
        (1., 0.),
    ] {
        let w = if x * y == 0. { 1. } else { FRAC_1_SQRT_2 };
        poles.push(Vec3::new(2. * x, y, 0.));
        if twisted {
            poles.push(Vec3::new(1. - 2. * y, 2. + 3. * x, 4.));
            weights.extend([w; 2]);
        } else {
            poles.push(Vec3::new(0.5 + 2.5 * x, y, 2.));
            poles.push(Vec3::new(1. + 3. * x, 2. + 2. * y, 4.));
            weights.extend([w; 3]);
        }
    }
    let wall = NurbsSurface::new(u, v, poles, Some(weights))
        .unwrap()
        .with_periodic(true, false)
        .unwrap();
    let mut b = Body::new(BodyKind::Solid);
    let front = b.add_shell(b.exterior());
    let mat = b.add_region(true);
    let back = b.add_shell(mat);
    let s = b.add_surface(Surface::Nurbs(wall), P);
    let side = b.add_face(Some(s), P, front, back);
    for (centre, a, minor, sign) in [(Vec3::ZERO, 2., 1., N), (Vec3::new(1., 2., 4.), 3., 2., P)] {
        let s = b.add_surface(Plane::new(centre, Vec3::Z, Vec3::X).unwrap(), P);
        let cap = b.add_face(Some(s), sign, front, back);
        let major_axis = if twisted && sign == P {
            Vec3::Y
        } else {
            Vec3::X
        };
        let c = b.add_curve(
            Ellipse::new(centre, Vec3::Z, major_axis, a, minor).unwrap(),
            P,
        );
        let rim = b.add_edge(None, Some(c));
        b.add_loop(cap, &[(rim, sign)]).unwrap();
        b.add_loop(side, &[(rim, sign.flipped())]).unwrap();
    }
    b
}
