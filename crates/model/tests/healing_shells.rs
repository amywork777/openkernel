use openkernel_geom::{Line, Plane};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{heal_body, mass_properties, HealOptions};
use openkernel_topo::{
    check, Action, AttributeDef, Body, BodyKind, Event, FaultCode, FieldKind, FieldValue,
    GroupKind, OwnerKind, Sense,
};

fn sheet(scale: f64, oblique: bool, disconnected: bool) -> Body {
    let frame = if oblique {
        Frame::from_z(Vec3::new(10., -2., 3.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let mut b = Body::new(BodyKind::Sheet);
    b.set_resolution(1000. * scale, 1e-7 * scale).unwrap();
    let shell = b.add_shell(b.exterior());
    let surface = b.add_surface(
        Plane::new(frame.origin(), frame.z(), frame.x()).unwrap(),
        Sense::Positive,
    );
    let points = [
        (0., 0.),
        (2., 0.),
        (2., 3.),
        (0., 3.),
        (5., 0.),
        (7., 0.),
        (5., 3.),
    ];
    let vertices = points.map(|(x, y)| {
        let point = b.add_point(frame.point(x * scale, y * scale, 0.));
        b.add_vertex(point)
    });
    let mut edges = Vec::new();
    for (a, z) in [
        (0, 1),
        (1, 2),
        (2, 0),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 4),
    ] {
        let (p, q) = (b.position(vertices[a]), b.position(vertices[z]));
        let curve = b.add_curve(
            Line::new(p, (q - p).normalized().unwrap()).unwrap(),
            Sense::Positive,
        );
        edges.push(b.add_edge(Some([vertices[a], vertices[z]]), Some(curve)));
    }
    let separate = if disconnected {
        shell
    } else {
        b.add_shell(b.exterior())
    };
    for (uses, shell) in [
        (
            vec![
                (edges[0], Sense::Positive),
                (edges[1], Sense::Positive),
                (edges[2], Sense::Positive),
            ],
            shell,
        ),
        (
            vec![
                (edges[2], Sense::Negative),
                (edges[3], Sense::Positive),
                (edges[4], Sense::Positive),
            ],
            shell,
        ),
        (
            vec![
                (edges[5], Sense::Positive),
                (edges[6], Sense::Positive),
                (edges[7], Sense::Positive),
            ],
            separate,
        ),
    ] {
        let face = b.add_face(Some(surface), Sense::Positive, shell, shell);
        b.add_loop(face, &uses).unwrap();
    }
    let group = b.add_group(GroupKind::Face);
    for face in b.faces().collect::<Vec<_>>() {
        b.add_to_group(group, face).unwrap();
    }
    let mut definition =
        AttributeDef::new("source shell", 1, &[OwnerKind::Shell], vec![FieldKind::Int]);
    definition.actions[Event::Split as usize] = Action::Propagate;
    let definition = b.add_attribute_def(definition).unwrap();
    b.add_attribute(definition, shell, vec![FieldValue::Ints(vec![7])])
        .unwrap();
    b
}

#[test]
fn disconnected_sheet_components_get_separate_shells_without_geometry_changes() {
    for scale in [0.01, 1., 10.] {
        for oblique in [false, true] {
            let body = sheet(scale, oblique, true);
            let faults = check(&body);
            assert_eq!(faults.len(), 1);
            assert_eq!(faults[0].code, FaultCode::ShellNotConnected);
            let options = HealOptions {
                tolerance: 1e-7 * scale,
                tiny_edge: 1e-12 * scale,
                sliver_width: 1e-12 * scale,
                rebuild_pcurves: false,
            };
            let result = heal_body(&body, &options).unwrap();
            assert!(
                result.report.after_faults.is_empty(),
                "{:?}",
                result.report.after_faults
            );
            assert_eq!(result.report.split_shells, 1);
            let (before, after) = (body.census(), result.body.census());
            assert_eq!(after.shells, before.shells + 1);
            assert_eq!(after.faces, before.faces);
            assert_eq!(after.edges, before.edges);
            assert_eq!(after.vertices, before.vertices);
            assert_eq!(after.curves, before.curves);
            assert_eq!(after.surfaces, before.surfaces);
            for vertex in body.vertices() {
                assert_eq!(body.position(vertex), result.body.position(vertex));
            }
            for face in body.faces() {
                assert_eq!(body.face(face).surface, result.body.face(face).surface);
                assert_eq!(body.face(face).sense, result.body.face(face).sense);
                assert_eq!(body.face(face).loops, result.body.face(face).loops);
            }
            let group = body.groups().next().unwrap();
            assert_eq!(body.group(group), result.body.group(group));
            assert_eq!(body.attributes().count(), 1);
            assert_eq!(result.body.attributes().count(), 2);
            for shell in result.body.shells() {
                let attrs = result.body.attributes_of(shell);
                assert_eq!(attrs.len(), 1);
                assert_eq!(
                    result.body.attribute(attrs[0]).fields,
                    vec![FieldValue::Ints(vec![7])]
                );
            }
            assert_eq!(body.region(body.exterior()).shells.len(), 1);
            assert_eq!(result.body.region(body.exterior()).shells.len(), 2);
            assert_eq!(check(&body), faults);
            let mass = mass_properties(&result.body).unwrap();
            assert!((mass.area / (9. * scale * scale) - 1.).abs() < 1e-10);
            assert_eq!(mass.volume, 0.);
            let again = heal_body(&result.body, &options).unwrap();
            assert_eq!(again.report.split_shells, 0);
            assert_eq!(again.body.census(), result.body.census());
        }
    }
}

#[test]
fn already_separate_shells_and_connected_faces_are_unchanged() {
    let body = sheet(1., true, false);
    assert!(check(&body).is_empty());
    let result = heal_body(
        &body,
        &HealOptions {
            rebuild_pcurves: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(result.report.after_faults.is_empty());
    assert_eq!(body.census(), result.body.census());
    assert_eq!(result.report.split_shells, 0);
    for shell in body.shells() {
        assert_eq!(body.shell(shell), result.body.shell(shell));
    }
}

#[test]
fn solid_and_wire_shells_reject_without_mutation() {
    let mut solid = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
    let census = solid.census();
    for shell in solid.shells().collect::<Vec<_>>() {
        let held = solid.shell(shell).clone();
        assert!(solid.split_sheet_shell(shell).is_err());
        assert_eq!(solid.shell(shell), &held);
    }
    assert_eq!(solid.census(), census);
    assert!(check(&solid).is_empty());
    let mut sheet = sheet(1., false, true);
    let shell = sheet.shells().next().unwrap();
    let vertices = sheet.vertices().take(2).collect::<Vec<_>>();
    let wire = sheet.add_edge(Some([vertices[0], vertices[1]]), None);
    sheet.add_wire_edge(shell, wire);
    let (census, held) = (sheet.census(), sheet.shell(shell).clone());
    assert!(sheet.split_sheet_shell(shell).is_err());
    assert_eq!(sheet.census(), census);
    assert_eq!(sheet.shell(shell), &held);
}
