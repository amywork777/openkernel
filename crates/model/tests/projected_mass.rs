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

#[test]
fn spherical_cap_areas_are_positive_when_a_split_trim_touches_a_pole() {
    use openkernel_geom::Sphere;
    let pi = std::f64::consts::PI;
    for height in [0.0_f64, 0.5, -0.5] {
        let axis = Vec3::new((1. - height * height).sqrt(), 0., height);
        let circle =
            Circle::new(axis * height, axis, Vec3::Y, (1. - height * height).sqrt()).unwrap();
        for reversed in [false, true] {
            let mut body = Body::new(BodyKind::Sheet);
            let shell = body.add_shell(body.exterior());
            let surface = body.add_surface(
                Sphere::new(Vec3::ZERO, 1., Vec3::Z, Vec3::X).unwrap(),
                Sense::Positive,
            );
            let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
            let curve = body.add_curve(circle, Sense::Positive);
            let vertices = (0..4)
                .map(|i| {
                    let p = body.add_point(circle.point(i as f64 * pi / 2.));
                    body.add_vertex(p)
                })
                .collect::<Vec<_>>();
            let mut uses = (0..4)
                .map(|i| {
                    (
                        body.add_edge(Some([vertices[i], vertices[(i + 1) % 4]]), Some(curve)),
                        if reversed {
                            Sense::Negative
                        } else {
                            Sense::Positive
                        },
                    )
                })
                .collect::<Vec<_>>();
            if reversed {
                uses.reverse();
            }
            body.add_loop(face, &uses).unwrap();
            assert!(
                check(&body).is_empty(),
                "{height} {reversed}: {:?}",
                check(&body)
            );
            let m = mass_properties(&body).unwrap();
            let expected = 2. * pi * (1. - if reversed { -height } else { height });
            assert!(
                (m.area - expected).abs() < 1e-8,
                "{height} {reversed}: {} {expected}",
                m.area
            );
        }
    }
}

#[test]
fn spherical_seam_with_a_hole_keeps_the_complement_area() {
    use openkernel_geom::Sphere;
    for tilt in [0.0_f64, f64::EPSILON, -f64::EPSILON, 1e-7, -1e-7] {
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let surface = body.add_surface(
            Sphere::new(Vec3::ZERO, 1., Vec3::Z, -Vec3::X).unwrap(),
            Sense::Positive,
        );
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        let poles = [Vec3::Z, -Vec3::Z].map(|p| {
            let p = body.add_point(p);
            body.add_vertex(p)
        });
        let meridian = body.add_curve(
            Circle::new(
                Vec3::ZERO,
                Vec3::new(-tilt.sin(), tilt.cos(), 0.),
                Vec3::new(tilt.cos(), tilt.sin(), 0.),
                1.,
            )
            .unwrap(),
            Sense::Positive,
        );
        let seam = body.add_edge(Some(poles), Some(meridian));
        body.add_loop(face, &[(seam, Sense::Positive), (seam, Sense::Negative)])
            .unwrap();
        let height: f64 = 0.75;
        let hole = Circle::new(
            -Vec3::X * height,
            Vec3::X,
            Vec3::Z,
            (1. - height * height).sqrt(),
        )
        .unwrap();
        let circle = body.add_curve(hole, Sense::Positive);
        let point = body.add_point(hole.point(std::f64::consts::FRAC_PI_2));
        let vertex = body.add_vertex(point);
        let rim = body.add_edge(Some([vertex, vertex]), Some(circle));
        body.add_loop(face, &[(rim, Sense::Positive)]).unwrap();
        assert!(check(&body).is_empty(), "{:?}", check(&body));
        body.transform(&openkernel_math::Transform::translation(Vec3::new(
            1.5, 0.25, -0.5,
        )));
        let m = mass_properties(&body).unwrap();
        let expected = 2. * std::f64::consts::PI * (1. + height);
        assert!(
            (m.area - expected).abs() < 1e-9,
            "{tilt}: {} {expected}",
            m.area
        );
    }
}

#[test]
fn revolved_spline_poles_use_an_orientation_preserving_boundary_chart() {
    use openkernel_geom::{Circle, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
    use openkernel_math::Transform;
    let profile = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::ZERO, Vec3::X * 0.5, Vec3::new(1., 0., 1.)],
        None,
    )
    .unwrap();
    let support = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    let (nu, nv) = support.counts();
    let k = support.u_knots().as_slice();
    let sum = k[0] + k[k.len() - 1];
    let order = (0..nv)
        .flat_map(|v| (0..nu).rev().map(move |u| u * nv + v))
        .collect::<Vec<_>>();
    let support = NurbsSurface::new(
        NurbsDirection {
            degree: support.v_degree(),
            count: nv,
            knots: support.v_knots().clone(),
        },
        NurbsDirection {
            degree: support.u_degree(),
            count: nu,
            knots: KnotVector::new(k.iter().rev().map(|&x| sum - x).collect()).unwrap(),
        },
        order.iter().map(|&i| support.points()[i]).collect(),
        support
            .weights()
            .map(|w| order.iter().map(|&i| w[i]).collect()),
    )
    .unwrap()
    .with_periodic(false, true)
    .unwrap();
    assert_eq!(support.is_periodic(), (false, true));
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let surface = body.add_surface(support, Sense::Positive);
    let face = body.add_face(Some(surface), Sense::Negative, shell, shell);
    let vertices = [Vec3::ZERO, Vec3::new(1., 0., 1.)].map(|p| {
        let p = body.add_point(p);
        body.add_vertex(p)
    });
    let curve = body.add_curve(profile, Sense::Positive);
    let seam = body.add_edge(Some(vertices), Some(curve));
    let circle = body.add_curve(
        Circle::new(Vec3::Z, Vec3::Z, Vec3::X, 1.).unwrap(),
        Sense::Positive,
    );
    let rim = body.add_edge(Some([vertices[1], vertices[1]]), Some(circle));
    body.add_loop(
        face,
        &[
            (seam, Sense::Negative),
            (seam, Sense::Positive),
            (rim, Sense::Positive),
        ],
    )
    .unwrap();
    let expected = std::f64::consts::PI / 6. * (5_f64.powf(1.5) - 1.);
    for translation in [Vec3::ZERO, Vec3::new(2., -3., 0.25)] {
        let mut moved = body.clone();
        moved.transform(&Transform::translation(translation));
        assert!(check(&moved).is_empty(), "{:?}", check(&moved));
        let m = mass_properties(&moved).unwrap();
        assert!((m.area - expected).abs() < 1e-8, "{} {expected}", m.area);
    }
}

#[test]
fn clamped_spline_projection_has_zero_velocity_across_an_active_boundary() {
    use openkernel_geom::{KnotVector, Line, NurbsDirection, NurbsSurface};
    let d = || NurbsDirection {
        degree: 1,
        count: 2,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
    };
    let s = NurbsSurface::new(
        d(),
        d(),
        vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::X + Vec3::Y],
        None,
    )
    .unwrap();
    let mut body = openkernel_model::surface_sheet(
        &s.into(),
        openkernel_math::Interval::new(0., 0.8),
        openkernel_math::Interval::new(0.1, 1.),
    )
    .unwrap();
    body.set_resolution(10., 1e-3).unwrap();
    let top = body
        .edges()
        .find(|&e| {
            body.edge(e)
                .ends
                .unwrap()
                .iter()
                .all(|&v| body.position(v).y == 1.)
        })
        .unwrap();
    let ends = body.edge(top).ends.unwrap();
    let a = body.position(ends[0]);
    let b = body.position(ends[1]);
    let displaced = |p: Vec3| Vec3::new(p.x, p.y + 2e-4 * p.x, p.z);
    let c = body.add_curve(
        Line::new(
            displaced(a),
            (displaced(b) - displaced(a)).normalized().unwrap(),
        )
        .unwrap(),
        Sense::Positive,
    );
    body.set_edge_curve(top, Some(c));
    assert!(check(&body).is_empty(), "{:?}", check(&body));
    let m = mass_properties(&body).unwrap();
    assert!((m.area - 0.72).abs() < 1e-10, "{}", m.area);
}

#[test]
fn collapsed_spline_corner_area_is_independent_of_loop_start() {
    use openkernel_geom::{KnotVector, Line, NurbsDirection, NurbsSurface};
    let d = || NurbsDirection {
        degree: 1,
        count: 2,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
    };
    for start in 0..6 {
        let shift = if start < 3 {
            Vec3::ZERO
        } else {
            Vec3::new(4., -3., 2.)
        };
        let size = if start < 3 { 1. } else { 1e-3 };
        let mut net = vec![Vec3::ZERO, Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y]
            .into_iter()
            .map(|p| p * size + shift)
            .collect::<Vec<_>>();
        net[1].z += 2. * f64::EPSILON * shift.norm();
        let support = NurbsSurface::new(d(), d(), net, None).unwrap();
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let s = body.add_surface(support, Sense::Positive);
        let f = body.add_face(Some(s), Sense::Positive, shell, shell);
        let points = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y].map(|p| p * size + shift);
        let vertices = points.map(|p| {
            let p = body.add_point(p);
            body.add_vertex(p)
        });
        let mut edges = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let c = body.add_curve(
                Line::new(points[i], (points[j] - points[i]).normalized().unwrap()).unwrap(),
                Sense::Positive,
            );
            edges.push((
                body.add_edge(Some([vertices[i], vertices[j]]), Some(c)),
                Sense::Positive,
            ));
        }
        edges.rotate_left(start % 3);
        body.add_loop(f, &edges).unwrap();
        assert!(check(&body).is_empty(), "{:?}", check(&body));
        let m = mass_properties(&body).unwrap();
        assert!(
            (m.area - 0.5 * size * size).abs() < 1e-11 * size * size,
            "{start}: {}",
            m.area
        );
    }
}

#[test]
fn collapsed_high_boundary_has_exact_area_with_warped_parameters() {
    use openkernel_geom::{KnotVector, Line, NurbsCurve, NurbsDirection, NurbsSurface};
    let apex = Vec3::Y;
    let boundary = [Vec3::ZERO, Vec3::X * 0.5, Vec3::X + Vec3::Y];
    let net = NurbsSurface::new(
        NurbsDirection {
            degree: 3,
            count: 4,
            knots: KnotVector::bezier(3, 0., 1.).unwrap(),
        },
        NurbsDirection {
            degree: 2,
            count: 3,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        },
        [0., 0.001, 0.999, 1.]
            .into_iter()
            .flat_map(|t| boundary.map(|p| p * (1. - t) + apex * t))
            .collect(),
        None,
    )
    .unwrap();
    for start in 0..3 {
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let s = body.add_surface(net.clone(), Sense::Positive);
        let face = body.add_face(Some(s), Sense::Negative, shell, shell);
        let points = [Vec3::ZERO, Vec3::X + Vec3::Y, apex];
        let vertices = points.map(|p| {
            let p = body.add_point(p);
            body.add_vertex(p)
        });
        let curved = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            boundary.to_vec(),
            None,
        )
        .unwrap();
        let c = body.add_curve(curved, Sense::Positive);
        let mut uses = vec![(
            body.add_edge(Some([vertices[0], vertices[1]]), Some(c)),
            Sense::Positive,
        )];
        for (i, j) in [(1, 2), (2, 0)] {
            let c = body.add_curve(
                Line::new(points[i], (points[j] - points[i]).normalized().unwrap()).unwrap(),
                Sense::Positive,
            );
            uses.push((
                body.add_edge(Some([vertices[i], vertices[j]]), Some(c)),
                Sense::Positive,
            ));
        }
        uses.rotate_left(start);
        body.add_loop(face, &uses).unwrap();
        assert!(check(&body).is_empty(), "{:?}", check(&body));
        let m = mass_properties(&body).unwrap();
        assert!((m.area - 2. / 3.).abs() < 1e-10, "{}", m.area);
    }
}
