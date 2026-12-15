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

fn slot(y: f64) -> Body {
    use openkernel_model::{
        extrude, Profile,
        ProfileSide::{Arc, Line},
    };
    let (a, r) = (0.012, 0.004);
    let p = |x, v| Vec3::new(x, y + v, -0.01);
    let start = p(-a, -r);
    let outline = Profile::new(
        start,
        Vec3::Z,
        &[
            Line { to: p(a, -r) },
            Arc {
                to: p(a, r),
                centre: p(a, 0.),
                anticlockwise: true,
            },
            Line { to: p(-a, r) },
            Arc {
                to: start,
                centre: p(-a, 0.),
                anticlockwise: true,
            },
        ],
    )
    .unwrap();
    extrude(&outline, Vec3::Z * 0.03).unwrap()
}

#[test]
fn suppress_only_thin_webs_in_an_aligned_through_pattern() {
    use openkernel_model::{tessellate, BooleanOptions, FacetOptions};
    let t = Transform::rotation(Vec3::new(0.1, -0.2, 0.3), Vec3::new(2., 1., -3.), 0.7).unwrap();
    let stock = copy_under(&block(&Frame::world(), 0.08, 0.06, 0.01).unwrap(), &t);
    for (gap, shift, count) in [(7.49e-6, 0., 14), (7.51e-6, 0., 18), (2e-6, 1e-6, 18)] {
        let pitch = 0.008 + gap;
        let tools = [pitch, -pitch, shift].map(|y| copy_under(&slot(y), &t));
        let cut = |mode: BooleanMode, opt: &BooleanOptions| {
            mode.apply_many(&stock, &tools, BooleanOp::Subtract, opt)
                .unwrap()
        };
        let exact = cut(BooleanMode::Exact, &Default::default());
        let merged = cut(BooleanMode::ParasolidCompat, &Default::default());
        assert_eq!(exact.faces().count(), 18);
        assert_eq!(merged.faces().count(), count);
        assert!(check(&merged).is_empty());
        assert!(tessellate(&merged, &FacetOptions::new(1e-5, 0.1))
            .unwrap()
            .is_closed());
        if count == 14 {
            assert!(
                mass_properties(&merged).unwrap().volume < mass_properties(&exact).unwrap().volume
            );
            let opt = BooleanOptions {
                tolerance: 2e-8,
                ..Default::default()
            };
            assert_eq!(cut(BooleanMode::ParasolidCompat, &opt).faces().count(), 18);
        } else {
            compare(&exact, &merged).unwrap()
        }
    }
}

#[test]
fn rib_imprints_require_two_buried_ends_and_a_near_flush_step() {
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(3., 1., -2.), 0.91).unwrap();
    let stock = block(&Frame::world(), 0.09, 0.06, 0.02).unwrap();
    let cavity = block(&Frame::at(Vec3::Z * 0.003), 0.084, 0.054, 0.02).unwrap();
    let tray = copy_under(&subtract(&stock, &cavity).unwrap(), &t);
    for (gap, length, count) in [(9.9e-6, 0.057, 23), (10.1e-6, 0.057, 19), (5e-6, 0.050, 21)] {
        let mut part = tray.clone();
        let mut exact = tray.clone();
        for x in [-0.02, 0.02] {
            let tool = block(
                &Frame::at(Vec3::new(x, 0., 0.002)),
                0.002,
                length,
                0.018 - gap,
            )
            .unwrap();
            let tool = copy_under(&tool, &t);
            part = compat(&part, &tool, BooleanOp::Unite);
            exact = unite(&exact, &tool).unwrap();
        }
        assert_eq!(part.faces().count(), count);
        if count != 23 {
            compare(&exact, &part).unwrap()
        } else {
            assert_eq!(exact.faces().count(), 19);
            let delta =
                mass_properties(&part).unwrap().volume - mass_properties(&exact).unwrap().volume;
            assert!((delta - 2. * 0.002 * 0.054 * gap).abs() < 1e-15);
        }
    }
}

#[test]
fn arbitrary_length_slot_rows_retain_the_original_end_arc_lengths() {
    let stock = block(&Frame::world(), 0.08, 0.09, 0.01).unwrap();
    for n in [2, 4, 5, 6] {
        let mut tools = vec![];
        for i in 0..n {
            tools.push(slot((i as f64 - (n - 1) as f64 / 2.) * 0.008004));
        }
        let part = BooleanMode::ParasolidCompat
            .apply_many(&stock, &tools, BooleanOp::Subtract, &Default::default())
            .unwrap();
        assert_eq!(part.faces().count(), 8 + 2 * n);
        let mut count = 0;
        for edge in part.edges() {
            if let Some((openkernel_geom::Curve::Circle(c), _)) = part.edge_curve(edge) {
                let range = part.edge_interval(edge).unwrap();
                let length = c.radius * (range.end - range.start).abs();
                assert!((length - std::f64::consts::PI * 0.004).abs() < 1e-12);
                count += 1;
            }
        }
        assert_eq!(count, 4 * n);
    }
}
