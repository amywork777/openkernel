//! Points where two surfaces touch.
//!
//! At such a point the surfaces have one tangent plane, and how they lie
//! beside each other is told by the difference of their curvatures, a
//! quadratic form on that plane. If it has one sign the surfaces meet
//! nowhere else near. If it takes both signs the surfaces cross each other
//! along two curves that pass through each other at the point, and the
//! directions of the curves are the two along which the form is zero (Ye
//! and Maekawa, "Differential geometry of intersection curves of two
//! surfaces", 1999).

use crate::Surface;
use openkernel_math::{Point3, Vec3};

/// Surfaces whose normals make an angle with a sine below this are
/// touching, as far as following their intersection goes.
pub(crate) const SINGULAR: f64 = 1e-7;

/// The least part of the greater curvature that a principal difference of
/// curvatures must be for the form to be known from second derivatives.
const FLAT: f64 = 1e-6;

/// How two surfaces lie beside each other at a point where they touch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Contact {
    /// They have no other point in common near it.
    Isolated,
    /// They cross along two curves with these unit tangents.
    Crossing([Vec3; 2]),
}

/// A point where two surfaces touch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Touch {
    pub point: Point3,
    pub contact: Contact,
    /// The least radius of curvature of either surface there.
    pub radius: f64,
}

/// The second fundamental form of a surface at a point of it, against a
/// normal and two unit directions square to it and to each other.
fn bend(surface: &Surface, p: Point3, normal: Vec3, axes: [Vec3; 2]) -> Option<[f64; 3]> {
    let (u, v) = surface.parameters_of(p);
    let jet = surface.derivs2(u, v);
    let (du, dv) = (jet.first.du, jet.first.dv);
    // Scaled to unit length, so that the determinant does not depend on
    // the units of the parameters.
    let (su, sv) = (du.norm(), dv.norm());
    let (au, av) = (du / su, dv / sv);
    let dot = au.dot(av);
    let det = 1.0 - dot * dot;
    if !det.is_finite() || det <= 64.0 * f64::EPSILON {
        return None;
    }
    let rates = axes.map(|w| {
        let (x, y) = (w.dot(au), w.dot(av));
        [(x - dot * y) / (det * su), (y - dot * x) / (det * sv)]
    });
    let form = |a: [f64; 2], b: [f64; 2]| {
        normal.dot(
            jet.duu * (a[0] * b[0])
                + jet.duv * (a[0] * b[1] + a[1] * b[0])
                + jet.dvv * (a[1] * b[1]),
        )
    };
    let made = [
        form(rates[0], rates[0]),
        form(rates[0], rates[1]),
        form(rates[1], rates[1]),
    ];
    made.iter().all(|x| x.is_finite()).then_some(made)
}

/// The tangent plane of the first surface at a point, with how far the
/// second one leans from it and how much more the first one bends.
struct Lean {
    axes: [Vec3; 2],
    slope: [f64; 2],
    form: [f64; 3],
    /// The greatest curvature of either surface, or a bound close to it.
    curvature: f64,
}

fn lean(surfaces: [&Surface; 2], p: Point3) -> Option<Lean> {
    let normal = surfaces[0].normal_near(p)?;
    let other = surfaces[1].normal_near(p)?;
    let other = if normal.dot(other) < 0.0 {
        -other
    } else {
        other
    };
    let x = normal.any_perpendicular()?;
    let axes = [x, normal.cross(x)];
    let [a, b] = [
        bend(surfaces[0], p, normal, axes)?,
        bend(surfaces[1], p, normal, axes)?,
    ];
    let size = |f: [f64; 3]| (f[0] * f[0] + 2.0 * f[1] * f[1] + f[2] * f[2]).sqrt();
    Some(Lean {
        axes,
        slope: axes.map(|w| w.dot(other)),
        form: [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
        curvature: size(a).max(size(b)),
    })
}

/// How the surfaces lie beside each other at a point known to be on both
/// with one tangent plane, or `None` where second derivatives do not tell.
pub(crate) fn contact(surfaces: [&Surface; 2], p: Point3) -> Option<Touch> {
    let Lean {
        axes,
        form: [a, b, c],
        curvature,
        ..
    } = lean(surfaces, p)?;
    let (middle, reach) = (0.5 * (a + c), (0.5 * (a - c)).hypot(b));
    let (high, low) = (middle + reach, middle - reach);
    if curvature.is_nan() || high.abs().min(low.abs()) <= FLAT * curvature {
        return None;
    }
    let contact = if high * low > 0.0 {
        Contact::Isolated
    } else {
        // From the direction in which the form is greatest, the two lie at
        // equal angles either way.
        let first = 0.5 * b.atan2(0.5 * (a - c));
        let aside = (high / -low).sqrt().atan();
        Contact::Crossing([first + aside, first - aside].map(|angle| {
            let (s, c) = angle.sin_cos();
            axes[0] * c + axes[1] * s
        }))
    };
    Some(Touch {
        point: p,
        contact,
        radius: 1.0 / curvature,
    })
}

/// The point nearest `start` where the distance of the first surface from
/// the second is at rest, no further than `reach` from it, and how the two
/// lie there. Whether they touch there is for the caller to ask: the point
/// is on the first surface, and may be off the second.
pub(crate) fn settle(surfaces: [&Surface; 2], start: Point3, reach: f64) -> Option<Touch> {
    let on = |p: Point3| {
        let (u, v) = surfaces[0].parameters_of(p);
        surfaces[0].point(u, v)
    };
    let mut p = on(start);
    let mut last = f64::INFINITY;
    for _ in 0..40 {
        let held = lean(surfaces, p)?;
        let [a, b, c] = held.form;
        let det = a * c - b * b;
        let [x, y] = held.slope;
        let step = (held.axes[0] * (b * y - c * x) + held.axes[1] * (b * x - a * y)) / det;
        let size = step.norm();
        if !size.is_finite() || size > reach {
            return None;
        }
        // Down to rounding the steps no longer shrink.
        let rest = 1e-12 * (1.0 + p.norm());
        if size <= rest && size >= 0.5 * last {
            break;
        }
        p = on(p + step);
        if p.distance(start) > reach {
            return None;
        }
        if size <= 1e-16 * (1.0 + p.norm()) {
            break;
        }
        last = size;
    }
    let leaning = lean(surfaces, p)?.slope;
    if leaning[0].hypot(leaning[1]) > 1e-3 * SINGULAR {
        return None;
    }
    contact(surfaces, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cylinder, Plane, Sphere, Torus};

    fn crossing(touch: Touch) -> [Vec3; 2] {
        match touch.contact {
            Contact::Crossing(ways) => ways,
            Contact::Isolated => panic!("the surfaces cross"),
        }
    }

    #[test]
    fn a_cylinder_in_the_hole_of_a_ring_crosses_it_both_ways() {
        // Beside (36, 0, 0) the ring is at x = 36 + y²/20 - z²/5 and the
        // cylinder at x = 36 - y²/72.
        let ring: Surface = Torus::new(Vec3::X * 46.0, Vec3::Z, 12.5, 2.5, Vec3::X)
            .unwrap()
            .into();
        let rod: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 36.0, Vec3::X)
            .unwrap()
            .into();
        let slope = ((1.0_f64 / 20.0 + 1.0 / 72.0) * 5.0).sqrt();
        for pair in [[&ring, &rod], [&rod, &ring]] {
            let start = Vec3::new(35.99, 0.2, -0.1);
            let touch = settle(pair, start, 1.0).unwrap();
            assert!(touch.point.distance(Vec3::X * 36.0) < 1e-13);
            let mut slopes = crossing(touch).map(|w| w.z / w.y);
            slopes.sort_by(f64::total_cmp);
            assert!((slopes[0] + slope).abs() < 1e-12 && (slopes[1] - slope).abs() < 1e-12);
            assert!(crossing(touch).iter().all(|w| w.x.abs() < 1e-14));
        }
        assert!(settle([&ring, &rod], Vec3::new(35.9, 2.0, 0.0), 0.1).is_none());
    }

    #[test]
    fn a_ball_on_a_plane_touches_it_alone_and_a_rod_along_it_is_not_told() {
        let ground: Surface = Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into();
        let ball: Surface = Sphere::new(Vec3::Z * 2.0, 2.0, Vec3::Y, Vec3::X)
            .unwrap()
            .into();
        let touch = settle([&ground, &ball], Vec3::new(0.3, 0.1, 0.0), 1.0).unwrap();
        assert_eq!(touch.contact, Contact::Isolated);
        assert!(touch.point.norm() < 1e-14);
        let rod: Surface = Cylinder::new(Vec3::Z, Vec3::X, 1.0, Vec3::Y)
            .unwrap()
            .into();
        assert!(contact([&ground, &rod], Vec3::ZERO).is_none());
        assert!(contact([&ground, &ground], Vec3::ZERO).is_none());
    }
}
