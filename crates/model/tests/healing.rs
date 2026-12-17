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

#[test]
fn disconnected_vertex_fans_split_without_moving_geometry() {
    let mut body = Body::new(BodyKind::Sheet);
    let surface = body.add_surface(
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    let point = body.add_point(Vec3::ZERO);
    let shared = body.add_vertex(point);
    for sign in [1., -1.] {
        let shell = body.add_shell(body.exterior());
        let vertices = [
            shared,
            {
                let p = body.add_point(Vec3::X * sign);
                body.add_vertex(p)
            },
            {
                let p = body.add_point(Vec3::Y * sign);
                body.add_vertex(p)
            },
        ];
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        let mut uses = Vec::new();
        for i in 0..3 {
            let a = vertices[i];
            let b = vertices[(i + 1) % 3];
            let c = body.add_curve(
                Line::new(
                    body.position(a),
                    (body.position(b) - body.position(a)).normalized().unwrap(),
                )
                .unwrap(),
                Sense::Positive,
            );
            uses.push((body.add_edge(Some([a, b]), Some(c)), Sense::Positive));
        }
        body.add_loop(face, &uses).unwrap();
    }
    assert_eq!(check(&body).len(), 1);
    let input = body.census();
    let healed = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(healed.report.split_vertices, 1);
    assert!(
        healed.report.after_faults.is_empty(),
        "{:?}",
        healed.report.after_faults
    );
    assert_eq!(body.census(), input);
    assert_eq!(healed.body.census().vertices, input.vertices + 1);
    assert!((mass_properties(&healed.body).unwrap().area - 1.).abs() < 1e-12);
    assert_eq!(
        heal_body(&healed.body, &Default::default())
            .unwrap()
            .report
            .split_vertices,
        0
    );
}

fn curved_sectors(gap: f64, splines: bool) -> Body {
    use openkernel_geom::{Circle, NurbsCurve};
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    for (low, high, z) in [(0.5, 1., 0.), (1., 2., gap)] {
        let origin = Vec3::Z * z;
        let surface = body.add_surface(
            Plane::new(origin, Vec3::Z, Vec3::X).unwrap(),
            Sense::Positive,
        );
        let points = [
            origin + Vec3::X * high,
            origin + Vec3::Y * high,
            origin + Vec3::Y * low,
            origin + Vec3::X * low,
        ];
        let vertices = points.map(|p| {
            let p = body.add_point(p);
            body.add_vertex(p)
        });
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        let mut uses = Vec::new();
        for i in 0..4 {
            let j = (i + 1) % 4;
            let (curve, sense): (Curve, Sense) = if i == 0 || i == 2 {
                let c =
                    Circle::new(origin, Vec3::Z, Vec3::X, if i == 0 { high } else { low }).unwrap();
                if splines {
                    let n = NurbsCurve::arc(&c, 0., std::f64::consts::FRAC_PI_2).unwrap();
                    (
                        n.into(),
                        if i == 0 {
                            Sense::Positive
                        } else {
                            Sense::Negative
                        },
                    )
                } else {
                    (
                        c.into(),
                        if i == 0 {
                            Sense::Positive
                        } else {
                            Sense::Negative
                        },
                    )
                }
            } else {
                (
                    Line::new(points[i], (points[j] - points[i]).normalized().unwrap())
                        .unwrap()
                        .into(),
                    Sense::Positive,
                )
            };
            let c = body.add_curve(curve, sense);
            uses.push((
                body.add_edge(Some([vertices[i], vertices[j]]), Some(c)),
                Sense::Positive,
            ));
        }
        body.add_loop(face, &uses).unwrap();
    }
    body
}

#[test]
fn curved_sewing_preserves_both_traces_and_honors_the_gap_budget() {
    for splines in [false, true] {
        let input = curved_sectors(2e-8, splines);
        assert!(check(&input)
            .iter()
            .all(|f| f.code == openkernel_topo::FaultCode::ShellNotConnected));
        let opts = HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        };
        let healed = heal_body(&input, &opts).unwrap();
        assert_eq!(healed.report.sewn_edges, 1, "{splines}");
        assert!(
            healed.report.after_faults.is_empty(),
            "{:?}",
            healed.report.after_faults
        );
        let joint = healed
            .body
            .edges()
            .find(|&e| healed.body.edge(e).fins.len() == 2)
            .unwrap();
        assert!(healed.body.edge(joint).curve.is_none());
        for &fin in &healed.body.edge(joint).fins {
            assert!(healed.body.fin_curve(fin).is_some());
        }
        assert!(
            (mass_properties(&healed.body).unwrap().area - mass_properties(&input).unwrap().area)
                .abs()
                < 1e-10
        );
        assert_eq!(
            heal_body(&curved_sectors(2e-5, splines), &opts)
                .unwrap()
                .report
                .sewn_edges,
            0
        );
        assert_eq!(input.census().edges, 8);
    }
}

#[test]
fn invalid_spline_trim_reconstructed_from_supports_only_within_budget() {
    use openkernel_geom::{KnotVector, NurbsCurve};
    let mut body = openkernel_model::cylinder(&Frame::world(), 1., 2.).unwrap();
    let edge = body.edges().next().unwrap();
    let (Curve::Circle(circle), sense) = body.edge_curve(edge).unwrap() else {
        panic!()
    };
    let (circle, sense) = (*circle, sense);
    let k = 4. / 3. * (std::f64::consts::PI / 8.).tan();
    let controls = [
        (1., 0.),
        (1., k),
        (k, 1.),
        (0., 1.),
        (-k, 1.),
        (-1., k),
        (-1., 0.),
        (-1., -k),
        (-k, -1.),
        (0., -1.),
        (k, -1.),
        (1., -k),
        (1., 0.),
    ];
    let points = controls
        .iter()
        .map(|&(x, y)| {
            circle.centre
                + (circle.x_axis * x + circle.normal.cross(circle.x_axis) * y) * circle.radius
        })
        .collect();
    let knots = KnotVector::from_distinct(&[0., 0.25, 0.5, 0.75, 1.], &[4, 3, 3, 3, 4]).unwrap();
    let n = NurbsCurve::new(3, knots, points, None)
        .unwrap()
        .with_periodic(true)
        .unwrap();
    let c = body.add_curve(n, sense);
    body.set_edge_curve(edge, Some(c));
    assert!(check(&body)
        .iter()
        .any(|f| f.code == openkernel_topo::FaultCode::EdgeOffSurface));
    let refused = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(refused.report.reconstructed_splines, 0);
    assert!(!refused.report.after_faults.is_empty());
    let healed = heal_body(
        &body,
        &HealOptions {
            tolerance: 4e-4,
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(healed.report.reconstructed_splines, 1);
    assert!(
        healed.report.after_faults.is_empty(),
        "{:?}",
        healed.report.after_faults
    );
    assert!(
        (mass_properties(&healed.body).unwrap().volume - 2. * std::f64::consts::PI).abs() < 1e-10
    );
}

#[test]
fn coupled_vertex_pinches_are_repaired_as_one_transaction() {
    use std::collections::BTreeMap;
    let mut body = Body::new(BodyKind::Solid);
    let front = body.add_shell(body.exterior());
    let region = body.add_region(true);
    let back = body.add_shell(region);
    let n = 8;
    let mut vertices = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let u = std::f64::consts::TAU * i as f64 / n as f64;
            let v = std::f64::consts::TAU * j as f64 / n as f64;
            let p = Vec3::new((3. + v.cos()) * u.cos(), (3. + v.cos()) * u.sin(), v.sin());
            if i == 4 && (j == 0 || j == 4) {
                vertices.push(vertices[j]);
            } else {
                let p = body.add_point(p);
                vertices.push(body.add_vertex(p));
            }
        }
    }
    let mut edges = BTreeMap::new();
    for i in 0..n {
        for j in 0..n {
            let a = i * n + j;
            let b = ((i + 1) % n) * n + j;
            let c = ((i + 1) % n) * n + (j + 1) % n;
            let d = i * n + (j + 1) % n;
            for triangle in [[a, b, c], [a, c, d]] {
                let points = triangle.map(|i| body.position(vertices[i]));
                let normal = (points[1] - points[0])
                    .cross(points[2] - points[0])
                    .normalized()
                    .unwrap();
                let surface = body.add_surface(
                    Plane::new(
                        points[0],
                        normal,
                        (points[1] - points[0]).normalized().unwrap(),
                    )
                    .unwrap(),
                    Sense::Positive,
                );
                let face = body.add_face(Some(surface), Sense::Positive, front, back);
                let mut uses = Vec::new();
                for k in 0..3 {
                    let a = triangle[k];
                    let b = triangle[(k + 1) % 3];
                    let pair = (a.min(b), a.max(b));
                    let edge = *edges.entry(pair).or_insert_with(|| {
                        let p = body.position(vertices[pair.0]);
                        let q = body.position(vertices[pair.1]);
                        let curve = body.add_curve(
                            Line::new(p, (q - p).normalized().unwrap()).unwrap(),
                            Sense::Positive,
                        );
                        body.add_edge(Some([vertices[pair.0], vertices[pair.1]]), Some(curve))
                    });
                    uses.push((
                        edge,
                        if a < b {
                            Sense::Positive
                        } else {
                            Sense::Negative
                        },
                    ));
                }
                body.add_loop(face, &uses).unwrap();
            }
        }
    }
    let faults = check(&body);
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert!(faults
        .iter()
        .all(|f| f.code == openkernel_topo::FaultCode::VertexNotManifold));
    let mut partial = body.clone();
    partial.split_vertex_fans(vertices[0]).unwrap();
    assert!(check(&partial)
        .iter()
        .any(|f| f.code == openkernel_topo::FaultCode::EulerPoincare));
    let healed = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(healed.report.split_vertices, 2);
    assert!(
        healed.report.after_faults.is_empty(),
        "{:?}",
        healed.report.after_faults
    );
}

#[test]
fn repairs_cavity_and_exterior_shell_orientation_independently() {
    use openkernel_model::subtract;
    let outer = block(&Frame::world(), 10., 10., 10.).unwrap();
    let inner = block(
        &Frame::new(Vec3::new(1., 1., 3.), Vec3::X, Vec3::Y).unwrap(),
        2.,
        2.,
        2.,
    )
    .unwrap();
    let original = subtract(&outer, &inner).unwrap();
    let expected = mass_properties(&original).unwrap();
    for flip_outer in [false, true] {
        for flip_inner in [false, true] {
            let mut broken = original.clone();
            for face in broken.faces().collect::<Vec<_>>() {
                let exterior =
                    broken.shell(broken.face(face).front_shell).region == broken.exterior();
                if if exterior { flip_outer } else { flip_inner } {
                    broken.reverse_face_orientation(face);
                }
            }
            assert!(check(&broken).is_empty());
            let result = heal_body(&broken, &HealOptions::default()).unwrap();
            assert!(check(&result.body).is_empty());
            let actual = mass_properties(&result.body).unwrap();
            assert!((actual.volume - expected.volume).abs() < 1e-8);
            assert!((actual.area - expected.area).abs() < 1e-8);
            assert!(actual.centre.distance(expected.centre) < 1e-10);
            assert_eq!(
                result.report.repaired_orientations,
                usize::from(flip_outer) + usize::from(flip_inner)
            );
        }
    }
}

#[test]
fn pcurve_repair_does_not_collapse_a_single_vertex_hole() {
    use openkernel_geom::Circle;
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let surface = body.add_surface(
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
        Sense::Positive,
    );
    let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
    let vertices = [(-2., -2.), (2., -2.), (2., 2.), (-2., 2.)].map(|(x, y)| {
        let point = body.add_point(Vec3::new(x, y, 0.));
        body.add_vertex(point)
    });
    let mut boundary = Vec::new();
    for i in 0..4 {
        let a = vertices[i];
        let b = vertices[(i + 1) % 4];
        let curve = body.add_curve(
            Line::new(
                body.position(a),
                (body.position(b) - body.position(a)).normalized().unwrap(),
            )
            .unwrap(),
            Sense::Positive,
        );
        boundary.push((body.add_edge(Some([a, b]), Some(curve)), Sense::Positive));
    }
    body.add_loop(face, &boundary).unwrap();
    let point = body.add_point(Vec3::X);
    let vertex = body.add_vertex(point);
    let circle = body.add_curve(
        Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap(),
        Sense::Positive,
    );
    let edge = body.add_edge(Some([vertex, vertex]), Some(circle));
    body.add_loop(face, &[(edge, Sense::Negative)]).unwrap();
    for scale in [1., 1e-3] {
        let mut scaled = body.clone();
        scaled.transform(&openkernel_math::Transform::scaling(Vec3::ZERO, scale).unwrap());
        assert!(check(&scaled).is_empty());
        let healed = heal_body(&scaled, &Default::default()).unwrap();
        assert!(healed.report.after_faults.is_empty());
        let interval = healed.body.edge_interval(edge).unwrap();
        assert!((interval.end - interval.start).abs() > 1e-10);
        let measured = mass_properties(&healed.body).unwrap();
        assert!(
            (measured.area - (16. - std::f64::consts::PI) * scale * scale).abs()
                < 1e-8 * scale * scale,
            "area {}",
            measured.area
        );
    }
}

#[test]
fn restores_closed_spline_charts_without_moving_control_points() {
    use openkernel_geom::{NurbsCurve, NurbsSurface, Surface};
    for scale in [0.001, 1., 10.] {
        let mut body = openkernel_model::cylinder(&Frame::world(), scale, 2. * scale).unwrap();
        let wall = body
            .faces()
            .find(|&f| {
                matches!(
                    body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Cylinder(_))
                )
            })
            .unwrap();
        let profile =
            NurbsCurve::segment(Vec3::X * scale, (Vec3::X + Vec3::Z * 2.) * scale).unwrap();
        let spline = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z)
            .unwrap()
            .with_periodic(false, false)
            .unwrap();
        let points = spline.points().to_vec();
        let weights = spline.weights().unwrap().to_vec();
        let source = body.add_surface(spline, Sense::Positive);
        body.set_face_surface(wall, Some(source), Sense::Positive);
        assert!(!check(&body).is_empty());
        let healed = heal_body(
            &body,
            &HealOptions {
                rebuild_pcurves: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            healed.report.after_faults.is_empty(),
            "{:?}",
            healed.report.after_faults
        );
        assert_eq!(healed.report.reparameterized_splines, 1);
        assert_eq!(healed.body.face(wall).surface, Some(source));
        assert_eq!(
            healed.body.surface(source).node_id,
            body.surface(source).node_id
        );
        let s = healed
            .body
            .surface(healed.body.face(wall).surface.unwrap())
            .def
            .as_basic()
            .unwrap();
        let Surface::Nurbs(s) = s else {
            panic!("expected unchanged spline")
        };
        assert_eq!(s.points(), points);
        assert_eq!(s.weights().unwrap(), weights);
        assert_eq!(s.is_periodic(), (true, false));
        assert!(
            !body
                .surface(source)
                .def
                .as_basic()
                .unwrap()
                .u_range()
                .periodic
        );
        let m = mass_properties(&healed.body).unwrap();
        assert!((m.volume / (2. * std::f64::consts::PI * scale.powi(3)) - 1.).abs() < 1e-10);
        assert!((m.area / (6. * std::f64::consts::PI * scale * scale) - 1.).abs() < 1e-10);
    }
}

#[test]
fn a_nearly_closed_spline_skin_is_not_closed_beyond_the_repair_budget() {
    use openkernel_geom::{NurbsCurve, NurbsDirection, NurbsSurface, Surface};
    let mut body = openkernel_model::cylinder(&Frame::world(), 1., 2.).unwrap();
    let wall = body
        .faces()
        .find(|&f| {
            matches!(
                body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cylinder(_))
            )
        })
        .unwrap();
    let profile = NurbsCurve::segment(Vec3::X, Vec3::X + Vec3::Z * 2.).unwrap();
    let spline = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    let (rows, cols) = spline.counts();
    let mut points = spline.points().to_vec();
    for p in &mut points[(rows - 1) * cols..] {
        p.x += 1e-3;
    }
    let spline = NurbsSurface::new(
        NurbsDirection {
            degree: spline.u_degree(),
            knots: spline.u_knots().clone(),
            count: rows,
        },
        NurbsDirection {
            degree: spline.v_degree(),
            knots: spline.v_knots().clone(),
            count: cols,
        },
        points.clone(),
        spline.weights().map(Vec::from),
    )
    .unwrap();
    let source = body.add_surface(spline, Sense::Positive);
    body.set_face_surface(wall, Some(source), Sense::Positive);
    let healed = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(healed.report.reparameterized_splines, 0);
    let Some(Surface::Nurbs(s)) = healed.body.surface(source).def.as_basic() else {
        panic!("expected spline")
    };
    assert_eq!(s.points(), points);
    assert_eq!(s.is_periodic(), (false, false));
    assert!(!healed.report.after_faults.is_empty());
}
