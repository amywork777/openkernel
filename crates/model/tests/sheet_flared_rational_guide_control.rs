use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};
fn posed(curve: &NurbsCurve, yes: bool) -> NurbsCurve {
    if !yes {
        return curve.clone();
    }
    let points = curve
        .points()
        .iter()
        .map(|p| Vec3::new(p.z + 2.7, p.x - 1.3, p.y + 0.8))
        .collect();
    NurbsCurve::new(
        curve.degree(),
        curve.knots().clone(),
        points,
        curve.weights().map(<[f64]>::to_vec),
    )
    .unwrap()
    .with_periodic(curve.is_periodic())
    .unwrap()
}

// A degree-four guide carries the exact linear flare times a rational cubic
// denominator. Degree elevation must not turn its roundoff into a false refusal.
fn check(multiple: bool) {
    for scale in [0.01, 1.] {
        for reverse in [false, true] {
            for pose in [false, true] {
                for mode in 0..3 {
                    let flare = [0.25, -0.2, 0.4][mode];
                    let ring =
                        NurbsCurve::conic(Vec3::ZERO, Vec3::X * scale, Vec3::Y * scale).unwrap();
                    let ring = if reverse { ring.reversed() } else { ring };
                    let ring = ring.over(0., 1.).unwrap();
                    let offsets = vec![
                        Vec3::ZERO,
                        Vec3::new(0.4 / 3., -0.3 / 6., 1.) * scale,
                        Vec3::new(0.4 / 3., 0.3 / 6., 2.) * scale,
                        Vec3::Z * (3. * scale),
                    ];
                    let path_weights = [1., 0.8, 1.2, 1.];
                    let path = NurbsCurve::new(
                        3,
                        KnotVector::bezier(3, 0., 1.).unwrap(),
                        offsets.clone(),
                        Some(path_weights.to_vec()),
                    )
                    .unwrap();
                    let q = |v: f64| path.point(v);
                    let parameters = vec![0., 0.5, 1.];
                    let sections: Vec<_> = parameters
                        .iter()
                        .map(|&v| {
                            let expanded = ring.transformed(
                                &Transform::scaling(Vec3::ZERO, 1. + flare * v).unwrap(),
                            );
                            posed(&expanded.transformed(&Transform::translation(q(v))), pose)
                        })
                        .collect();
                    let at = match mode {
                        0 => vec![0.125, 0.625],
                        1 => vec![0., 0.5, 1.],
                        _ => vec![0.125, 0.5, 0.875],
                    };
                    let guides: Vec<_> = at
                        .iter()
                        .map(|&u| {
                            let p = ring.point(u);
                            // Exact degree-four Bernstein product of the linear
                            // radius and cubic rational denominator, plus translation.
                            let mut points = Vec::new();
                            let mut weights = Vec::new();
                            for i in 0..=4 {
                                let t = i as f64 / 4.;
                                let mut h = Vec3::ZERO;
                                let mut w = 0.;
                                if i < 4 {
                                    let a = (1. - t) * path_weights[i];
                                    h += (p + offsets[i]) * a;
                                    w += a;
                                }
                                if i > 0 {
                                    let a = t * path_weights[i - 1];
                                    h += (p * (1. + flare) + offsets[i - 1]) * a;
                                    w += a;
                                }
                                points.push(h / w);
                                weights.push(w);
                            }
                            let curve = NurbsCurve::new(
                                4,
                                KnotVector::bezier(4, 0., 1.).unwrap(),
                                points,
                                Some(weights),
                            )
                            .unwrap();
                            for j in 0..=32 {
                                let v = j as f64 / 32.;
                                assert!(
                                    curve.point(v).distance(p * (1. + flare * v) + q(v)) < 1e-10
                                );
                            }
                            SheetGuide {
                                parameter: u,
                                curve: posed(&curve, pose),
                            }
                        })
                        .collect();
                    let options = SheetLoftOptions {
                        degree: 2,
                        parameters: Some(parameters),
                        guides: if multiple {
                            guides.clone()
                        } else {
                            vec![guides[0].clone()]
                        },
                    };
                    let control = loft_sheet(&sections, &options).unwrap();
                    let face = control.faces().next().unwrap();
                    let Surface::Nurbs(s) = control
                        .surface(control.face(face).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                    else {
                        panic!("spline support")
                    };
                    assert_eq!(s.is_periodic(), (true, false));
                    for i in 0..=48 {
                        for j in 0..=24 {
                            let (u, v) = (i as f64 / 48., j as f64 / 24.);
                            let p = ring.point(u) * (1. + flare * v) + q(v);
                            let expected = if pose {
                                Vec3::new(p.z + 2.7, p.x - 1.3, p.y + 0.8)
                            } else {
                                p
                            };
                            assert!(s.point(u, v).distance(expected) < 1e-9);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn degree_four_rational_guide_retains_flared_periodic_sections() {
    check(false);
}
#[test]
fn multiple_rational_guides_retain_flared_periodic_sections() {
    check(true);
}
