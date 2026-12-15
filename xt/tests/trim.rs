use openkernel_xt::{read_text, rewrite_text};

fn roundtrip(file: &str) -> openkernel_topo::Body {
    let body = read_text(file).unwrap().remove(0);
    let saved = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let restored = read_text(&saved).unwrap().remove(0);
    openkernel_topo::compare(&body, &restored).unwrap();
    restored
}
const WIRE: &str = include_str!("corpus/trimmed-wire.x_t");
#[test]
fn tolerant_start_with_trimmed_line() {
    let file = rewrite_text(WIRE).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    let body = read_text(&file).unwrap().remove(0);
    let saved = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    openkernel_topo::compare(&body, &read_text(&saved).unwrap()[0]).unwrap();
    // Both points fit the vertex tolerance, but the new explicit trim
    // cannot be reconstructed by projecting the vertex onto the line.
    let shifted = WIRE.replace("+12 0 0 0 2 0 0 0 2", "+12 1e-6 0 0 2 0 0 1e-6 2");
    rewrite_text(&shifted).unwrap();
    let body = roundtrip(&shifted);
    let e = body.edges().next().unwrap();
    let (openkernel_geom::Curve::Trimmed(c), _) = body.edge_curve(e).unwrap() else {
        panic!()
    };
    assert_eq!(c.interval().low, 1e-6);
}
#[test]
fn reject_bad_trim_parameters_owners_and_precision() {
    for (a, b) in [
        ("141 13 11 13 13", "141 13 11 13 12"),
        ("141 13 11", "141 13 12"),
        ("1e-6 0 29", "1e-4 0 29"),
        ("+0 0 0 1 0 0", "-0 0 0 1 0 0"),
        ("2 0 0 0 2", "2 0 0 0 3"),
        ("+12 0 0", "+11 0 0"),
    ] {
        let bad = WIRE.replace(a, b);
        assert_ne!(bad, WIRE);
        assert!(rewrite_text(&bad).is_err(), "{a}");
    }
}

// Edge 24 joins the bottom and left planes of the independent block.
// The lower fin has a polynomial UV line, the other a rational UV line.
fn tolerant_box() -> String {
    include_str!("corpus/tolerant-block.x_t").to_owned()
}

#[test]
fn each_tolerant_fin_has_its_own_trimmed_surface_curve() {
    let text = tolerant_box();
    let file = rewrite_text(&text).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    let body = roundtrip(&file);
    let edge = body
        .edges()
        .find(|&e| body.edge(e).tolerance.is_some())
        .unwrap();
    assert_eq!(body.edge(edge).tolerance, Some(1e-5));
    assert!(body.edge(edge).curve.is_none());
    let mut rational = Vec::new();
    for &f in &body.edge(edge).fins {
        let c = body.curve(body.fin(f).curve.unwrap());
        let Some(openkernel_geom::Curve::Trimmed(t)) = c.def.as_basic() else {
            panic!()
        };
        let openkernel_geom::Curve::Sp(sp) = t.basis() else {
            panic!()
        };
        rational.push(sp.uv_curve().is_rational());
    }
    rational.sort();
    assert_eq!(rational, [false, true]);
    for (from, to) in [
        ("70 24 110 0 -", "70 24 0 0 -"),
        ("+17 112", "+12 112"),
        ("24 36 86 +", "24 110 86 +"),
        ("1e-5 70", "-1e-5 70"),
        ("0 1 6 0 2", "0 1 6 0 3"),
        ("106 106 100", "106 106 111"),
        ("25 0 0 0 1", "25 36 0 0 1"),
    ] {
        let bad = text.replace(from, to);
        assert_ne!(text, bad);
        assert!(rewrite_text(&bad).is_err(), "{from}");
    }
}

#[test]
fn interior_gap_counts_even_with_coincident_trim_ends() {
    // Quadratic first fin reaches half its middle pole's normal displacement.
    // The rational second fin traverses the same segment at a different speed.
    let bowed = |v: &str| {
        tolerant_box()
            .replace("102 1 2 2 2 1 FFF", "102 2 3 2 2 1 FFF")
            .replace("45 4 103 0 0 3 0", &format!("45 6 103 0 0 1.5 {v} 3 0"))
            .replace("104 2 2 128", "104 3 3 128")
    };
    rewrite_text(&bowed("1.98e-5")).unwrap();
    assert!(rewrite_text(&bowed("2.02e-5")).is_err());
    // The peer can be wrong even when every sampled point of the first
    // trace lies on the other face. Here the UV line doubles back.
    let overlap = tolerant_box()
        .replace("102 1 2 2 2 1 FFF", "102 2 3 2 2 1 FFF")
        .replace("45 4 103 0 0 3 0", "45 6 103 0 0 6 0 3 0")
        .replace("104 2 2 128", "104 3 3 128");
    assert!(rewrite_text(&overlap).is_err());
}

#[test]
fn periodic_trim_crosses_the_spline_seam() {
    // Clockwise unit circle centred on X, with the seam at (1,1,0).
    // This half-circle goes from the left to the right via the top.
    let file = WIRE
        .replace("+12 0 0 0 2 0 0 0 2", "+12 0 0 0 2 0 0 3 5")
        .replace(
            "30 12 9 0 1 0 11 13 +0 0 0 1 0 0",
            concat!(
                "134 12 9 0 1 0 11 13 +14 0 136 14 2 9 4 5 1 TTT1 15 16 17\n",
                " 45 36 15 1 1 0 1 1.4142135623730951 .7071067811865476 0 .7071067811865476\n",
                " 2 0 0 1 1.4142135623730951 -.7071067811865476 0 .7071067811865476\n",
                " 1 -1 0 1 0 -.7071067811865476 0 .7071067811865476\n",
                " 0 0 0 1 0 .7071067811865476 0 .7071067811865476 1 1 0 1\n",
                " 127 5 16 3 2 2 2 3 128 5 17 0 1 2 3 4"
            ),
        );
    let out = rewrite_text(&file).unwrap();
    assert_eq!(rewrite_text(&out).unwrap(), out);
    let body = roundtrip(&file);
    let e = body.edges().next().unwrap();
    let interval = body.edge_interval(e).unwrap();
    assert_eq!((interval.start, interval.end), (3., 5.));
    // Clamping the second endpoint to t=4 would incorrectly accept this.
    let clamped = file
        .replace("0 9 2 0 0", "0 9 1 1 0")
        .replace("2 0 0 3 5", "1 1 0 3 5");
    assert!(rewrite_text(&clamped).is_err());
    let kink = file.replace(
        "0 .7071067811865476 0 .7071067811865476 1 1",
        "0 .25 0 .7071067811865476 1 1",
    );
    assert_ne!(kink, file);
    assert!(rewrite_text(&kink).is_err());
}

#[test]
fn a_parameter_curve_cannot_leave_a_bounded_patch_and_be_clamped_back() {
    // A bilinear patch with S(u,v)=(v,u,0) and 0<=u<=3, 0<=v<=2.
    let patch = tolerant_box().replace(
        "50 12 11 0 6 13 0 107 +0 0 0 0 0 -1 0 1 0",
        concat!(
            "124 12 11 0 6 13 0 107 +200 0\n",
            " 126 200 FF1 1 2 2 1 1 2 2 FFF3 3 201 202 203 204 205\n",
            " 45 12 201 0 0 0 2 0 0 0 3 0 2 3 0\n",
            " 127 2 202 2 2 127 2 203 2 2 128 2 204 0 3 128 2 205 0 2"
        ),
    );
    assert_ne!(patch, tolerant_box());
    rewrite_text(&patch).unwrap();
    let outside = patch.replace("45 4 103 0 0 3 0", "45 4 103 0 -1 3 -1");
    assert!(rewrite_text(&outside).is_err());
    let bowed = patch
        .replace("102 1 2 2 2 1 FFF", "102 2 3 2 2 1 FFF")
        .replace("45 4 103 0 0 3 0", "45 6 103 0 0 1.5 -1 3 0")
        .replace("104 2 2 128", "104 3 3 128");
    assert!(rewrite_text(&bowed).is_err());
}

#[test]
fn fin_validation_resolves_short_spans_of_the_support_itself() {
    // A C1 strip, S(u,v)=(v,u,h(u)). One quadratic basis function
    // peaks at 3/4 inside [1,1.01]. All ordinary UV probes miss it.
    for rational in [false, true] {
        let mut model = tolerant_box().replace(
            "50 12 11 0 6 13 0 107 +0 0 0 0 0 -1 0 1 0",
            concat!(
                "124 12 11 0 6 13 0 107 +200 0\n",
                " 126 200 FF2 1 7 2 1 1 6 2 FFF3 3 201 202 203 204 205\n",
                " 45 42 201 0 0 0 2 0 0 0 .495 0 2 .495 0 0 .995 0 2 .995 0\n",
                " 0 1.005 HEIGHT 2 1.005 HEIGHT 0 1.015 0 2 1.015 0\n",
                " 0 2.01 0 2 2.01 0 0 3 0 2 3 0\n",
                " 127 6 202 3 1 1 1 1 3 127 2 203 2 2\n",
                " 128 6 204 0 .99 1 1.01 1.02 3 128 2 205 0 2"
            ),
        );
        if rational {
            model = model
                .replace("102 1 2 2 2 1 FFF", "102 1 2 3 2 1 FFT")
                .replace("45 4 103 0 0 3 0", "45 6 103 0 0 1 9 0 3");
        }
        rewrite_text(&model.replace("HEIGHT", "1.32e-5")).unwrap();
        assert!(rewrite_text(&model.replace("HEIGHT", "1.34e-5")).is_err());
    }
}

fn three_sided_edge() -> String {
    // Add a triangular sheet in z=0, from the shared edge to (-4,0,0).
    // Fin 209 follows 90 and precedes 70. Both 209 and 70 are positive.
    tolerant_box()
        .replace("12 1 67 ", "12 1 79 ")
        .replace("1 0 1 1 5 12 36", "1 0 6 1 0 12 36")
        .replace("13 4 3 0 0 0 0 0 0 2", "13 4 3 0 0 0 200 0 0 2")
        .replace("23 5 17 +0 0 0 10 4", "23 5 17 +0 0 200 10 4")
        .replace("50 17 16 0 11 0", "50 17 16 0 11 202")
        .replace("16 35 34 0 ?92 34 0", "16 35 34 0 ?92 34 203")
        .replace("18 55 54 0 76 54 0", "18 55 54 0 76 54 205")
        .replace("29 63 62 0 55 0", "29 63 62 0 55 206")
        .replace("30 47 46 0 35 0", "30 47 46 0 35 207")
        .replace("48 70 24 110 0 -", "48 209 24 110 211 -")
        .replace("51 87 33 0 0 -", "51 87 33 0 209 -")
        .replace("70 94 0 1", concat!(
            "14 200 68 0 ?0 0 201 4 202 +0 0 0 11 4 15 201 69 0 209 200 0\n",
            " 50 202 70 0 200 0 17 222 +0 0 0 0 0 1 0 1 0\n",
            " 16 203 71 0 ?210 35 204 207 0 0 1 16 204 72 0 ?211 203 0 208 0 0 1\n",
            " 18 205 73 0 210 55 0 206 ?1 29 206 74 0 205 0 63 -4 0 0\n",
            " 30 207 75 0 203 208 47 0 +0 3 0 -.8 -.6 0 30 208 76 0 204 214 207 0 +-4 0 0 1 0 0\n",
            " 17 209 0 201 210 211 51 70 24 214 0 +17 210 0 201 211 209 205 212 203 0 0 +",
            "17 211 0 201 209 210 48 213 204 0 0 +17 212 0 0 0 0 51 210 203 0 0 -17 213 0 0 0 0 205 211 204 0 0 -",
            "133 214 77 0 209 215 208 0 +215 0 0 0 0 3 0 0 1\n",
            " 137 215 78 0 1 0 214 221 +202 216 0 ?134 216 79 0 0 0 0 0 +217 0\n",
            " 136 217 1 2 2 2 1 FFF1 218 219 220 45 4 218 0 0 3 0\n",
            " 127 2 219 2 2 128 2 220 0 1 141 221 214 221 221 215 141 222 215 222 222 202\n",
            " 70 94 0 1"
        ))
}

#[test]
fn every_pair_of_radial_fins_must_agree() {
    let sheet = three_sided_edge();
    let valid = rewrite_text(&sheet).unwrap();
    roundtrip(&valid);
    assert_eq!(rewrite_text(&valid).unwrap(), valid);
    assert!(rewrite_text(&sheet.replace("24 214 0 +", "24 0 0 +")).is_err());
    let displaced = sheet
        .replace("217 1 2 2 2 1 FFF", "217 2 3 2 2 1 FFF")
        .replace("45 4 218 0 0 3 0", "45 6 218 0 0 1.5 2.1e-5 3 0")
        .replace("219 2 2 128", "219 3 3 128");
    assert!(rewrite_text(&displaced).is_err());
    // Both non-reference traces are within 8e-6 of the first one.
    // Their midpoint offsets are perpendicular, so they miss each other
    // by more than the edge tolerance of 1e-5.
    let third = displaced.replace("2.1e-5", "1.6e-5");
    let second = |file: &str| {
        file.replace("113 1 2 3 2 1 FFT", "113 2 3 2 2 1 FFF")
            .replace("45 6 114 0 0 1 6 0 2", "45 6 114 0 0 1.5 1.6e-5 3 0")
            .replace("115 2 2 128", "115 3 3 128")
    };
    rewrite_text(&third).unwrap();
    rewrite_text(&second(&sheet)).unwrap();
    assert!(rewrite_text(&second(&third)).is_err());
}

#[test]
fn negative_trim_reverses_travel_on_a_positive_wrapper() {
    let reversed = WIRE
        .replace("+12 0 0 0 2 0 0 0 2", "+12 0 0 0 2 0 0 2 0")
        .replace("13 +0 0 0 1 0 0", "13 -2 0 0 -1 0 0");
    let body = roundtrip(&reversed);
    let e = body.edges().next().unwrap();
    let interval = body.edge_interval(e).unwrap();
    assert_eq!((interval.start, interval.end), (2., 0.));
    assert_eq!(
        body.edge_curve(e).unwrap().1,
        openkernel_topo::Sense::Negative
    );
}

#[test]
fn groups_on_explicit_fin_curves_remain_attached() {
    let file = tolerant_box()
        .replace("12 1 67 0", "12 1 68 120")
        .replace("133 36 35 0", "133 36 35 121")
        .replace(
            "70 94 0 1",
            "90 120 68 0 1 0 0 7 121 91 121 0 120 36 0 0 0 0 70 94 0 1",
        );
    let body = roundtrip(&file);
    assert_eq!(body.groups().count(), 1);
}

#[test]
fn negative_sp_basis_preserves_reversed_parameter_travel() {
    let file = tolerant_box()
        .replace("0 3 0 0 0 0 0 1\n", "0 3 0 0 0 0 1 0\n")
        .replace("116 +17", "116 -17")
        .replace("45 6 114 0 0 1 6 0 2", "45 6 114 6 0 2 0 0 1");
    let body = roundtrip(&file);
    let f = body
        .fins()
        .find(|&f| body.fin(f).curve.is_some() && !body.fin(f).sense.is_positive())
        .unwrap();
    let t = body.fin_interval(f).unwrap();
    assert_eq!((t.start, t.end), (1., 0.));
}

#[test]
fn a_trace_given_in_edge_order_is_reoriented_to_the_fin() {
    let file = tolerant_box()
        .replace("111 0 3 0 0 0 0 0 1", "111 0 0 0 0 3 0 0 1")
        .replace("45 6 114 0 0 1 6 0 2", "45 6 114 6 0 2 0 0 1");
    let body = roundtrip(&file);
    let f = body
        .fins()
        .find(|&f| body.fin(f).curve.is_some() && !body.fin(f).sense.is_positive())
        .unwrap();
    let t = body.fin_interval(f).unwrap();
    assert_eq!((t.start, t.end), (1., 0.));
}

#[test]
fn cutting_across_a_tolerant_edge_preserves_both_shortened_traces() {
    use openkernel_math::{Frame, Vec3};
    use openkernel_model::{block, boolean, mass_properties, BooleanOp::*};
    let blank = read_text(&tolerant_box()).unwrap().remove(0);
    for cut in [0.001, 1.5, 2.875] {
        let cutter = block(&Frame::at(Vec3::new(1., cut + 1.5, -1.)), 4., 3., 6.).unwrap();
        // The block has area 8 in a constant-y section, perimeter 12.
        // Cutting a blind pocket loses and gains one end cap of area 8.
        let overlap = 3. - cut;
        for (a, b, op, len, volume, area) in [
            (
                &blank,
                &cutter,
                Intersect,
                overlap,
                8. * overlap,
                16. + 12. * overlap,
            ),
            (
                &cutter,
                &blank,
                Intersect,
                overlap,
                8. * overlap,
                16. + 12. * overlap,
            ),
            (&blank, &cutter, Subtract, cut, 8. * cut, 16. + 12. * cut),
            (
                &cutter,
                &blank,
                Subtract,
                overlap,
                72. - 8. * overlap,
                108. + 12. * overlap,
            ),
            (
                &blank,
                &cutter,
                Unite,
                cut,
                72. + 8. * cut,
                108. + 12. * cut,
            ),
            (
                &cutter,
                &blank,
                Unite,
                cut,
                72. + 8. * cut,
                108. + 12. * cut,
            ),
        ] {
            let result =
                boolean(a, b, op, &Default::default()).unwrap_or_else(|e| panic!("{op:?}: {e}"));
            let saved = openkernel_xt::write_text(&[&result], &Default::default()).unwrap();
            let restored = read_text(&saved).unwrap().remove(0);
            openkernel_topo::compare(&result, &restored).unwrap();
            let m = mass_properties(&restored).unwrap();
            assert!((m.volume - volume).abs() < 1e-7, "{op:?} {}", m.volume);
            assert!((m.area - area).abs() < 1e-7, "{op:?} {}", m.area);
            let edge = restored
                .edges()
                .find(|&e| restored.edge(e).tolerance.is_some())
                .expect("lost tolerant edge");
            let [p, q] = restored
                .edge_ends(edge)
                .unwrap()
                .map(|v| restored.position(v));
            assert!((p.distance(q) - len).abs() < 1e-8);
            for &fin in &restored.edge(edge).fins {
                let t = restored.fin_interval(fin).unwrap();
                let c = restored.fin_curve(fin).unwrap().0;
                let from = if restored.fin(fin).sense.is_positive() {
                    p
                } else {
                    q
                };
                assert!(c.point(t.start).distance(from) < 1e-8);
                assert!((c.point(t.end).distance(from) - len).abs() < 1e-8);
            }
        }
    }
}

#[test]
fn group_on_an_sp_basis_retains_its_curve_handle_and_link() {
    let file = tolerant_box()
        .replace("12 1 67 0", "12 1 68 120")
        .replace("137 100 63 0", "137 100 63 121")
        .replace(
            "70 94 0 1",
            "90 120 68 0 1 0 0 7 121 91 121 0 120 100 0 0 0 0 70 94 0 1",
        );
    let body = roundtrip(&file);
    let c = body
        .curves()
        .find(|&c| body.curve(c).node_id.get() == 63)
        .unwrap();
    assert!(matches!(
        body.curve(c).def.as_basic(),
        Some(openkernel_geom::Curve::Sp(_))
    ));
    assert_eq!(body.groups().count(), 1);
}

#[test]
fn unused_sp_distance_is_not_the_edge_precision() {
    let input = tolerant_box().replace("101 0 ?134 101", "101 0 .1 134 101");
    let saved = rewrite_text(&input).unwrap();
    assert_ne!(saved, rewrite_text(&tolerant_box()).unwrap());
    let b = roundtrip(&saved);
    let e = b.edges().find(|&e| b.edge(e).tolerance.is_some()).unwrap();
    assert_eq!(b.edge(e).tolerance, Some(1e-5));
}

#[test]
fn oblique_sweeps_remap_both_polynomial_and_rational_fin_traces() {
    let file = tolerant_box()
        .replace("12 1 67 ", "12 1 69 ")
        .replace(
            "50 12 11 0 6 13 0 107 +0 0 0 0 0 -1 0 1 0",
            "67 12 11 0 6 13 0 107 +120 .6 -.8 0 ?141 122 12 122 122 120",
        )
        .replace(
            "50 17 16 0 11 0 16 117 +0 3 0 -1 0 0 0 -1 0",
            "67 17 16 0 11 0 16 117 +121 0 .8 .6 ?141 123 17 123 123 121",
        )
        .replace(
            "30 47 46 0 35 0 46 0 +0 0 4 0 1 0",
            concat!(
                "30 47 46 0 35 120 46 0 +0 0 4 0 1 0\n",
                " 30 120 68 0 1 121 47 122 +0 0 0 1 0 0\n",
                " 30 121 69 0 1 0 120 123 +0 3 0 0 0 1"
            ),
        )
        .replace("45 4 103 0 0 3 0", "45 4 103 0 0 2.25 -3.75")
        .replace("45 6 114 0 0 1 6 0 2", "45 6 114 0 0 1 4.5 -7.5 2");
    let canonical = rewrite_text(&file).unwrap();
    assert_eq!(canonical, rewrite_text(&canonical).unwrap());
    let body = roundtrip(&canonical);
    assert!(openkernel_topo::check(&body).is_empty());
    let edge = body
        .edges()
        .find(|&e| body.edge(e).tolerance.is_some())
        .unwrap();
    for &fin in &body.edge(edge).fins {
        let (curve, _) = body.fin_curve(fin).unwrap();
        for i in 0..=10 {
            let p = curve.point(i as f64 / 10.);
            assert!(p.x.abs() < 1e-12 && p.z.abs() < 1e-12 && p.y >= -1e-12 && p.y <= 3. + 1e-12);
        }
    }
    assert!(read_text(&file.replace("4.5 -7.5", "5.5 -7.5")).is_err());
}
