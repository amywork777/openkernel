use openkernel_xt::{read_text, rewrite_text, XtError};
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
    assert!(matches!(read_text(&shifted), Err(XtError::Unsupported(_))));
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
    include_str!("corpus/block.x_t")
        .replace("12 1 62 ", "12 1 67 ")
        .replace("50 12 11 0 6 13 0 0 +", "50 12 11 0 6 13 0 107 +")
        .replace("50 17 16 0 11 0 16 0 +", "50 17 16 0 11 0 16 117 +")
        .replace("16 24 23 0 ?70 0 25 36", "16 24 23 0 1e-5 70 0 25 0")
        .replace("90 24 0 86 +", "90 24 36 86 +")
        .replace("70 24 0 0 -", "70 24 110 0 -")
        .replace("30 37 36 0 25 38 36", "30 37 36 0 25 38 111")
        .replace(
            "30 36 35 0 24 37 0 0 +0 0 0 0 1 0",
            concat!(
                "133 36 35 0 70 100 0 0 +100 0 0 0 0 3 0 0 1\n",
                " 137 100 63 0 1 110 36 106 +12 101 0 ?134 101 64 0 0 0 0 0 +102 0\n",
                " 136 102 1 2 2 2 1 FFF1 103 104 105 45 4 103 0 0 3 0\n",
                " 127 2 104 2 2 128 2 105 0 1 141 106 36 106 106 100 141 107 100 107 107 12\n",
                " 133 110 65 0 90 111 100 0 +111 0 3 0 0 0 0 0 1\n",
                " 137 111 66 0 1 37 110 116 +17 112 0 ?134 112 67 0 0 0 0 0 +113 0\n",
                " 136 113 1 2 3 2 1 FFT1 114 115 118 45 6 114 0 0 1 6 0 2\n",
                " 127 2 115 2 2 128 2 118 0 1 141 116 110 116 116 111 141 117 111 117 117 17"
            ),
        )
}

#[test]
fn each_tolerant_fin_has_its_own_trimmed_surface_curve() {
    let text = tolerant_box();
    let file = rewrite_text(&text).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    assert!(matches!(read_text(&file), Err(XtError::Unsupported(_))));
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
