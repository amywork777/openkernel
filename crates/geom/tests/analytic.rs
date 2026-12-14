//! The analytic curves and surfaces follow the parametrisations of the XT
//! format reference, and their derivatives, normals and inversions agree.

use openkernel_geom::{
    Circle, Cone, Curve, Cylinder, Ellipse, GeomError, Line, Plane, Sphere, Surface, Torus,
};
use openkernel_math::{Frame, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A frame with nothing aligned to the world axes.
fn tilted() -> Frame {
    Frame::from_z(Vec3::new(0.5, -1.0, 2.0), Vec3::new(1.0, 2.0, -0.5)).unwrap()
}

fn curves() -> Vec<Curve> {
    let f = tilted();
    vec![
        Line::new(f.origin(), f.z()).unwrap().into(),
        Circle::new(f.origin(), f.z(), f.x(), 1.5).unwrap().into(),
        Ellipse::new(f.origin(), f.z(), f.x(), 3.0, 1.25)
            .unwrap()
            .into(),
    ]
}

fn surfaces() -> Vec<Surface> {
    let f = tilted();
    vec![
        Plane::new(f.origin(), f.z(), f.x()).unwrap().into(),
        Cylinder::new(f.origin(), f.z(), 1.5, f.x()).unwrap().into(),
        Cone::new(f.origin(), f.z(), 0.75, 0.4, f.x())
            .unwrap()
            .into(),
        Sphere::new(f.origin(), 2.0, f.z(), f.x()).unwrap().into(),
        Torus::new(f.origin(), f.z(), 3.0, 0.5, f.x())
            .unwrap()
            .into(),
    ]
}

#[test]
fn parametrisations_match_the_reference_formulas() {
    let f = tilted();
    let (p, x, y, a) = (f.origin(), f.x(), f.y(), f.z());
    let (u, v) = (0.7_f64, 0.3_f64);
    let radial = x * u.cos() + y * u.sin();
    let c = curves();
    assert!(c[0].point(u).distance(p + a * u) < 1e-14);
    assert!(
        c[1].point(u)
            .distance(p + x * (1.5 * u.cos()) + y * (1.5 * u.sin()))
            < 1e-14
    );
    assert!(
        c[2].point(u)
            .distance(p + x * (3.0 * u.cos()) + y * (1.25 * u.sin()))
            < 1e-14
    );
    let s = surfaces();
    assert!(s[0].point(u, v).distance(p + x * u + y * v) < 1e-14);
    assert!(s[1].point(u, v).distance(p + radial * 1.5 + a * v) < 1e-14);
    assert!(
        s[2].point(u, v)
            .distance(p - a * v + radial * (0.75 + v * 0.4_f64.tan()))
            < 1e-14
    );
    assert!(
        s[3].point(u, v)
            .distance(p + radial * (2.0 * v.cos()) + a * (2.0 * v.sin()))
            < 1e-14
    );
    assert!(
        s[4].point(u, v)
            .distance(p + radial * (3.0 + 0.5 * v.cos()) + a * (0.5 * v.sin()))
            < 1e-14
    );
}

#[test]
fn curve_derivatives_match_finite_differences() {
    let h = 1e-5;
    for c in curves() {
        for &t in &[0.0, 0.4, 2.0, 5.5] {
            let d = c.derivs(t);
            let d1 = (c.point(t + h) - c.point(t - h)) / (2.0 * h);
            let d2 = (c.point(t + h) - c.point(t) * 2.0 + c.point(t - h)) / (h * h);
            assert!(d.d1.distance(d1) < 1e-8, "{c:?} at {t}");
            assert!(d.d2.distance(d2) < 1e-4, "{c:?} at {t}");
        }
    }
}

#[test]
fn surface_derivatives_match_finite_differences_and_give_the_normal() {
    let h = 1e-6;
    for s in surfaces() {
        for &(u, v) in &[(0.3, 0.2), (2.0, -0.7), (4.5, 1.1)] {
            let d = s.derivs(u, v);
            let du = (s.point(u + h, v) - s.point(u - h, v)) / (2.0 * h);
            let dv = (s.point(u, v + h) - s.point(u, v - h)) / (2.0 * h);
            assert!(d.du.distance(du) < 1e-8, "{s:?} at {u},{v}");
            assert!(d.dv.distance(dv) < 1e-8, "{s:?} at {u},{v}");
            let natural = d.du.cross(d.dv).normalized().unwrap();
            assert!(
                s.normal(u, v).unwrap().distance(natural) < 1e-12,
                "{s:?} at {u},{v}"
            );
        }
    }
}

#[test]
fn natural_normals_point_the_documented_way() {
    let f = tilted();
    let s = surfaces();
    let (u, v) = (1.1, 0.4);
    let away_from_axis = |surface: &Surface| {
        let p = surface.point(u, v) - f.origin();
        let radial = p - f.z() * p.dot(f.z());
        surface.normal(u, v).unwrap().dot(radial)
    };
    assert_eq!(s[0].normal(u, v), Some(f.z()));
    assert!(
        away_from_axis(&s[1]) > 0.0,
        "cylinder normal points away from the axis"
    );
    assert!(
        away_from_axis(&s[2]) < 0.0,
        "cone normal points towards the axis"
    );
    assert!(
        away_from_axis(&s[3]) > 0.0,
        "sphere normal points away from the centre"
    );
    // On the outer half of the tube the torus normal points away from the axis.
    assert!(away_from_axis(&s[4]) > 0.0);
}

#[test]
fn inversion_recovers_parameters() {
    for c in curves() {
        for &t in &[0.0, 0.4, 2.0, 5.5] {
            assert!(
                (c.parameter_of(c.point(t)) - t).abs() < 1e-12,
                "{c:?} at {t}"
            );
        }
    }
    for s in surfaces() {
        for &(u, v) in &[(0.3, 0.2), (2.0, -0.7), (4.5, 1.1)] {
            let (fu, fv) = s.parameters_of(s.point(u, v));
            // A periodic direction reports its parameter in the base range.
            let v = if s.v_range().periodic {
                v.rem_euclid(TAU)
            } else {
                v
            };
            assert!(
                (fu - u).abs() < 1e-12 && (fv - v).abs() < 1e-12,
                "{s:?} at {u},{v} gave {fu},{fv}"
            );
        }
    }
}

#[test]
fn inversion_reports_periodic_parameters_in_the_base_range() {
    let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0).unwrap();
    let just_below_x = circle.parameter_of(Vec3::new(1.0, -1e-3, 0.0));
    assert!(just_below_x > TAU - 2e-3 && just_below_x < TAU);
    assert_eq!(circle.parameter_of(Vec3::X), 0.0);
    let torus = Torus::new(Vec3::ZERO, Vec3::Z, 3.0, 0.5, Vec3::X).unwrap();
    let (u, v) = torus.parameters_of(torus.derivs(-0.5, -0.25).point);
    assert!((u - (TAU - 0.5)).abs() < 1e-12 && (v - (TAU - 0.25)).abs() < 1e-12);
}

#[test]
fn distance_is_measured_to_the_nearest_point() {
    let f = tilted();
    let cylinder: Surface = Cylinder::new(f.origin(), f.z(), 1.5, f.x()).unwrap().into();
    assert!((cylinder.distance_to(f.point(4.0, 0.0, 9.0)) - 2.5).abs() < 1e-12);
    let sphere: Surface = Sphere::new(f.origin(), 2.0, f.z(), f.x()).unwrap().into();
    assert!((sphere.distance_to(f.point(0.0, 0.0, 5.0)) - 3.0).abs() < 1e-12);
    assert!((sphere.distance_to(f.point(0.3, 0.4, 0.0)) - 1.5).abs() < 1e-12);
    let line: Curve = Line::new(f.origin(), f.z()).unwrap().into();
    assert!((line.distance_to(f.point(3.0, 4.0, -2.0)) - 5.0).abs() < 1e-12);
}

#[test]
fn sphere_poles_and_ranges() {
    let sphere = Sphere::new(Vec3::ZERO, 2.0, Vec3::Z, Vec3::X).unwrap();
    assert!(
        sphere
            .derivs(1.0, FRAC_PI_2)
            .point
            .distance(Vec3::new(0.0, 0.0, 2.0))
            < 1e-15
    );
    assert!(sphere.normal(1.0, FRAC_PI_2).distance(Vec3::Z) < 1e-15);
    assert_eq!(
        sphere.parameters_of(Vec3::new(0.0, 0.0, -7.0)),
        (0.0, -FRAC_PI_2)
    );
    let s = Surface::from(sphere);
    assert_eq!(s.u_range().period(), Some(TAU));
    assert_eq!(s.v_range().interval.length(), PI);
    assert_eq!(s.v_range().period(), None);
}

#[test]
fn torus_kinds_have_the_right_v_range() {
    let torus = |a, b| Torus::new(Vec3::ZERO, Vec3::Z, a, b, Vec3::X);
    assert!(torus(3.0, 1.0).unwrap().v_range().periodic, "doughnut");
    let apple = torus(1.0, 2.0).unwrap();
    assert!(
        (apple.v_range().interval.high - TAU / 3.0).abs() < 1e-12,
        "apple stops where it meets the axis"
    );
    assert_eq!(apple.normal(0.0, TAU / 3.0), None);
    let lemon = torus(-1.0, 2.0).unwrap();
    assert!(
        (lemon.v_range().interval.high - PI / 3.0).abs() < 1e-12,
        "lemon is the inner part"
    );
    assert_eq!(
        torus(0.0, 1.0),
        Err(GeomError::OutOfRange("torus major_radius"))
    );
    assert_eq!(
        torus(-2.0, 1.0),
        Err(GeomError::OutOfRange("torus major_radius"))
    );
}

#[test]
fn cone_apex() {
    let cone = Cone::new(Vec3::ZERO, Vec3::Z, 1.0, PI / 4.0, Vec3::X).unwrap();
    let apex = cone.apex_parameter();
    assert!((apex + 1.0).abs() < 1e-15);
    // The axis points away from the half in use, so the apex is up the axis.
    assert!(cone.derivs(0.0, apex).point.distance(Vec3::Z) < 1e-15);
    assert_eq!(cone.normal(0.0, apex), None);
    assert_eq!(Surface::from(cone).v_range().interval.low, apex);
}

#[test]
fn malformed_definitions_are_rejected() {
    assert_eq!(
        Line::new(Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0)),
        Err(GeomError::NotUnit("line direction"))
    );
    assert_eq!(
        Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 0.0),
        Err(GeomError::OutOfRange("circle radius"))
    );
    assert_eq!(
        Circle::new(Vec3::ZERO, Vec3::Z, Vec3::Z, 1.0),
        Err(GeomError::NotPerpendicular(
            "circle normal",
            "circle x_axis"
        ))
    );
    assert!(Ellipse::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0, 2.0).is_err());
    assert_eq!(
        Plane::new(Vec3::new(f64::NAN, 0.0, 0.0), Vec3::Z, Vec3::X),
        Err(GeomError::NotFinite("plane point"))
    );
    assert!(Cylinder::new(Vec3::ZERO, Vec3::Z, -1.0, Vec3::X).is_err());
    assert!(Cone::new(Vec3::ZERO, Vec3::Z, 1.0, 0.0, Vec3::X).is_err());
    assert!(Sphere::new(Vec3::ZERO, f64::INFINITY, Vec3::Z, Vec3::X).is_err());
    // Public fields can be set to nonsense, and validate() catches it.
    let mut circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0).unwrap();
    circle.radius = -1.0;
    assert!(Curve::from(circle).validate().is_err());
}
