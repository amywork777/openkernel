use openkernel_geom::Surface;
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::*;
fn cap(height: f64) -> Body {
    let ball = sphere(&Frame::world(), 2.).unwrap();
    let clip = block(&Frame::at(Vec3::new(0., 0., height)), 6., 6., 4.).unwrap();
    let cut = intersect(&ball, &clip).unwrap();
    let f = cut
        .faces()
        .find(|&f| {
            matches!(
                cut.surface(cut.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Sphere(_))
            )
        })
        .unwrap();
    extract_sheet(&cut, &[f]).unwrap()
}
#[test]
fn spherical_caps_thicken_through_their_focal_collapse() {
    for h in [-0.8, 0., 0.8] {
        for scale in [0.5, 1., 2.] {
            let pose = Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.6).unwrap())
                .then(&Transform::translation(Vec3::new(3., -4., 2.)));
            let skin = copy_under(&cap(h), &pose);
            for d in [-0.3, -2., -3., 0.3] {
                let solid = thicken_sheet(&skin, d * scale).unwrap();
                assert!(openkernel_topo::check(&solid).is_empty());
                let volume_factor = if d < 0. {
                    8. - (2_f64 + d).max(0.).powi(3)
                } else {
                    (2_f64 + d).powi(3) - 8.
                };
                let expected =
                    2. * std::f64::consts::PI / 3. * (1. - h / 2.) * volume_factor * scale.powi(3);
                assert!(
                    (mass_properties(&solid).unwrap().volume - expected).abs() < 1e-7 * expected,
                    "h{h} d{d} scale{scale}"
                );
            }
        }
    }
}

fn torus_volume(major: f64, minor: f64) -> f64 {
    let pi = std::f64::consts::PI;
    if minor <= major {
        return 2. * pi * pi * major * minor * minor;
    }
    let q = ((minor - major) * (minor + major)).sqrt();
    pi * pi * major * minor * minor
        + 4. * pi * q.powi(3) / 3.
        + 2. * pi * major * major * q
        + 2. * pi * major * minor * minor * (major / minor).asin()
}
#[test]
fn closed_radial_skins_regularize_collapsed_and_overlapping_offsets() {
    for scale in [0.5, 1., 2.] {
        let frame = Frame::from_z(Vec3::new(2., -3., 1.), Vec3::new(1., 2., 3.)).unwrap();
        for source in [
            sphere(&frame, 2. * scale).unwrap(),
            torus(&frame, 3. * scale, scale).unwrap(),
        ] {
            let skin = extract_sheet(&source, &source.faces().collect::<Vec<_>>()).unwrap();
            assert_eq!(skin.kind(), openkernel_topo::BodyKind::Sheet);
            assert_eq!(mass_properties(&skin).unwrap().volume, 0.);
            let spherical = matches!(
                source
                    .surface(source.face(source.faces().next().unwrap()).surface.unwrap())
                    .def
                    .as_basic(),
                Some(Surface::Sphere(_))
            );
            for d in [-3., -2., -0.3, 0.3, 2.5] {
                let result = thicken_sheet(&skin, d * scale).unwrap();
                assert!(openkernel_topo::check(&result).is_empty());
                let measure = |r: f64| {
                    if spherical {
                        4. * std::f64::consts::PI / 3. * r.powi(3)
                    } else {
                        torus_volume(3., r)
                    }
                };
                let r = if spherical { 2. } else { 1. };
                let expected =
                    (measure(r + d.max(0.)) - measure((r + d.min(0.)).max(0.))) * scale.powi(3);
                assert!(
                    (mass_properties(&result).unwrap().volume - expected).abs() < 1e-8 * expected,
                    "spherical{spherical} d{d} scale{scale}"
                );
            }
        }
    }
}

#[test]
fn radial_horn_pinch_is_rejected_but_neighboring_envelopes_are_valid() {
    let source = torus(&Frame::world(), 3., 1.).unwrap();
    let skin = extract_sheet(&source, &source.faces().collect::<Vec<_>>()).unwrap();
    assert!(thicken_sheet(&skin, 2.).is_err());
    for d in [1.99, 2.01] {
        let solid = thicken_sheet(&skin, d).unwrap();
        let expected = torus_volume(3., 1. + d) - torus_volume(3., 1.);
        assert!((mass_properties(&solid).unwrap().volume - expected).abs() < 1e-8 * expected);
    }
    let sewn = sew_sheets(&[&skin]).unwrap();
    assert!((mass_properties(&sewn).unwrap().volume - torus_volume(3., 1.)).abs() < 1e-8);
}

#[test]
fn closed_multiface_skin_keeps_its_shared_edges_without_material() {
    let solid = block(&Frame::world(), 2., 3., 4.).unwrap();
    let skin = extract_sheet(&solid, &solid.faces().collect::<Vec<_>>()).unwrap();
    assert!(openkernel_topo::check(&skin).is_empty());
    assert!(skin.edges().all(|e| skin.edge(e).fins.len() == 2));
    assert_eq!(skin.edges().count(), solid.edges().count());
    assert_eq!(mass_properties(&skin).unwrap().volume, 0.);
    assert!(
        (mass_properties(&sew_sheets(&[&skin]).unwrap())
            .unwrap()
            .volume
            - 24.)
            .abs()
            < 1e-9
    );
}
