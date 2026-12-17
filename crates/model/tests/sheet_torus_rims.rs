use openkernel_math::{Frame, Interval, Transform, Vec3};
use openkernel_model::*;

#[test]
fn torus_patch_layers_have_analytic_volume_at_all_scales_and_poses() {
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
            let solid = copy_under(
                &torus(&frame, 3., 1.).unwrap(),
                &Transform::scaling(Vec3::ZERO, scale).unwrap(),
            );
            let base = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
            for reverse in [false, true] {
                let mut source = base.clone();
                if reverse {
                    source.reverse_orientation();
                }
                let before = source.clone();
                for (u0, u1, v0, v1) in [
                    (0.2, 1.4, 0.3, 1.2),
                    (-8., -8. + std::f64::consts::TAU, -0.7, 0.8),
                    (0.3, 1.8, -8., -8. + std::f64::consts::TAU),
                ] {
                    let (u, v) = (Interval::new(u0, u1), Interval::new(v0, v1));
                    for sheet in [
                        trim_sheet(&source, u, v).unwrap(),
                        extend_sheet(&source, u, v).unwrap(),
                    ] {
                        let du = u1 - u0;
                        let dv = v1 - v0;
                        let ds = v1.sin() - v0.sin();
                        let radius = scale;
                        let major = 3. * scale;
                        let area = du * radius * (major * dv + radius * ds);
                        assert!((mass_properties(&sheet).unwrap().area - area).abs() / area < 1e-8);
                        for sign in [-1., 1.] {
                            let distance = sign * 0.05 * scale;
                            let r = radius + distance * if reverse { -1. } else { 1. };
                            let volume = du
                                * (major * dv * (r * r - radius * radius) / 2.
                                    + ds * (r.powi(3) - radius.powi(3)) / 3.)
                                    .abs();
                            let layer = thicken_sheet(&sheet, distance).unwrap();
                            assert!(openkernel_topo::check(&layer).is_empty());
                            assert!(layer.kind() == openkernel_topo::BodyKind::Solid);
                            assert_eq!(layer.res_linear(), sheet.res_linear());
                            let actual = mass_properties(&layer).unwrap().volume;
                            assert!((actual-volume).abs()/volume < 1e-7,
                                "scale={scale} reverse={reverse} u={u:?} v={v:?} d={distance} relative={}",
                                (actual-volume).abs()/volume);
                        }
                    }
                }
                openkernel_topo::compare(&source, &before).unwrap();
            }
        }
    }
}
