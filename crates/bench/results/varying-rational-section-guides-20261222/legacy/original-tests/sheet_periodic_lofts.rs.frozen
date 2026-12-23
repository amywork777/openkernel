use openkernel_geom::{NurbsCurve, Surface};
use openkernel_math::Vec3;
use openkernel_model::{loft_sheet, mass_properties, ruled_sheet, SheetGuide, SheetLoftOptions};
use openkernel_topo::{check, Body, BodyKind};

fn support(body: &Body) -> &openkernel_geom::NurbsSurface {
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("expected spline support")
    };
    s
}
fn ring(radius: f64, z: f64) -> NurbsCurve {
    NurbsCurve::conic(Vec3::Z * z, Vec3::X * radius, Vec3::Y * radius).unwrap()
}
fn check_band(body: &Body) {
    assert!(check(body).is_empty());
    assert_eq!(body.kind(), BodyKind::Sheet);
    assert_eq!(body.faces().count(), 1);
    assert_eq!(body.edges().count(), 2);
    assert_eq!(body.vertices().count(), 0);
    assert_eq!(support(body).is_periodic(), (true, false));
    assert!(body.edges().all(|edge| body.edge(edge).ends.is_none()));
}

#[test]
fn periodic_lofts_retain_rational_sections_and_have_no_seam_edge() {
    for scale in [0.01, 1., 10.] {
        for reverse in [false, true] {
            let stations = vec![0., 0.2, 0.65, 1.];
            let sections: Vec<_> = stations
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    let c = NurbsCurve::conic(
                        Vec3::new(0.2 * t * t, -0.1 * t, 3. * t) * scale,
                        Vec3::new(1. + 0.2 * t, 0.1 * t, 0.05 * t) * scale,
                        Vec3::new(-0.1 * t, 0.8 + 0.1 * t * t, 0.) * scale,
                    )
                    .unwrap();
                    let c = if i % 2 == 0 {
                        c.elevated(3).unwrap()
                    } else {
                        c.insert_knot(0.37).unwrap()
                    };
                    if reverse {
                        c.reversed()
                    } else {
                        c
                    }
                })
                .collect();
            let before = sections.clone();
            for parameters in [None, Some(stations.clone())] {
                let body = loft_sheet(
                    &sections,
                    &SheetLoftOptions {
                        parameters: parameters.clone(),
                        ..Default::default()
                    },
                )
                .unwrap();
                check_band(&body);
                let s = support(&body);
                let normalized: Vec<_> = sections.iter().map(|c| c.over(0., 1.).unwrap()).collect();
                let expected: Vec<_> = if parameters.is_some() {
                    normalized.iter().zip(&stations).collect()
                } else {
                    vec![
                        (&normalized[0], &stations[0]),
                        (&normalized[3], &stations[3]),
                    ]
                };
                for (curve, &v) in expected {
                    for i in 0..=96 {
                        let u = i as f64 / 96.;
                        assert!(s.point(u, v).distance(curve.point(u)) < 1e-10 * scale);
                    }
                }
                for i in 0..=40 {
                    let v = i as f64 / 40.;
                    let a = s.derivs(0., v);
                    let b = s.derivs(1., v);
                    assert!(a.point.distance(b.point) < 1e-10 * scale);
                    assert!(a.du.distance(b.du) < 1e-9 * scale);
                    assert!(a.dv.distance(b.dv) < 1e-9 * scale);
                }
                assert!(mass_properties(&body).unwrap().area > 0.);
            }
            assert_eq!(sections, before);
        }
    }
}

#[test]
fn periodic_ruled_sheets_have_exact_cylinder_and_cone_areas() {
    for scale in [0.01, 1., 10.] {
        for taper in [0., 0.4] {
            let a = ring(scale, 0.);
            let b = ring((1. + taper) * scale, 3. * scale);
            for reverse in [false, true] {
                let (a, b) = if reverse {
                    (a.reversed(), b.reversed())
                } else {
                    (a.clone(), b.clone())
                };
                let body = ruled_sheet(&a, &b).unwrap();
                check_band(&body);
                let expected = std::f64::consts::PI
                    * (2. + taper)
                    * (9. + taper * taper).sqrt()
                    * scale
                    * scale;
                assert!((mass_properties(&body).unwrap().area - expected).abs() / expected < 1e-7);
                let s = support(&body);
                for i in 0..=64 {
                    let u = std::f64::consts::TAU * i as f64 / 64.;
                    let midpoint = (a.point(u) + b.point(u)) * 0.5;
                    assert!(s.point(u, 0.5).distance(midpoint) < 1e-10 * scale);
                }
            }
        }
    }
}

#[test]
fn periodic_lofts_reject_mixed_topology_and_unsupported_guides() {
    let a = ring(1., 0.);
    let b = ring(1., 3.);
    let line = NurbsCurve::segment(Vec3::ZERO, Vec3::X).unwrap();
    assert!(loft_sheet(&[a.clone(), line.clone()], &Default::default()).is_err());
    assert!(ruled_sheet(&a, &line).is_err());
    assert!(loft_sheet(std::slice::from_ref(&a), &Default::default()).is_err());
    assert!(loft_sheet(
        &[a.clone(), b.clone()],
        &SheetLoftOptions {
            degree: 0,
            ..Default::default()
        }
    )
    .is_err());
    assert!(loft_sheet(
        &[a.clone(), b.clone()],
        &SheetLoftOptions {
            guides: vec![SheetGuide {
                curve: line,
                parameter: 0.
            }],
            ..Default::default()
        }
    )
    .is_err());
    assert!(loft_sheet(
        &[a, b],
        &SheetLoftOptions {
            parameters: Some(vec![0., 0.]),
            ..Default::default()
        }
    )
    .is_err());
}
