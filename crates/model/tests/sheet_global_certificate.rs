use openkernel_geom::{Circle, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
use std::f64::consts::PI;

fn ribbon(rail: &NurbsCurve, rise: Vec3) -> NurbsSurface {
    NurbsSurface::new(
        NurbsDirection {
            degree: rail.degree(),
            knots: rail.knots().clone(),
            count: rail.points().len(),
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        },
        rail.points().iter().flat_map(|&p| [p, p + rise]).collect(),
        rail.weights()
            .map(|w| w.iter().flat_map(|&w| [w, w]).collect()),
    )
    .unwrap()
}
#[test]
fn wide_rational_bends_have_a_global_continuous_certificate() {
    for scale in [0.1, 1., 10.] {
        let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2. * scale).unwrap();
        let arc = NurbsCurve::arc(&circle, -0.75 * PI, 0.75 * PI).unwrap();
        let surface = ribbon(&arc, Vec3::Z * scale);
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
            .unwrap()
            .then(&Transform::translation(Vec3::new(4., -3., 2.)));
        for surface in [surface.clone(), surface.transformed(&pose)] {
            let u = surface.u_domain();
            let skin = surface_sheet(&surface.into(), u, Interval::new(0., 1.)).unwrap();
            assert_eq!(
                certify_sheet_injective(&skin).unwrap(),
                SheetInjectivity::Certified
            );
        }
    }
}
#[test]
fn a_transverse_self_crossing_is_not_certified() {
    let crossed = NurbsCurve::new(
        3,
        KnotVector::bezier(3, 0., 1.).unwrap(),
        vec![
            Vec3::new(-1., 0., 0.),
            Vec3::new(2., 2., 0.),
            Vec3::new(-2., 2., 0.),
            Vec3::new(1., 0., 0.),
        ],
        None,
    )
    .unwrap();
    let rail = crossed;
    let surface = ribbon(&rail, Vec3::Z);
    let u = surface.u_domain();
    let skin = surface_sheet(&surface.into(), u, Interval::new(0., 1.)).unwrap();
    assert_eq!(
        certify_sheet_injective(&skin).unwrap(),
        SheetInjectivity::Unresolved
    );
}

#[test]
fn a_nonswept_rational_c_band_is_globally_injective() {
    let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.).unwrap();
    let rail = NurbsCurve::arc(&circle, -0.75 * PI, 0.75 * PI).unwrap();
    let s = NurbsSurface::new(
        NurbsDirection {
            degree: rail.degree(),
            knots: rail.knots().clone(),
            count: rail.points().len(),
        },
        NurbsDirection {
            degree: 2,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            count: 3,
        },
        rail.points()
            .iter()
            .flat_map(|&p| [p, p * 1.15 + Vec3::Z * 0.3, p * 1.2 + Vec3::Z])
            .collect(),
        rail.weights()
            .map(|w| w.iter().flat_map(|&w| [w, w, w]).collect()),
    )
    .unwrap();
    let u = s.u_domain();
    let skin = surface_sheet(&s.into(), u, Interval::new(0., 1.)).unwrap();
    assert_eq!(
        certify_sheet_injective(&skin).unwrap(),
        SheetInjectivity::Certified
    );
}

#[test]
fn nested_curved_supports_with_overlapping_hulls_are_proved_disjoint() {
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(17., -12., 24.)));
    let make = |radius, shift| {
        let c = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, radius).unwrap();
        let rail = NurbsCurve::arc(&c, -0.75 * PI, 0.75 * PI).unwrap();
        let surface =
            ribbon(&rail, Vec3::Z).transformed(&Transform::translation(shift).then(&pose));
        let u = surface.u_domain();
        surface_sheet(&surface.into(), u, Interval::new(0., 1.)).unwrap()
    };
    let a = make(2., Vec3::ZERO);
    let b = make(2.3, Vec3::ZERO);
    for (index, sheet) in [&a, &b].into_iter().enumerate() {
        assert_eq!(
            certify_sheet_injective(sheet).unwrap(),
            SheetInjectivity::Certified,
            "individual {index}"
        );
    }
    assert_eq!(
        certify_sheets_injective(&[&a, &b]).unwrap(),
        SheetInjectivity::Certified
    );
    let crossing = make(2., Vec3::X * 0.5);
    assert_eq!(
        certify_sheets_injective(&[&a, &crossing]).unwrap(),
        SheetInjectivity::Unresolved
    );
    assert_eq!(
        certify_sheets_injective(&[&a, &a]).unwrap(),
        SheetInjectivity::Unresolved
    );
}
