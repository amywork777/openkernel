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
