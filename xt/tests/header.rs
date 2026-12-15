//! Header values can include both escaped delimiters and marker text.
use openkernel_xt::read_text;

const BALL: &str = include_str!("corpus/sphere.x_t");

#[test]
fn trailer_letters_inside_a_value_do_not_end_the_header() {
    for text in ["**END_OF_HEADER", "left^;**END_OF_HEADER****T51^;right"] {
        let input = BALL.replace("**PART3;", &format!("**PART3;NOTE={text};"));
        assert_eq!(read_text(&input).unwrap().len(), 1);
    }
}

#[test]
fn carets_and_semicolons_can_straddle_a_record_boundary() {
    for value in [
        "^^",
        "^^^;**END_OF_HEADER",
        "^;**END_OF_HEADER",
        "a^^^;b^n^^",
    ] {
        for i in 0..=value.len() {
            let note = format!("**PART3;NOTE={}  \r\n{};", &value[..i], &value[i..]);
            let input = BALL.replace("**PART3;", &note);
            assert_eq!(read_text(&input).unwrap().len(), 1);
            let truncated = input.split_once("**END_OF_HEADER***").unwrap().0;
            assert!(read_text(truncated).is_err());
        }
    }
}

#[test]
fn full_width_exchange_markers() {
    let body = read_text(BALL).unwrap().remove(0);
    let text = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    for prefix in ["**ABC", "**PARASOLID ", "**END_OF_HEADER"] {
        assert_eq!(
            text.lines().find(|s| s.starts_with(prefix)).unwrap().len(),
            80
        );
    }
}
