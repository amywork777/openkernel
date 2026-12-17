mod sheet_checks;
use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
#[test]
fn nonswept_layer_boolean_exchange() {
    let d = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let points = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| Vec3::new(i as f64, j as f64, 0.02 * (i * i * j * j) as f64))
        })
        .collect();
    let a = surface_sheet(
        &NurbsSurface::new(d.clone(), d, points, None)
            .unwrap()
            .into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    let b = copy_under(&a, &Transform::translation(Vec3::new(0.6, 0.5, 0.02)));
    let (a, b) = (
        thicken_sheet(&a, 0.3).unwrap(),
        thicken_sheet(&b, 0.3).unwrap(),
    );
    for body in [
        unite(&a, &b).unwrap(),
        intersect(&a, &b).unwrap(),
        subtract(&a, &b).unwrap(),
    ] {
        sheet_checks::exchange(&body);
    }
}
