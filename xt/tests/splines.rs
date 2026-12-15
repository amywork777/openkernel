use openkernel_geom::{Circle, Curve, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_topo::compare;
use openkernel_xt::{read_text, write_text};

fn patch() -> String {
    // The bottom plane is parameterized with u along Y and v along X.
    // The two distinct knot sets have different lengths and domains.
    include_str!("corpus/block.x_t")
        .replace("50 12 11 0 6 13 0 0 +0 0 0 0 0 -1 0 1 0",
            "124 12 11 0 6 13 0 0 +100 0\n 126 100 FF1 1 3 2 1 1 3 2 FFF3 3 101 102 103 104 105\n 45 18 101 0 0 0 2 0 0 0 1 0 2 1 0 0 3 0 2 3 0\n 127 3 102 2 1 2 127 2 103 2 2 128 3 104 0 1 3 128 2 105 0 2")
        .replace("30 36 35 0 24 37 0 0 +0 0 0 0 1 0",
            "134 36 35 0 24 37 0 0 +110 0\n 136 110 2 3 4 2 1 FFT1 111 112 113\n 45 12 111 0 0 0 1 0 3 0 2 0 3 0 1 127 2 112 3 3 128 2 113 0 1")
}

#[test]
fn asymmetric_surface_and_rational_curve() {
    let b = &read_text(&patch()).unwrap()[0];
    let s = b
        .surfaces()
        .find_map(|s| match b.surface(s).def.as_basic()? {
            Surface::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    assert_eq!(s.counts(), (3, 2));
    assert!(s.point(2., 0.5).distance(Vec3::new(0.5, 2., 0.)) < 1e-11);
    let c = b
        .curves()
        .find_map(|c| match b.curve(c).def.as_basic()? {
            Curve::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    assert_eq!(c.weights().unwrap(), &[1., 2., 1.]);
    assert_eq!(c.points()[1], Vec3::new(0., 1.5, 0.));
    let file = write_text(&[b], &Default::default()).unwrap();
    compare(b, &read_text(&file).unwrap()[0]).unwrap();
}

#[test]
fn reject_inconsistent_nets() {
    for (from, to) in [
        ("127 3 102 2 1 2", "127 3 102 2 0 2"),
        ("45 18 101", "45 999999999 101"),
        ("FF1 1 3 2", "FF1 1 2 3"),
        ("FFT1", "FFF1"),
        ("128 2 113 0 1", "128 2 113 0 0"),
        ("0 3 0 2 0 3 0 1 127", "0 3 0 -1 0 3 0 1 127"),
    ] {
        assert!(read_text(&patch().replace(from, to)).is_err(), "{from}");
    }
}

#[test]
fn periodic_rational_mantle_and_rim() {
    let mut bodies = read_text(include_str!("corpus/cylinder.x_t")).unwrap();
    let b = &mut bodies[0];
    let f = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
    let e = b.edges().next().unwrap();
    let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.).unwrap();
    let ring = NurbsCurve::circle(&circle).unwrap();
    let curve = b.add_curve(Curve::Nurbs(ring), openkernel_topo::Sense::Positive);
    b.set_edge_curve(e, Some(curve));
    let line = NurbsCurve::new(
        1,
        KnotVector::new(vec![0., 0., 1., 1.]).unwrap(),
        vec![2. * Vec3::X, Vec3::new(2., 0., 5.)],
        None,
    )
    .unwrap();
    let wall = NurbsSurface::revolve(&line, Vec3::ZERO, Vec3::Z).unwrap();
    let s = b.add_surface(Surface::Nurbs(wall), openkernel_topo::Sense::Positive);
    b.set_face_surface(f, Some(s), openkernel_topo::Sense::Positive);
    let file = write_text(&[b], &Default::default()).unwrap();
    compare(b, &read_text(&file).unwrap()[0]).unwrap();
}

fn derived() -> String {
    patch().replace("+110 0", "+110 115 135 115 2 0").replace(
        "+100 0",
        "+100 106 125 106 0 3 0 2 ????1 BBBB????????0 0 0 0",
    )
}

#[test]
fn optional_classification_records_do_not_change_geometry() {
    let with = read_text(&derived()).unwrap();
    compare(&with[0], &read_text(&patch()).unwrap()[0]).unwrap();
    let file = write_text(&[&with[0]], &Default::default()).unwrap();
    compare(&with[0], &read_text(&file).unwrap()[0]).unwrap();
}

#[test]
fn reject_inconsistent_classification_or_implicit_extension() {
    for (from, to) in [
        ("0 3 0 2 ????1", "0 4 0 2 ????1"),
        ("????1 BBBB", "0 4 0 2 1 BBBB"),
        ("BBBB", "PPBB"),
        ("135 115 2", "135 115 5"),
        ("135 115 2 0", "135 115 2 12"),
        ("+110 115", "+110 106"),
    ] {
        assert!(read_text(&derived().replace(from, to)).is_err(), "{from}");
    }
}

#[test]
fn record_rewrites_enforce_geometry_constraints() {
    use openkernel_xt::rewrite_text;
    let original = patch();
    rewrite_text(&original).unwrap();
    // A ridge at the internal degree-one knot changes the normal.
    let folded = original.replace("0 1 0 2 1 0 0 3 0", "0 1 0.2 2 1 0.2 0 3 0");
    assert_ne!(folded, original);
    assert!(rewrite_text(&folded).is_err());
    // Repeating an interior knot degree+1 times would break C0.
    let disconnected = original
        .replace("100 FF1 1 3 2", "100 FF1 1 4 2")
        .replace("45 18 101", "45 24 101")
        .replace("0 1 0 2 1 0 0 3 0", "0 1 0 2 1 0 0 1 0 2 1 0 0 3 0")
        .replace("127 3 102 2 1 2", "127 3 102 2 2 2");
    assert!(rewrite_text(&disconnected).is_err());
    for invalid in [
        original.replace("0 3 0 2 0 3 0 1 127", "0 3 0 -1 0 3 0 1 127"),
        original.replace("FFT1", "FFF1"),
        original.replace("128 2 113 0 1", "128 2 113 0 0"),
    ] {
        assert!(rewrite_text(&invalid).is_err());
    }
}

#[test]
fn auxiliary_helical_forms_survive_record_rewrite() {
    use openkernel_xt::rewrite_text;
    // Deliberately loose fits to the planar patch and its straight edge.
    // These describe optional classifications, never replacement geometry.
    let model = derived()
        .replace(
            "135 115 2 0",
            "135 115 2 116\n 163 116 -1 0 0 0 1 0 0 0 0 +0 1 3 2",
        )
        .replace(
            "BBBB????????0 0 0 0",
            "BBBB????H???107 0 0 0\n 184 107 0 0 0 1 0 0 -0 1 2 0 6",
        );
    let saved = rewrite_text(&model).unwrap();
    assert_eq!(saved, rewrite_text(&saved).unwrap());
    let original = read_text(&patch()).unwrap().remove(0);
    compare(&original, &read_text(&saved).unwrap()[0]).unwrap();
    let (mut body, forms) = openkernel_xt::read_with_helices(&saved).unwrap().remove(0);
    assert_eq!(forms.len(), 2);
    assert_eq!((forms[0].owner(), forms[1].owner()), (11, 35));
    let s = forms[0].description();
    assert_eq!(s.axis, Vec3::X);
    assert_eq!(s.reference, None);
    assert!(!s.right_handed);
    assert_eq!((s.turns, s.pitch, s.tolerance), ([0., 1.], 2., 6.));
    let c = forms[1].description();
    assert_eq!(c.axis, Vec3::Y);
    assert_eq!(c.axis_origin, -Vec3::X);
    assert_eq!(c.reference, Some(Vec3::ZERO));
    assert!(c.right_handed);
    assert_eq!((c.turns, c.pitch, c.tolerance), ([0., 1.], 3., 2.));
    let file = openkernel_xt::write_with_helices(&[(&body, &forms), (&body, &forms)]).unwrap();
    for (part, copy) in openkernel_xt::read_with_helices(&file).unwrap() {
        compare(&original, &part).unwrap();
        assert_eq!(forms, copy);
    }
    assert!(
        openkernel_xt::write_with_helices(&[(&body, &[forms[0].clone(), forms[0].clone()])])
            .is_err()
    );
    body.transform(&openkernel_math::Transform::scaling(Vec3::ZERO, 2.).unwrap());
    assert!(openkernel_xt::write_with_helices(&[(&body, &forms)]).is_err());
    for (a, b) in [
        ("????H???", "????????"),
        ("H???107", "H???116"),
        ("-0 1 2 0 6", "-0 1 2 1 6"),
        ("+0 1 3 2", "+1 0 3 2"),
        ("-1 0 0 0 1 0", "-1 0 0 0 2 0"),
        ("135 115 2 116", "135 115 2 107"),
    ] {
        let bad = model.replace(a, b);
        assert_ne!(bad, model);
        assert!(rewrite_text(&bad).is_err(), "{a}");
    }
}

#[test]
fn explicit_and_implicit_surface_extensions() {
    use openkernel_xt::rewrite_text;
    let file = |domains: &str| {
        derived().replace(
            "0 3 0 2 ????1 BBBB????????",
            &format!("{domains} 1 BBBBBBBB????"),
        )
    };
    let explicit = file("0.5 2.5 0 2 0 3 0 2");
    let implicit = file("0 3 0 2 -1 4 0 2")
        .replace("3 2 FFF3 3 101", "3 2 TFF3 4 101")
        .replace(
            "45 18 101 0 0 0 2 0 0 0 1 0 2 1 0 0 3 0 2 3 0",
            "45 24 101 0 0 0 1 2 0 0 1 0 2 0 2 4 2 0 2 0 3 0 1 2 3 0 1",
        );
    for input in [&explicit, &implicit] {
        let encoded = rewrite_text(input).unwrap();
        assert_eq!(rewrite_text(&encoded).unwrap(), encoded);
    }
    compare(
        &read_text(&explicit).unwrap()[0],
        &read_text(&patch()).unwrap()[0],
    )
    .unwrap();
    assert!(read_text(&implicit).is_err());
    for bad in [
        file("0 3 0 2 0 2 0 2"),
        file("0 3 0 2 0 4 1 2"),
        file("0 3 0 2 0 2.9 0 2"),
        file("2 1 0 2 0 3 0 2"),
        explicit.replace("BBBBBBBB", "BBBB????"),
        implicit.replace("BBBBBBBB", "BBBBPPBB"),
    ] {
        assert!(rewrite_text(&bad).is_err())
    }
}

#[test]
fn implicit_polynomial_patch_stays_unweighted() {
    let input = derived().replace(
        "0 3 0 2 ????1 BBBB????????",
        "0 3 0 2 -1 4 -2 2.5 1 BBBBBBBB????",
    );
    let encoded = openkernel_xt::rewrite_text(&input).unwrap();
    let body = read_text(&encoded).unwrap().remove(0);
    let net = body
        .surfaces()
        .find_map(|id| match body.surface(id).def.as_basic()? {
            Surface::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    assert!(net.weights().is_none());
    assert_eq!(net.u_knots().as_slice(), &[-1., -1., 1., 4., 4.]);
    assert_eq!(net.v_knots().as_slice(), &[-2., -2., 2.5, 2.5]);
    for u in [-1., 0., 1., 2., 4.] {
        for v in [-2., 0., 1., 2.5] {
            assert!(net.point(u, v).distance(Vec3::new(v, u, 0.)) < 1e-11);
        }
    }
    let explicit = write_text(&[&body], &Default::default()).unwrap();
    compare(&body, &read_text(&explicit).unwrap()[0]).unwrap();
}

#[test]
fn implicit_rational_patch_continues_through_all_four_sides() {
    let file = derived()
        .replace(
            "0 3 0 2 ????1 BBBB????????",
            "0 3 0 2 -0.25 3.25 -0.5 3 1 BBBBBBBB????",
        )
        .replace("3 2 FFF3 3 101", "3 2 TFF3 4 101")
        .replace(
            "45 18 101 0 0 0 2 0 0 0 1 0 2 1 0 0 3 0 2 3 0",
            "45 24 101 0 0 0 1 2 0 0 1 0 2 0 2 4 2 0 2 0 3 0 1 2 3 0 1",
        );
    let bezier = file
        .replace("FF1 1 3 2 1 1 3 2", "FF2 1 3 2 1 1 2 2")
        .replace("127 3 102 2 1 2", "127 2 102 3 3")
        .replace("128 3 104 0 1 3", "128 2 104 0 3")
        .replace("0 2 0 2 4 2 0 2", "0 1.5 0 1.25 2.5 1.5 0 1.25");
    // The uniform quadratic has the same restriction to [0,3].
    // Each end pole of the Bezier net is the average of its two
    // neighbours in the unclamped homogeneous net.
    let uniform = bezier
        .replace("FF2 1 3 2 1 1 2 2", "FF2 1 3 2 1 1 4 2")
        .replace("127 2 102 3 3", "127 4 102 2 1 1 2")
        .replace("128 2 104 0 3", "128 4 104 -3 0 3 6")
        .replace(
            "45 24 101 0 0 0 1 2 0 0 1",
            "45 24 101 0 -1.5 0 .75 1.5 -1.5 0 .75",
        )
        .replace("0 3 0 1 2 3 0 1", "0 4.5 0 .75 1.5 4.5 0 .75");
    for (input, quad) in [(file, false), (bezier, true), (uniform, true)] {
        let rewritten = openkernel_xt::rewrite_text(&input).unwrap();
        let b = read_text(&rewritten).unwrap().remove(0);
        let n = b
            .surfaces()
            .find_map(|id| match b.surface(id).def.as_basic()? {
                Surface::Nurbs(s) => Some(s),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            (
                n.u_domain().low,
                n.u_domain().high,
                n.v_domain().low,
                n.v_domain().high
            ),
            (-0.25, 3.25, -0.5, 3.)
        );
        for u in [-0.25, 0., 0.8, 1., 1.25, 3., 3.25] {
            let y = if quad {
                let t = u / 3.;
                u / (1. + 0.5 * t * (1. - t))
            } else if u <= 1. {
                2. * u / (1. + u)
            } else {
                let t = (u - 1.) * 0.5;
                (2. + t) / (2. - t)
            };
            for v in [-0.5, 0., 0.5, 2., 3.] {
                let p = n.point(u, v);
                assert!(
                    p.distance(Vec3::new(v, y, 0.)) < 1e-11,
                    "{p:?} expected {v} {y}"
                );
            }
        }
        let explicit = write_text(&[&b], &Default::default()).unwrap();
        compare(&b, &read_text(&explicit).unwrap()[0]).unwrap();
    }
}

// With t=u/3 the weighted patch is (v,3t,0) times
// w=3+21(1-t)^2. Extending from t=1 to 2 produces cubic Bernstein
// weights [24,-4,-4,24] although w is positive everywhere.
#[test]
fn positive_denominator_with_mixed_bernstein_coefficients() {
    let data = derived()
        .replace(
            "0 3 0 2 ????1 BBBB????????",
            "0 3 0 2 0 6 0 2 1 BBBBBBBB????",
        )
        .replace(
            "FF1 1 3 2 1 1 3 2 FFF3 3 101",
            "FF3 1 4 2 1 1 2 2 TFF3 4 101",
        )
        .replace("127 3 102 2 1 2", "127 2 102 4 4")
        .replace("128 3 104 0 1 3", "128 2 104 0 3")
        .replace(
            "45 18 101 0 0 0 2 0 0 0 1 0 2 1 0 0 3 0 2 3 0",
            "45 32 101 0 0 0 24 48 0 0 24 0 24 0 10 20 24 0 10 0 6 0 3 6 6 0 3 0 9 0 3 6 9 0 3",
        );
    let encoded = openkernel_xt::rewrite_text(&data).unwrap();
    let body = read_text(&encoded).unwrap().remove(0);
    let patch = body
        .surfaces()
        .find_map(|id| match body.surface(id).def.as_basic()? {
            Surface::Nurbs(s) => Some(s),
            _ => None,
        })
        .unwrap();
    assert_eq!(patch.u_domain().high, 6.);
    for i in 0..=60 {
        let u = i as f64 / 10.;
        for v in [0., 0.5, 1., 2.] {
            assert!(patch.point(u, v).distance(Vec3::new(v, u, 0.)) < 1e-10);
        }
    }
    let explicit = write_text(&[&body], &Default::default()).unwrap();
    compare(&body, &read_text(&explicit).unwrap()[0]).unwrap();
}

#[test]
fn repeated_surface_data_bounds_must_match_net_and_flags() {
    let same = derived().replace(
        "0 3 0 2 ????1 BBBB????????",
        "0 3 0 2 0 3 0 2 1 BBBBBBBB????",
    );
    assert_ne!(same, derived());
    let expected = read_text(&derived()).unwrap();
    let restored = read_text(&same).unwrap();
    compare(&expected[0], &restored[0]).unwrap();
    for bad in [
        same.replace("BBBBBBBB", "BBBBBBBD"),
        same.replace("0 3 0 2 0 3 0 2", "0 4 0 2 0 4 0 2"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}
