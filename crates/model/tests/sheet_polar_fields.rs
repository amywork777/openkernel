use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Frame, Interval, Transform, Vec3};
use openkernel_model::*;

fn field(u: Interval, v: Interval, value: f64, rational: bool) -> NurbsSurface {
    let direction = |d: Interval| NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, d.low, d.high).unwrap(),
        count: 2,
    };
    NurbsSurface::new(
        direction(u),
        direction(v),
        vec![Vec3::X * value; 4],
        rational.then(|| vec![1., 2., 3., 4.]),
    )
    .unwrap()
}

#[test]
fn polar_constant_fields_keep_the_exact_requested_spherical_patch() {
    let tau = std::f64::consts::TAU;
    let pole = std::f64::consts::FRAC_PI_2;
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
            let before = source.clone();
            for (u0, u1, v0, v1) in [
                (0.3, 1.4, -pole, 0.4),
                (-8., -5.9, 0.2, pole),
                (1.1822563430549629, 6.919696814669343, -pole, pole),
                (-8., -8. + tau, -pole, 0.4),
                (0.3, 1.4, -1.5, 1.5),
            ] {
                let u = Interval::new(u0, u1);
                let v = Interval::new(v0, v1);
                for sheet in [
                    trim_sheet(&source, u, v).unwrap(),
                    extend_sheet(&source, u, v).unwrap(),
                ] {
                    let factor = (u1 - u0) * (v1.sin() - v0.sin());
                    for d in [-0.05, 0., 0.05] {
                        for rational in [false, true] {
                            let distance = d * scale;
                            let result =
                                variable_offset_sheet(&sheet, &field(u, v, distance, rational))
                                    .unwrap();
                            assert!(openkernel_topo::check(&result).is_empty());
                            assert_eq!(result.census(), sheet.census());
                            assert_eq!(result.res_linear(), sheet.res_linear());
                            assert_eq!(
                                result.face_orientation(result.faces().next().unwrap()),
                                sheet.face_orientation(sheet.faces().next().unwrap())
                            );
                            let r = 2. * scale + distance * if reverse { -1. } else { 1. };
                            let area = factor * r * r;
                            assert!(
                                (mass_properties(&result).unwrap().area - area).abs() / area < 1e-8
                            );
                        }
                    }
                    let incomplete =
                        field(Interval::new(u0, (u0 + u1) / 2.), v, 0.01 * scale, false);
                    assert!(variable_offset_sheet(&sheet, &incomplete).is_err());
                    let collapse = field(u, v, -3. * scale * if reverse { -1. } else { 1. }, false);
                    assert!(variable_offset_sheet(&sheet, &collapse).is_err());
                }
            }
            openkernel_topo::compare(&source, &before).unwrap();
        }
    }
}
