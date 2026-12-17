use openkernel_geom::Surface;
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::*;
use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind, Sense};

fn support(body: &Body) -> &Surface {
    body.surface(body.face(body.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
}

#[test]
fn complete_analytic_offsets_preserve_closed_topology_and_oriented_normals() {
    for scale in [0.01, 1., 100.] {
        for frame in [
            Frame::world(),
            Frame::new(
                Vec3::new(2., -3., 4.),
                Vec3::new(1., 2., 3.).normalized().unwrap(),
                Vec3::new(2., -1., 0.).normalized().unwrap(),
            )
            .unwrap(),
        ] {
            for solid in [sphere(&frame, 2.).unwrap(), torus(&frame, 3., 1.).unwrap()] {
                let mut solid = copy_under(&solid, &Transform::scaling(Vec3::ZERO, scale).unwrap());
                solid.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
                let base = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
                for reverse in [false, true] {
                    for negative_support in [false, true] {
                        let mut source = base.clone();
                        if reverse {
                            source.reverse_orientation();
                        }
                        let face = source.faces().next().unwrap();
                        if negative_support {
                            let sid = source.add_surface(support(&source).clone(), Sense::Negative);
                            source.set_face_surface(
                                face,
                                Some(sid),
                                if reverse {
                                    Sense::Positive
                                } else {
                                    Sense::Negative
                                },
                            );
                        }
                        source.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
                        let def = source
                            .add_attribute_def(AttributeDef::new(
                                "zone",
                                1,
                                &[OwnerKind::Face],
                                vec![FieldKind::Int],
                            ))
                            .unwrap();
                        source
                            .add_attribute(def, face, vec![FieldValue::Ints(vec![23])])
                            .unwrap();
                        let before = source.clone();
                        for d in [-0.1, 0., 0.1] {
                            let distance = d * scale;
                            let offset = offset_sheet(&source, distance).unwrap();
                            assert!(openkernel_topo::check(&offset).is_empty());
                            // Imported entity senses can leave an unused source support.
                            // Compare live topology to the original extracted sheet.
                            assert_eq!(offset.census(), base.census());
                            assert_eq!(offset.edges().count(), 0);
                            let f = offset.faces().next().unwrap();
                            assert!(offset.face(f).loops.is_empty());
                            assert_eq!(offset.face_orientation(f), source.face_orientation(face));
                            assert_eq!(offset.attributes_of(f).len(), 1);
                            assert_eq!(offset.res_linear(), source.res_linear());
                            for i in 0..17 {
                                for j in 0..19 {
                                    let (u, v) = (i as f64 * 0.4, -1.4 + j as f64 * 0.15);
                                    let s = support(&source);
                                    let expected = s.point(u, v)
                                        + s.normal(u, v).unwrap()
                                            * distance
                                            * if reverse { -1. } else { 1. };
                                    assert!(
                                        support(&offset).point(u, v).distance(expected)
                                            < 1e-10 * scale
                                    );
                                }
                            }
                            let natural_d = distance * if reverse { -1. } else { 1. };
                            let expected = match support(&source) {
                                Surface::Sphere(s) => {
                                    4. * std::f64::consts::PI * (s.radius + natural_d).powi(2)
                                }
                                Surface::Torus(t) => {
                                    4. * std::f64::consts::PI.powi(2)
                                        * t.major_radius
                                        * (t.minor_radius + natural_d)
                                }
                                _ => unreachable!(),
                            };
                            let actual = mass_properties(&offset).unwrap().area;
                            assert!((actual - expected).abs() < expected * 1e-8);
                        }
                        openkernel_topo::compare(&source, &before).unwrap();
                    }
                }
            }
        }
    }
}

#[test]
fn complete_analytic_offsets_still_reject_singular_and_self_intersecting_supports() {
    for (solid, distances) in [
        (
            sphere(&Frame::world(), 2.).unwrap(),
            vec![-2., -3., f64::NAN, f64::INFINITY],
        ),
        (
            torus(&Frame::world(), 3., 1.).unwrap(),
            vec![-1., -2., 2., 3., f64::NAN, f64::INFINITY],
        ),
    ] {
        let sheet = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
        for distance in distances {
            assert!(offset_sheet(&sheet, distance).is_err());
        }
    }
}

#[test]
fn complete_torus_windows_restore_a_closed_face_from_arbitrary_chart_origins() {
    use openkernel_math::Interval;
    for scale in [0.01, 1., 100.] {
        let mut solid = copy_under(
            &torus(&Frame::world(), 3., 1.).unwrap(),
            &Transform::scaling(Vec3::ZERO, scale).unwrap(),
        );
        solid.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
        let base = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
        for reverse in [false, true] {
            let mut source =
                trim_sheet(&base, Interval::new(0.2, 1.4), Interval::new(0.3, 1.2)).unwrap();
            if reverse {
                source.reverse_orientation();
            }
            let before = source.clone();
            for (u0, v0) in [(0., 0.), (0.3, -0.4), (-8., 6.)] {
                let u = Interval::new(u0, u0 + std::f64::consts::TAU);
                let v = Interval::new(v0, v0 + std::f64::consts::TAU);
                for restored in [
                    trim_sheet(&source, u, v).unwrap(),
                    extend_sheet(&source, u, v).unwrap(),
                ] {
                    let face = restored.faces().next().unwrap();
                    assert!(openkernel_topo::check(&restored).is_empty());
                    assert_eq!(restored.census(), base.census());
                    assert_eq!(
                        restored.face_orientation(face),
                        source.face_orientation(source.faces().next().unwrap())
                    );
                    assert_eq!(restored.res_linear(), source.res_linear());
                    let expected = 4. * std::f64::consts::PI.powi(2) * 3. * scale.powi(2);
                    assert!(
                        (mass_properties(&restored).unwrap().area - expected).abs()
                            < expected * 1e-8
                    );
                    assert!(offset_sheet(&restored, 0.1 * scale).is_ok());
                }
            }
            for (u, v) in [
                (
                    Interval::new(0., 7.),
                    Interval::new(0., std::f64::consts::TAU),
                ),
                (
                    Interval::new(0., std::f64::consts::TAU),
                    Interval::new(0., 7.),
                ),
            ] {
                assert!(trim_sheet(&source, u, v).is_err());
                assert!(extend_sheet(&source, u, v).is_err());
            }
            openkernel_topo::compare(&source, &before).unwrap();
        }
    }
}

#[test]
fn spherical_polar_windows_have_only_physical_boundaries() {
    use openkernel_math::Interval;
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    for scale in [0.01, 1., 100.] {
        let frame = Frame::new(
            Vec3::new(2., -3., 4.),
            Vec3::new(1., 2., 3.).normalized().unwrap(),
            Vec3::new(2., -1., 0.).normalized().unwrap(),
        )
        .unwrap();
        let mut solid = copy_under(
            &sphere(&frame, 2.).unwrap(),
            &Transform::scaling(Vec3::ZERO, scale).unwrap(),
        );
        solid.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
        let base = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
        for reverse in [false, true] {
            let mut source =
                trim_sheet(&base, Interval::new(0.2, 1.4), Interval::new(-0.3, 0.4)).unwrap();
            if reverse {
                source.reverse_orientation();
            }
            let face = source.faces().next().unwrap();
            let def = source
                .add_attribute_def(AttributeDef::new(
                    "polar-zone",
                    1,
                    &[OwnerKind::Face],
                    vec![FieldKind::Int],
                ))
                .unwrap();
            source
                .add_attribute(def, face, vec![FieldValue::Ints(vec![23])])
                .unwrap();
            let before = source.clone();
            for (v, edges) in [
                (Interval::new(-FRAC_PI_2, FRAC_PI_2), 0),
                (Interval::new(0.2, FRAC_PI_2), 1),
                (Interval::new(-FRAC_PI_2, -0.2), 1),
                (Interval::new(-0.3, 0.4), 2),
            ] {
                for u0 in [0.3, -8.] {
                    let u = Interval::new(u0, u0 + TAU);
                    for restored in [
                        trim_sheet(&source, u, v).unwrap(),
                        extend_sheet(&source, u, v).unwrap(),
                    ] {
                        assert!(openkernel_topo::check(&restored).is_empty());
                        assert_eq!(restored.edges().count(), edges);
                        let f = restored.faces().next().unwrap();
                        assert_eq!(restored.face_orientation(f), source.face_orientation(face));
                        assert_eq!(restored.attributes_of(f).len(), 1);
                        assert_eq!(restored.res_linear(), source.res_linear());
                        let radius = 2. * scale;
                        let factor = 2. * PI * (v.high.sin() - v.low.sin());
                        let expected = factor * radius.powi(2);
                        assert!(
                            (mass_properties(&restored).unwrap().area - expected).abs()
                                < expected * 1e-8
                        );
                        let distance = 0.05 * scale;
                        let shifted = radius + if reverse { -distance } else { distance };
                        let offset = offset_sheet(&restored, distance).unwrap();
                        assert!(
                            (mass_properties(&offset).unwrap().area - factor * shifted.powi(2))
                                .abs()
                                < expected * 1e-8
                        );
                        let layer = thicken_sheet(&restored, distance).unwrap();
                        assert!(openkernel_topo::check(&layer).is_empty());
                        let volume = factor / 3. * (shifted.powi(3) - radius.powi(3)).abs();
                        assert!(
                            (mass_properties(&layer).unwrap().volume - volume).abs()
                                < volume * 1e-7
                        );
                    }
                }
            }
            for (u, v) in [
                (
                    Interval::new(0., TAU + 0.01),
                    Interval::new(-FRAC_PI_2, FRAC_PI_2),
                ),
                (
                    Interval::new(0., TAU),
                    Interval::new(-FRAC_PI_2 - 0.01, FRAC_PI_2),
                ),
                (
                    Interval::new(0., TAU),
                    Interval::new(-FRAC_PI_2, FRAC_PI_2 + 0.01),
                ),
            ] {
                assert!(trim_sheet(&source, u, v).is_err());
                assert!(extend_sheet(&source, u, v).is_err());
            }
            openkernel_topo::compare(&source, &before).unwrap();
        }
    }
}
