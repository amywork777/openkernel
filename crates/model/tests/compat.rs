//! Native behavior is an explicit Boolean policy, independent of file tolerance.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    block, copy_under, cylinder, intersect, mass_properties, subtract, unite, Body, BooleanMode,
    BooleanOp,
};
use openkernel_topo::{check, compare};

fn compat(a: &Body, b: &Body, op: BooleanOp) -> Body {
    let part = BooleanMode::ParasolidCompat
        .apply(a, b, op, &Default::default())
        .unwrap();
    assert!(check(&part).is_empty());
    part
}

fn pair(scale: f64, rotation: f64) -> (Body, Body) {
    let a = block(&Frame::world(), scale * 0.1, scale * 0.08, scale * 0.02).unwrap();
    let frame = Frame::new(
        scale * Vec3::new(0.0125, 0.008, 0.004),
        Vec3::Z,
        Vec3::new(rotation.cos(), rotation.sin(), 0.),
    )
    .unwrap();
    let b = block(&frame, scale * 0.075, scale * 0.064, scale * 0.024).unwrap();
    (a, b)
}

#[test]
fn corner_transition_follows_displacement_in_the_stock_frame() {
    assert_eq!(BooleanMode::default(), BooleanMode::Exact);
    for angle in [-5e-5, 5e-5] {
        let (a, b) = pair(1., angle);
        let exact = intersect(&a, &b).unwrap();
        assert_eq!(exact.faces().count(), 8);
        compare(
            &exact,
            &BooleanMode::Exact
                .apply(&a, &b, BooleanOp::Intersect, &Default::default())
                .unwrap(),
        )
        .unwrap();
        let native = compat(&a, &b, BooleanOp::Intersect);
        assert_eq!(native.faces().count(), 6);
        let m = mass_properties(&native).unwrap();
        assert!((m.volume / 0.0000768 - 1.).abs() < 1e-8);
        assert!((m.centre.x - 0.0125) * angle < 0.);
        assert_eq!(compat(&a, &b, BooleanOp::Unite).faces().count(), 11);
        let t =
            Transform::rotation(Vec3::new(0.04, 0.02, -0.07), Vec3::new(1., 2., 3.), 0.73).unwrap();
        let moved = compat(
            &copy_under(&b, &t),
            &copy_under(&a, &t),
            BooleanOp::Intersect,
        );
        assert_eq!(moved.faces().count(), 6);
        assert!((mass_properties(&moved).unwrap().volume / m.volume - 1.).abs() < 1e-10);
        let (a, b) = pair(10., angle);
        compare(
            &intersect(&a, &b).unwrap(),
            &compat(&a, &b, BooleanOp::Intersect),
        )
        .unwrap();
    }
}

#[test]
fn thin_exit_floor_is_distinct_from_radial_tangency() {
    let a = block(&Frame::world(), 0.1, 0.07, 0.015).unwrap();
    for gap in [2e-6, 12e-6] {
        let b = block(&Frame::at(Vec3::Z * gap), 0.04, 0.14, 0.03).unwrap();
        let count = |body: &Body| body.regions().filter(|&r| body.region(r).solid).count();
        assert_eq!(count(&subtract(&a, &b).unwrap()), 1);
        assert_eq!(
            count(&compat(&a, &b, BooleanOp::Subtract)),
            if gap < 1e-5 { 2 } else { 1 }
        );
        let jaw = cylinder(&Frame::at(Vec3::new(0.06 - gap, 0., -0.01)), 0.01, 0.04).unwrap();
        compare(
            &subtract(&a, &jaw).unwrap(),
            &compat(&a, &jaw, BooleanOp::Subtract),
        )
        .unwrap();
    }
}

#[test]
fn near_equal_coaxial_bore_keeps_the_drill_radius_under_the_post() {
    let blank = block(&Frame::world(), 0.1, 0.07, 0.015).unwrap();
    let post = cylinder(&Frame::at(Vec3::Z * 0.012), 0.01, 0.016).unwrap();
    let part = unite(&blank, &post).unwrap();
    let drill = cylinder(&Frame::at(-Vec3::Z * 0.01), 0.009999, 0.05).unwrap();
    assert_eq!(subtract(&part, &drill).unwrap().faces().count(), 9);
    let result = compat(&part, &drill, BooleanOp::Subtract);
    assert_eq!(result.faces().count(), 7);
    let expected = mass_properties(&subtract(&blank, &drill).unwrap()).unwrap();
    assert!((mass_properties(&result).unwrap().volume / expected.volume - 1.).abs() < 1e-10);
}

#[test]
fn an_annular_groove_can_break_through_the_floor() {
    let blank = cylinder(&Frame::world(), 0.05, 0.015).unwrap();
    let core = cylinder(&Frame::at(-Vec3::Z * 0.01), 0.023, 0.04).unwrap();
    for gap in [1e-6, 12e-6] {
        let cut = cylinder(&Frame::at(Vec3::Z * gap), 0.031, 0.015).unwrap();
        let groove = subtract(&cut, &core).unwrap();
        let part = compat(&blank, &groove, BooleanOp::Subtract);
        let count = part.regions().filter(|&r| part.region(r).solid).count();
        assert_eq!(count, if gap < 1e-5 { 2 } else { 1 });
    }
}
