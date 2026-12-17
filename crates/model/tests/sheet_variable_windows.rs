use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Frame, Interval, Vec3};
use openkernel_model::*;

fn support(body: &Body) -> &Surface {
    body.surface(body.face(body.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
}
fn field(u: Interval, v: Interval, values: [f64; 4]) -> NurbsSurface {
    let direction = |domain: Interval| NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, domain.low, domain.high).unwrap(),
        count: 2,
    };
    NurbsSurface::new(
        direction(u),
        direction(v),
        values.into_iter().map(|d| Vec3::X * d).collect(),
        None,
    )
    .unwrap()
}
fn controls() -> Vec<Body> {
    [
        cylinder(&Frame::world(), 2., 3.).unwrap(),
        cone(&Frame::world(), 2., 1., 3.).unwrap(),
        torus(&Frame::world(), 3., 1.).unwrap(),
    ]
    .into_iter()
    .map(|solid| {
        let face = solid
            .faces()
            .find(|&f| {
                matches!(
                    solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Cylinder(_) | Surface::Cone(_) | Surface::Torus(_))
                )
            })
            .unwrap();
        extract_sheet(&solid, &[face]).unwrap()
    })
    .collect()
}
fn check_samples(source: &Body, offset: &Body, distances: &NurbsSurface, reverse: bool) {
    let (u, v) = (distances.u_domain(), distances.v_domain());
    for i in 0..17 {
        for j in 0..19 {
            let a = u.low + u.length() * i as f64 / 16.;
            let b = v.low + v.length() * j as f64 / 18.;
            let s = support(source);
            let expected = s.point(a, b)
                + s.normal(a, b).unwrap()
                    * distances.point(a, b).x
                    * if reverse { -1. } else { 1. };
            assert!(support(offset).point(a, b).distance(expected) <= source.res_linear() * 0.5);
        }
    }
    assert!(openkernel_topo::check(offset).is_empty());
    assert_eq!(
        offset.face_orientation(offset.faces().next().unwrap()),
        source.face_orientation(source.faces().next().unwrap())
    );
}
#[test]
fn finite_periodic_support_windows_do_not_force_seam_closure() {
    let (u, v) = (Interval::new(0.2, 1.4), Interval::new(0.2, 1.2));
    for s in controls() {
        for reverse in [false, true] {
            let mut source = trim_sheet(&s, u, v).unwrap();
            source.set_resolution(100., 1e-6).unwrap();
            if reverse {
                source.reverse_orientation();
            }
            for values in [[0.03; 4], [0.01, 0.02, 0.03, 0.04]] {
                let distances = field(u, v, values);
                let offset = variable_offset_sheet(&source, &distances).unwrap();
                check_samples(&source, &offset, &distances, reverse);
                let Surface::Nurbs(fit) = support(&offset) else {
                    unreachable!()
                };
                assert!(!fit.u_range().periodic && !fit.v_range().periodic);
            }
        }
    }
}
#[test]
fn full_turn_keeps_periodic_seam_constraints() {
    let u = Interval::new(0.2, 0.2 + std::f64::consts::TAU);
    let v = Interval::new(0.2, 1.2);
    let mut source = trim_sheet(&controls()[0], u, v).unwrap();
    source.set_resolution(100., 1e-6).unwrap();
    let distances = field(u, v, [0.01, 0.02, 0.01, 0.02]);
    let offset = variable_offset_sheet(&source, &distances).unwrap();
    check_samples(&source, &offset, &distances, false);
    let Surface::Nurbs(fit) = support(&offset) else {
        unreachable!()
    };
    assert!(fit.u_range().periodic);
    assert!(!fit.v_range().periodic);
    assert!(variable_offset_sheet(&source, &field(u, v, [0., 0., 0.1, 0.1])).is_err());
}

#[test]
fn torus_windows_keep_only_the_complete_direction_periodic() {
    let partial = Interval::new(0.2, 1.2);
    let whole = Interval::new(0.2, 0.2 + std::f64::consts::TAU);
    for (u, v, periodic) in [
        (whole, partial, (true, false)),
        (partial, whole, (false, true)),
    ] {
        let mut source = trim_sheet(&controls()[2], u, v).unwrap();
        source.set_resolution(100., 1e-6).unwrap();
        let distances = field(u, v, [0.02; 4]);
        let offset = variable_offset_sheet(&source, &distances).unwrap();
        check_samples(&source, &offset, &distances, false);
        let Surface::Nurbs(fit) = support(&offset) else {
            unreachable!()
        };
        assert_eq!((fit.u_range().periodic, fit.v_range().periodic), periodic);
    }
}
