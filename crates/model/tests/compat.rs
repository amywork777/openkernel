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
    // The bore stays at the drill radius. On the upper cap the
    // annulus is absent, contributing its area times h/6 to the
    // volume difference by divergence about the mid-plane.
    let annulus = std::f64::consts::PI * (0.01_f64.powi(2) - 0.009999_f64.powi(2));
    let mass = mass_properties(&result).unwrap();
    assert!((mass.volume - expected.volume + annulus * 0.015 / 6.).abs() < 1e-15);
    assert!((mass.area - expected.area + annulus).abs() < 1e-14);
    let rim = result
        .edges()
        .find(|&e| result.edge(e).tolerance.is_some())
        .unwrap();
    let radii = result
        .edge(rim)
        .fins
        .iter()
        .map(|&f| {
            let (openkernel_geom::Curve::Circle(c), _) = result.fin_curve(f).unwrap() else {
                panic!("circle")
            };
            c.radius
        })
        .collect::<Vec<_>>();
    assert!((radii[0] - 0.009999).abs() < 1e-12 && (radii[1] - 0.01).abs() < 1e-12);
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
            // Only the two wall contacts have vanished. Their flux
            // is a third of the difference from filling the whole step.
            assert!((delta - 2. * 0.002 * 0.054 * gap / 3.).abs() < 1e-15);
            assert_eq!(
                part.edges()
                    .filter(|&e| part.edge(e).tolerance.is_some())
                    .count(),
                4
            );
            let mut joints = [0, 0];
            for v in part
                .vertices()
                .filter(|&v| part.vertex(v).tolerance.is_some())
            {
                let p = t.inverse().point(part.position(v));
                let j = usize::from(p.x > 0.);
                let drop = gap * [0.5, 0.75][j];
                assert!((p.z - (0.02 - drop)).abs() < 1e-12);
                joints[j] += 1;
            }
            assert_eq!(joints, [4, 4]);
            // The underlying top planes stay at the requested height.
            let z = t.vector(Vec3::Z);
            let tops=part.faces().filter(|&f| {
                let surface=part.surface(part.face(f).surface.unwrap()).def.as_basic().unwrap();
                matches!(surface,openkernel_geom::Surface::Plane(p)
                    if p.normal.cross(z).norm()<1e-10 && (t.inverse().point(p.point).z-(0.02-gap)).abs()<1e-12)
            }).count();
            assert_eq!(tops, 2);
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

#[test]
fn through_cut_preserves_two_rims_after_a_later_cut() {
    use openkernel_geom::Curve;
    use openkernel_model::Probe;
    let blank = cylinder(&Frame::world(), 0.05, 0.015).unwrap();
    let core = cylinder(&Frame::at(-Vec3::Z * 0.01), 0.023, 0.04).unwrap();
    let gap = 3e-6;
    let outer = cylinder(&Frame::at(Vec3::Z * gap), 0.031, 0.015).unwrap();
    let annulus = subtract(&outer, &core).unwrap();
    let grooved = compat(&blank, &annulus, BooleanOp::Subtract);
    let drill = cylinder(&Frame::at(-Vec3::Z * 0.01), 0.006, 0.04).unwrap();
    let part = compat(&grooved, &drill, BooleanOp::Subtract);
    let probe = Probe::new(&part).unwrap();
    let mut n = 0;
    for edge in part.edges().filter(|&e| part.edge(e).tolerance.is_some()) {
        let mut zs = vec![];
        for &fin in &part.edge(edge).fins {
            let (Curve::Circle(c), _) = part.fin_curve(fin).unwrap() else {
                panic!("expected circular trim")
            };
            assert!(probe.nearest(c.point(0.72)).distance < 1e-12);
            zs.push(c.centre.z);
        }
        assert!(((zs[0] - zs[1]).abs() - gap).abs() < 1e-12);
        n += 1;
    }
    assert_eq!(n, 4);
}

#[test]
fn tilted_pad_keeps_free_corner_and_mass_under_rotation() {
    let (a, b) = pair(1., -5e-5);
    let joined = compat(&a, &b, BooleanOp::Unite);
    assert_eq!(
        joined
            .edges()
            .filter(|&e| joined.edge(e).tolerance.is_some())
            .count(),
        2
    );
    for v in b.vertices().filter(|&v| b.position(v).z > 0.02) {
        assert!(joined
            .vertices()
            .any(|u| joined.position(u).distance(b.position(v)) < 1e-12));
    }
    let t = Transform::rotation(Vec3::new(0.1, -0.2, 0.3), Vec3::new(2., 1., -3.), 0.7).unwrap();
    let m = mass_properties(&joined).unwrap();
    let moved = mass_properties(&copy_under(&joined, &t)).unwrap();
    assert!(moved.centre.distance(t.point(m.centre)) < 1e-12);
    assert!((m.volume / moved.volume - 1.).abs() < 1e-12);
    assert!((m.area / moved.area - 1.).abs() < 1e-12);
}

#[test]
fn a_tolerant_vertex_between_two_traces_is_itself_on_the_boundary() {
    for angle in [-4e-5, 4e-5] {
        let (a, b) = pair(1., angle);
        let joined = compat(&a, &b, BooleanOp::Unite);
        let probe = openkernel_model::Probe::new(&joined).unwrap();
        let mut count = 0;
        for v in joined
            .vertices()
            .filter(|&v| joined.vertex(v).tolerance.is_some())
        {
            let p = joined.position(v);
            assert!(probe.nearest(p).distance < 1e-14);
            count += 1;
        }
        assert!(count > 0);
    }
}

#[test]
fn annular_floors_depend_on_radius_and_absolute_clearance() {
    let t = Transform::rotation(Vec3::new(0.08, 0.01, -0.04), Vec3::new(3., 2., 1.), 0.72).unwrap();
    let blank = cylinder(&Frame::world(), 0.05, 0.015).unwrap();
    for (radius, gap, split) in [
        (0.015, 7e-6, true),
        (0.015, 8e-6, false),
        (0.023, 9e-6, true),
        (0.023, 9.9e-6, false),
    ] {
        let core = cylinder(&Frame::at(-Vec3::Z * 0.01), radius, 0.04).unwrap();
        let outer = cylinder(&Frame::at(Vec3::Z * gap), radius + 0.006, 0.015).unwrap();
        let ring = subtract(&outer, &core).unwrap();
        let (a, b) = (copy_under(&blank, &t), copy_under(&ring, &t));
        let cut = compat(&a, &b, BooleanOp::Subtract);
        assert_eq!(
            cut.regions().filter(|&r| cut.region(r).solid).count(),
            1 + usize::from(split)
        );
        if !split {
            compare(&cut, &subtract(&a, &b).unwrap()).unwrap();
        }
    }
}

#[test]
fn nested_intersection_retains_the_trim_lines_and_shared_vertices() {
    for angle in [-3.2e-5, 4.7e-5] {
        let (a, b) = pair(1., angle);
        let cut = compat(&a, &b, BooleanOp::Intersect);
        let p = Vec3::new(0.05, 0.04, 0.004);
        let q = b
            .vertices()
            .map(|v| b.position(v))
            .min_by(|u, v| u.distance(p).total_cmp(&v.distance(p)))
            .unwrap();
        assert_eq!(
            cut.vertices()
                .filter(|&v| cut.vertex(v).tolerance.is_some())
                .count(),
            3
        );
        let probe = openkernel_model::Probe::new(&cut).unwrap();
        assert!(probe.nearest(p.lerp(q, 0.5)).distance < 1e-13);
        assert!(probe.nearest(Vec3::new(0.05, 0.04, 0.012)).distance < 1e-13);
        assert!(openkernel_model::tessellate(
            &cut,
            &openkernel_model::FacetOptions::new(1e-5, 0.15)
        )
        .unwrap()
        .is_closed());
    }
}

#[test]
fn ordered_slots_keep_the_entry_and_exit_contacts() {
    let stock = block(&Frame::world(), 0.08, 0.06, 0.01).unwrap();
    let gap = 2.5e-6;
    let pitch = 0.008 + gap;
    for sign in [1., -1.] {
        let cut = BooleanMode::ParasolidCompat
            .apply_many(
                &stock,
                &[slot(-pitch * sign), slot(0.), slot(pitch * sign)],
                BooleanOp::Subtract,
                &Default::default(),
            )
            .unwrap();
        let mut n = 0;
        for v in cut
            .vertices()
            .filter(|&v| cut.vertex(v).tolerance.is_some())
        {
            let p = cut.position(v);
            let mid = p.y.signum() * pitch / 2.;
            let dz = if p.z > 0.005 { sign * gap / 4. } else { 0. };
            assert!((p.y - mid - dz).abs() < 1e-12);
            n += 1;
        }
        assert_eq!(n, 8);
        assert!(check(&cut).is_empty());
    }
}

#[test]
fn tolerant_rings_are_rigid_motion_invariant_with_or_without_vertices() {
    let t =
        Transform::rotation(Vec3::new(-0.08, 0.05, 0.09), Vec3::new(1., -2., 3.), 0.82).unwrap();
    for plate in [false, true] {
        let stock = if plate {
            block(&Frame::world(), 0.11, 0.09, 0.02).unwrap()
        } else {
            cylinder(&Frame::world(), 0.05, 0.02).unwrap()
        };
        let tool = cylinder(&Frame::at(Vec3::Z * 3e-6), 0.013, 0.02).unwrap();
        let part = compat(&stock, &tool, BooleanOp::Subtract);
        let before = mass_properties(&part).unwrap();
        for mode in [BooleanMode::Exact, BooleanMode::ParasolidCompat] {
            let reading = mode.measure(&part).unwrap();
            let moved = mode.measure(&copy_under(&part, &t)).unwrap();
            assert_eq!(
                reading.estimated_spans,
                usize::from(mode == BooleanMode::ParasolidCompat)
            );
            assert_eq!(reading.estimated_spans, moved.estimated_spans);
            if mode == BooleanMode::Exact {
                assert_eq!(
                    (reading.volume, reading.area, reading.centre),
                    (before.volume, before.area, before.centre)
                );
            }
            assert!(moved.centre.distance(t.point(reading.centre)) < 1e-12);
            assert!((reading.volume / moved.volume - 1.).abs() < 1e-11);
            assert!((reading.area / moved.area - 1.).abs() < 1e-11);
        }
        assert_eq!(before, mass_properties(&part).unwrap());
        assert_eq!(
            BooleanMode::ParasolidCompat
                .measure(&stock)
                .unwrap()
                .estimated_spans,
            0
        );
    }
}

#[test]
fn a_thin_post_drills_cleanly_without_building_a_sliver_cutter() {
    let blank = block(&Frame::world(), 0.1, 0.07, 0.015).unwrap();
    let post = cylinder(&Frame::at(Vec3::Z * 0.012), 0.01, 0.016).unwrap();
    let raised = unite(&blank, &post).unwrap();
    for (gap, faces) in [(2e-8, 7), (2e-6, 7), (9e-6, 9)] {
        let drill = cylinder(&Frame::at(-Vec3::Z * 0.01), 0.01 - gap, 0.05).unwrap();
        let part = compat(&raised, &drill, BooleanOp::Subtract);
        assert_eq!(part.faces().count(), faces);
        assert_eq!(
            BooleanMode::ParasolidCompat
                .measure(&part)
                .unwrap()
                .estimated_spans,
            usize::from(faces == 7)
        );
    }
}

#[test]
fn a_pair_of_inclined_caps_has_a_frame_independent_reading() {
    let t = Transform::rotation(Vec3::new(0.03, -0.12, 0.05), Vec3::new(2., 1., -3.), 1.2).unwrap();
    let tilt = Vec3::new(0.8, 0.6, 0.);
    let cut = |stock: &Body, z, slope, side| {
        let frame = Frame::from_z(Vec3::Z * z, (Vec3::Z - tilt * slope) * side).unwrap();
        subtract(stock, &block(&frame, 0.5, 0.5, 0.5).unwrap()).unwrap()
    };
    for bore in [None, Some(0.), Some(0.002)] {
        let mut stock = cylinder(&Frame::world(), 0.04, 0.15).unwrap();
        if let Some(x) = bore {
            let tool = cylinder(&Frame::at(Vec3::new(x, 0., -0.05)), 0.02, 0.25).unwrap();
            stock = subtract(&stock, &tool).unwrap();
        }
        let lower = cut(&stock, 0.055, 0.45, -1.);
        for slope in [0.45, 0.7] {
            let part = cut(&lower, 0.069, slope, 1.);
            let mode = BooleanMode::ParasolidCompat;
            let m = mode.measure(&part).unwrap();
            let raw = BooleanMode::Exact.measure(&part).unwrap();
            let moved = mode.measure(&copy_under(&part, &t)).unwrap();
            if slope == 0.45 || bore.is_some_and(|x| x != 0.) {
                assert_eq!(m, raw);
            } else {
                assert_eq!(m.estimated_spans, 1 + usize::from(bore.is_some()));
                assert!(m.volume < raw.volume);
                assert!((m.centre - raw.centre).dot(tilt) < -1e-7);
                assert!((m.centre - raw.centre).dot(tilt.cross(Vec3::Z)).abs() < 1e-14);
                assert_eq!(raw.volume, mass_properties(&part).unwrap().volume);
            }
            assert_eq!(m.estimated_spans, moved.estimated_spans);
            assert!(moved.centre.distance(t.point(m.centre)) < 1e-12);
            assert!((m.volume / moved.volume - 1.).abs() < 1e-11);
            assert!((m.area / moved.area - 1.).abs() < 1e-11);
        }
    }
}
