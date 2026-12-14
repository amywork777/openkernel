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
