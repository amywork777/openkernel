use openkernel_xt::{read_text, rewrite_text, XtError};
const WIRE: &str = include_str!("corpus/trimmed-wire.x_t");
#[test]
fn tolerant_start_with_trimmed_line() {
    let file = rewrite_text(WIRE).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    assert!(matches!(read_text(&file), Err(XtError::Unsupported(_))));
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
