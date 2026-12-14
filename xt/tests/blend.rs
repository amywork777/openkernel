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

#[test]
fn exact_boss_root_respects_spine_sense_and_support_order() {
    use std::f64::consts::PI;
    let boss = include_str!("corpus/boss-root.x_t")
        .lines()
        .collect::<String>();
    for file in [
        boss.clone(),
        boss.replace("-R36 38 50", "+R38 36 50"),
        boss.replace("-R36 38 50", "+R36 38 50")
            .replace("33 53 +", "33 53 -"),
    ] {
        let raw = rewrite_text(&file).unwrap();
        let b = read_text(&raw).unwrap().remove(0);
        let normalized = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        let copy = read_text(&normalized).unwrap().remove(0);
        openkernel_topo::compare(&b, &copy).unwrap();
        let m = openkernel_model::mass_properties(&copy).unwrap();
        assert!((m.volume - PI * (215. / 3. - 1.5 * PI)).abs() < 1e-8);
        assert!((m.area - PI * (75. + 3. * PI)).abs() < 1e-8);
    }
}

#[test]
fn a_convex_roll_cannot_be_mistaken_for_the_other_three_quarters() {
    use std::f64::consts::PI;
    let rim = include_str!("corpus/rolled-rim.x_t")
        .lines()
        .collect::<String>();
    let b = read_text(&rim).unwrap().remove(0);
    let m = openkernel_model::mass_properties(&b).unwrap();
    assert!((m.volume - PI * (95. / 3. + PI)).abs() < 1e-8);
    assert!((m.area - PI * (33. + 2. * PI)).abs() < 1e-8);
    let swapped = rim.replace("+R25 27 34", "+R27 25 34");
    assert_ne!(rim, swapped);
    assert!(read_text(&swapped).is_err());
}

#[test]
fn all_twelve_straight_blends_share_the_six_planes() {
    use std::f64::consts::PI;
    let block = include_str!("corpus/rolled-block.x_t")
        .lines()
        .collect::<String>();
    for file in [
        block.clone(),
        block.replace("-R210 216 326", "+R216 210 326"),
        block
            .replace("-R210 216 326", "+R210 216 326")
            .replace("203 340 +", "203 340 -"),
    ] {
        let raw = rewrite_text(&file).unwrap();
        assert_eq!(raw, rewrite_text(&raw).unwrap());
        let b = read_text(&raw).unwrap().remove(0);
        let m = openkernel_model::mass_properties(&b).unwrap();
        assert!((m.volume - (400. + 58. * PI / 3.)).abs() < 1e-8);
        assert!((m.area - (208. + 40. * PI)).abs() < 1e-8);
    }
    let flipped = block.replace("-R210 216 326", "+R210 216 326");
    assert_ne!(flipped, block);
    assert!(read_text(&flipped).is_err());
}
