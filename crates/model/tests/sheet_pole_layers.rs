use openkernel_math::{Frame, Interval, Transform, Vec3};
use openkernel_model::*;
use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind};

#[test]
fn exact_pole_wedges_thicken_without_degenerate_walls() {
    for scale in [0.01, 1., 100.] {
        let frame = Frame::new(
            Vec3::new(2., -3., 4.),
            Vec3::new(1., 2., 3.).normalized().unwrap(),
            Vec3::new(2., -1., 0.).normalized().unwrap(),
        )
        .unwrap();
        let solid = copy_under(
            &sphere(&frame, 2.).unwrap(),
            &Transform::scaling(Vec3::ZERO, scale).unwrap(),
        );
        let base = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
        for reverse in [false, true] {
            let mut source = base.clone();
            if reverse {
                source.reverse_orientation();
            }
            let face = source.faces().next().unwrap();
            let def = source
                .add_attribute_def(AttributeDef::new(
                    "meridian-zone",
                    1,
                    &[OwnerKind::Face],
                    vec![FieldKind::Int],
                ))
                .unwrap();
            source
                .add_attribute(def, face, vec![FieldValue::Ints(vec![41])])
                .unwrap();
            let before = source.clone();
            for (u0, span) in [
                (0.3, 1.1),
                (-8., 2.1),
                (1.1822563430549629, 5.73744047161438),
            ] {
                let u = Interval::new(u0, u0 + span);
                for (v0, v1) in [
                    (-std::f64::consts::FRAC_PI_2, 0.4),
                    (0.2, std::f64::consts::FRAC_PI_2),
                    (-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2),
                    (-1.5, 1.5),
                ] {
                    let v = Interval::new(v0, v1);
                    for sheet in [
                        trim_sheet(&source, u, v).unwrap_or_else(|e| {
                            panic!("trim scale={scale} reverse={reverse} u0={u0} v={v:?}: {e:?}")
                        }),
                        extend_sheet(&source, u, v).unwrap_or_else(|e| {
                            panic!("extend scale={scale} reverse={reverse} u0={u0} v={v:?}: {e:?}")
                        }),
                    ] {
                        let f = sheet.faces().next().unwrap();
                        assert!(openkernel_topo::check(&sheet).is_empty());
                        assert_eq!(sheet.face_orientation(f), source.face_orientation(face));
                        assert_eq!(sheet.attributes_of(f).len(), 1);
                        assert_eq!(sheet.res_linear(), source.res_linear());
                        let factor = span * (v1.sin() - v0.sin());
                        let radius = 2. * scale;
                        let area = factor * radius.powi(2);
                        assert!((mass_properties(&sheet).unwrap().area - area).abs() < area * 1e-8);
                        for sign in [-1., 1.] {
                            let distance = sign * 0.05 * scale;
                            let r = radius + distance * if reverse { -1. } else { 1. };
                            let volume = factor * (r.powi(3) - radius.powi(3)).abs() / 3.;
                            let layer = thicken_sheet(&sheet, distance).unwrap_or_else(|e| panic!("thicken scale={scale} reverse={reverse} u0={u0} v={v:?} distance={distance}: {e:?}"));
                            assert!(openkernel_topo::check(&layer).is_empty());
                            assert_eq!(layer.res_linear(), sheet.res_linear());
                            assert!(layer.kind() == openkernel_topo::BodyKind::Solid);
                            let actual = mass_properties(&layer).unwrap().volume;
                            assert!((actual-volume).abs()/volume < 1e-7,
                                "scale={scale} reverse={reverse} u0={u0} v={v:?} sign={sign} relative={}", (actual-volume).abs()/volume);
                        }
                    }
                }
            }
            openkernel_topo::compare(&source, &before).unwrap();
        }
    }
}
