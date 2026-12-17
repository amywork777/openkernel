use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Frame, Interval, Transform, Vec3};
use openkernel_model::*;
use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind};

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
fn complete_analytic_constant_fields_preserve_oriented_closed_geometry() {
    for scale in [0.01, 1., 100.] {
        let frame = Frame::new(
            Vec3::new(2., -3., 4.),
            Vec3::new(1., 2., 3.).normalized().unwrap(),
            Vec3::new(2., -1., 0.).normalized().unwrap(),
        )
        .unwrap();
        for (is_sphere, solid) in [
            (true, sphere(&frame, 2.).unwrap()),
            (false, torus(&frame, 3., 1.).unwrap()),
        ] {
            let solid = copy_under(&solid, &Transform::scaling(Vec3::ZERO, scale).unwrap());
            let base = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
            for reverse in [false, true] {
                let mut source = base.clone();
                if reverse {
                    source.reverse_orientation();
                }
                let face = source.faces().next().unwrap();
                let def = source
                    .add_attribute_def(AttributeDef::new(
                        "field-zone",
                        1,
                        &[OwnerKind::Face],
                        vec![FieldKind::Int],
                    ))
                    .unwrap();
                source
                    .add_attribute(def, face, vec![FieldValue::Ints(vec![53])])
                    .unwrap();
                let before = source.clone();
                let u = Interval::new(-8., -8. + std::f64::consts::TAU);
                let v = if is_sphere {
                    Interval::new(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2)
                } else {
                    Interval::new(0.3, 0.3 + std::f64::consts::TAU)
                };
                for d in [-0.05, 0., 0.05] {
                    for rational in [false, true] {
                        let distance = d * scale;
                        let offset =
                            variable_offset_sheet(&source, &field(u, v, distance, rational))
                                .unwrap();
                        assert!(openkernel_topo::check(&offset).is_empty());
                        assert_eq!(offset.edges().count(), 0);
                        assert_eq!(offset.vertices().count(), 0);
                        let f = offset.faces().next().unwrap();
                        assert_eq!(offset.face_orientation(f), source.face_orientation(face));
                        assert_eq!(offset.attributes_of(f).len(), 1);
                        assert_eq!(offset.res_linear(), source.res_linear());
                        let r = (if is_sphere { 2. } else { 1. }) * scale
                            + distance * if reverse { -1. } else { 1. };
                        let area = if is_sphere {
                            4. * std::f64::consts::PI * r * r
                        } else {
                            4. * std::f64::consts::PI.powi(2) * 3. * scale * r
                        };
                        assert!(
                            (mass_properties(&offset).unwrap().area - area).abs() / area < 1e-8
                        );
                    }
                }
                assert!(variable_offset_sheet(
                    &source,
                    &field(Interval::new(0.2, 1.2), v, 0.05 * scale, false)
                )
                .is_err());
                assert!(variable_offset_sheet(
                    &source,
                    &field(
                        u,
                        v,
                        (if is_sphere { -3. * scale } else { 3. * scale })
                            * if reverse { -1. } else { 1. },
                        false
                    )
                )
                .is_err());
                openkernel_topo::compare(&source, &before).unwrap();
            }
        }
    }
}
