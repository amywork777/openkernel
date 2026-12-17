use openkernel_geom::{Circle, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, Plane};
use openkernel_math::{Interval, Vec3};
use openkernel_model::*;
fn range(a: f64, b: f64) -> Interval {
    Interval::new(a, b)
}
fn horizontal(z: f64) -> Body {
    surface_sheet(
        &Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap().into(),
        range(-3., 3.),
        range(-3., 3.),
    )
    .unwrap()
}
fn vertical() -> Body {
    surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap().into(),
        range(-3., 3.),
        range(-2., 2.),
    )
    .unwrap()
}
fn area(body: &Body) -> f64 {
    mass_properties(body).unwrap().area
}
#[test]
fn native_arrangement_splits_curved_annular_trim_without_chords() {
    let base = horizontal(0.);
    let circle =
        |r| NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, r).unwrap()).unwrap();
    let skin = trim_sheet_wires(&base, &[vec![circle(2.)], vec![circle(0.5).reversed()]]).unwrap();
    let original = skin.clone();
    let result = imprint_sheet(&skin, &vertical()).unwrap();
    assert_eq!(result.faces().count(), 2);
    assert!((area(&result) - area(&skin)).abs() < 1e-8);
    assert_eq!(mass_properties(&result).unwrap().volume, 0.);
    assert!(openkernel_topo::check(&result).is_empty());
    openkernel_topo::compare(&skin, &original).unwrap();
}
fn bowl() -> Body {
    let d = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let z = [0.4, -0.4, 0.4];
    let p = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| Vec3::new(2. * i as f64 - 2., 2. * j as f64 - 2., z[i] + z[j]))
        })
        .collect();
    surface_sheet(
        &NurbsSurface::new(d.clone(), d, p, None).unwrap().into(),
        range(0., 1.),
        range(0., 1.),
    )
    .unwrap()
}
#[test]
fn closed_nonswept_intersection_preserves_both_sides_and_supports() {
    let skin = bowl();
    let result = imprint_sheet(&skin, &horizontal(0.2)).unwrap();
    assert_eq!(result.faces().count(), 2);
    assert!((area(&result) - area(&skin)).abs() < 1e-6);
    let original = skin
        .surface(skin.face(skin.faces().next().unwrap()).surface.unwrap())
        .def
        .clone();
    for f in result.faces() {
        assert_eq!(
            result.surface(result.face(f).surface.unwrap()).def,
            original
        );
    }
}
#[test]
fn three_sheet_arrangement_preserves_all_input_areas() {
    let a = horizontal(0.);
    let b = vertical();
    let c = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Y, Vec3::Z).unwrap().into(),
        range(-2., 2.),
        range(-3., 3.),
    )
    .unwrap();
    let result = arrange_sheets(&[&a, &b, &c]).unwrap();
    for (out, input) in result.iter().zip([&a, &b, &c]) {
        assert_eq!(out.faces().count(), 4);
        assert!((area(out) - area(input)).abs() < 1e-8);
    }
    assert!(arrange_sheets(&[]).is_err());
}

#[test]
fn curved_support_with_nonpolygonal_outer_trim_and_hole_is_partitioned() {
    let base = bowl();
    let circle = |r| {
        NurbsCurve::circle(&Circle::new(Vec3::new(0.5, 0.5, 0.), Vec3::Z, Vec3::X, r).unwrap())
            .unwrap()
    };
    let skin =
        trim_sheet_wires(&base, &[vec![circle(0.45)], vec![circle(0.1).reversed()]]).unwrap();
    let tool = horizontal(0.2);
    let result = imprint_sheet(&skin, &tool).unwrap();
    assert_eq!(result.faces().count(), 2);
    assert!((area(&result) - area(&skin)).abs() < 1e-6);
    let again = imprint_sheet(&result, &tool).unwrap();
    assert_eq!(again.census(), result.census());
    assert!((area(&again) - area(&skin)).abs() < 1e-6);
    let missed = imprint_sheet(&skin, &horizontal(5.)).unwrap();
    assert_eq!(missed.census(), skin.census());
}
