//! Independent equivalent definitions of a radius-two cylindrical wall.
use openkernel_xt::{read_text, rewrite_text};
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
    use std::f64::consts::PI;
    let reversed = spun()
        .replace("-41 0 0 0", "+41 0 0 0")
        .replace("+2 0 0 0 0 1 31", "+2 0 0 0 0 -1 31");
    let spline = spun().replace(
        "30 41 19 0 1 0 23 40 +2 0 0 0 0 1",
        concat!(
            "134 41 19 0 1 0 23 40 +42 0 136 42 1 2 3 2 1 FFF1 43 44 45 ",
            "45 6 43 2 0 0 2 0 5 127 2 44 2 2 128 2 45 0 1"
        ),
    );
    for file in [swept(), spun(), reversed, spline] {
        check_body(&file, 20. * PI, 28. * PI);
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

fn check_body(file: &str, volume: f64, area: f64) {
    let canonical = rewrite_text(file).unwrap();
    assert_eq!(canonical, rewrite_text(&canonical).unwrap());
    let b = read_text(&canonical).unwrap().remove(0);
    let output = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let body = read_text(&output).unwrap().remove(0);
    openkernel_topo::compare(&b, &body).unwrap();
    let m = openkernel_model::mass_properties(&body).unwrap();
    assert!(
        (m.volume - volume).abs() < 1e-8,
        "{m:?} expected {volume} {area}"
    );
    assert!(
        (m.area - area).abs() < 1e-8,
        "{m:?} expected {volume} {area}"
    );
}

#[test]
fn offsets_use_the_sensed_normal_and_keep_the_original_basis() {
    use std::f64::consts::PI;
    check_body(&offset(), 20. * PI, 28. * PI);
    for (part, old, base, volume, area) in [
        (
            include_str!("corpus/sphere.x_t"),
            "53 8 6 0 7 0 0 0 +1 -2 3 2.5 0 0 1 1 0 0",
            "53 11 7 0 1 0 8 12 -1 -2 3 3.5 0 0 1 1 0 0",
            4. * PI * 2.5f64.powi(3) / 3.,
            25. * PI,
        ),
        (
            include_str!("corpus/torus.x_t"),
            "54 8 6 0 7 0 0 0 +1 -2 3 0 0 1 5 2.5 1 0 0",
            "54 11 7 0 1 0 8 12 -1 -2 3 0 0 1 5 3.5 1 0 0",
            2. * PI * PI * 5. * 2.5 * 2.5,
            4. * PI * PI * 5. * 2.5,
        ),
    ] {
        let text = part
            .replace("12 1 6 ", "12 1 7 ")
            .replace("6 8 +", "6 8 -")
            .replace(
                old,
                &format!("60 8 6 0 7 11 0 0 -UF11 1 ?{base} 141 12 8 12 12 11"),
            );
        check_body(&text, volume, area);
        assert!(read_text(&text.replace("-UF11 1", "-UF11 4")).is_err());
    }
}

#[test]
fn cone_offset_moves_the_reference_circle_outward_and_up() {
    use std::f64::consts::PI;
    let file = include_str!("corpus/frustum.x_t")
        .replace("12 1 18 ", "12 1 19 ")
        .replace(
            "52 9 8 0 6 10 0 0 +0 0 0 0 0 -1 6 0.6 0.8 1 0 0",
            "60 9 8 0 6 10 0 0 +VF41 1 ?141 40 9 40 40 41",
        )
        .replace(
            "50 11 10 0 8 0 10 0 +",
            "52 41 19 0 1 0 11 40 +0 0 -.6 0 0 -1 5.2 .6 .8 1 0 0 50 11 10 0 8 41 10 0 +",
        );
    let r = 2.25;
    check_body(
        &file,
        PI * 5. * (36. + 6. * r + r * r) / 3.,
        PI * (36. + r * r + (6. + r) * 6.25),
    );
    let b = read_text(&file).unwrap().remove(0);
    let face = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
    let Some(openkernel_geom::Surface::Cone(c)) =
        b.surface(b.face(face).surface.unwrap()).def.as_basic()
    else {
        panic!()
    };
    assert!(c.point.norm() < 1e-14);
    assert!((c.radius - 6.).abs() < 1e-14);
    assert!(
        b.face_normal(face, 0., -2.)
            .unwrap()
            .distance(openkernel_math::Vec3::new(0.8, 0., 0.6))
            < 1e-12
    );
}

#[test]
fn parallel_plane_moves_along_its_normal() {
    let file = CYLINDER.replace("12 1 18 ", "12 1 19 ").replace(
        "50 11 10 0 8 0 10 0 +0 0 5 0 0 1 1 0 0",
        "60 11 10 0 8 41 10 0 +VF41 -1 ?141 40 11 40 40 41 50 41 19 0 1 0 11 40 +0 0 6 0 0 1 1 0 0",
    );
    check_body(
        &file,
        20. * std::f64::consts::PI,
        28. * std::f64::consts::PI,
    );
    assert!(read_text(&file.replace("+VF41", "+IF41")).is_err());
}

#[test]
fn spun_frustum_uses_the_correct_side_of_the_apex() {
    use std::f64::consts::PI;
    let file = include_str!("corpus/frustum.x_t")
        .replace("12 1 18 ", "12 1 19 ")
        .replace(
            "52 9 8 0 6 10 0 0 +0 0 0 0 0 -1 6 0.6 0.8 1 0 0",
            "68 9 8 0 6 10 0 0 -41 0 0 0 0 0 1 ?0 0 8 ?10 1 0 0 ?141 40 9 40 40 41",
        )
        .replace(
            "31 23 18 0 21 0 22 0 +",
            "30 41 19 0 1 0 23 40 +6 0 0 -.6 0 .8 31 23 18 0 21 41 22 0 +",
        );
    let r = 2.25;
    check_body(
        &file,
        PI * 5. * (36. + 6. * r + r * r) / 3.,
        PI * (36. + r * r + (6. + r) * 6.25),
    );
    let reversed = file
        .replace("-41 0 0 0", "+41 0 0 0")
        .replace("?0 0 8 ?10", "0 0 8 ?-10 ?")
        .replace("?-10 ? ", "?-10 ?")
        .replace("-.6 0 .8", ".6 0 -.8");
    check_body(
        &reversed,
        PI * 5. * (36. + 6. * r + r * r) / 3.,
        PI * (36. + r * r + (6. + r) * 6.25),
    );
    assert!(read_text(&file.replace("?10 1 0 0", "?10 -1 0 0")).is_err());
}

#[test]
fn sweeping_a_line_keeps_the_positive_cross_product_orientation() {
    let file = include_str!("corpus/block.x_t")
        .replace(
            "50 12 11 0 6 13 0 0 +0 0 0 0 0 -1 0 1 0",
            "67 12 11 0 6 13 0 0 +36 1 0 0 ?141 96 12 96 96 36",
        )
        .replace("30 36 35 0 24 37 0 0 +", "30 36 35 0 24 37 0 96 +");
    check_body(&file, 24., 52.);
    assert!(read_text(&file.replace("+36 1 0 0", "+36 0 1 0")).is_err());
}

#[test]
fn preserve_null_frame_for_a_profile_skew_to_the_axis() {
    let skew = spun()
        .replace("????1 0 0 ?", "??????")
        .replace("+2 0 0 0 0 1 31", "+2 0 0 0 .6 .8 31");
    let text = rewrite_text(&skew).unwrap();
    assert_eq!(rewrite_text(&text).unwrap(), text);
    assert!(read_text(&text).is_err());
    assert!(rewrite_text(&spun().replace("????1 0 0 ?", "??????")).is_err());
    assert!(rewrite_text(&spun().replace("+2 0 0 0 0 1 31", "+2 0 0 0 .6 .8 31")).is_err());
}

#[test]
fn spun_circles_give_a_sphere_between_poles_or_a_complete_ring_torus() {
    use std::f64::consts::PI;
    let torus=include_str!("corpus/torus.x_t")
        .replace("12 1 6 ","12 1 7 ")
        .replace("6 8 0 0 2","6 8 11 0 2")
        .replace("54 8 6 0 7 0 0 0 +1 -2 3 0 0 1 5 2.5 1 0 0",
            "68 8 6 0 7 0 0 0 +11 1 -2 0 0 0 1 ????1 0 0 ?31 11 7 0 1 0 0 12 +6 -2 3 0 1 0 1 0 0 2.5 141 12 8 12 12 11");
    let oval = torus.replace(
        "31 11 7 0 1 0 0 12 +6 -2 3 0 1 0 1 0 0 2.5",
        "32 11 7 0 1 0 0 12 6 -2 3 +0 1 0 1 0 0 2.5 1.5",
    );
    // Pappus, with a separate midpoint integral for the perimeter.
    let perimeter = (0..1024)
        .map(|i| {
            let (s, c) = (2. * PI * (i as f64 + 0.5) / 1024.).sin_cos();
            (2.5 * s).hypot(1.5 * c)
        })
        .sum::<f64>()
        * 2.
        * PI
        / 1024.;
    check_body(&oval, 37.5 * PI * PI, 10. * PI * perimeter);
    check_body(
        &oval
            .replace("+11 1 -2", "-11 1 -2")
            .replace("+0 1 0 1 0 0 2.5", "+0 -1 0 1 0 0 2.5"),
        37.5 * PI * PI,
        10. * PI * perimeter,
    );
    assert!(read_text(&oval.replace("6 -2 3 +", "3 -2 3 +")).is_err());
    assert!(read_text(&oval.replace("+11 1 -2", "-11 1 -2")).is_err());
    let sphere=include_str!("corpus/sphere.x_t")
        .replace("12 1 6 ","12 1 7 ")
        .replace("6 8 0 0 2","6 8 11 0 2")
        .replace("53 8 6 0 7 0 0 0 +1 -2 3 2.5 0 0 1 1 0 0",concat!(
            "68 8 6 0 7 0 0 0 +11 1 -2 0 0 0 1 1 -2 5.5 1 -2 .5 -1.5707963267948966 1.5707963267948966 1 0 0 ?",
            "31 11 7 0 1 0 0 12 +1 -2 3 0 1 0 1 0 0 2.5 141 12 8 12 12 11"));
    for file in [&torus, &sphere] {
        let (v, a) = if file == &torus {
            (62.5 * PI * PI, 50. * PI * PI)
        } else {
            (4. * PI * 2.5f64.powi(3) / 3., 25. * PI)
        };
        check_body(file, v, a);
        let flipped = file
            .replace("0 0 +11 1", "0 0 -11 1")
            .replace("3 0 1 0 1 0 0 2.5", "3 0 -1 0 1 0 0 2.5")
            .replace("1 -2 5.5 1 -2 .5", "1 -2 .5 1 -2 5.5");
        assert_ne!(flipped, *file);
        check_body(&flipped, v, a);
        // The spin uses the opposite parameter order. Its signed offset
        // must follow the converted surface normal on the whole shell.
        let smaller = flipped
            .replace("12 1 7 ", "12 1 8 ")
            .replace(
                "68 8 6 0 7 0 0 0 -11",
                "60 8 6 0 7 13 0 0 -UF13 -.5 ?141 14 8 14 14 13 68 13 8 0 1 0 8 14 -11",
            )
            .replace("141 12 8 12 12 11", "141 12 13 12 12 11");
        if file == &torus {
            check_body(&smaller, 40. * PI * PI, 40. * PI * PI);
        } else {
            check_body(&smaller, 32. * PI / 3., 16. * PI);
        }
        for bad in [
            file.replace("1 0 0 ?31", "-1 0 0 ?31"),
            file.replace("0 0 +11 1", "0 0 -11 1"),
        ] {
            assert_ne!(bad, *file);
            assert!(read_text(&bad).is_err());
        }
    }
    assert!(
        read_text(&sphere.replace("1.5707963267948966 1 0 0", "7.853981633974483 1 0 0")).is_err()
    );
}

#[test]
fn oblique_circular_sweep_and_elliptical_sweep_have_exact_rulings() {
    use std::f64::consts::{PI, TAU};
    let oblique = swept()
        .replace("+22 0 0 1 ?", "+22 .6 0 .8 ?")
        .replace("+0 0 5 0 0 1", "+3 0 4 0 0 1");
    let oval = swept()
        .replace(
            "31 22 17 0 20 23 0 40 +0 0 0 0 0 1 1 0 0 2",
            "32 22 17 0 20 23 0 40 0 0 0 +0 0 1 1 0 0 2 1",
        )
        .replace(
            "31 23 18 0 21 0 22 0 +0 0 5 0 0 1 1 0 0 2",
            "32 23 18 0 21 0 22 0 0 0 5 +0 0 1 1 0 0 2 1",
        );
    let rational = oblique.replace(
        "31 22 17 0 20 23 0 40 +0 0 0 0 0 1 1 0 0 2",
        concat!(
            "134 22 17 0 20 23 0 40 +41 0 136 41 2 9 4 5 1 TTT1 42 43 44\n",
            " 45 36 42 2 0 0 1 1.4142135623730951 1.4142135623730951 0 .7071067811865476 0 2 0 1",
            " -1.4142135623730951 1.4142135623730951 0 .7071067811865476 -2 0 0 1",
            " -1.4142135623730951 -1.4142135623730951 0 .7071067811865476 0 -2 0 1",
            " 1.4142135623730951 -1.4142135623730951 0 .7071067811865476 2 0 0 1",
            " 127 5 43 3 2 2 2 3 128 5 44 0 1 2 3 4"
        ),
    );
    assert!(read_text(&oblique.replace(".6 0 .8 ?", "1 0 0 ?")).is_err());

    for (file, b, dx, h) in [
        (oblique, 2., 3., 4.),
        (oval, 1., 0., 5.),
        (rational, 2., 3., 4.),
    ] {
        // Area element of (2 cos t + s dx, b sin t, s h).
        let step = TAU / 1024.;
        let lateral = (0..1024)
            .map(|i| {
                let (sin, cos) = (i as f64 * step).sin_cos();
                (b * b * cos * cos * (dx * dx + h * h) + 4. * h * h * sin * sin).sqrt() * step
            })
            .sum::<f64>();
        let part = check_rulings(&file, b, dx, h, 1.);
        let d = openkernel_math::Vec3::new(dx, 0., h);
        let m = openkernel_model::mass_properties(&part).unwrap();
        let area = lateral + 4. * PI * b;
        assert!((m.volume - 2. * PI * b * h).abs() < 1e-8, "{m:?}");
        assert!((m.area / area - 1.).abs() < 5e-9);
        assert!(m.centre.distance(d * 0.5) < 1e-8);
    }
}

#[test]
fn reversed_oblique_rulings_have_negative_v() {
    check_rulings(include_str!("corpus/oblique-sweep.x_t"), 2., 3., 4., -1.);
}

#[test]
fn reversed_oblique_mass_matches_forward() {
    let file = include_str!("corpus/oblique-sweep.x_t");
    let reverse = check_rulings(file, 2., 3., 4., -1.);
    let forward = check_rulings(
        &file.replace("-22 -.6 0 -.8 ?", "+22 .6 0 .8 ?"),
        2.,
        3.,
        4.,
        1.,
    );
    let a = openkernel_model::mass_properties(&reverse).unwrap();
    let b = openkernel_model::mass_properties(&forward).unwrap();
    assert!(
        (a.volume - 16. * std::f64::consts::PI).abs() < 1e-8,
        "{a:?}"
    );
    assert!((a.area - b.area).abs() < 1e-8);
    assert!(a.centre.distance(openkernel_math::Vec3::new(1.5, 0., 2.)) < 1e-8);
}

fn check_rulings(file: &str, b: f64, dx: f64, h: f64, sign: f64) -> openkernel_topo::Body {
    use openkernel_geom::Surface;
    use openkernel_math::Vec3;
    let raw = rewrite_text(file).unwrap();
    let original = read_text(&raw).unwrap().remove(0);
    let text = openkernel_xt::write_text(&[&original], &Default::default()).unwrap();
    let part = read_text(&text).unwrap().remove(0);
    openkernel_topo::compare(&original, &part).unwrap();
    let s = part
        .surfaces()
        .find_map(|id| match part.surface(id).def.as_basic()? {
            Surface::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    let d = Vec3::new(dx, 0., h);
    for i in 0..=32 {
        let u = s.u_domain().low + i as f64 * s.u_domain().length() / 32.;
        let p = s.point(u, 0.);
        assert!(((p.x / 2.).powi(2) + (p.y / b).powi(2) - 1.).abs() < 1e-12);
        for j in 0..=4 {
            let f = j as f64 / 4.;
            assert!(s.point(u, sign * f * d.norm()).distance(p + d * f) < 1e-12);
        }
    }
    let surface = Surface::Nurbs(s.clone());
    for i in 0..=256 {
        let u = s.u_domain().low + i as f64 * s.u_domain().length() / 256.;
        for v in [0., sign * d.norm()] {
            let p = s.point(u, v);
            let (x, y) = surface.parameters_of(p);
            let gap = p.distance(s.point(x, y));
            assert!(gap < 1e-9, "{u} {v} => {x} {y} miss {gap}");
        }
    }
    part
}

#[test]
fn offsets_of_sweeps_and_spins_use_the_converted_normal() {
    use std::f64::consts::PI;
    let nested = |basis: &str, profile: &str| {
        offset()
            .replace("12 1 19 ", "12 1 20 ")
            .replace("51 41 19 0 1 0 11 40 +0 0 0 0 0 1 1 1 0 0 ", basis)
            .replace(
                "31 23 18 0 21 0 22 0 +",
                &format!("{profile} 141 43 41 43 43 42 31 23 18 0 21 42 22 0 +"),
            )
    };
    let sweep = nested(
        "67 41 19 0 1 0 11 40 +42 0 0 1 ?",
        "31 42 20 0 1 0 23 43 +0 0 0 0 0 1 1 0 0 1",
    );
    let spin = nested(
        "68 41 19 0 1 0 11 40 -42 0 0 0 0 0 1 ????1 0 0 ?",
        "30 42 20 0 1 0 23 43 +1 0 0 0 0 1",
    )
    .replace("+UF41", "-UF41");
    for text in [sweep, spin] {
        check_body(&text, 20. * PI, 28. * PI);
        assert!(read_text(&text.replace("UF41 1", "UF41 -1")).is_err());
        assert!(rewrite_text(&text.replace("43 43 42", "43 43 41")).is_err());
    }
}
