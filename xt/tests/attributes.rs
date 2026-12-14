use openkernel_xt::{read_coloured, read_text, rewrite_text};
fn sample() -> String {
    include_str!("corpus/sphere.x_t")
        .replace("12 1 6 0", "12 1 7 0")
        .replace("14 7 5 0", "14 7 5 11")
        .replace("4 0 20 8", "4 1 20 8")
        .replace("T74 20 10 0 0\n 0 ", "T74 20 10 1 0\n 11 ")
        .replace(
            " 0 0 0 0 1 0\n",
            concat!(
                " 0 0 0 0 81 7 11 7 12 7 0 0 0 0 13 14 15 16 17 18 19\n",
                " 80 7 12 0 20 9000 0 0 0 0 3 5 0 0 0 FFFFTFFFFFFFFF1 2 3 4 5 6 7\n",
                " 82 2 13 -7 9 83 1 14 2.5 84 7 15 Top cap85 1 16 0 0 2\n",
                " 86 1 17 2 0 0 89 1 18 0 1 0 87 2 19 1 2 3 0 0 1\n",
                " 79 13 20 Example/Notes1 0\n"
            ),
        )
}
#[test]
fn custom_definition_survives_record_rewrite() {
    let canonical = rewrite_text(&sample()).unwrap();
    assert_eq!(rewrite_text(&canonical).unwrap(), canonical);
    assert!(canonical.replace('\n', "").contains("Top cap"));
    assert!(read_text(&sample()).is_err());
    assert!(read_coloured(&sample()).is_err());
}
#[test]
fn reject_count_kind_and_owner_mismatches() {
    for (a, b) in [
        ("81 7", "81 6"),
        ("13 14 15", "14 13 15"),
        ("FFFFT", "FFFFF"),
        ("0 1 0 87", "0 2 0 87"),
        ("1 2 3 0 0 1", "1 2 3 0 0 2"),
        ("81 7", "81 999999999"),
    ] {
        let bad = sample().replace(a, b);
        assert_ne!(bad, sample());
        assert!(rewrite_text(&bad).is_err(), "{a}");
    }
}

#[test]
fn attribute_text_cannot_stall_physical_record_wrapping() {
    let input = sample().replace("84 7 15 Top cap", &format!("84 80 15 {}", " ".repeat(80)));
    assert!(rewrite_text(&input).is_err());
}
