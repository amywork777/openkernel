use openkernel_geom::{Line, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{heal_body, mass_properties, HealOptions};
use openkernel_topo::{check, Body, BodyKind, FaultCode, GroupKind, Sense, VertexId};

fn rectangle(gap: f64, scale: f64, oblique: bool, connected: bool) -> (Body, VertexId, VertexId) {
    let frame = if oblique {
        Frame::from_z(Vec3::new(10., -2., 3.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let points = [(0., 0.), (2., 0.), (2., 3.), (0., 3.), (2. + gap, 0.)]
        .map(|(x, y)| frame.point(x * scale, y * scale, 0.));
    let mut b = Body::new(BodyKind::Sheet);
    b.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
    let shell = b.add_shell(b.exterior());
    let surface = b.add_surface(
        Plane::new(frame.origin(), frame.z(), frame.x()).unwrap(),
        Sense::Positive,
    );
    let face = b.add_face(Some(surface), Sense::Positive, shell, shell);
    let vertices = points.map(|p| {
        let p = b.add_point(p);
        b.add_vertex(p)
    });
    let mut pairs = vec![(0, 1)];
    if connected {
        pairs.push((1, 4));
    }
    pairs.extend([(4, 2), (2, 3), (3, 0)]);
    let mut uses = Vec::new();
    for (i, j) in pairs {
        let curve = b.add_curve(
            Line::new(points[i], (points[j] - points[i]).normalized().unwrap()).unwrap(),
            Sense::Positive,
        );
        let edge = b.add_edge(Some([vertices[i], vertices[j]]), Some(curve));
        uses.push((edge, Sense::Positive));
    }
    b.add_loop(face, &uses).unwrap();
    let group = b.add_group(GroupKind::Vertex);
    b.add_to_group(group, vertices[4]).unwrap();
    (b, vertices[1], vertices[4])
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
fn disconnected_loop_corners_are_stitched_within_budget() {
    for scale in [0.01, 1., 10.] {
        for oblique in [false, true] {
            for gap in [0., 2.5e-8] {
                let (body, keep, remove) = rectangle(gap, scale, oblique, false);
                let before = body.census();
                assert!(check(&body)
                    .iter()
                    .any(|f| f.code == FaultCode::LoopNotClosed));
                let healed = heal_body(&body, &options(scale)).unwrap();
                assert!(
                    healed.report.after_faults.is_empty(),
                    "{:?}",
                    healed.report.after_faults
                );
                assert_eq!(healed.report.welded_vertices, 1);
                assert_eq!(healed.body.census().vertices, before.vertices - 1);
                assert_eq!(healed.body.census().edges, before.edges);
                assert!(healed.body.contains(keep));
                assert!(!healed.body.contains(remove));
                assert_eq!(healed.body.position(keep), body.position(keep));
                let group = body.groups().next().unwrap();
                assert_eq!(healed.body.group(group).members, vec![keep.into()]);
                assert_eq!(body.census(), before);
                assert_eq!(body.group(group).members, vec![remove.into()]);
                let mass = mass_properties(&healed.body).unwrap();
                assert!((mass.area / (6. * scale * scale) - 1.).abs() < 1e-7);
            }
        }
    }
}

#[test]
fn distant_gaps_and_already_connected_near_vertices_stay_distinct() {
    let (body, _, _) = rectangle(1e-3, 1., false, false);
    let result = heal_body(&body, &options(1.)).unwrap();
    assert!(!result.report.after_faults.is_empty());
    assert_eq!(result.report.welded_vertices, 0);
    assert_eq!(result.body.census(), body.census());
    let (body, keep, remove) = rectangle(2.5e-8, 1., true, true);
    assert!(check(&body).is_empty());
    let mut collapsed = body.clone();
    assert!(collapsed.weld_vertices(keep, remove).is_err());
    assert_eq!(collapsed.census(), body.census());
    assert!(check(&collapsed).is_empty());
    let result = heal_body(&body, &options(1.)).unwrap();
    assert!(result.report.after_faults.is_empty());
    assert_eq!(result.report.welded_vertices, 0);
    assert_eq!(result.body.census(), body.census());
}

#[test]
fn a_broken_corner_and_an_unrelated_touching_fan_are_repaired_together() {
    for separate_shells in [false, true] {
        let (mut body, keep, _) = rectangle(0., 1., false, false);
        let surface = body.surfaces().next().unwrap();
        let shell = if separate_shells {
            body.add_shell(body.exterior())
        } else {
            body.shells().next().unwrap()
        };
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        let mut vertices = vec![keep];
        for p in [Vec3::new(3., -1., 0.), Vec3::new(4., -1., 0.)] {
            let point = body.add_point(p);
            vertices.push(body.add_vertex(point));
        }
        let mut uses = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (a, b) = (body.position(vertices[i]), body.position(vertices[j]));
            let curve = body.add_curve(
                Line::new(a, (b - a).normalized().unwrap()).unwrap(),
                Sense::Positive,
            );
            let edge = body.add_edge(Some([vertices[i], vertices[j]]), Some(curve));
            uses.push((edge, Sense::Positive));
        }
        body.add_loop(face, &uses).unwrap();
        let before = check(&body);
        assert!(before.iter().any(|f| f.code == FaultCode::LoopNotClosed));
        assert!(before
            .iter()
            .any(|f| f.code == FaultCode::VertexNotManifold));
        let healed = heal_body(&body, &options(1.)).unwrap();
        if !separate_shells {
            // Splitting this fan would disconnect its one declared shell.
            assert!(!healed.report.after_faults.is_empty());
            assert_eq!(healed.body.census(), body.census());
            assert_eq!(healed.report.welded_vertices, 0);
            continue;
        }
        assert!(
            healed.report.after_faults.is_empty(),
            "{:?}",
            healed.report.after_faults
        );
        assert_eq!(healed.report.welded_vertices, 1);
        assert_eq!(healed.report.split_vertices, 1);
        assert_eq!(healed.body.census().vertices, body.census().vertices);
        assert!((mass_properties(&healed.body).unwrap().area - 6.5).abs() < 1e-10);
        assert_eq!(check(&body), before);
    }
}
