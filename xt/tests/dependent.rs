//! Independent equivalent definitions of a radius-two cylindrical wall.
use openkernel_xt::{read_text, rewrite_text, XtError};
const CYLINDER: &str = include_str!("corpus/cylinder.x_t");
const WALL: &str = "51 9 8 0 6 10 0 0 +0 0 0 0 0 1 2 1 0 0";

fn swept() -> String {
    CYLINDER
        .replace(WALL, "67 9 8 0 6 10 0 0 +22 0 0 1 ?141 40 9 40 40 22")
        .replace("31 22 17 0 20 23 0 0 +", "31 22 17 0 20 23 0 40 +")
}

fn spun() -> String {
    CYLINDER
        .replace("12 1 18 ", "12 1 19 ")
        .replace(
            WALL,
            "68 9 8 0 6 10 0 0 -41 0 0 0 0 0 1 ????1 0 0 ?141 40 9 40 40 41",
        )
        .replace("12 5 9 +", "12 5 9 -")
        .replace(
            "31 23 18 0 21 0 22 0 +",
            "30 41 19 0 1 0 23 40 +2 0 0 0 0 1 31 23 18 0 21 41 22 0 +",
        )
}

fn offset() -> String {
    CYLINDER
        .replace("12 1 18 ", "12 1 19 ")
        .replace(WALL, "60 9 8 0 6 10 0 0 +UF41 1 ?141 40 9 40 40 41")
        .replace(
            "50 11 10 0 8 0 10 0 +",
            "51 41 19 0 1 0 11 40 +0 0 0 0 0 1 1 1 0 0 50 11 10 0 8 41 10 0 +",
        )
}

#[test]
fn dependent_surfaces_keep_profile_links_and_senses() {
    for file in [swept(), spun(), offset()] {
        let canonical = rewrite_text(&file).unwrap();
        assert_eq!(canonical, rewrite_text(&canonical).unwrap());
        assert!(matches!(
            read_text(&canonical),
            Err(XtError::Unsupported(_))
        ));
    }
}

#[test]
fn reject_wrong_bases_directions_and_offsets() {
    for bad in [
        swept().replace("+22 0 0 1", "+22 0 0 2"),
        spun().replace("-41 0 0 0", "-9 0 0 0"),
        spun().replace("????1 0 0", "????0 0 1"),
        offset().replace("+UF41", "-UF41"),
        offset().replace("UF41 1", "UF41 1e-12"),
        offset().replace("40 40 41", "40 40 9"),
    ] {
        assert!(rewrite_text(&bad).is_err());
    }
}
