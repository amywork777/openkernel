//! A unit rolling ball travels up Z at (1,1). One plane's stored
//! normal is reversed, so the *signed* offsets differ.
use openkernel_xt::{read_text, rewrite_text, XtError};
fn construction() -> String {
    include_str!("corpus/sphere.x_t")
        .replace("12 1 6 0 9 0", "12 1 12 0 9 20")
        .replace("6 8 0 0 2 0 0", "6 8 13 0 2 0 0")
        .replace("53 8 6 0 7 0 0 0 +", "53 8 6 0 7 11 0 0 +")
        .replace(
            "70 9 0 1",
            concat!(
                "50 11 7 0 1 12 8 15 +0 0 0 1 0 0 0 1 0\n",
                " 50 12 8 0 1 14 11 16 -0 0 0 0 1 0 0 0 1\n",
                " 30 13 9 0 1 0 0 17 +1 1 0 0 0 1\n",
                " 56 14 10 0 1 0 12 18 +R11 12 13 1 -1 1 1 0 0 0 0\n",
                " 141 15 14 15 15 11 141 16 14 16 16 12 141 17 14 17 17 13\n",
                " 141 18 20 19 19 14 141 19 21 18 18 14\n",
                " 59 20 11 0 1 21 0 0 +0 14 59 21 12 0 1 0 20 0 +1 14\n",
                " 70 9 0 1"
            ),
        )
}

#[test]
fn preserve_signed_offsets_both_boundary_slots_and_spine_sense() {
    for sign in ["+", "-"] {
        let file = construction().replace("17 +1 1 0", &format!("17 {sign}1 1 0"));
        let saved = rewrite_text(&file).unwrap();
        assert_eq!(saved, rewrite_text(&saved).unwrap());
        assert!(matches!(read_text(&saved), Err(XtError::Unsupported(_))));
    }
}
#[test]
fn inconsistent_blend_data_is_rejected() {
    for (from, to) in [
        ("R11 12 13", "R11 11 13"),
        ("R11 12 13", "R11 12 8"),
        ("13 1 -1 1 1", "13 1 -1 2 1"),
        ("13 1 -1 1 1", "13 1 1 1 1"),
        ("13 1 -1 1 1", "13 1 -2 1 1"),
        ("17 +1 1 0", "17 +1 2 0"),
        ("141 16 14", "141 16 11"),
        ("0 +1 14", "0 +2 14"),
        ("0 +1 14", "0 +1 8"),
        ("0 +1 14", "0 +0 14"),
    ] {
        let bad = construction().replace(from, to);
        assert_ne!(bad, construction());
        assert!(rewrite_text(&bad).is_err(), "{from} to {to}");
    }
}

#[test]
fn circular_spine_pairs_arbitrary_limits_on_the_offset_intersection() {
    let file = construction()
        .replace("15 +0 0 0 1 0 0 0 1 0", "15 +0 0 0 0 0 1 0 1 0")
        .replace(
            "50 12 8 0 1 14 11 16 -0 0 0 0 1 0 0 0 1",
            "51 12 8 0 1 14 11 16 -0 0 0 0 0 1 4 1 0 0",
        )
        .replace(
            "30 13 9 0 1 0 0 17 +1 1 0 0 0 1",
            "31 13 9 0 1 0 0 17 +0 0 1 0 0 1 1 0 0 5",
        )
        .replace(
            "13 1 -1 1 1 0 0 0 0",
            "13 1 -1 1 1 0 0 31 32 41 1 31 L5 0 1 41 1 32 L0 5 1",
        );
    let saved = rewrite_text(&file).unwrap();
    assert_eq!(rewrite_text(&saved).unwrap(), saved);
    for (from, to) in [
        ("L0 5 1", "L0 5 2"),
        ("L5 0 1", "H5 0 1"),
        ("31 32 41", "31 31 41"),
        ("1 4 1 0 0", "1 6 1 0 0"),
    ] {
        let bad = file.replace(from, to);
        assert_ne!(bad, file);
        assert!(rewrite_text(&bad).is_err(), "{to}");
    }
}
