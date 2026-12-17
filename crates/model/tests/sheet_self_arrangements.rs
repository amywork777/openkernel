use openkernel_geom::{Circle, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
fn ribbon(rational: bool, scale: f64, pose: &Transform) -> Body {
    let rail = [(-1., 0.), (2., 2.), (-2., 2.), (1., 0.)];
    let s = NurbsSurface::new(
        NurbsDirection {
            degree: 3,
            knots: KnotVector::bezier(3, 0., 1.).unwrap(),
            count: 4,
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        },
        rail.into_iter()
            .flat_map(|(x, y)| {
                [
                    pose.point(Vec3::new(x, y, 0.) * scale),
                    pose.point(Vec3::new(x, y, 1.) * scale),
                ]
            })
            .collect(),
        rational.then(|| vec![1., 1., 1.1, 1.1, 1.1, 1.1, 1., 1.]),
    )
    .unwrap();
    surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap()
}
#[test]
fn a_single_chart_transverse_crossing_is_partitioned_without_discarding_skin() {
    for rational in [false, true] {
        for scale in [0.1, 1., 10.] {
            let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.4)
                .unwrap()
                .then(&Transform::translation(Vec3::new(3., -2., 1.)));
            let skin = ribbon(rational, scale, &pose);
            let original = skin.clone();
            let split = arrange_sheet_self_intersections(&skin).unwrap();
            assert_eq!(split.faces().count(), 3);
            assert!(openkernel_topo::check(&split).is_empty());
            assert!(
                (mass_properties(&split).unwrap().area - mass_properties(&skin).unwrap().area)
                    .abs()
                    < 1e-6 * scale * scale
            );
            assert_eq!(mass_properties(&split).unwrap().volume, 0.);
            let mesh = tessellate(&split, &FacetOptions::new(0.01 * scale, 0.15)).unwrap();
            assert!(!mesh.triangles.is_empty());
            assert!(
                mesh.triangles.len() < 20_000,
                "branch switching inflated the mesh"
            );
            openkernel_topo::compare(&skin, &original).unwrap();
        }
    }
}
#[test]
fn arbitrary_outer_trim_and_hole_survive_crossing_partitions() {
    let base = ribbon(false, 1., &Transform::IDENTITY);
    let circle = |r| {
        NurbsCurve::circle(&Circle::new(Vec3::new(0.5, 0.5, 0.), Vec3::Z, Vec3::X, r).unwrap())
            .unwrap()
    };
    let skin =
        trim_sheet_wires(&base, &[vec![circle(0.49)], vec![circle(0.08).reversed()]]).unwrap();
    let split = arrange_sheet_self_intersections(&skin).unwrap();
    assert_eq!(split.faces().count(), 3);
    assert!(openkernel_topo::check(&split).is_empty());
    assert!(
        (mass_properties(&split).unwrap().area - mass_properties(&skin).unwrap().area).abs() < 1e-6
    );
}

#[test]
fn reversed_v_profile_retains_orientation_and_face_tags() {
    use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind};
    let source = ribbon(true, 1., &Transform::IDENTITY);
    let f = source.faces().next().unwrap();
    let openkernel_geom::Surface::Nurbs(n) = source
        .surface(source.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        unreachable!()
    };
    let s = NurbsSurface::new(
        NurbsDirection {
            degree: 1,
            knots: n.v_knots().clone(),
            count: 2,
        },
        NurbsDirection {
            degree: 3,
            knots: n.u_knots().clone(),
            count: 4,
        },
        (0..2)
            .flat_map(|j| (0..4).map(move |i| n.points()[i * 2 + j]))
            .collect(),
        Some(
            (0..2)
                .flat_map(|j| (0..4).map(move |i| n.weights().unwrap()[i * 2 + j]))
                .collect(),
        ),
    )
    .unwrap();
    let mut skin = surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap();
    skin.reverse_orientation();
    let def = skin
        .add_attribute_def(AttributeDef::new(
            "zone",
            1,
            &[OwnerKind::Face],
            vec![FieldKind::Int],
        ))
        .unwrap();
    let face = skin.faces().next().unwrap();
    skin.add_attribute(def, face, vec![FieldValue::Ints(vec![29])])
        .unwrap();
    let result = arrange_sheet_self_intersections(&skin).unwrap();
    assert_eq!(result.faces().count(), 3);
    for face in result.faces() {
        assert_eq!(
            result.face_orientation(face),
            Some(openkernel_topo::Sense::Negative)
        );
        let tags = result.attributes_of(face);
        assert_eq!(tags.len(), 1);
        assert_eq!(
            result.attribute(tags[0]).fields,
            vec![FieldValue::Ints(vec![29])]
        );
    }
    assert!(
        (mass_properties(&result).unwrap().area - mass_properties(&skin).unwrap().area).abs()
            < 1e-6
    );
}

fn nonswept(rational: bool, transposed: bool, scale: f64) -> Body {
    let rail = [(-1., 0.), (2., 2.), (-2., 2.), (1., 0.)];
    let s = NurbsSurface::new(
        NurbsDirection {
            degree: 3,
            knots: KnotVector::bezier(3, 0., 1.).unwrap(),
            count: 4,
        },
        NurbsDirection {
            degree: 2,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            count: 3,
        },
        rail.into_iter()
            .enumerate()
            .flat_map(|(i, (x, y))| {
                (0..3).map(move |j| {
                    Vec3::new(
                        x + 0.15 * (i as f64) * (j as f64)
                            + if j == 1 {
                                0.04 * (i * (3 - i)) as f64
                            } else {
                                0.
                            },
                        y * (1. + 0.2 * j as f64) + if j == 1 { 0.07 * x } else { 0. },
                        j as f64 * 0.5,
                    )
                })
            })
            .collect(),
        rational.then(|| {
            (0..4)
                .flat_map(|i| {
                    (0..3).map(move |j| {
                        1. + 0.01 * i as f64 + 0.02 * j as f64 + 0.005 * (i * j) as f64
                    })
                })
                .collect()
        }),
    )
    .unwrap();
    assert!(s.translation_profile(1e-12).is_none());
    let s = if transposed {
        NurbsSurface::new(
            NurbsDirection {
                degree: s.v_degree(),
                knots: s.v_knots().clone(),
                count: 3,
            },
            NurbsDirection {
                degree: s.u_degree(),
                knots: s.u_knots().clone(),
                count: 4,
            },
            (0..3)
                .flat_map(|j| (0..4).map(move |i| i * 3 + j))
                .map(|k| s.points()[k])
                .collect(),
            s.weights().map(|w| {
                (0..3)
                    .flat_map(|j| (0..4).map(move |i| w[i * 3 + j]))
                    .collect()
            }),
        )
        .unwrap()
    } else {
        s
    };
    let pose = Transform::scaling(Vec3::ZERO, scale)
        .unwrap()
        .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.4).unwrap())
        .then(&Transform::translation(Vec3::new(3., -2., 1.)));
    surface_sheet(
        &s.transformed(&pose).into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap()
}

#[test]
fn nonswept_tensor_crossing_keeps_all_skin() {
    for (rational, transposed, scale) in [(false, false, 1.), (true, true, 3.), (true, false, 30.)]
    {
        let mut skin = nonswept(rational, transposed, scale);
        if transposed {
            skin.reverse_orientation();
        }
        let def = skin
            .add_attribute_def(openkernel_topo::AttributeDef::new(
                "panel-zone",
                1,
                &[openkernel_topo::OwnerKind::Face],
                vec![openkernel_topo::FieldKind::Int],
            ))
            .unwrap();
        let face = skin.faces().next().unwrap();
        skin.add_attribute(def, face, vec![openkernel_topo::FieldValue::Ints(vec![7])])
            .unwrap();
        let original = skin.clone();
        let result = arrange_sheet_self_intersections(&skin).unwrap();
        for face in result.faces() {
            assert_eq!(
                result.face_orientation(face),
                Some(if transposed {
                    openkernel_topo::Sense::Negative
                } else {
                    openkernel_topo::Sense::Positive
                })
            );
            let attrs = result.attributes_of(face);
            assert_eq!(attrs.len(), 1);
            assert_eq!(
                result.attribute(attrs[0]).fields,
                vec![openkernel_topo::FieldValue::Ints(vec![7])]
            );
        }
        openkernel_topo::compare(&skin, &original).unwrap();
        assert!(result.faces().count() > 2);
        let bent_contacts = result
            .edges()
            .filter(|&edge| {
                let Some((mut c, _)) = result.edge_curve(edge) else {
                    return false;
                };
                while let openkernel_geom::Curve::Trimmed(t) = c {
                    c = t.basis();
                }
                let openkernel_geom::Curve::Sp(sp) = c else {
                    return false;
                };
                let uv = sp.uv_curve();
                let a = uv.point(uv.domain().low);
                let b = uv.point(uv.domain().high);
                (a.x - b.x).abs() > 1e-6 && (a.y - b.y).abs() > 1e-6
            })
            .count();
        assert!(
            bent_contacts > 0,
            "grid partition alone does not resolve a crossing"
        );
        assert!(openkernel_topo::check(&result).is_empty());
        let mesh = tessellate(
            &result,
            &FacetOptions::new(0.08 * scale / 30., 8_f64.to_radians()),
        )
        .unwrap();
        assert!(!mesh.triangles.is_empty());
        assert!(
            (mass_properties(&skin).unwrap().area - mass_properties(&result).unwrap().area).abs()
                < 1e-6 * scale * scale
        );
    }
}

#[test]
fn nonswept_curved_outer_trim_and_hole_keep_all_skin() {
    let base = nonswept(true, false, 1.);
    let circle = |r| {
        NurbsCurve::circle(&Circle::new(Vec3::new(0.5, 0.5, 0.), Vec3::Z, Vec3::X, r).unwrap())
            .unwrap()
    };
    let skin =
        trim_sheet_wires(&base, &[vec![circle(0.49)], vec![circle(0.08).reversed()]]).unwrap();
    let original = skin.clone();
    let result = arrange_sheet_self_intersections(&skin).unwrap();
    assert!(openkernel_topo::check(&result).is_empty());
    assert!(
        (mass_properties(&skin).unwrap().area - mass_properties(&result).unwrap().area).abs()
            < 1e-6
    );
    openkernel_topo::compare(&skin, &original).unwrap();
}

#[test]
fn regular_tangential_self_contact_is_partitioned() {
    // x=t(t²-1/2), y=(t²-1/2)², t=2u-1. Both distinct preimages
    // at t=±sqrt(1/2) are regular with parallel tangents.
    let rail = [
        (-0.5, 0.25),
        (0.75, -0.75),
        (0., 19. / 12.),
        (-0.75, -0.75),
        (0.5, 0.25),
    ];
    let s = NurbsSurface::new(
        NurbsDirection {
            degree: 4,
            knots: KnotVector::bezier(4, 0., 1.).unwrap(),
            count: 5,
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        },
        rail.into_iter()
            .flat_map(|(x, y)| [Vec3::new(x, y, 0.), Vec3::new(x, y, 1.)])
            .collect(),
        None,
    )
    .unwrap();
    let (rail, _, _) = s.translation_profile(1e-12).unwrap();
    let contacts = openkernel_geom::projected_spline_contacts(
        &rail.restricted(0., 0.25).unwrap(),
        &rail.restricted(0.75, 1.).unwrap(),
        Vec3::Z,
        1e-8,
    )
    .unwrap();
    assert_eq!(contacts.len(), 1);
    for (a, b) in contacts {
        assert!(
            rail.point(a).x.abs() < 1e-8,
            "poorly located tangent root: {a}"
        );
        assert!(
            rail.point(b).x.abs() < 1e-8,
            "poorly located tangent root: {b}"
        );
    }
    let skin = surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap();
    let result = arrange_sheet_self_intersections(&skin).unwrap();
    assert_eq!(result.faces().count(), 3);
    assert!(openkernel_topo::check(&result).is_empty());
    assert!(
        (mass_properties(&skin).unwrap().area - mass_properties(&result).unwrap().area).abs()
            < 1e-6
    );
}
