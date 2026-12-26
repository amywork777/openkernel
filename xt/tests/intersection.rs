use openkernel_xt::rewrite_text;

fn block() -> String {
    include_str!("corpus/block.x_t")
        .replace("50 12 11 0 6 13 0 0 +", "50 12 11 0 6 13 0 103 +")
        .replace("50 17 16 0 11 0 16 0 +", "50 17 16 0 11 0 16 104 +")
        .replace(
            "30 36 35 0 24 37 0 0 +0 0 0 0 1 0",
            concat!(
                "38 36 35 0 24 37 0 0 +12 17 100 101 102\n",
                " 40 2 100 0 1 2 ????0 0 0 0 3 0 41 1 101 L0 0 0 41 1 102 L0 3 0\n",
                " 141 103 36 103 103 12 141 104 36 104 104 17"
            ),
        )
}

#[test]
fn open_chart_and_arbitrary_limits() {
    let file = rewrite_text(&block()).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    for (a, b) in [
        ("+12 17 100", "+12 12 100"),
        ("104 104 17", "104 104 12"),
        ("0 1 2 ????", "0 1 3 ????"),
        ("0 1 2 ????", "0 0 2 ????"),
        ("L0 3 0", "L0 2 0"),
        ("101 L0", "101 H0"),
        ("????0 0 0 0 3 0", "????0 0 0 1 3 0"),
    ] {
        let bad = block().replace(a, b);
        assert_ne!(bad, block());
        assert!(rewrite_text(&bad).is_err(), "{a}");
    }
}

#[test]
fn sensed_normals_preserve_the_edge_direction() {
    use openkernel_topo::compare;
    use openkernel_xt::{read_text, write_text};
    let reversed = block()
        .replace("0 103 +", "0 103 -")
        .replace("5 12 +", "5 12 -")
        .replace("+12 17 100", "+17 12 100");
    for file in [block(), reversed.clone()] {
        let body = read_text(&file).unwrap().remove(0);
        let out = write_text(&[&body], &Default::default()).unwrap();
        compare(&body, &read_text(&out).unwrap()[0]).unwrap();
    }
    assert!(read_text(&reversed.replace("+17 12 100", "+12 17 100")).is_err());
    let shifted = block().replace("100 0 1 2", "100 2 5 2");
    rewrite_text(&shifted).unwrap();
    let b = read_text(&shifted).unwrap().remove(0);
    let saved = write_text(&[&b], &Default::default()).unwrap();
    let copy = read_text(&saved).unwrap().remove(0);
    let c = copy
        .curves()
        .find_map(|id| match copy.curve(id).def.as_basic()? {
            openkernel_geom::Curve::Intersection(c) => Some(c),
            _ => None,
        })
        .unwrap();
    assert_eq!(c.base_scale(), 5.);
    assert_eq!(c.chart()[0].t, 2.);
    assert_eq!(c.chart()[1].t, 17.);
}

#[test]
fn trim_on_a_scaled_intersection_respects_the_chart_domain() {
    let input = block()
        .replace("12 1 62 ", "12 1 63 ")
        .replace("100 0 1 2", "100 2 5 2")
        .replace("?70 0 25 36", "?70 0 25 105")
        .replace(
            "38 36 35 0 24 37 0 0",
            concat!(
                "133 105 63 0 24 36 0 0 +36 0 0 0 0 3 0 2 17\n",
                " 141 106 105 106 106 36 38 36 35 0 1 37 105 106"
            ),
        )
        .replace("5 12 36 56", "5 12 105 56");
    let out = rewrite_text(&input).unwrap();
    assert_eq!(rewrite_text(&out).unwrap(), out);
    assert!(rewrite_text(&input.replace("0 2 17\n", "0 2 16\n")).is_err());
}

// The first and last chart points locate a single branch near each
// singularity. The two singular points themselves are outside the chart.
fn singular_wire() -> String {
    include_str!("corpus/trimmed-wire.x_t")
        .replace("12 1 9 ", "12 1 10 ")
        .replace("2 1 3 0 11 9", "2 1 3 20 11 9")
        .replace("8 9 1e-5 1", "8 9 ?1")
        .replace("0 1e-6 0 29", "0 -1 0 29")
        .replace("9 2 0 0\n", "9 0 1 0\n")
        .replace(
            "133 11 8 0 4 12 0 0 +12 0 0 0 2 0 0 0 2",
            concat!(
                "38 11 8 0 4 0 0 0 +20 21 22 23 24\n",
                " 51 20 9 0 1 21 0 25 +0 0 0 1 0 0 1 0 0 1\n",
                " 51 21 10 0 1 0 20 26 +0 0 0 0 0 1 1 1 0 0\n",
                " 40 5 22 0 1 5 ????0.28 -0.96 0.28 0.8 -0.6 0.8 1 0 1\n",
                " 0.8 0.6 0.8 0.28 0.96 0.28"
            ),
        )
        .replace(
            "30 12 9 0 1 0 11 13 +0 0 0 1 0 0",
            concat!(
                "41 2 23 T0 -1 0 0.28 -0.96 0.28\n",
                " 41 2 24 T0 1 0 0.28 0.96 0.28"
            ),
        )
        .replace(
            "141 13 11 13 13 12",
            "141 25 11 25 25 20 141 26 11 26 26 21",
        )
}
#[test]
fn terminator_hint_selects_the_branch() {
    let text = singular_wire();
    let file = rewrite_text(&text).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    // The curve runs from one point where the two rods touch to the other,
    // with the parameters its chart gives between them.
    let body = openkernel_xt::read_text(&text).unwrap().remove(0);
    let curve = body
        .curves()
        .find_map(|id| match body.curve(id).def.as_basic()? {
            openkernel_geom::Curve::Intersection(c) => Some(c.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(curve.ends_where_surfaces_touch(), [true; 2]);
    let chart = curve.chart();
    assert_eq!(chart.len(), 7);
    assert!(chart[1].t.abs() < 1e-15 && (chart[1].scale - 1.0).abs() < 1e-15);
    for i in 0..=64 {
        // One of the two ellipses in which equal rods cross.
        let p = curve.point(curve.domain().at(f64::from(i) / 64.0));
        assert!((p.x * p.x + p.y * p.y - 1.0).abs() < 1e-12 && (p.x - p.z).abs() < 1e-9);
    }
    let again = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    openkernel_topo::compare(&body, &openkernel_xt::read_text(&again).unwrap()[0]).unwrap();
    for (from, to) in [
        ("T0 -1 0 0.28", "T0 -1 0 -0.28"),
        ("T0 1 0 0.28", "T1 0 1 0.28"),
        ("0.8 0.6 0.8", "0 1 0"),
        ("0.8 0.6 0.8", "-0.8 0.6 0.8"),
    ] {
        let bad = text.replace(from, to);
        assert_ne!(text, bad);
        assert!(rewrite_text(&bad).is_err(), "{from} -> {to}");
    }
}

#[test]
fn duplicate_planes_use_the_surface_incident_to_the_intersection_edge() {
    use openkernel_topo::{compare, Sense};
    use openkernel_xt::{read_text, write_text};
    let mut b = read_text(&block()).unwrap().remove(0);
    let originals: Vec<_> = b.surfaces().map(|s| b.surface(s).def.clone()).collect();
    for surface in originals {
        b.add_surface(surface, Sense::Negative);
    }
    let xt = write_text(&[&b], &Default::default()).unwrap();
    compare(&b, &read_text(&xt).unwrap()[0]).unwrap();
}

#[test]
fn intersection_chart_on_swept_plane_checks_position_and_sense() {
    use openkernel_xt::{read_text, write_text};
    // A line on the bottom face along +X swept along -Y gives -Z.
    let file = block()
        .replace(
            "50 12 11 0 6 13 0 103 +0 0 0 0 0 -1 0 1 0",
            "67 12 11 0 6 13 0 103 +40 0 -1 0 ?141 105 12 105 105 40",
        )
        .replace("30 40 39 0 28 41 39 0 +", "30 40 39 0 28 41 39 105 +");
    for input in [&file, &file.replace("+40 0 -1 0", "-40 0 1 0")] {
        let rewritten = rewrite_text(input).unwrap();
        let b = read_text(&rewritten).unwrap().remove(0);
        let out = write_text(&[&b], &Default::default()).unwrap();
        openkernel_topo::compare(&b, &read_text(&out).unwrap()[0]).unwrap();
    }
    assert!(read_text(&file.replace("+40 0 -1 0", "-40 0 -1 0")).is_err());
    assert!(read_text(&file.replace("+40 0 -1 0", "+40 0 -.8 .6")).is_err());
}

/// A rod with a groove cut by a ring that touches it at one point: the groove
/// closes there, and both its rims pass through the point.
#[test]
fn a_solid_pinched_where_surfaces_touch_comes_back_as_it_was() {
    use openkernel_math::{Frame, Transform, Vec3};
    use openkernel_model::{copy_under, cylinder, mass_properties, subtract, torus};
    use openkernel_xt::{read_text, write_text};
    let rod = cylinder(&Frame::world(), 36.0, 46.0).unwrap();
    let ring = torus(&Frame::at(Vec3::new(46.0, 0.0, 23.0)), 12.5, 2.5).unwrap();
    let cut = subtract(&rod, &ring).unwrap();
    // Turned many ways, so that a value that is only nearly kept shows.
    let turned = (1..=12).map(|i| {
        let axis = Vec3::new(1.0, 2.0, -0.5);
        let turn = Transform::rotation(Vec3::new(3.0, -8.0, 5.0), axis, 0.45 * f64::from(i));
        copy_under(&cut, &turn.unwrap())
    });
    for body in turned.chain([cut.clone()]) {
        let file = write_text(&[&body], &Default::default()).unwrap();
        assert_eq!(rewrite_text(&file).unwrap(), file);
        let back = read_text(&file).unwrap().remove(0);
        openkernel_topo::compare(&body, &back).unwrap();
        assert_eq!(back.kind(), openkernel_topo::BodyKind::General);
        let volume = |b| mass_properties(b).unwrap().volume;
        assert!((volume(&back) - volume(&body)).abs() < 1e-9 * volume(&body));
        assert_eq!(write_text(&[&back], &Default::default()).unwrap(), file);
    }
}
