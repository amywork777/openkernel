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
