//! Analytic STEP offsets in both directions, using simpler equivalent
//! supports as independent references.
use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cone, cylinder, mass_properties, torus};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, Body};

fn replace(file: &str, name: &str, old: &str, new: &str, d: f64) -> String {
    let original = file
        .lines()
        .find(|l| l.contains(&format!("={name}(")))
        .unwrap();
    let (id, def) = original.split_once('=').unwrap();
    assert!(def.contains(old), "{def}");
    file.replace(
        original,
        &format!(
            "{id}=OFFSET_SURFACE('',#9000,{d:?},.U.);\n#9000={}",
            def.replace(old, new)
        ),
    )
}

fn verify(body: &Body, file: &str) -> Body {
    let before = mass_properties(body).unwrap();
    let b = read_text(file).unwrap().remove(0);
    assert!(check(&b).is_empty());
    let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
    let step = write_text(&restored, Schema::Ap203).unwrap();
    let copy = read_text(&step).unwrap().remove(0);
    for part in [&b, &copy] {
        let m = mass_properties(part).unwrap();
        assert!((before.volume - m.volume).abs() < 1e-9, "{m:?}");
        assert!((before.area - m.area).abs() < 1e-9);
        assert!(before.centre.distance(m.centre) < 1e-9);
    }
    b
}

#[test]
fn conical_parallel_distance_is_perpendicular_to_the_generator() {
    let f = Frame::from_z(Vec3::new(7., -2., 3.), Vec3::new(3., -1., 5.)).unwrap();
    for (base, top) in [(5., 2.), (2., 5.)] {
        let b = cone(&f, base, top, 4.).unwrap();
        let original = write_text(&b, Schema::Ap214).unwrap();
        for (r, d) in [(4., 0.8), (6., -0.8)] {
            // cos(angle) = 4/5. At a fixed axial station the change
            // in radius is d/cos(angle), hence +1 or -1.
            let file = replace(
                &original,
                "CONICAL_SURFACE",
                ",5.0,",
                &format!(",{r:?},"),
                d,
            );
            let offset = verify(&b, &file);
            let c = offset
                .surfaces()
                .find_map(|s| match offset.surface(s).def.as_basic()? {
                    Surface::Cone(c) => Some(c),
                    _ => None,
                })
                .unwrap();
            let wide = if base > top {
                f.origin()
            } else {
                f.point(0., 0., 4.)
            };
            assert!((c.radius - r - 0.8 * d).abs() < 1e-12);
            assert!(c.point.distance(wide - c.axis * (0.6 * d)) < 1e-12);
        }
    }
}

#[test]
fn simple_offsets_and_metric_lengths() {
    let f = Frame::world();
    for (b, name, r, d) in [
        (
            cylinder(&f, 2., 3.).unwrap(),
            "CYLINDRICAL_SURFACE",
            2.,
            -0.5,
        ),
        (torus(&f, 4., 1.).unwrap(), "TOROIDAL_SURFACE", 1., 0.5),
    ] {
        let original = write_text(&b, Schema::Ap214).unwrap();
        let file = replace(
            &original,
            name,
            &format!(",{r:?});"),
            &format!(",{:?});", r - d),
            d,
        );
        verify(&b, &file);
    }
    let sphere = include_str!("corpus/metric-sphere.stp");
    let file = replace(sphere, "SPHERICAL_SURFACE", "2.5E1", "20.", 5.);
    verify(&read_text(sphere).unwrap()[0], &file);
    let disc = include_str!("corpus/disc.stp").replace(
        "#8=PLANE('',#1);",
        "#8=OFFSET_SURFACE('',#91,0.25,.F.);
            #91=PLANE('',#92);
            #92=AXIS2_PLACEMENT_3D('',#93,$,$);
            #93=CARTESIAN_POINT('',(0.,0.,-0.25));",
    );
    let b = read_text(&disc).unwrap().remove(0);
    let Surface::Plane(p) = b
        .surface(b.surfaces().next().unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(p.point, Vec3::ZERO);
}

#[test]
fn invalid_offsets_do_not_create_substitute_surfaces() {
    let sphere = include_str!("corpus/metric-sphere.stp");
    for (base, d) in [("0.", 25.), ("25.", -25.), ("25.", -30.)] {
        let file = replace(sphere, "SPHERICAL_SURFACE", "2.5E1", base, d);
        assert!(read_text(&file).is_err());
    }
    let file = replace(sphere, "SPHERICAL_SURFACE", "2.5E1", "20.", 5.);
    for bad in [
        file.replace("#9000,", "#50,"),
        file.replace(".U.", ".T."),
        file.replace(".U.", ".MAYBE."),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn spline_shell_planar_caps_keep_mass_across_two_step_generations() {
    use openkernel_geom::{Curve, KnotVector, NurbsCurve};
    use openkernel_math::Transform;
    use openkernel_model::{copy_under, hollow, loft, LoftOptions};
    for (w, h, q, x, y, wall) in [
        (
            0.0033826629172765053,
            0.007362709331620194,
            0.8932532182492228,
            -0.00034929203650755475,
            0.000408975807004351,
            0.00003206410334734884,
        ),
        (
            0.004042917584346536,
            0.010160138012869632,
            1.0339818114691532,
            -0.0015006411825268435,
            0.001350565408255156,
            0.000019120458115157415,
        ),
        // Thin tapered shell with trims crossing narrow surface-knot spans.
        (
            0.1275082193521926,
            0.4790618103981685,
            2.5387556533450986,
            0.05628305657010557,
            0.017704284933021214,
            0.0005461888713202386,
        ),
    ] {
        let section = |z, scale| {
            let points = (0..15)
                .map(|i| {
                    let a = std::f64::consts::TAU * ((i + 11) % 12) as f64 / 12.;
                    let r = w * scale * (1. + (0.04 + 0.02 * q) * (3. * a).cos());
                    Vec3::new(r * a.cos(), r * a.sin(), z)
                })
                .collect();
            Curve::Nurbs(
                NurbsCurve::new(
                    3,
                    KnotVector::new((0..19).map(|i| i as f64 - 3.).collect()).unwrap(),
                    points,
                    None,
                )
                .unwrap(),
            )
        };
        let source = loft(
            &[section(0., 1.), section(h, 0.7 + 0.05 * q)],
            &LoftOptions::default(),
        )
        .unwrap();
        let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
            .unwrap()
            .then(&Transform::translation(Vec3::new(x, y, h)));
        let body = hollow(&copy_under(&source, &t), wall, &[]).unwrap();
        let before = mass_properties(&body).unwrap();
        let reflection = Transform::reflection(Vec3::new(x, y, h), Vec3::new(2., -1., 3.)).unwrap();
        let reflected = mass_properties(&copy_under(&body, &reflection)).unwrap();
        assert!(
            (before.volume / reflected.volume - 1.).abs() < 1e-8,
            "{before:?} != {reflected:?}"
        );
        assert!((before.area / reflected.area - 1.).abs() < 1e-8);
        assert!(reflection.point(before.centre).distance(reflected.centre) < 1e-9);
        let mut copy = body;
        for _ in 0..2 {
            let text = write_text(&copy, Schema::Ap214).unwrap();
            copy = read_text(&text).unwrap().remove(0);
            assert_eq!(check(&copy), []);
            let after = mass_properties(&copy).unwrap();
            assert!(
                (after.volume / before.volume - 1.).abs() < 1e-8,
                "{before:?} != {after:?}"
            );
            assert!((after.area / before.area - 1.).abs() < 1e-8);
            assert!(after.centre.distance(before.centre) < 1e-9);
        }
    }
}
