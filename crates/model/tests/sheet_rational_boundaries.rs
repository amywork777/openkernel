use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{boundary_sheet, mass_properties};
use openkernel_topo::{check, Body, BodyKind};

fn support(body: &Body) -> &NurbsSurface {
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline support")
    };
    s
}
fn curve(points: Vec<Vec3>, weights: Vec<f64>) -> NurbsCurve {
    NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        points,
        Some(weights),
    )
    .unwrap()
}
fn boundaries(scale: f64, bowed: bool) -> [NurbsCurve; 4] {
    let bottom = curve(
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
        vec![1., 0.5_f64.sqrt(), 1.],
    );
    let top = bottom
        .transformed(&Transform::scaling(Vec3::ZERO, 1.4).unwrap())
        .transformed(&Transform::translation(Vec3::Z * 3.));
    let side = |a, b, bow| {
        if bowed {
            curve(vec![a, (a + b) * 0.5 + bow, b], vec![1., 0.85, 1.])
        } else {
            NurbsCurve::segment(a, b).unwrap()
        }
    };
    let right = side(bottom.point(1.), top.point(1.), Vec3::new(-0.1, 0.2, 0.1));
    let left = side(bottom.point(0.), top.point(0.), Vec3::new(0.2, -0.1, -0.1));
    [bottom, right, top, left]
        .map(|c| c.transformed(&Transform::scaling(Vec3::ZERO, scale).unwrap()))
}
fn whole_boundary(original: &NurbsCurve, actual: &NurbsCurve, scale: f64) {
    let mut expected = original
        .over(0., 1.)
        .unwrap()
        .clamped()
        .unwrap()
        .elevated(actual.degree())
        .unwrap();
    let (values, counts) = actual.knots().distinct();
    for (k, count) in values.into_iter().zip(counts) {
        if k <= 0. || k >= 1. {
            continue;
        }
        let held = expected
            .knots()
            .as_slice()
            .iter()
            .filter(|&&x| x == k)
            .count();
        for _ in held..count {
            expected = expected.insert_knot(k).unwrap();
        }
    }
    assert_eq!(expected.knots(), actual.knots());
    assert_eq!(expected.points().len(), actual.points().len());
    let weight = |c: &NurbsCurve, i| c.weights().map_or(1., |w| w[i]);
    for (i, (a, b)) in expected.points().iter().zip(actual.points()).enumerate() {
        assert!(a.distance(*b) < 1e-10 * scale);
        assert!(
            (weight(&expected, i) / weight(&expected, 0) - weight(actual, i) / weight(actual, 0))
                .abs()
                < 1e-11
        );
    }
}
fn classical(c: &[NurbsCurve; 4], u: f64, v: f64) -> [Vec3; 3] {
    let [b, r, t, l] = c;
    let [a, x, y, z] = [b.point(0.), b.point(1.), t.point(0.), t.point(1.)];
    let bilinear =
        a * ((1. - u) * (1. - v)) + x * (u * (1. - v)) + y * ((1. - u) * v) + z * (u * v);
    [
        b.point(u) * (1. - v) + t.point(u) * v + l.point(v) * (1. - u) + r.point(v) * u - bilinear,
        b.derivative(u) * (1. - v) + t.derivative(u) * v - l.point(v) + r.point(v)
            - ((x - a) * (1. - v) + (z - y) * v),
        -b.point(u) + t.point(u) + l.derivative(v) * (1. - u) + r.derivative(v) * u
            - ((y - a) * (1. - u) + (z - x) * u),
    ]
}

#[test]
fn rational_coons_preserves_whole_boundaries_and_classical_cartesian_blends() {
    for scale in [0.01, 1., 10.] {
        for bowed in [false, true] {
            for reverse in [false, true] {
                let [b, r, t, l] = boundaries(scale, bowed);
                let original = if reverse {
                    [b.reversed(), l, t.reversed(), r]
                } else {
                    [b, r, t, l]
                };
                let mut refined = original.clone();
                for (i, c) in refined.iter_mut().enumerate() {
                    let elevated = c
                        .elevated(if i < 2 { 3 } else { 4 })
                        .unwrap()
                        .insert_knot(if i < 2 { 0.23 } else { 0.61 })
                        .unwrap();
                    let factor = [1., 7e-4, 3., 1.][i];
                    *c = NurbsCurve::new(
                        elevated.degree(),
                        elevated.knots().clone(),
                        elevated.points().to_vec(),
                        elevated
                            .weights()
                            .map(|w| w.iter().map(|w| w * factor).collect()),
                    )
                    .unwrap()
                    .over(i as f64 * 2., i as f64 * 2. + 3.)
                    .unwrap();
                }
                let before = refined.clone();
                let [b, r, t, l] = &refined;
                let body = boundary_sheet(b, r, t, l).unwrap();
                let s = support(&body);
                assert!(check(&body).is_empty());
                assert_eq!(body.kind(), BodyKind::Sheet);
                assert_eq!(
                    (
                        body.faces().count(),
                        body.edges().count(),
                        body.vertices().count()
                    ),
                    (1, 4, 4)
                );
                assert_eq!(s.is_periodic(), (false, false));
                for (curve, actual) in refined.iter().zip([
                    s.iso_curve(true, 0.).unwrap(),
                    s.iso_curve(false, 1.).unwrap(),
                    s.iso_curve(true, 1.).unwrap(),
                    s.iso_curve(false, 0.).unwrap(),
                ]) {
                    whole_boundary(curve, &actual, scale);
                }
                for i in 0..=32 {
                    for j in 0..=16 {
                        let (u, v) = (i as f64 / 32., j as f64 / 16.);
                        let target = classical(&original, u, v);
                        let jet = s.derivs(u, v);
                        assert!(jet.point.distance(target[0]) < 1e-10 * scale);
                        assert!(jet.du.distance(target[1]) < 1e-9 * scale);
                        assert!(jet.dv.distance(target[2]) < 1e-9 * scale);
                    }
                }
                assert_eq!(refined, before);
            }
        }
    }
}

#[test]
fn nonconic_denominators_and_real_internal_spans_use_exact_products() {
    let b = NurbsCurve::new(
        2,
        KnotVector::new(vec![0., 0., 0., 0.31, 0.72, 1., 1., 1.]).unwrap(),
        vec![
            Vec3::ZERO,
            Vec3::new(0.2, 0.1, 0.),
            Vec3::new(0.5, -0.2, 0.1),
            Vec3::new(0.8, 0.1, 0.),
            Vec3::X,
        ],
        Some(vec![1., 0.6, 1.3, 0.9, 1.]),
    )
    .unwrap();
    let t = b.transformed(&Transform::translation(Vec3::Y * 2. + Vec3::Z));
    let l = NurbsCurve::segment(b.point(0.), t.point(0.)).unwrap();
    let r = NurbsCurve::segment(b.point(1.), t.point(1.)).unwrap();
    let curves = [b, r, t, l];
    let body = boundary_sheet(&curves[0], &curves[1], &curves[2], &curves[3]).unwrap();
    let s = support(&body);
    for u in [0., 0.1, 0.31, 0.5, 0.72, 0.9, 1.] {
        for v in [0., 0.2, 0.7, 1.] {
            let target = classical(&curves, u, v);
            let jet = s.derivs(u, v);
            assert!(jet.point.distance(target[0]) < 1e-10);
            assert!(jet.du.distance(target[1]) < 1e-9);
            assert!(jet.dv.distance(target[2]) < 1e-9);
        }
    }
}

#[test]
fn unpaired_weights_work_while_invalid_corners_and_closed_boundaries_reject() {
    let [b, r, t, l] = boundaries(1., true);
    for side in [false, true] {
        let c = if side { &r } else { &t };
        let mut weights = c.weights().unwrap().to_vec();
        weights[1] *= 0.9;
        let altered = NurbsCurve::new(
            c.degree(),
            c.knots().clone(),
            c.points().to_vec(),
            Some(weights),
        )
        .unwrap();
        assert!(if side {
            boundary_sheet(&b, &altered, &t, &l)
        } else {
            boundary_sheet(&b, &r, &altered, &l)
        }
        .is_ok());
    }
    assert!(boundary_sheet(
        &b,
        &r,
        &t,
        &l.transformed(&Transform::translation(Vec3::Z * 0.01))
    )
    .is_err());
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
    for periodic in [false, true] {
        let ring = ring.clone().with_periodic(periodic).unwrap();
        let top = ring.transformed(&Transform::translation(Vec3::Z));
        let side = NurbsCurve::segment(ring.point(ring.domain().low), top.point(top.domain().low))
            .unwrap();
        assert!(boundary_sheet(&ring, &side, &top, &side).is_err());
    }
}

#[test]
fn polynomial_rectangle_keeps_its_existing_surface() {
    let b = NurbsCurve::segment(Vec3::ZERO, Vec3::X * 2.).unwrap();
    let r = NurbsCurve::segment(Vec3::X * 2., Vec3::X * 2. + Vec3::Y * 3.).unwrap();
    let t = NurbsCurve::segment(Vec3::Y * 3., Vec3::X * 2. + Vec3::Y * 3.).unwrap();
    let l = NurbsCurve::segment(Vec3::ZERO, Vec3::Y * 3.).unwrap();
    let body = boundary_sheet(&b, &r, &t, &l).unwrap();
    assert!(!support(&body).is_rational());
    assert!((mass_properties(&body).unwrap().area - 6.).abs() < 1e-10);
}
