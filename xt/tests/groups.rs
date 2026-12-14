use openkernel_xt::{read_coloured, read_text, rewrite_text};

// Two groups share the sphere's face. A mixed group also lists its
// surface, so neither chain can substitute for the other.
fn grouped() -> String {
    include_str!("corpus/sphere.x_t")
        .replace("12 1 6 0", "12 1 8 15")
        .replace("14 7 5 0", "14 7 5 11")
        .replace("53 8 6 0", "53 8 6 13")
        .replace(
            " 0 0 0 0 1 0\n",
            concat!(
                " 0 0 0 0 90 15 7 0 1 16 0 2 11 90 16 8 0 1 0 15 9 12\n",
                " 91 11 0 15 7 12 0 0 0 91 12 0 16 7 0 11 13 0 91 13 0 16 8 0 0 0 12 1 0\n"
            ),
        )
}

#[test]
fn two_independent_group_chains_survive_rewriting() {
    let input = grouped();
    let file = rewrite_text(&input).unwrap();
    assert_eq!(rewrite_text(&file).unwrap(), file);
    let body = read_text(&input).unwrap().remove(0);
    let out = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let restored = read_text(&out).unwrap().remove(0);
    openkernel_topo::compare(&body, &restored).unwrap();
    assert_eq!(body.attributes().count(), restored.attributes().count());
    assert_eq!(body.groups().count(), restored.groups().count());
    assert!(read_coloured(&input).is_err());
}
#[test]
fn wrong_type_owner_and_cycles_are_rejected() {
    for (from, to) in [
        ("16 0 2 11", "16 0 4 11"),
        ("16 7 0 11 13", "15 7 0 11 13"),
        ("8 0 0 0 12 1", "8 0 0 12 12 1"),
        ("16 7 0 11 13", "16 7 11 11 13"),
        ("16 8 0 1 0 15", "16 8 0 1 0 0"),
        ("16 8 0 1 0 15 9", "16 7 0 1 0 15 9"),
    ] {
        let bad = grouped().replace(from, to);
        assert_ne!(bad, grouped());
        assert!(rewrite_text(&bad).is_err(), "{from}");
    }
}
