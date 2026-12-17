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
