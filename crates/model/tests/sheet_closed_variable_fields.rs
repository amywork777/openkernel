use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Frame, Interval, Vec3};
use openkernel_model::*;
use openkernel_topo::{AttributeDef, FieldKind, FieldValue, OwnerKind};

fn support(body: &Body) -> &Surface {
    body.surface(body.face(body.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
}
fn field(u: Interval, v: Interval, mode: usize, scale: f64, rational: bool) -> NurbsSurface {
    let (nu, nv) = (if mode == 1 { 2 } else { 5 }, if mode == 0 { 2 } else { 5 });
    let direction = |n, d: Interval| NurbsDirection {
        degree: n - 1,
        knots: KnotVector::bezier(n - 1, d.low, d.high).unwrap(),
        count: n,
    };
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let bump = (mode == 1 || i == 2) && (mode == 0 || j == 2);
            points.push(Vec3::X * scale * (if bump { 0.07 } else { 0.01 }));
            weights.push(if bump { 2. } else { 1. });
        }
    }
    NurbsSurface::new(
        direction(nu, u),
        direction(nv, v),
        points,
        rational.then_some(weights),
    )
    .unwrap()
}

#[test]
fn smooth_nonconstant_closed_torus_fields_retain_a_loopless_periodic_face() {
    let tau = std::f64::consts::TAU;
    for scale in [0.01, 1., 10.] {
        let frame = Frame::new(
            Vec3::new(3., -2., 1.) * scale,
            Vec3::new(1., 2., 3.).normalized().unwrap(),
            Vec3::new(2., -1., 0.).normalized().unwrap(),
        )
        .unwrap();
        let solid = torus(&frame, 3. * scale, scale).unwrap();
        for reverse in [false, true] {
            let mut source = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
            if reverse {
                source.reverse_orientation();
            }
            let note = source
                .add_attribute_def(AttributeDef::new(
                    "variable-closed-source",
                    1,
                    &[OwnerKind::Face],
                    vec![FieldKind::Int],
                ))
                .unwrap();
            let face = source.faces().next().unwrap();
            source
                .add_attribute(note, face, vec![FieldValue::Ints(vec![53])])
                .unwrap();
            let before = source.clone();
            let u = Interval::new(-8., -8. + tau);
            let v = Interval::new(0.2, 0.2 + tau);
            for mode in 0..3 {
                for rational in [false, true] {
                    let distances = field(u, v, mode, scale, rational);
                    let result = variable_offset_sheet(&source, &distances).unwrap();
                    assert!(openkernel_topo::check(&result).is_empty());
                    assert_eq!(result.census(), source.census());
                    assert_eq!(result.res_linear(), source.res_linear());
                    let face = result.faces().next().unwrap();
                    assert!(result.face(face).loops.is_empty());
                    assert_eq!(
                        result.face_orientation(face),
                        source.face_orientation(source.faces().next().unwrap())
                    );
                    let attrs = result.attributes_of(face);
                    assert_eq!(attrs.len(), 1);
                    assert_eq!(
                        result.attribute(attrs[0]).fields,
                        vec![FieldValue::Ints(vec![53])]
                    );
                    let Surface::Nurbs(fit) = support(&result) else {
                        panic!("expected fitted support")
                    };
                    assert_eq!(fit.is_periodic(), (true, true));
                    for i in 0..=30 {
                        for j in 0..=32 {
                            let (a, b) = (
                                u.low + u.length() * i as f64 / 30.,
                                v.low + v.length() * j as f64 / 32.,
                            );
                            let expected = support(&source).point(a, b)
                                + support(&source).normal(a, b).unwrap()
                                    * distances.point(a, b).x
                                    * if reverse { -1. } else { 1. };
                            assert!(
                                fit.point(a, b).distance(expected) <= source.res_linear() * 0.5
                            );
                        }
                    }
                    assert!(mass_properties(&result).unwrap().area > 0.);
                    openkernel_topo::compare(&source, &before).unwrap();
                }
            }
            assert!(variable_offset_sheet(
                &source,
                &field(Interval::new(0., 1.), v, 0, scale, false)
            )
            .is_err());
            assert!(variable_offset_sheet(
                &source,
                &field(u, Interval::new(0., 1.), 1, scale, false)
            )
            .is_err());
        }
    }
}

#[test]
fn closed_periodic_fits_support_normal_offsets_and_layers() {
    let tau = std::f64::consts::TAU;
    let u = Interval::new(-8., -8. + tau);
    let v = Interval::new(0.2, 0.2 + tau);
    for scale in [0.01, 1., 10.] {
        let solid = torus(&Frame::world(), 3. * scale, scale).unwrap();
        let source = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
        for reverse in [false, true] {
            for mode in 0..3 {
                let mut source =
                    variable_offset_sheet(&source, &field(u, v, mode, scale, false)).unwrap();
                if reverse {
                    source.reverse_orientation();
                }
                let before = source.clone();
                for d in [-0.02 * scale, 0.02 * scale] {
                    let offset = offset_sheet(&source, d).unwrap();
                    assert!(openkernel_topo::check(&offset).is_empty());
                    assert_eq!(offset.census(), source.census());
                    assert_eq!(offset.res_linear(), source.res_linear());
                    assert_eq!(
                        offset.face_orientation(offset.faces().next().unwrap()),
                        source.face_orientation(source.faces().next().unwrap())
                    );
                    for i in 0..=20 {
                        for j in 0..=20 {
                            let (a, b) = (
                                u.low + u.length() * i as f64 / 20.,
                                v.low + v.length() * j as f64 / 20.,
                            );
                            let s = support(&source);
                            let expected = s.point(a, b)
                                + s.normal(a, b).unwrap() * d * if reverse { -1. } else { 1. };
                            assert!(
                                support(&offset).point(a, b).distance(expected)
                                    < source.res_linear()
                            );
                        }
                    }
                    let layer = thicken_sheet(&source, d).unwrap();
                    assert!(openkernel_topo::check(&layer).is_empty());
                    assert_eq!(layer.regions().count(), 3);
                    assert_eq!(layer.shells().count(), 4);
                    assert!(mass_properties(&layer).unwrap().volume > 0.);
                    openkernel_topo::compare(&source, &before).unwrap();
                }
                assert!(
                    offset_sheet(&source, -2. * scale * if reverse { -1. } else { 1. }).is_err()
                );
            }
        }
    }
}

#[test]
fn periodic_fitted_support_windows_restore_complete_faces() {
    let tau = std::f64::consts::TAU;
    let u = Interval::new(-8., -8. + tau);
    let v = Interval::new(0.2, 0.2 + tau);
    for scale in [0.01, 1., 10.] {
        let solid = torus(&Frame::world(), 3. * scale, scale).unwrap();
        let source = extract_sheet(&solid, &[solid.faces().next().unwrap()]).unwrap();
        for reverse in [false, true] {
            let mut fitted = variable_offset_sheet(&source, &field(u, v, 2, scale, false)).unwrap();
            if reverse {
                fitted.reverse_orientation();
            }
            let face = fitted.faces().next().unwrap();
            let def = fitted
                .add_attribute_def(AttributeDef::new(
                    "restored-periodic-fit",
                    1,
                    &[OwnerKind::Face],
                    vec![FieldKind::Int],
                ))
                .unwrap();
            fitted
                .add_attribute(def, face, vec![FieldValue::Ints(vec![71])])
                .unwrap();
            let before = fitted.clone();
            let partial = trim_sheet(
                &fitted,
                Interval::new(u.low + 0.5, u.high - 0.5),
                Interval::new(v.low + 0.4, v.high - 0.4),
            )
            .unwrap();
            assert!(!partial
                .face(partial.faces().next().unwrap())
                .loops
                .is_empty());
            for result in [
                trim_sheet(&fitted, u, v).unwrap(),
                extend_sheet(&partial, u, v).unwrap(),
                untrim_sheet(&partial).unwrap(),
                trim_sheet(
                    &fitted,
                    Interval::new(u.low + tau, u.high + tau),
                    Interval::new(v.low - tau, v.high - tau),
                )
                .unwrap(),
            ] {
                assert!(openkernel_topo::check(&result).is_empty());
                assert_eq!(result.census(), fitted.census());
                assert_eq!(result.res_linear(), fitted.res_linear());
                let new_face = result.faces().next().unwrap();
                assert!(result.face(new_face).loops.is_empty());
                assert_eq!(
                    result.face_orientation(new_face),
                    fitted.face_orientation(face)
                );
                let attrs = result.attributes_of(new_face);
                assert_eq!(attrs.len(), 1);
                assert_eq!(
                    result.attribute(attrs[0]).fields,
                    vec![FieldValue::Ints(vec![71])]
                );
                assert!(
                    (mass_properties(&result).unwrap().area
                        / mass_properties(&fitted).unwrap().area
                        - 1.)
                        .abs()
                        < 1e-7
                );
                for i in 0..=12 {
                    for j in 0..=13 {
                        let a = u.low + u.length() * i as f64 / 12.;
                        let b = v.low + v.length() * j as f64 / 13.;
                        assert!(
                            support(&result)
                                .point(a, b)
                                .distance(support(&fitted).point(a, b))
                                < 1e-13 * scale
                        );
                    }
                }
            }
            assert!(trim_sheet(&fitted, Interval::new(u.low, u.high + 0.1), v).is_err());
            assert!(trim_sheet(&fitted, u, Interval::new(v.low, v.high + 0.1)).is_err());
            openkernel_topo::compare(&fitted, &before).unwrap();
        }
    }
}
