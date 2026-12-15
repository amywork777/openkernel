//! A circular rim is closed in model space despite an open UV segment.
use openkernel_geom::{Circle, Curve, NurbsCurve, SpCurve, Surface, TrimmedCurve};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cylinder, mass_properties};
use openkernel_topo::Sense;
use std::f64::consts::TAU;

fn rim(shift: f64, tapered: bool) {
    let mut b = if tapered {
        openkernel_model::cone(&Frame::world(), 3., 2., 3.).unwrap()
    } else {
        cylinder(&Frame::world(), 2., 3.).unwrap()
    };
    let e = b
        .edges()
        .find(|&e| b.edge_curve(e).unwrap().0.point(0.).z == 3.)
        .unwrap();
    b.set_edge_curve(e, None);
    b.set_edge_tolerance(e, Some(1e-6)).unwrap();
    for f in b.edge(e).fins.clone() {
        let face = b.face(b.fin_face(f));
        let surface = b
            .surface(face.surface.unwrap())
            .def
            .as_basic()
            .unwrap()
            .clone();
        let (uv, sense) = match surface {
            Surface::Cylinder(_) => (
                NurbsCurve::segment(Vec3::new(0., 3., 0.), Vec3::new(TAU, 3., 0.)).unwrap(),
                Sense::Negative,
            ),
            Surface::Cone(_) => (
                NurbsCurve::segment(Vec3::new(0., -3., 0.), Vec3::new(TAU, -3., 0.)).unwrap(),
                Sense::Negative,
            ),
            Surface::Plane(_) => (
                NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.).unwrap())
                    .unwrap(),
                Sense::Positive,
            ),
            _ => panic!(),
        };
        let sp = SpCurve::new(surface, uv).unwrap();
        let d = sp.range().interval;
        let shift = if sense.is_positive() {
            0.
        } else {
            shift * d.length()
        };
        let trim = TrimmedCurve::new(Curve::Sp(sp), d.low - shift, d.high - shift).unwrap();
        let c = b.add_curve(trim, sense);
        b.set_fin_curve(f, Some(c));
    }
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&text).unwrap().remove(0);
    openkernel_topo::compare(&b, &copy).unwrap();
    for f in copy.fins().filter(|&f| copy.fin(f).curve.is_some()) {
        let (curve, _) = copy.fin_curve(f).unwrap();
        let interval = copy.fin_interval(f).unwrap();
        for i in 0..=64 {
            let p = curve.point(interval.at(i as f64 / 64.));
            assert!((p.x.hypot(p.y) - 2.).abs() < 1e-12);
            assert!((p.z - 3.).abs() < 1e-12);
        }
    }
    let before = mass_properties(&b).unwrap();
    let m = mass_properties(&copy).unwrap();
    assert!((before.volume - m.volume).abs() < 1e-10);
    assert!((before.area - m.area).abs() < 1e-10);
    if tapered {
        assert!((m.volume - 9.5 * TAU).abs() < 1e-8);
        return;
    }
    assert!((m.volume - 6. * TAU).abs() < 1e-8, "volume {}", m.volume);
    assert!((m.area - 10. * TAU).abs() < 1e-8, "area {}", m.area);
}
#[test]
fn full_tolerant_rim_across_the_cylinder_seam() {
    rim(0., false);
    rim(0.25, false);
}

#[test]
fn conical_rim_preserves_longitude_across_the_seam() {
    rim(0.25, true);
}

fn spun_rim() -> String {
    include_str!("corpus/swept-rim.x_t")
        .replace("12 1 24 0", "12 1 25 0")
        .replace("31 17 5 0 15 19 30 44 +", "31 17 5 0 15 19 30 0 +")
        .replace(
            "31 18 6 0 1 0 0 0 +",
            "30 45 25 0 1 0 18 44 +2 0 0 0 0 1 31 18 6 0 1 45 0 0 +",
        )
        .replace(
            "67 23 13 0 10 0 22 38 -17 0 0 -1 ?141 44 23 44 44 17",
            "68 23 13 0 10 0 22 38 -45 0 0 0 0 0 1 ????1 0 0 ?141 44 23 44 44 45",
        )
        .replace("0 -3 6.283185307179586 -3", "3 0 3 6.283185307179586")
}

#[test]
fn reversed_sweep_and_spun_line_preserve_the_upper_rim() {
    for file in [include_str!("corpus/swept-rim.x_t"), spun_rim().as_str()] {
        let body = openkernel_xt::read_text(file).unwrap().remove(0);
        let saved = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        openkernel_topo::compare(&body, &openkernel_xt::read_text(&saved).unwrap()[0]).unwrap();
        let mass = mass_properties(&body).unwrap();
        assert!((mass.volume - 6. * TAU).abs() < 1e-8);
        assert_eq!(
            body.fins().filter(|&f| body.fin(f).curve.is_some()).count(),
            2
        );
        for f in body.fins().filter(|&f| body.fin(f).curve.is_some()) {
            let (curve, _) = body.fin_curve(f).unwrap();
            let span = body.fin_interval(f).unwrap();
            for i in 0..=32 {
                let p = curve.point(span.at(i as f64 / 32.));
                assert!((p.x.hypot(p.y) - 2.).abs() < 1e-12 && (p.z - 3.).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn spun_frustum_rim_uses_axial_height_from_either_profile_limit() {
    // Generator (2.6,0,2.2) + t(-.6,0,.8) reaches the rim at t=1
    // and crosses the axis at t=13/3. The lower radius is 4.25.
    let file = spun_rim()
        .replace("0 0 1 1 0 0 2e0\n 30 45", "0 0 1 1 0 0 4.25\n 30 45")
        .replace("+2 0 0 0 0 1 31", "+2.6 0 2.2 -.6 0 .8 31")
        .replace(
            "????1 0 0 ?",
            "?0 0 5.666666666666667 ?4.333333333333333 1 0 0 ?",
        )
        .replace("3 0 3 6.283185307179586", "1 0 1 6.283185307179586");
    let reversed = file
        .replace("-45 0 0 0", "+45 0 0 0")
        .replace(
            "?0 0 5.666666666666667 ?4.333333333333333 ",
            "0 0 5.666666666666667 ?-4.333333333333333 ?",
        )
        .replace("-.6 0 .8", ".6 0 -.8")
        .replace("1 0 1 6.283185307179586", "-1 0 -1 6.283185307179586");
    for text in [file, reversed] {
        let b = openkernel_xt::read_text(&text).unwrap().remove(0);
        let volume = mass_properties(&b).unwrap().volume;
        assert!(
            (volume - std::f64::consts::PI * (4.25 * 4.25 + 8.5 + 4.)).abs() < 1e-8,
            "{volume}"
        );
        let saved = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        openkernel_topo::compare(&b, &openkernel_xt::read_text(&saved).unwrap()[0]).unwrap();
    }
}

#[test]
fn spun_meridians_carry_an_upper_rim_with_a_shifted_profile_origin() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let h = 1.5_f64;
    for major in [0., 1.75] {
        let radius = h.hypot(2. - major);
        let latitude = (h / radius).asin();
        for sign in [-1., 1.] {
            let t = FRAC_PI_2 + sign * latitude;
            let limits = if major == 0. {
                format!(
                    "0 0 {} 0 0 {} 0 {PI} ",
                    h - sign * radius,
                    h + sign * radius
                )
            } else {
                "????".to_owned()
            };
            let text = spun_rim()
                .replace(
                    "30 45 25 0 1 0 18 44 +2 0 0 0 0 1",
                    &format!(
                        "31 45 25 0 1 0 18 44 +{major} 0 {h} 0 {} 0 0 0 {} {radius}",
                        -sign, -sign
                    ),
                )
                .replace("????1 0 0 ?", &format!("{limits}1 0 0 ?"))
                .replace(
                    "-45 0 0 0",
                    if sign < 0. { "+45 0 0 0" } else { "-45 0 0 0" },
                )
                .replace("3 0 3 6.283185307179586", &format!("{t} 0 {t} {TAU}"));
            let b = openkernel_xt::read_text(&text).unwrap().remove(0);
            let saved = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
            openkernel_topo::compare(&b, &openkernel_xt::read_text(&saved).unwrap()[0]).unwrap();
            // Integrate pi (major + sqrt(radius² - z²))² between the flat ends.
            let expected = PI
                * (2. * h * (major * major + radius * radius) - 2. * h.powi(3) / 3.
                    + 2. * major * (h * (2. - major) + radius * radius * latitude));
            let volume = mass_properties(&b).unwrap().volume;
            assert!(
                (volume - expected).abs() < 1e-8,
                "{major} {sign} {volume} {expected}"
            );
        }
    }
}
