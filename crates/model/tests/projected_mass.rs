use openkernel_geom::{Circle, Cylinder};
use openkernel_math::Vec3;
use openkernel_model::mass_properties;
use openkernel_topo::{check, Body, BodyKind, Sense};

#[test]
fn tolerant_circular_trim_uses_the_speed_of_its_surface_projection() {
    for gap in [-5e-4, 5e-4] {
        let mut body = Body::new(BodyKind::Sheet);
        body.set_resolution(1000., 1e-3).unwrap();
        let shell = body.add_shell(body.exterior());
        let support = body.add_surface(
            Cylinder::new(Vec3::ZERO, Vec3::Z, 1., Vec3::X).unwrap(),
            Sense::Positive,
        );
        let face = body.add_face(Some(support), Sense::Positive, shell, shell);
        for (z, sense) in [(0., Sense::Positive), (2., Sense::Negative)] {
            let c = body.add_curve(
                Circle::new(Vec3::Z * z, Vec3::Z, Vec3::X, 1. + gap).unwrap(),
                Sense::Positive,
            );
            let e = body.add_edge(None, Some(c));
            body.add_loop(face, &[(e, sense)]).unwrap();
        }
        assert!(check(&body).is_empty(), "{:?}", check(&body));
        let m = mass_properties(&body).unwrap();
        assert!(
            (m.area - 4. * std::f64::consts::PI).abs() < 1e-10,
            "{}",
            m.area
        );
        assert!(m.centre.distance(Vec3::Z) < 1e-10);
    }
}

#[test]
fn tolerant_closed_boundary_moments_follow_rigid_motion() {
    use openkernel_geom::Curve;
    use openkernel_math::{Frame, Transform};
    let mut body = openkernel_model::cylinder(&Frame::world(), 1., 2.).unwrap();
    body.set_resolution(1000., 1e-3).unwrap();
    let edge = body.edges().next().unwrap();
    let (Curve::Circle(c), sense) = body.edge_curve(edge).unwrap() else {
        panic!("circle")
    };
    let c = Circle::new(
        c.centre + Vec3::X * 2e-4,
        c.normal,
        c.x_axis,
        c.radius + 3e-4,
    )
    .unwrap();
    let c = body.add_curve(c, sense);
    body.set_edge_curve(edge, Some(c));
    assert!(check(&body).is_empty());
    let before = mass_properties(&body).unwrap();
    let motion = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(4., -3., 2.)));
    body.transform(&motion);
    let after = mass_properties(&body).unwrap();
    assert!((after.volume - before.volume).abs() < 1e-9);
    assert!(
        after.centre.distance(motion.point(before.centre)) < 1e-9,
        "{:?} {:?}",
        after.centre,
        motion.point(before.centre)
    );
}

#[test]
fn tolerant_spline_trims_close_their_parameter_gap() {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Surface};
    use openkernel_math::Interval;
    let s = NurbsSurface::new(
        NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::new(vec![0., 0., 1., 1.]).unwrap(),
        },
        NurbsDirection {
            degree: 2,
            count: 3,
            knots: KnotVector::new(vec![0., 0., 0., 1., 1., 1.]).unwrap(),
        },
        vec![
            Vec3::new(0., 0., 0.),
            Vec3::new(0., 0.5, 0.),
            Vec3::new(0., 1., 1.),
            Vec3::new(1., 0., 0.),
            Vec3::new(1., 0.5, 0.),
            Vec3::new(1., 1., 1.),
        ],
        None,
    )
    .unwrap();
    let gap = 2e-4;
    let mut body = openkernel_model::surface_sheet(
        &Surface::Nurbs(s.clone()),
        Interval::new(0., 1.),
        Interval::new(0., 0.5),
    )
    .unwrap();
    body.set_resolution(1000., 1e-3).unwrap();
    let top = body
        .edges()
        .find(|&e| {
            body.edge(e)
                .ends
                .unwrap()
                .iter()
                .all(|&v| (body.position(v).y - 0.5).abs() < 1e-12)
        })
        .unwrap();
    let curve = body.add_curve(s.iso_curve(true, 0.5 + gap).unwrap(), Sense::Positive);
    body.set_edge_curve(top, Some(curve));
    assert!(check(&body).is_empty(), "{:?}", check(&body));
    let measured = mass_properties(&body).unwrap();
    let h: f64 = 0.5 + gap;
    let expected = 0.5 * h * (1. + 4. * h * h).sqrt() + 0.25 * (2. * h).asinh();
    assert!(
        (measured.area - expected).abs() < 1e-10,
        "{} {expected}",
        measured.area
    );
}
