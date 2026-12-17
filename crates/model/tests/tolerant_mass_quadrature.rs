//! Regression for choosing boundary quadrature from the selected fin trace,
//! rather than the (analytic) canonical edge of a tolerant edge.

use openkernel_geom::{Curve, KnotVector, Line, NurbsCurve, SpCurve, TrimmedCurve};
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{block, mass_properties};
use openkernel_topo::{check, Body, Sense};

/// The two bodies differ only by exact knot insertion in their second fin.
/// The first fin MUST remain a real Line: making it an SP line masks the bug
/// by enabling adaptive integration through the canonical edge.
fn equivalent_bodies() -> (Body, Body) {
    let mut body = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    // Green integration uses a primitive integrated against dv. Pick a fin
    // with a nonconstant v, so missing its rational speed cannot cancel away.
    let edge = body
        .edges()
        .find(|&edge| {
            let fin = body.edge(edge).fins[1];
            let face = body.face(body.fin_face(fin));
            let surface = body.surface(face.surface.unwrap()).def.as_basic().unwrap();
            let [a, b] = body.edge_ends(edge).unwrap().map(|v| body.position(v));
            let (_, va) = surface.parameters_of(a);
            let (_, vb) = surface.parameters_of(b);
            (vb - va).abs() > 1.0
        })
        .unwrap();
    let fins = body.edge(edge).fins.clone();
    assert_eq!(fins.len(), 2);
    body.set_edge_curve(edge, None);
    body.set_edge_tolerance(edge, Some(1e-4)).unwrap();

    let ends = |body: &Body, fin| {
        let [a, b] = body.edge_ends(edge).unwrap().map(|v| body.position(v));
        if body.fin(fin).sense.is_positive() {
            (a, b)
        } else {
            (b, a)
        }
    };
    let (from, to) = ends(&body, fins[0]);
    let line = body.add_curve(Line::through(from, to).unwrap(), Sense::Positive);
    body.set_fin_curve(fins[0], Some(line));
    assert!(matches!(body.edge_curve(edge).unwrap().0, Curve::Line(_)));

    let (from, to) = ends(&body, fins[1]);
    let face = body.face(body.fin_face(fins[1]));
    let surface = body
        .surface(face.surface.unwrap())
        .def
        .as_basic()
        .unwrap()
        .clone();
    let at = |p| {
        let (u, v) = surface.parameters_of(p);
        Vec3::new(u, v, 0.0)
    };
    let (a, b) = (at(from), at(to));
    let across = Vec3::new(-(b - a).y, (b - a).x, 0.0).normalized().unwrap();
    // Positive rational weights concentrate parameter speed near the ends,
    // without a large geometric bend. An angle-only polyline remains coarse;
    // this is deliberately NOT a low-degree polynomial quadrature identity.
    // The convex hull bounds the separation from the straight fin by 2e-5,
    // comfortably inside the explicitly assigned 1e-4 edge tolerance.
    let uv = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0.0, 1.0).unwrap(),
        vec![a, a.lerp(b, 0.5) + across * 2e-5, b],
        Some(vec![1.0, 64.0, 1.0]),
    )
    .unwrap()
    .insert_knot(0.17)
    .unwrap();
    // Already nonuniform before refinement. Insertions preserve precisely
    // the same rational curve, rather than approximating or resampling it.
    let mut refined = uv.clone();
    for knot in [
        0.001, 0.004, 0.01, 0.025, 0.06, 0.12, 0.25, 0.4, 0.6, 0.75, 0.88, 0.94, 0.975, 0.99,
        0.996, 0.999,
    ] {
        refined = refined.insert_knot(knot).unwrap();
    }
    for i in 0..=256 {
        let t = i as f64 / 256.0;
        assert!(uv.point(t).distance(refined.point(t)) < 2e-12);
    }

    let make = |uv: NurbsCurve| {
        let mut image = body.clone();
        let sp = SpCurve::new(surface.clone(), uv).unwrap();
        // Both endpoints stay fixed, and the entire trace lies exactly on
        // this planar support by construction, not just within its tolerance.
        assert!(sp.point(0.0).distance(from) < 1e-12);
        assert!(sp.point(1.0).distance(to) < 1e-12);
        let trace = TrimmedCurve::new(Curve::Sp(sp), 0.0, 1.0).unwrap();
        let curve = image.add_curve(trace, Sense::Positive);
        image.set_fin_curve(fins[1], Some(curve));
        assert!(matches!(
            image.fin_curve(fins[0]).unwrap().0,
            Curve::Line(_)
        ));
        assert!(matches!(image.edge_curve(edge).unwrap().0, Curve::Line(_)));
        assert_eq!(check(&image), [], "fixture must pass the strict checker");
        image
    };
    (make(uv), make(refined))
}

#[test]
fn separated_rational_fin_mass_is_invariant_under_exact_knot_insertion() {
    let (coarse, refined) = equivalent_bodies();
    let turn = Transform::rotation(Point3::ZERO, Vec3::new(0.6, 0.0, 0.8), 0.9).unwrap();
    let grow = Transform::scaling(Vec3::new(1.0, 2.0, 3.0), 2.0).unwrap();
    // Keep the unposed case separate for an immediately readable failure.
    for pose in [None, Some(turn.then(&grow))] {
        let (mut a, mut b) = (coarse.clone(), refined.clone());
        let scale = if let Some(t) = &pose {
            a.transform(t);
            b.transform(t);
            t.scale()
        } else {
            1.0
        };
        assert_eq!(check(&a), [], "coarse fixture: {pose:?}");
        assert_eq!(check(&b), [], "refined fixture: {pose:?}");
        let a = mass_properties(&a).unwrap();
        let b = mass_properties(&b).unwrap();
        // The body has tolerant, independently bowed fins; its mass need not
        // equal the original box. Only exact representation invariance is
        // asserted. These bounds allow numerical integration roundoff.
        assert!(
            (a.area - b.area).abs() < 2e-9 * scale.powi(2),
            "exact knot insertion changed area: {} vs {}; pose={pose:?}",
            a.area,
            b.area,
        );
        assert!(
            (a.volume - b.volume).abs() < 2e-9 * scale.powi(3),
            "exact knot insertion changed volume: {} vs {}; pose={pose:?}",
            a.volume,
            b.volume,
        );
    }
}
