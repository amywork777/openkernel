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
