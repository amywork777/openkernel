use openkernel_geom::{Curve, Line, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, heal_body, mass_properties, HealOptions};
use openkernel_topo::{check, Body, BodyKind, Sense};

fn two_sheets(gap: f64) -> Body {
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let s = body.add_surface(
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    for (lo, hi) in [(0., 1.), (1. + gap, 2.)] {
        let points = [
            Vec3::new(lo, 0., 0.),
            Vec3::new(hi, 0., 0.),
            Vec3::new(hi, 1., 0.),
            Vec3::new(lo, 1., 0.),
        ];
        let vertices = points.map(|p| {
            let p = body.add_point(p);
            body.add_vertex(p)
        });
        let f = body.add_face(Some(s), Sense::Positive, shell, shell);
        let mut uses = Vec::new();
        for i in 0..4 {
            let j = (i + 1) % 4;
            let c = body.add_curve(
                Line::new(points[i], (points[j] - points[i]).normalized().unwrap()).unwrap(),
                Sense::Positive,
            );
            let e = body.add_edge(Some([vertices[i], vertices[j]]), Some(c));
            uses.push((e, Sense::Positive));
        }
        body.add_loop(f, &uses).unwrap();
    }
    body
}
#[test]
fn bounded_welding_preserves_the_input_and_refuses_large_gaps() {
    let body = two_sheets(2e-8);
    let before = body.census();
    let opts = HealOptions {
        rebuild_pcurves: false,
        ..Default::default()
    };
    let healed = heal_body(&body, &opts).unwrap();
    assert_eq!(healed.report.sewn_edges, 1);
    assert!(healed.report.after_faults.is_empty());
    assert_eq!(healed.body.census().edges, before.edges - 1);
    assert_eq!(body.census(), before);
    assert_eq!(
        heal_body(&two_sheets(1e-3), &opts)
            .unwrap()
            .report
            .sewn_edges,
        0
    );
}
#[test]
fn orientation_and_missing_pcurves_are_repaired() {
    let mut body = block(&Frame::world(), 2., 3., 4.).unwrap();
    body.reverse_orientation();
    assert!(check(&body).is_empty());
    assert!(mass_properties(&body).unwrap().volume < 0.);
    let fixed = heal_body(&body, &Default::default()).unwrap();
    assert_eq!(fixed.report.repaired_orientations, 1);
    assert_eq!(fixed.report.rebuilt_pcurves, fixed.body.fins().count());
    assert!(fixed.report.after_faults.is_empty());
    assert!((mass_properties(&fixed.body).unwrap().volume - 24.).abs() < 1e-10);
    for f in fixed.body.fins() {
        let (curve, _) = fixed.body.fin_curve(f).unwrap();
        assert!(matches!(curve, Curve::Sp(_)));
        let interval = fixed.body.fin_interval(f).unwrap();
        let (p, q) = (
            fixed.body.position(fixed.body.fin_start_vertex(f).unwrap()),
            fixed.body.position(fixed.body.fin_vertex(f).unwrap()),
        );
        assert!(curve.point(interval.start).distance(p) < 1e-9);
        assert!(curve.point(interval.end).distance(q) < 1e-9);
    }
}
#[test]
fn tiny_split_edge_is_merged_without_changing_the_solid() {
    let mut body = block(&Frame::world(), 2., 3., 4.).unwrap();
    let edge = body.edges().next().unwrap();
    let ends = body.edge(edge).ends.unwrap();
    let p = body.position(ends[0]);
    let q = body.position(ends[1]);
    let old = body.edge(edge).curve.unwrap();
    let (_, other) = body.split_edge(edge, p + (q - p).normalized().unwrap() * 1e-8);
    body.set_edge_curve(other.unwrap(), Some(old));
    let h = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(h.report.merged_tiny_edges, 1);
    assert!(h.report.after_faults.is_empty());
    assert_eq!(h.body.census().edges, 12);
    assert!((mass_properties(&h.body).unwrap().volume - 24.).abs() < 1e-10);
}
#[test]
fn sliver_merge_removes_only_a_coplanar_partition() {
    let mut body = two_sheets(0.);
    // Compress the first planar strip, keeping the shared edge at x=1.
    for p in body.points().collect::<Vec<_>>() {
        let v = body.point(p).position;
        if v.x == 0. {
            body.set_point_position(p, Vec3::new(1. - 5e-7, v.y, v.z));
        }
    }
    // Refresh the straight supporting lines after changing the test geometry.
    for e in body.edges().collect::<Vec<_>>() {
        let v = body.edge(e).ends.unwrap();
        let a = body.position(v[0]);
        let b = body.position(v[1]);
        let c = body.add_curve(
            Line::new(a, (b - a).normalized().unwrap()).unwrap(),
            Sense::Positive,
        );
        body.set_edge_curve(e, Some(c));
    }
    let h = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            sliver_width: 1e-6,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(h.report.sewn_edges, 1);
    assert_eq!(h.report.merged_sliver_faces, 1);
    assert_eq!(h.body.census().faces, 1);
    assert!(h.report.after_faults.is_empty());
    let block = block(&Frame::world(), 1., 1., 1e-8).unwrap();
    let h = heal_body(
        &block,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(h.report.merged_sliver_faces, 0);
}
#[test]
fn normalized_spline_parameters_preserve_geometry_and_bad_budgets_fail() {
    use openkernel_geom::{KnotVector, NurbsCurve};
    let mut body = block(&Frame::world(), 2., 3., 4.).unwrap();
    let edge = body.edges().next().unwrap();
    let ends = body.edge(edge).ends.unwrap();
    let p = ends.map(|v| body.position(v));
    let c = NurbsCurve::new(
        1,
        KnotVector::new(vec![1e8, 1e8, 1e8 + 2., 1e8 + 2.]).unwrap(),
        p.to_vec(),
        None,
    )
    .unwrap();
    let c = body.add_curve(c, Sense::Positive);
    body.set_edge_curve(edge, Some(c));
    let h = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(h.report.reparameterized_splines, 1);
    assert!(h.report.after_faults.is_empty());
    let (c, _) = h.body.edge_curve(edge).unwrap();
    for i in 0..=10 {
        let t = i as f64 / 10.;
        assert!(c.point(t).distance(p[0] + (p[1] - p[0]) * t) < 1e-12);
    }
    for t in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(heal_body(
            &body,
            &HealOptions {
                tolerance: t,
                ..Default::default()
            }
        )
        .is_err());
    }
}

#[test]
fn structurally_invalid_weld_is_atomic_and_reversal_is_involutive() {
    let mut body = block(&Frame::world(), 2., 3., 4.).unwrap();
    let edges = body.edges().collect::<Vec<_>>();
    let before = body.census();
    for pair in [[edges[0], edges[0]], [edges[0], edges[1]]] {
        assert!(body.weld_boundary_edges(pair[0], pair[1], false).is_err());
        assert_eq!(body.census(), before);
        assert!(check(&body).is_empty());
    }
    let healed = heal_body(&body, &Default::default()).unwrap();
    let mut body = healed.body;
    body.reverse_orientation();
    body.reverse_orientation();
    assert!(check(&body).is_empty());
    assert!((mass_properties(&body).unwrap().volume - 24.).abs() < 1e-10);
}

#[test]
fn pcurve_repair_preserves_closed_edge_parameter_intervals() {
    let body = openkernel_model::cylinder(&Frame::world(), 1., 2.).unwrap();
    let original = mass_properties(&body).unwrap();
    let healed = heal_body(&body, &Default::default()).unwrap();
    assert!(healed.report.after_faults.is_empty());
    assert!(healed
        .body
        .edges()
        .all(|e| healed.body.edge_interval(e).is_some()));
    let measured = mass_properties(&healed.body).unwrap();
    assert!((measured.volume - original.volume).abs() < 1e-8);
    assert!((measured.area - original.area).abs() < 1e-8);
}

#[test]
fn tiny_edge_merge_checks_deviation_over_the_whole_long_segment() {
    let mut body = block(&Frame::world(), 100., 1., 1.).unwrap();
    body.transform(&openkernel_math::Transform::scaling(Vec3::ZERO, 1e4).unwrap());
    body.set_resolution(1e9, 1e-3).unwrap();
    let edge = body
        .edges()
        .find(|&e| {
            let v = body.edge(e).ends.unwrap();
            body.position(v[0]).distance(body.position(v[1])) > 1e5
        })
        .unwrap();
    let ends = body.edge(edge).ends.unwrap();
    let p = body.position(ends[0]);
    let q = body.position(ends[1]);
    let axis = (q - p).normalized().unwrap();
    let original = body.edge(edge).curve.unwrap();
    let (_, long) = body.split_edge(edge, p + axis * 1e-6);
    body.set_edge_curve(long.unwrap(), Some(original));
    let tilted = Line::new(p, (axis + Vec3::Z * 1e-13).normalized().unwrap()).unwrap();
    let curve = body.add_curve(tilted, Sense::Positive);
    body.set_edge_curve(edge, Some(curve));
    assert!(check(&body).is_empty(), "{:?}", check(&body));
    let options = HealOptions {
        tolerance: 1e-9,
        tiny_edge: 2e-6,
        rebuild_pcurves: false,
        ..Default::default()
    };
    let healed = heal_body(&body, &options).unwrap();
    assert_eq!(healed.report.merged_tiny_edges, 0);
    assert!(healed.report.after_faults.is_empty());
}
