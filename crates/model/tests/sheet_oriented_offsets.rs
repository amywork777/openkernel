use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Plane, Surface};
use openkernel_math::{Frame, Interval, Vec3};
use openkernel_model::*;
use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind, Sense};

fn support(body: &Body) -> &Surface {
    body.surface(body.face(body.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
}
fn examples() -> Vec<Body> {
    let plane = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    let solid = cylinder(&Frame::world(), 2., 3.).unwrap();
    let face = solid
        .faces()
        .find(|&f| {
            matches!(
                solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cylinder(_))
            )
        })
        .unwrap();
    let cylinder = trim_sheet(
        &extract_sheet(&solid, &[face]).unwrap(),
        Interval::new(0.2, 1.2),
        Interval::new(0.2, 1.2),
    )
    .unwrap();
    let d = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let surface = NurbsSurface::new(
        d.clone(),
        d,
        (0..3)
            .flat_map(|i| {
                (0..3).map(move |j| Vec3::new(i as f64, j as f64, 0.03 * (i * i + j * j) as f64))
            })
            .collect(),
        None,
    )
    .unwrap();
    let spline = surface_sheet(
        &surface.into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    vec![plane, cylinder, spline]
}
#[test]
fn imported_senses_offset_and_thicken_along_the_oriented_normal() {
    for base in examples() {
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
                source.set_resolution(100., 1e-7).unwrap();
                let before = source.clone();
                for distance in [-0.03, 0.03] {
                    let offset = offset_sheet(&source, distance).unwrap();
                    let f = offset.faces().next().unwrap();
                    assert_eq!(offset.face_orientation(f), source.face_orientation(face));
                    assert_eq!(offset.attributes_of(f).len(), 1);
                    assert_eq!(offset.res_linear(), source.res_linear());
                    for i in 0..11 {
                        for j in 0..11 {
                            let (u, v) = (0.25 + i as f64 * 0.05, 0.25 + j as f64 * 0.05);
                            let s = support(&source);
                            let expected = s.point(u, v)
                                + s.normal(u, v).unwrap()
                                    * distance
                                    * if reverse { -1. } else { 1. };
                            assert!(support(&offset).point(u, v).distance(expected) < 1e-7);
                        }
                    }
                    let thick = thicken_sheet(&source, distance).unwrap();
                    let expected =
                        thicken_sheet(&base, distance * if reverse { -1. } else { 1. }).unwrap();
                    let (a, b) = (
                        mass_properties(&thick).unwrap(),
                        mass_properties(&expected).unwrap(),
                    );
                    assert!(a.volume > 0. && (a.volume - b.volume).abs() < 1e-7);
                    assert!(openkernel_topo::check(&thick).is_empty());
                }
                openkernel_topo::compare(&source, &before).unwrap();
            }
        }
    }
}
#[test]
fn variable_displacement_preserves_reversed_support_and_notes() {
    let mut source = examples().pop().unwrap();
    source.reverse_orientation();
    let d = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let field = NurbsSurface::new(
        d.clone(),
        d,
        vec![
            Vec3::X * 0.01,
            Vec3::X * 0.02,
            Vec3::X * 0.03,
            Vec3::X * 0.04,
        ],
        None,
    )
    .unwrap();
    let offset = variable_offset_sheet(&source, &field).unwrap();
    assert_eq!(
        offset.face_orientation(offset.faces().next().unwrap()),
        Some(Sense::Negative)
    );
    for i in 0..13 {
        for j in 0..13 {
            let (u, v) = (i as f64 / 12., j as f64 / 12.);
            let s = support(&source);
            let expected = s.point(u, v) - s.normal(u, v).unwrap() * field.point(u, v).x;
            assert!(support(&offset).point(u, v).distance(expected) < 1e-7);
        }
    }
}
