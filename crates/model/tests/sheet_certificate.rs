use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
fn patch(fold: bool, rational: bool, scale: f64, pose: &Transform) -> Body {
    let d = NurbsDirection {
        degree: 3,
        knots: KnotVector::bezier(3, 0., 1.).unwrap(),
        count: 4,
    };
    let points = (0..4)
        .flat_map(|i| {
            (0..4).map(move |j| {
                if fold {
                    let (x, y) = [(-1., 0.), (2., 2.), (-2., 2.), (1., 0.)][i];
                    Vec3::new(x, y, j as f64 / 3.)
                } else {
                    Vec3::new(i as f64, j as f64, 0.02 * ((i * i + j * j) as f64))
                }
            })
        })
        .map(|p| pose.point(p * scale))
        .collect();
    let weights = rational.then(|| (0..16).map(|i| 1. + 0.001 * i as f64).collect());
    surface_sheet(
        &NurbsSurface::new(d.clone(), d, points, weights)
            .unwrap()
            .into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap()
}
#[test]
fn continuous_certificate_is_pose_scale_and_rational_safe() {
    for rational in [false, true] {
        for scale in [0.01, 1., 100., 1000.] {
            let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
                .unwrap()
                .then(&Transform::translation(Vec3::new(10., -20., 5.)));
            let sheet = patch(false, rational, scale, &pose);
            assert_eq!(
                certify_sheet_injective(&sheet).unwrap(),
                SheetInjectivity::Certified
            );
            assert_eq!(
                certify_sheet_injective(&patch(true, rational, scale, &pose)).unwrap(),
                SheetInjectivity::Unresolved
            );
        }
    }
}
#[test]
fn multiple_faces_are_unresolved_even_when_mesh_is_clear() {
    let solid = block(&openkernel_math::Frame::world(), 1., 1., 1.).unwrap();
    let faces: Vec<_> = solid
        .faces()
        .enumerate()
        .filter_map(|(i, f)| [0, 2].contains(&i).then_some(f))
        .collect();
    assert_eq!(
        certify_sheet_injective(&extract_sheet(&solid, &faces).unwrap()).unwrap(),
        SheetInjectivity::Unresolved
    );
    assert!(certify_sheet_injective(&solid).is_err());
}

#[test]
fn multi_span_graph_with_internal_knots_is_certified() {
    let u = NurbsDirection {
        degree: 2,
        knots: KnotVector::new(vec![0., 0., 0., 0.5, 1., 1., 1.]).unwrap(),
        count: 4,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let points = [0., 0.25, 0.75, 1.]
        .into_iter()
        .flat_map(|x| {
            [
                Vec3::new(x, 0., 0.02 * x * x),
                Vec3::new(x, 1., 0.02 * x * x),
            ]
        })
        .collect();
    let body = surface_sheet(
        &NurbsSurface::new(u, v, points, None).unwrap().into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    assert_eq!(
        certify_sheet_injective(&body).unwrap(),
        SheetInjectivity::Certified
    );
}

#[test]
fn multi_face_certificates_cover_exact_seams_and_separated_supports() {
    let base = patch(false, true, 1., &Transform::translation(Vec3::ZERO));
    let a = trim_sheet(&base, Interval::new(0., 0.5), Interval::new(0., 1.)).unwrap();
    let b = trim_sheet(&base, Interval::new(0.5, 1.), Interval::new(0., 1.)).unwrap();
    let joined = sew_sheets(&[&a, &b]).unwrap();
    assert_eq!(
        certify_sheet_injective(&joined).unwrap(),
        SheetInjectivity::Certified
    );
    let distant = copy_under(&base, &Transform::translation(Vec3::Z * 10.));
    assert_eq!(
        certify_sheets_injective(&[&base, &distant]).unwrap(),
        SheetInjectivity::Certified
    );
    let near = copy_under(&base, &Transform::translation(Vec3::Z * 0.01));
    // These graph supports are separated even though their whole control
    // hulls overlap. Adaptive continuous image bounds now establish that gap.
    assert_eq!(
        certify_sheets_injective(&[&base, &near]).unwrap(),
        SheetInjectivity::Certified
    );
}

#[test]
fn coincident_crossing_and_tolerant_contacts_are_not_certified() {
    use openkernel_geom::Plane;
    let a = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(-1., 1.),
        Interval::new(-1., 1.),
    )
    .unwrap();
    let b = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Y, Vec3::X).unwrap().into(),
        Interval::new(-1., 1.),
        Interval::new(-1., 1.),
    )
    .unwrap();
    assert_eq!(
        certify_sheets_injective(&[&a, &b]).unwrap(),
        SheetInjectivity::Unresolved
    );
    assert_eq!(
        certify_sheets_injective(&[&a, &a]).unwrap(),
        SheetInjectivity::Unresolved
    );
    let base = patch(false, false, 1., &Transform::translation(Vec3::ZERO));
    let left = trim_sheet(&base, Interval::new(0., 0.5), Interval::new(0., 1.)).unwrap();
    let right = trim_sheet(&base, Interval::new(0.5, 1.), Interval::new(0., 1.)).unwrap();
    assert_eq!(
        certify_sheets_injective(&[&left, &right]).unwrap(),
        SheetInjectivity::Unresolved
    );
    let joined = sew_sheets(&[&left, &right]).unwrap();
    let tolerant = tolerant_sheet(&joined, 1e-6).unwrap();
    assert_eq!(
        certify_sheet_injective(&tolerant).unwrap(),
        SheetInjectivity::Unresolved
    );
    assert_eq!(
        certify_sheets_injective(&[]).unwrap(),
        SheetInjectivity::Unresolved
    );
}

#[test]
fn planar_tolerance_residuals_are_not_certified_as_clearance() {
    use openkernel_geom::Plane;
    use openkernel_topo::Sense;
    let support: openkernel_geom::Surface =
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into();
    let a = surface_sheet(&support, Interval::new(0., 1.), Interval::new(0., 1.)).unwrap();
    let mut b = copy_under(&a, &Transform::translation(Vec3::Z * 1e-9));
    let f = b.faces().next().unwrap();
    let s = b.add_surface(support, Sense::Positive);
    b.set_face_surface(f, Some(s), Sense::Positive);
    assert!(openkernel_topo::check(&b).is_empty());
    assert_eq!(
        certify_sheets_injective(&[&a, &b]).unwrap(),
        SheetInjectivity::Unresolved
    );
}

fn separate_support(side: f64, rational: bool, scale: f64, axis: usize) -> Body {
    support_with_spans(side, rational, scale, axis, false)
}
fn support_with_spans(side: f64, rational: bool, scale: f64, axis: usize, multi: bool) -> Body {
    let d = NurbsDirection {
        degree: if multi { 2 } else { 3 },
        knots: if multi {
            KnotVector::new(vec![0., 0., 0., 0.5, 1., 1., 1.]).unwrap()
        } else {
            KnotVector::bezier(3, 0., 1.).unwrap()
        },
        count: 4,
    };
    let points = (0..4)
        .flat_map(|i| {
            (0..4).map(move |j| {
                let x = side * if side < 0. { (3 - i) as f64 } else { i as f64 };
                let z = 0.02 * (x * x + (j * j) as f64) + 0.003 * x * (j * j) as f64;
                let p = Vec3::new(x, j as f64, z) * scale;
                match axis {
                    0 => p,
                    1 => Vec3::new(p.z, p.x, p.y),
                    _ => Vec3::new(p.y, p.z, p.x),
                }
            })
        })
        .collect();
    let weights = rational.then(|| (0..16).map(|i| 1. + (i % 4) as f64 * 0.001).collect());
    let sheet = surface_sheet(
        &NurbsSurface::new(d.clone(), d, points, weights)
            .unwrap()
            .into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    if !rational {
        return sheet;
    }
    // Preserve the exact rational boundary as a UV trace. Extracting a
    // standalone rational isocurve can round its Euclidean controls.
    let corners = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
    let wire = (0..4)
        .map(|i| openkernel_geom::NurbsCurve::segment(corners[i], corners[(i + 1) % 4]).unwrap())
        .collect();
    trim_sheet_wires(&sheet, &[wire]).unwrap()
}
#[test]
fn distinct_rational_supports_certify_exact_owned_boundary_contact() {
    for rational in [false, true] {
        for scale in [0.01, 1., 100.] {
            for axis in 0..3 {
                let a = separate_support(-1., rational, scale, axis);
                let b = separate_support(1., rational, scale, axis);
                assert_eq!(
                    certify_sheet_injective(&a).unwrap(),
                    SheetInjectivity::Certified
                );
                assert_eq!(
                    certify_sheet_injective(&b).unwrap(),
                    SheetInjectivity::Certified
                );
                assert_eq!(
                    certify_sheets_injective(&[&a, &b]).unwrap(),
                    SheetInjectivity::Unresolved
                );
                for inputs in [[&a, &b], [&b, &a]] {
                    let joined = canonicalize_sheet_charts(&sew_sheets(&inputs).unwrap()).unwrap();
                    assert_eq!(
                        certify_sheet_injective(&joined).unwrap(),
                        SheetInjectivity::Certified,
                        "{rational} {scale} {axis}"
                    );
                }
            }
        }
    }
}
#[test]
fn different_support_contact_requires_full_accurate_boundary_ownership() {
    let a = separate_support(-1., false, 1., 0);
    let b = separate_support(1., false, 1., 0);
    let joined = sew_sheets(&[&a, &b]).unwrap();
    assert_eq!(
        certify_sheet_injective(&tolerant_sheet(&joined, 1e-6).unwrap()).unwrap(),
        SheetInjectivity::Unresolved
    );
    let partial = trim_sheet(&b, Interval::new(0., 1.), Interval::new(0.25, 0.75)).unwrap();
    let joined = sew_sheets(&[&a, &partial]).unwrap();
    assert_eq!(
        certify_sheet_injective(&joined).unwrap(),
        SheetInjectivity::Unresolved
    );
    let same_side = separate_support(-0.5, false, 1., 0);
    assert_eq!(
        certify_sheets_injective(&[&a, &same_side]).unwrap(),
        SheetInjectivity::Unresolved
    );
}

#[test]
fn multispan_different_support_boundaries_certify() {
    for rational in [false, true] {
        let a = support_with_spans(-1., rational, 1., 0, true);
        let b = support_with_spans(1., rational, 1., 0, true);
        let joined = sew_sheets(&[&a, &b]).unwrap();
        assert_eq!(
            certify_sheet_injective(&joined).unwrap(),
            SheetInjectivity::Certified
        );
    }
}
