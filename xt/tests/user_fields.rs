use openkernel_xt::{read_text, read_with_user_fields, rewrite_text};

fn tagged() -> String {
    // Every visible record has two signed words, including the body
    // (which has no node ID). The list is visible, its pointer block is not.
    include_str!("corpus/sphere.x_t")
        .replace("_120060\n", "_120062\n")
        .replace("0 2 0 0\n", "0 2 0 0 -2147483648 2147483647\n")
        .replace("T74", "T17 18 74")
        .replace("V19", "V-1 2 19")
        .replace("S13", "S-2 3 13")
        .replace("2 7\n", "2 7 -3 4\n")
        .replace("3 0\n 53", "3 0 -4 5\n 53")
        .replace("1 0 0\n 14", "1 0 0 -5 6\n 14")
        .replace("0 5\n 70", "0 5 -6 7\n 70")
}
#[test]
fn preserve_opaque_words_including_on_the_body() {
    let text = tagged();
    let (bodies, users) = read_with_user_fields(&text).unwrap();
    assert_eq!(bodies[0].census().faces, 1);
    assert_eq!(users.len(), 8);
    assert_eq!(users[&1], [i32::MIN, i32::MAX]);
    assert_eq!(users[&7], [-6, 7]);
    assert_eq!(users[&8], [-5, 6]);
    assert!(read_text(&text).is_err());
    let saved = rewrite_text(&text).unwrap();
    assert!(saved.contains("USFLD_SIZE=2;"));
    assert_eq!(read_with_user_fields(&saved).unwrap().1, users);
    assert_eq!(rewrite_text(&saved).unwrap(), saved);
}
#[test]
fn refuse_impossible_widths_overflow_and_missing_words() {
    for bad in [
        tagged().replace("_120062\n", "_1200617\n"),
        tagged().replace("2147483647", "2147483648"),
        tagged().replace("-6 7\n", "-6\n"),
        tagged().replace("T17 18 74", "T0 0 17 18 74"),
    ] {
        assert_ne!(bad, tagged());
        assert!(rewrite_text(&bad).is_err())
    }
}

fn tagged_array() -> String {
    let header = include_str!("corpus/sphere.x_t")
        .split_once("_120060\n")
        .unwrap()
        .0;
    let mut text = format!("{header}_1200616\n 74 2 1 2 0 201 101");
    for base in [100, 200] {
        for (j, record) in [
            "12 @1 6 0 0 0 0 0 0 1000 1e-8 0 0 0 1 0 1 1 @5 @7 0 0 @2 0 0 ",
            "19 @2 1 0 @1 @3 0 @4 V",
            "19 @3 2 0 @1 0 @2 @5 S",
            "13 @4 3 0 0 0 0 0 0 @2 @6 ",
            "13 @5 4 0 @1 0 @6 0 0 @3 0 ",
            "14 @6 5 0 ?0 0 0 @5 @7 +0 0 0 0 @4 ",
            "53 @7 6 0 @6 0 0 0 +1 -2 3 2.5 0 0 1 1 0 0 ",
        ]
        .iter()
        .enumerate()
        {
            text.push_str(&format!(
                "\n {}",
                record.replace('@', &(base / 10).to_string())
            ));
            let id = base + j + 1;
            text.push_str(&vec![id.to_string(); 16].join(" "));
        }
    }
    text.push_str(" 1 0\n");
    text
}
#[test]
fn part_array_keeps_global_indices_even_with_repeated_body_local_ids() {
    let text = tagged_array();
    let saved = rewrite_text(&text).unwrap();
    let (bodies, words) = read_with_user_fields(&saved).unwrap();
    assert_eq!(words.len(), 14);
    assert_eq!(bodies.len(), 2);
    for (&i, w) in &words {
        assert_eq!(w, &[i as i32; 16])
    }
    assert_eq!(rewrite_text(&saved).unwrap(), saved);
}

#[test]
fn chained_part_arrays_follow_list_order_and_validate_links() {
    let base = tagged_array();
    let expected = rewrite_text(&base).unwrap();
    let block = |next: u32, first: u32| format!("74 20 81 1 {next} {first}{}", " 0".repeat(19));
    let chain =
        |head: &str, tail: &str| base.replace("74 2 1 2 0 201 101", &format!("{head} {tail}"));
    let head = "74 1 1 1 81 201";
    let second = block(0, 101);
    let linked = chain(head, &second);
    assert_eq!(rewrite_text(&linked).unwrap(), expected);
    assert_eq!(
        read_with_user_fields(&linked).unwrap().1,
        read_with_user_fields(&base).unwrap().1
    );
    let empty = chain(
        "74 1 1 0 81 0",
        &format!("74 20 81 2 0 201 101{}", " 0".repeat(18)),
    );
    assert_eq!(rewrite_text(&empty).unwrap(), expected);
    let reverse = chain(&second, head);
    assert_eq!(rewrite_text(&reverse).unwrap(), expected);
    for invalid in [
        chain(head, &block(81, 101)),
        chain(head, &block(1, 101)),
        chain(head, &block(0, 201)),
        chain(head, &block(0, 0)),
        chain(head, &second.replace("81 1 0", "81 0 0")),
        chain(head, &second.replace("81 1 0", "81 21 0")),
        chain(head, &second.replace("101 0", "101 9")),
        chain(head, ""),
        chain(head, &second.replace("81 1 0", "1 1 0")),
        chain("74 1 1 0 0 0", ""),
        chain("74 1 1 1 101 201", ""),
    ] {
        assert!(rewrite_text(&invalid).is_err());
    }
}
