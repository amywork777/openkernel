use openkernel_geom::{Circle, Curve, Cylinder, Line, NurbsCurve};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{heal_body, mass_properties, HealOptions};
use openkernel_topo::{check, Body, BodyKind, CurveId, FaultCode, GroupKind, Sense};
use std::f64::consts::{PI, TAU};

fn strip(scale: f64, oblique: bool, crossing: bool, gap: f64) -> (Body, CurveId, f64) {
    let frame = if oblique {
        Frame::from_z(Vec3::new(5., -3., 2.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let (radius, height) = (2. * scale, 3. * scale);
    let (a, b) = if crossing {
        (5. * PI / 3., PI / 3.)
    } else {
        (PI / 6., PI / 3.)
    };
    let circle = Circle::new(frame.origin(), frame.z(), frame.x(), radius).unwrap();
    let high = Circle::new(
        frame.origin() + frame.z() * height,
        frame.z(),
        frame.x(),
        radius,
    )
    .unwrap();
    let mut curve = NurbsCurve::circle(&circle)
        .unwrap()
        .with_periodic(false)
        .unwrap();
    if gap != 0. {
        let mut points = curve.points().to_vec();
        *points.last_mut().unwrap() += frame.x() * gap * scale;
        curve = NurbsCurve::new(
            curve.degree(),
            curve.knots().clone(),
            points,
            curve.weights().map(<[f64]>::to_vec),
        )
        .unwrap();
    }
    let mut body = Body::new(BodyKind::Sheet);
    body.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
    let shell = body.add_shell(body.exterior());
    let support = body.add_surface(
        Cylinder::new(frame.origin(), frame.z(), radius, frame.x()).unwrap(),
        Sense::Positive,
    );
    let face = body.add_face(Some(support), Sense::Positive, shell, shell);
    let points = [
        circle.point(a),
        circle.point(b),
        high.point(b),
        high.point(a),
    ];
    let vertices = points.map(|p| {
        let p = body.add_point(p);
        body.add_vertex(p)
    });
    let curve = body.add_curve(curve, Sense::Positive);
    let lower = body.add_edge(Some([vertices[0], vertices[1]]), Some(curve));
    let high = body.add_curve(high, Sense::Positive);
    let upper = body.add_edge(Some([vertices[3], vertices[2]]), Some(high));
    let mut line = |a: usize, b: usize| {
        let c = body.add_curve(
            Line::new(points[a], (points[b] - points[a]).normalized().unwrap()).unwrap(),
            Sense::Positive,
        );
        body.add_edge(Some([vertices[a], vertices[b]]), Some(c))
    };
    let right = line(1, 2);
    let left = line(3, 0);
    body.add_loop(
        face,
        &[
            (lower, Sense::Positive),
            (right, Sense::Positive),
            (upper, Sense::Negative),
            (left, Sense::Positive),
        ],
    )
    .unwrap();
    let group = body.add_group(GroupKind::Curve);
    body.add_to_group(group, curve).unwrap();
    (body, curve, radius * height * (b - a).rem_euclid(TAU))
}
fn options(scale: f64) -> HealOptions {
    HealOptions {
        tolerance: 1e-7 * scale,
        tiny_edge: 1e-12 * scale,
        sliver_width: 1e-12 * scale,
        rebuild_pcurves: false,
    }
}

#[test]
fn a_closed_spline_carrier_recovers_its_missing_periodic_chart() {
    for scale in [0.01, 1., 10.] {
        for oblique in [false, true] {
            let (body, id, area) = strip(scale, oblique, true, 0.);
            assert!(check(&body)
                .iter()
                .any(|f| f.code == FaultCode::LoopOrientation));
            let result = heal_body(&body, &options(scale)).unwrap();
            assert!(
                result.report.after_faults.is_empty(),
                "{:?}",
                result.report.after_faults
            );
            assert_eq!(result.report.reparameterized_splines, 1);
            assert_eq!(result.body.census(), body.census());
            let (Some(Curve::Nurbs(before)), Some(Curve::Nurbs(after))) = (
                body.curve(id).def.as_basic(),
                result.body.curve(id).def.as_basic(),
            ) else {
                panic!("spline carrier")
            };
            assert!(!before.is_periodic());
            assert!(after.is_periodic());
            assert_eq!(before.points(), after.points());
            assert_eq!(before.weights(), after.weights());
            assert_eq!(before.knots(), after.knots());
            assert_eq!(body.curve(id).node_id, result.body.curve(id).node_id);
            let group = body.groups().next().unwrap();
            assert_eq!(body.group(group), result.body.group(group));
            assert!((mass_properties(&result.body).unwrap().area / area - 1.).abs() < 1e-10);
            let again = heal_body(&result.body, &options(scale)).unwrap();
            assert_eq!(again.report.reparameterized_splines, 0);
        }
    }
}

#[test]
fn valid_finite_charts_and_over_budget_seams_stay_unmodified() {
    for scale in [0.01, 1., 10.] {
        let (body, id, _) = strip(scale, true, false, 0.);
        assert!(check(&body).is_empty());
        let result = heal_body(&body, &options(scale)).unwrap();
        assert_eq!(result.report.reparameterized_splines, 0);
        assert_eq!(body.curve(id), result.body.curve(id));
        let (body, id, _) = strip(scale, true, true, 2e-7);
        let result = heal_body(&body, &options(scale)).unwrap();
        assert!(!result.report.after_faults.is_empty());
        assert_eq!(result.report.reparameterized_splines, 0);
        assert_eq!(body.curve(id), result.body.curve(id));
    }
}
