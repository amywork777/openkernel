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

// Replace both explicit contacts on our convex roll by intersections
// with construction boundaries. Opposite chart order on the second
// ring is cancelled by the curve's negative sense.
fn contacts() -> String {
    include_str!("corpus/rolled-rim.x_t")
        .lines()
        .collect::<String>()
        .replace("12 1 25 0 2 0", "12 1 27 0 2 38")
        .replace("10 27 25 0 +R", "10 27 25 40 +R")
        .replace(
            "141 35 26 35 35 25 141 36 26 36 36 27",
            "141 35 26 42 42 25 141 36 26 43 43 27",
        )
        .replace(
            "31 22 7 0 19 23 21 0 +0e0 0e0 3e0 0e0 0e0 1e0 1e0 0e0 0e0 3e0",
            "38 22 7 0 19 23 21 0 +25 38 46 48 48",
        )
        .replace(
            "31 23 9 0 20 34 22 0 +0e0 0e0 4e0 0e0 0e0 1e0 1e0 0e0 0e0 2e0",
            "38 23 9 0 20 34 22 0 -39 27 47 49 49",
        )
        .replace(
            "17 28 0 12",
            concat!(
                "59 38 26 0 1 39 0 44 +1 26 59 39 27 0 1 0 38 45 +0 26 ",
                "141 40 38 41 41 26 141 41 39 40 40 26 ",
                "141 42 22 35 35 25 141 43 23 36 36 27 ",
                "141 44 22 44 44 38 141 45 23 45 45 39 ",
                "40 5 46 0 1 5 ????3 0 3 0 3 3 -3 0 3 0 -3 3 3 0 3 ",
                "40 5 47 0 1 5 ????2 0 4 0 -2 4 -2 0 4 0 2 4 2 0 4 ",
                "41 1 48 H3 0 3 41 1 49 H2 0 4 17 28 0 12"
            ),
        )
}

#[test]
fn implicit_contact_charts_recover_oppositely_parameterized_rings() {
    let raw = rewrite_text(&contacts()).unwrap();
    assert_eq!(raw, rewrite_text(&raw).unwrap());
    let b = read_text(&raw).unwrap().remove(0);
    let m = openkernel_model::mass_properties(&b).unwrap();
    let expected = read_text(include_str!("corpus/rolled-rim.x_t"))
        .unwrap()
        .remove(0);
    let control = openkernel_model::mass_properties(&expected).unwrap();
    assert!((m.volume - control.volume).abs() < 1e-9 && (m.area - control.area).abs() < 1e-9);
    let output = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    openkernel_topo::compare(&b, &read_text(&output).unwrap()[0]).unwrap();
    for (old, new) in [
        ("44 +1 26", "44 +0 26"),
        ("0 -2 4 -2 0 4", "0 -2 4 -1 0 4"),
        ("-3 0 3 0 -3 3", "-3 0 3 0 3 3"),
        ("H3 0 3", "H2 0 3"),
    ] {
        let bad = contacts().replace(old, new);
        assert_ne!(bad, contacts());
        assert!(rewrite_text(&bad).is_err());
    }
}

#[test]
fn a_plane_contact_line_is_oriented_by_the_chart() {
    let file = include_str!("corpus/rolled-block.x_t")
        .lines()
        .collect::<String>()
        .replace("12 1 238 0 2 0", "12 1 239 0 2 380")
        .replace("10 207 205 0 -R", "10 207 205 381 -R")
        .replace("141 338 206 345 365", "141 338 206 382 365")
        .replace("141 345 208 363 338", "141 345 208 363 382")
        .replace(
            "30 167 81 0 71 168 166 0 +2e0 -4e0 1e0 -1e0 0e0 0e0",
            concat!(
                "38 167 81 0 71 168 166 0 +380 210 384 385 386 ",
                "59 380 239 0 1 0 0 383 +1 206 141 381 380 381 381 206 ",
                "141 382 167 345 338 210 141 383 167 383 383 380 ",
                "40 3 384 0 1 3 ????2 -4 1 0 -4 1 -2 -4 1 ",
                "41 1 385 L2 -4 1 41 1 386 L-2 -4 1"
            ),
        );
    let raw = rewrite_text(&file).unwrap();
    let b = read_text(&raw).unwrap().remove(0);
    let m = openkernel_model::mass_properties(&b).unwrap();
    assert!((m.area - (208. + 40. * std::f64::consts::PI)).abs() < 1e-8);
    for v in ["0 -4 1.01", "0 -4.1 1", "2.5 -4 1"] {
        let bad = file.replace("????2 -4 1 0 -4 1", &format!("????2 -4 1 {v}"));
        assert_ne!(bad, file);
        assert!(rewrite_text(&bad).is_err());
    }
}

// The unit ball centre travels at radius 2, z=3. Both of these
// supports touch it along the same (2.8, 3.6) circle with a 3:4
// outward normal in the axial and radial directions.
fn inclined_contact(spherical: bool, charts: bool) -> String {
    let mut text = if charts {
        contacts()
    } else {
        include_str!("corpus/rolled-rim.x_t").lines().collect()
    };
    let (support, r) = if spherical {
        (
            "53 25 14 0 9 26 24 35 +0 0 1.5 3.5 0 0 1 1 0 0",
            10_f64.sqrt(),
        )
    } else {
        ("52 25 14 0 9 26 24 35 +0 0 0 0 0 -1 5.5 .6 .8 1 0 0", 5.5)
    };
    text = text
        .replace(
            "51 25 14 0 9 26 24 35 +0e0 0e0 0e0 0e0 0e0 1e0 3e0 1e0 0e0 0e0",
            support,
        )
        .replace(
            "31 21 5 0 18 22 0 0 +0e0 0e0 0e0 0e0 0e0 1e0 1e0 0e0 0e0 3e0",
            &format!("31 21 5 0 18 22 0 0 +0 0 0 0 0 1 1 0 0 {r}"),
        );
    if charts {
        text.replace(
            "????3 0 3 0 3 3 -3 0 3 0 -3 3 3 0 3 ",
            "????2.8 0 3.6 0 2.8 3.6 -2.8 0 3.6 0 -2.8 3.6 2.8 0 3.6 ",
        )
        .replace("48 H3 0 3 ", "48 H2.8 0 3.6 ")
    } else {
        text.replace(
            "31 22 7 0 19 23 21 0 +0e0 0e0 3e0 0e0 0e0 1e0 1e0 0e0 0e0 3e0",
            "31 22 7 0 19 23 21 0 +0 0 3.6 0 0 1 1 0 0 2.8",
        )
    }
}

#[test]
fn cone_and_sphere_meet_a_plane_through_a_partial_roll() {
    use std::f64::consts::{FRAC_PI_2, PI};
    // Integrate the circular meridian r=2+cos(t), z=3+sin(t).
    let angle = 0.6_f64.asin();
    let integral = |t: f64| 5. * t.sin() + 2. * t + (2. * t).sin() - t.sin().powi(3) / 3.;
    let roll = integral(FRAC_PI_2) - integral(angle);
    let band = 2. * (2. * (FRAC_PI_2 - angle) + 0.4);
    for spherical in [false, true] {
        let (v, a) = if spherical {
            (
                3.5 * 3.5 * 3.6 - (2.1_f64.powi(3) + 1.5_f64.powi(3)) / 3.,
                10. + 7. * 3.6,
            )
        } else {
            (
                1.2 * (5.5 * 5.5 + 5.5 * 2.8 + 2.8 * 2.8),
                5.5 * 5.5 + 8.3 * 4.5,
            )
        };
        for charts in [false, true] {
            let file = inclined_contact(spherical, charts);
            let raw = rewrite_text(&file).unwrap();
            let b = read_text(&raw)
                .unwrap_or_else(|e| panic!("sphere {spherical}, charts {charts}: {e:?}"))
                .remove(0);
            let normalized = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
            let copy = read_text(&normalized).unwrap().remove(0);
            openkernel_topo::compare(&b, &copy).unwrap();
            let m = openkernel_model::mass_properties(&b).unwrap();
            assert!((m.volume - PI * (v + roll)).abs() < 1e-8, "{m:?}");
            assert!((m.area - PI * (a + band + 4.)).abs() < 1e-8, "{m:?}");
        }
    }
}

#[test]
fn coaxial_torus_contact_and_wrong_supports() {
    let cone = inclined_contact(false, false);
    let base = "52 25 14 0 9 26 24 35 +0 0 0 0 0 -1 5.5 .6 .8 1 0 0";
    let torus = cone
        .replace(base, "54 25 14 0 9 26 24 35 +0 0 2.85 0 0 1 1.8 1.25 1 0 0")
        .replace(
            "31 21 5 0 18 22 0 0 +0 0 0 0 0 1 1 0 0 5.5",
            "31 21 5 0 18 22 0 0 +0 0 2.85 0 0 1 1 0 0 3.05",
        )
        .replace(
            "50 24 11 0 8 25 0 0 +0e0 0e0 0e0",
            "50 24 11 0 8 25 0 0 +0 0 2.85",
        );
    let b = read_text(&torus).unwrap().remove(0);
    let tori = b
        .surfaces()
        .filter(|&s| {
            matches!(
                b.surface(s).def.as_basic(),
                Some(openkernel_geom::Surface::Torus(_))
            )
        })
        .count();
    assert_eq!(tori, 2);
    let t = 0.6_f64.asin();
    let a = 3.05 * 3.05
        + 4.
        + 2. * (1.25 * (1.8 * t + 1.25 * 0.6) + 2. * (std::f64::consts::FRAC_PI_2 - t) + 0.4);
    let m = openkernel_model::mass_properties(&b).unwrap();
    assert!((m.area - std::f64::consts::PI * a).abs() < 1e-8);
    for bad in [
        cone.replace("35 +0 0 0", "35 -0 0 0"),
        cone.replace("35 +0 0 0", "35 +0.01 0 0"),
        cone.replace("5.5 .6 .8", "5.6 .6 .8"),
        torus.replace("1.8 1.25", "1.8 1.5"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}
