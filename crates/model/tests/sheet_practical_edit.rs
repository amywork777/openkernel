use openkernel_geom::{KnotVector, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::*;

fn curved_support() -> NurbsSurface {
    let p = [0., 0., 1.];
    let b = [0., 0.5, 0.];
    let dir = openkernel_geom::NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    NurbsSurface::new(
        dir.clone(),
        dir,
        (0..3)
            .flat_map(|i| {
                (0..3).map(move |j| {
                    Vec3::new(
                        i as f64 / 2.,
                        j as f64 / 2.,
                        0.2 * p[i] + 0.3 * p[j] + 0.1 * b[i] * b[j],
                    )
                })
            })
            .collect(),
        None,
    )
    .unwrap()
}

#[test]
fn support_edits_preserve_imported_orientation_resolution_and_notes() {
    use openkernel_math::Interval;
    use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind, Sense};
    let s = curved_support();
    for reverse in [false, true] {
        for support_negative in [false, true] {
            let mut source = surface_sheet(
                &s.clone().into(),
                Interval::new(0.2, 0.8),
                Interval::new(0.2, 0.8),
            )
            .unwrap();
            if reverse {
                source.reverse_orientation();
            }
            let face = source.faces().next().unwrap();
            if support_negative {
                let sid = source.add_surface(s.clone(), Sense::Negative);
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
                    "surface-zone",
                    1,
                    &[OwnerKind::Face],
                    vec![FieldKind::Int],
                ))
                .unwrap();
            source
                .add_attribute(def, face, vec![FieldValue::Ints(vec![17])])
                .unwrap();
            source.set_resolution(1000., 2e-8).unwrap();
            let original = source.clone();
            for edit in [
                trim_sheet(&source, Interval::new(0.3, 0.7), Interval::new(0.3, 0.7)),
                extend_sheet(&source, Interval::new(0.1, 0.9), Interval::new(0.1, 0.9)),
                extend_sheet(&source, Interval::new(-0.1, 0.8), Interval::new(0.2, 1.2)),
                extend_sheet_g2(&source, Interval::new(-0.1, 0.8), Interval::new(0.2, 1.2)),
                untrim_sheet(&source),
            ] {
                let edited = edit.unwrap();
                let f = edited.faces().next().unwrap();
                assert_eq!(edited.face_orientation(f), source.face_orientation(face));
                assert_eq!(edited.res_linear(), source.res_linear());
                assert_eq!(edited.attributes_of(f).len(), 1);
                assert!(openkernel_topo::check(&edited).is_empty());
            }
            openkernel_topo::compare(&source, &original).unwrap();
        }
    }
}

#[test]
fn analytic_imported_faces_trim_and_extend_in_native_parameters() {
    use openkernel_math::{Frame, Interval};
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
    let source = extract_sheet(&solid, &[face]).unwrap();
    let part = trim_sheet(&source, Interval::new(0.2, 1.2), Interval::new(0.5, 2.)).unwrap();
    assert!((mass_properties(&part).unwrap().area - 3.).abs() < 1e-8);
    let grown = extend_sheet(&part, Interval::new(0.1, 1.6), Interval::new(-1., 4.)).unwrap();
    assert!((mass_properties(&grown).unwrap().area - 15.).abs() < 1e-8);
    let full = trim_sheet(
        &source,
        Interval::new(0., std::f64::consts::TAU),
        Interval::new(0., 3.),
    )
    .unwrap();
    assert!((mass_properties(&full).unwrap().area - 12. * std::f64::consts::PI).abs() < 1e-8);
}
