mod sheet_checks;
use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Plane, Surface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
use sheet_checks::exchange;
#[test]
fn rolling_sheet_fillet_has_exact_radius_contacts_and_clipped_span() {
    let a = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(-2., 0.),
        Interval::new(0., 3.),
    )
    .unwrap();
    let b = surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap().into(),
        Interval::new(0.5, 2.5),
        Interval::new(-2., 0.),
    )
    .unwrap();
    for scale in [0.1, 1., 10.] {
        let pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.4).unwrap())
            .then(&Transform::translation(Vec3::new(4., -3., 2.)));
        let a = copy_under(&a, &pose);
        let b = copy_under(&b, &pose);
        let patch = fillet_sheets(&a, &b, 0.2 * scale, -1).unwrap();
        assert!(
            (mass_properties(&patch).unwrap().area - 0.2 * std::f64::consts::PI * scale * scale)
                .abs()
                < 1e-7
        );
        let f = patch.faces().next().unwrap();
        let s = patch
            .surface(patch.face(f).surface.unwrap())
            .def
            .as_basic()
            .unwrap();
        let Surface::Cylinder(c) = s else { panic!() };
        assert!((c.radius - 0.2 * scale).abs() < 1e-12);
        for (u, source) in [(0., &a), (std::f64::consts::FRAC_PI_2, &b)] {
            let n = source
                .face_normal(source.faces().next().unwrap(), 0., 0.)
                .unwrap();
            assert!(patch.face_normal(f, u, 0.).unwrap().dot(n) > 1. - 1e-10);
        }
        exchange(&patch);
    }
    assert!(fillet_sheets(&a, &b, 3., -1).is_err());
    assert!(fillet_sheets(&a, &b, 0.2, 1).is_err());
    assert!(fillet_sheets(&a, &a, 0.2, -1).is_err());
}
fn patch(y: f64, z: f64) -> Body {
    let d = NurbsDirection {
        degree: 3,
        knots: KnotVector::bezier(3, 0., 1.).unwrap(),
        count: 4,
    };
    let points = (0..4)
        .flat_map(|i| {
            (0..4).map(move |j| {
                Vec3::new(
                    i as f64 / 3.,
                    y + j as f64 / 3.,
                    z + 0.02 * (i * i + j * j) as f64,
                )
            })
        })
        .collect();
    let s = NurbsSurface::new(
        d.clone(),
        d,
        points,
        Some((0..16).map(|i| 1. + 0.01 * i as f64).collect()),
    )
    .unwrap();
    surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap()
}
#[test]
fn edge_blends_derive_g1_and_g2_from_curved_supports() {
    let a = patch(-1., 0.);
    let b = patch(1., 0.4);
    let edge_at = |body: &Body, y: f64| {
        body.edges()
            .find(|&e| {
                body.edge_ends(e)
                    .unwrap()
                    .iter()
                    .all(|&v| (body.position(v).y - y).abs() < 1e-9)
            })
            .unwrap()
    };
    for order in [1, 2] {
        let bridge =
            blend_sheet_edges(&a, edge_at(&a, 0.), &b, edge_at(&b, 1.), 1., order).unwrap();
        let face = bridge.faces().next().unwrap();
        let Surface::Nurbs(s) = bridge
            .surface(bridge.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!()
        };
        for i in 0..=30 {
            let u = i as f64 / 30.;
            for (v, source) in [(0., &a), (1., &b)] {
                let f = source.faces().next().unwrap();
                let Surface::Nurbs(n) = source
                    .surface(source.face(f).surface.unwrap())
                    .def
                    .as_basic()
                    .unwrap()
                else {
                    panic!()
                };
                let actual = s.derivs2(u, v);
                let uv = n.parameters_of(actual.first.point);
                let normal = n.normal(uv.0, uv.1).unwrap();
                assert!(actual.first.point.distance(n.point(uv.0, uv.1)) < 1e-8);
                assert!(bridge.face_normal(face, u, v).unwrap().dot(normal) > 1. - 1e-8);
                if order == 2 {
                    let j = n.derivs2(uv.0, uv.1);
                    let (x, y) = (j.first.du, j.first.dv);
                    let d = actual.first.dv;
                    let (aa, ab, bb) = (x.dot(x), x.dot(y), y.dot(y));
                    let det = aa * bb - ab * ab;
                    let alpha = (d.dot(x) * bb - d.dot(y) * ab) / det;
                    let beta = (d.dot(y) * aa - d.dot(x) * ab) / det;
                    let expected = j.duu * (alpha * alpha)
                        + j.duv * (2. * alpha * beta)
                        + j.dvv * (beta * beta);
                    assert!((actual.dvv - expected).dot(normal).abs() < 1e-6);
                }
            }
        }
        exchange(&bridge);
        let thick = thicken_sheet(&bridge, 0.01).unwrap();
        assert!(mass_properties(&thick).unwrap().volume > 0.);
        exchange(&thick);
    }
    assert!(blend_sheet_edges(&a, edge_at(&a, 0.), &b, edge_at(&b, 1.), 0., 2).is_err());
}

#[test]
fn curved_sheet_fillet_trims_neighbors_without_creating_a_solid() {
    use openkernel_math::Frame;
    let cyl = cylinder(&Frame::world(), 2., 3.).unwrap();
    let faces:Vec<_>=cyl.faces().filter(|&f|!matches!(cyl.surface(cyl.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p)) if p.point.z.abs()<1e-8)).collect();
    let sheet = extract_sheet(&cyl, &faces).unwrap();
    let edge = sheet
        .edges()
        .find(|&e| sheet.edge(e).fins.len() == 2)
        .unwrap();
    let result = fillet_sheet_edge(&sheet, edge, 0.2).unwrap();
    assert_eq!(result.kind(), openkernel_topo::BodyKind::Sheet);
    assert_eq!(result.census().faces, 3);
    let pi = std::f64::consts::PI;
    let expected = 16. * pi - 4. * pi * 2. * 0.2 + 3. * pi * 0.04 + pi * pi * 0.2 * 1.8;
    assert!((mass_properties(&result).unwrap().area - expected).abs() < 1e-7);
    exchange(&result);
    assert!(sheet_self_intersections(&result, 0.02)
        .unwrap()
        .intersections
        .is_empty());
    assert!(fillet_sheet_edge(&sheet, edge, 2.1).is_err());
    assert!(fillet_sheet_edge(&sheet, edge, -0.1).is_err());
}
