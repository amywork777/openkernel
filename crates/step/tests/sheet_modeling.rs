use openkernel_geom::{NurbsCurve, Plane, Surface};
use openkernel_math::{Interval, Vec3};
use openkernel_model::*;
use openkernel_topo::{check, BodyKind};

fn plane() -> Surface {
    Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into()
}
fn range(a: f64, b: f64) -> Interval {
    Interval::new(a, b)
}
fn exchange(body: &Body) {
    assert!(check(body).is_empty(), "{:?}", check(body));
    let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
    openkernel_topo::compare(body, &restored).unwrap();
    for schema in [
        openkernel_step::Schema::Ap203,
        openkernel_step::Schema::Ap214,
        openkernel_step::Schema::Ap242,
    ] {
        let text = openkernel_step::write_text(&restored, schema).unwrap();
        let copy = openkernel_step::read_text(&text).unwrap().remove(0);
        assert_eq!(copy.kind(), body.kind());
        assert_eq!(copy.census(), body.census());
        assert!(check(&copy).is_empty());
        let before = tessellate(body, &FacetOptions::new(0.01, 0.2)).unwrap();
        let after = tessellate(&copy, &FacetOptions::new(0.01, 0.2)).unwrap();
        assert!(!before.triangles.is_empty());
        assert!(!after.triangles.is_empty());
        for (source, target) in [(&before, &copy), (&after, body)] {
            for &point in &source.points {
                let distance = target
                    .surfaces()
                    .filter_map(|id| target.surface(id).def.as_basic())
                    .map(|surface| surface.distance_to(point))
                    .fold(f64::INFINITY, f64::min);
                assert!(distance < 1e-7, "exchanged mesh left support by {distance}");
            }
        }
        if body.kind() == BodyKind::Solid {
            assert!(
                (mass_properties(body).unwrap().volume - mass_properties(&copy).unwrap().volume)
                    .abs()
                    < 1e-8
            );
        }
    }
}
#[test]
fn plane_trim_offset_thicken_exchange() {
    let sheet = surface_sheet(&plane(), range(-2., 3.), range(-1., 4.)).unwrap();
    assert_eq!(sheet.kind(), BodyKind::Sheet);
    exchange(&sheet);
    let trim = trim_sheet(&sheet, range(0., 2.), range(0., 3.)).unwrap();
    exchange(&trim);
    for d in [-2., 2.] {
        let shifted = offset_sheet(&trim, d).unwrap();
        assert!(shifted
            .vertices()
            .all(|v| (shifted.position(v).z - d).abs() < 1e-10));
        exchange(&shifted);
        let solid = thicken_sheet(&trim, d).unwrap();
        assert!((mass_properties(&solid).unwrap().volume - 12.).abs() < 1e-8);
        exchange(&solid);
    }
    assert!(untrim_sheet(&sheet).is_err());
    assert!(surface_sheet(&plane(), range(1., 1.), range(0., 1.)).is_err());
    assert!(offset_sheet(&sheet, f64::NAN).is_err());
    assert!(thicken_sheet(&sheet, 0.).is_err());
}
#[test]
fn ruled_trim_untrim_extend_exchange() {
    let a = NurbsCurve::interpolate(
        &[Vec3::ZERO, Vec3::new(1., 0., 1.), Vec3::new(2., 0., 0.)],
        2,
    )
    .unwrap();
    let b = a.transformed(&openkernel_math::Transform::translation(Vec3::Y * 3.));
    let sheet = ruled_sheet(&a, &b).unwrap();
    exchange(&sheet);
    let s = sheet.surface(sheet.face(sheet.faces().next().unwrap()).surface.unwrap());
    let Surface::Nurbs(n) = s.def.as_basic().unwrap() else {
        panic!()
    };
    let u = n.u_domain();
    let v = n.v_domain();
    let trimmed = trim_sheet(
        &sheet,
        range(u.at(0.2), u.at(0.8)),
        range(v.at(0.1), v.at(0.9)),
    )
    .unwrap();
    exchange(&trimmed);
    let untrimmed = untrim_sheet(&trimmed).unwrap();
    openkernel_topo::compare(&sheet, &untrimmed).unwrap();
    let extended = extend_sheet(
        &sheet,
        range(u.low - 0.1, u.high + 0.1),
        range(v.low - 0.1, v.high + 0.1),
    )
    .unwrap();
    exchange(&extended);
    assert!(trim_sheet(&sheet, range(u.low - 1., u.high), v).is_err());
}
#[test]
fn sew_cube_and_open_corner() {
    let defs = [
        (Vec3::ZERO, -Vec3::Z, Vec3::Y),
        (Vec3::Z, Vec3::Z, Vec3::X),
        (Vec3::ZERO, -Vec3::Y, Vec3::X),
        (Vec3::Y, Vec3::Y, Vec3::Z),
        (Vec3::ZERO, -Vec3::X, Vec3::Z),
        (Vec3::X, Vec3::X, Vec3::Y),
    ];
    let sheets: Vec<_> = defs
        .into_iter()
        .map(|(p, n, x)| {
            surface_sheet(
                &Plane::new(p, n, x).unwrap().into(),
                range(0., 1.),
                range(0., 1.),
            )
            .unwrap()
        })
        .collect();
    let refs: Vec<_> = sheets.iter().collect();
    let solid = sew_sheets(&refs).unwrap();
    assert_eq!(solid.kind(), BodyKind::Solid);
    assert!((mass_properties(&solid).unwrap().volume - 1.).abs() < 1e-9);
    exchange(&solid);
    let open = sew_sheets(&[&sheets[0], &sheets[2]]).unwrap();
    assert_eq!(open.kind(), BodyKind::Sheet);
    assert_eq!(open.census().edges, 7);
    exchange(&open);
    assert!(sew_sheets(&[]).is_err());
    assert!(sew_sheets(&[&sheets[0], &sheets[0]]).is_err());
}

#[test]
fn reject_disconnected_nonmanifold_and_nonfinite_sheets() {
    let a = surface_sheet(&plane(), range(0., 1.), range(0., 1.)).unwrap();
    let b = offset_sheet(&a, 3.).unwrap();
    assert!(sew_sheets(&[&a, &b]).is_err());
    assert!(sew_sheets(&[&a, &a, &a]).is_err());
    assert!(surface_sheet(&plane(), range(0., f64::INFINITY), range(0., 1.)).is_err());
    let mut invalid = a.clone();
    let vertex = invalid.vertices().next().unwrap();
    let point = invalid.vertex(vertex).point;
    invalid.set_point_position(point, Vec3::new(0., 0., 5.));
    assert!(sew_sheets(&[&invalid]).is_err());
    assert!(thicken_sheet(&invalid, 1.).is_err());
}

#[test]
fn extract_trimmed_analytic_faces_without_mutation() {
    let solid = cylinder(&Frame::world(), 2., 3.).unwrap();
    let original = solid.clone();
    let closed = extract_sheet(&solid, &solid.faces().collect::<Vec<_>>()).unwrap();
    assert_eq!(closed.kind(), BodyKind::Sheet);
    assert_eq!(mass_properties(&closed).unwrap().volume, 0.);
    exchange(&closed);
    let restored = sew_sheets(&[&closed]).unwrap();
    assert!((mass_properties(&restored).unwrap().volume - std::f64::consts::PI * 12.).abs() < 1e-8);
    for face in solid.faces() {
        let sheet = extract_sheet(&solid, &[face]).unwrap();
        assert_eq!(sheet.kind(), BodyKind::Sheet);
        exchange(&sheet);
    }
    let face = solid.faces().next().unwrap();
    assert!(extract_sheet(&solid, &[face, face]).is_err());
    assert!(extract_sheet(&solid, &[]).is_err());
    openkernel_topo::compare(&solid, &original).unwrap();
}

#[test]
fn sew_curved_faces_and_multiface_sheets() {
    let solid = cylinder(&Frame::world(), 2., 3.).unwrap();
    let faces: Vec<_> = solid.faces().collect();
    let sheets: Vec<_> = faces
        .iter()
        .map(|f| extract_sheet(&solid, &[*f]).unwrap())
        .collect();
    let restored = sew_sheets(&sheets.iter().collect::<Vec<_>>()).unwrap();
    assert!((mass_properties(&restored).unwrap().volume - std::f64::consts::PI * 12.).abs() < 1e-8);
    exchange(&restored);
    let adjacent = solid.faces_of_edge(solid.edges().next().unwrap());
    let partial = extract_sheet(&solid, &adjacent).unwrap();
    let remaining = faces.iter().position(|f| !adjacent.contains(f)).unwrap();
    let restored = sew_sheets(&[&partial, &sheets[remaining]]).unwrap();
    exchange(&restored);
}

#[test]
fn arbitrary_trim_wires_and_holes() {
    use openkernel_geom::Circle;
    let base = surface_sheet(&plane(), range(-5., 5.), range(-5., 5.)).unwrap();
    let outer =
        NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 3.).unwrap()).unwrap();
    let inner = NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap())
        .unwrap()
        .reversed();
    let sheet = trim_sheet_wires(&base, &[vec![outer], vec![inner]]).unwrap();
    assert!((mass_properties(&sheet).unwrap().area - std::f64::consts::PI * 8.).abs() < 1e-7);
    exchange(&sheet);
    assert!(trim_sheet_wires(&base, &[]).is_err());
    let open = NurbsCurve::segment(Vec3::ZERO, Vec3::X).unwrap();
    assert!(trim_sheet_wires(&base, &[vec![open]]).is_err());
}

#[test]
fn curved_offset_and_thickening() {
    let a = NurbsCurve::interpolate(
        &[Vec3::ZERO, Vec3::new(1., 0., 0.2), Vec3::new(2., 0., 0.)],
        2,
    )
    .unwrap();
    let b = a.transformed(&openkernel_math::Transform::translation(Vec3::Y * 3.));
    let sheet = ruled_sheet(&a, &b).unwrap();
    for d in [-0.1, 0.1] {
        let shifted = offset_sheet(&sheet, d).unwrap();
        let source = sheet
            .surface(sheet.face(sheet.faces().next().unwrap()).surface.unwrap())
            .def
            .as_basic()
            .unwrap();
        let target = shifted
            .surface(
                shifted
                    .face(shifted.faces().next().unwrap())
                    .surface
                    .unwrap(),
            )
            .def
            .as_basic()
            .unwrap();
        for i in 0..31 {
            for j in 0..11 {
                let (u, v) = (i as f64 / 30., j as f64 / 10.);
                assert!(
                    target
                        .point(u, v)
                        .distance(source.point(u, v) + source.normal(u, v).unwrap() * d)
                        < sheet.res_linear()
                );
            }
        }
        exchange(&shifted);
        let solid = thicken_sheet(&sheet, d).unwrap();
        assert!(mass_properties(&solid).unwrap().volume > 0.5);
        exchange(&solid);
    }
}

#[test]
fn curved_trim_holes_and_cylindrical_offsets() {
    use openkernel_geom::Circle;
    let a = NurbsCurve::interpolate(
        &[Vec3::ZERO, Vec3::new(1., 0., 0.2), Vec3::new(2., 0., 0.)],
        2,
    )
    .unwrap();
    let b = a.transformed(&openkernel_math::Transform::translation(Vec3::Y * 3.));
    let base = ruled_sheet(&a, &b).unwrap();
    let circle = |r| {
        NurbsCurve::circle(&Circle::new(Vec3::new(0.5, 0.5, 0.), Vec3::Z, Vec3::X, r).unwrap())
            .unwrap()
    };
    let trimmed =
        trim_sheet_wires(&base, &[vec![circle(0.4)], vec![circle(0.1).reversed()]]).unwrap();
    exchange(&trimmed);
    exchange(&offset_sheet(&trimmed, 0.1).unwrap());
    let solid = cylinder(&Frame::world(), 2., 3.).unwrap();
    let face = solid
        .faces()
        .find(|&f| {
            matches!(
                solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cylinder(_))
            )
        })
        .unwrap();
    let wall = extract_sheet(&solid, &[face]).unwrap();
    for d in [-0.3, 0.3] {
        let shifted = offset_sheet(&wall, d).unwrap();
        assert!(
            (mass_properties(&shifted).unwrap().area - std::f64::consts::TAU * (2. + d) * 3.).abs()
                < 1e-7
        );
        exchange(&shifted);
    }
    assert!(offset_sheet(&wall, -2.).is_err());
}

#[test]
fn smooth_closed_bezier_trim_and_nonmatching_curved_edges() {
    use openkernel_geom::KnotVector;
    let base = surface_sheet(&plane(), range(-5., 5.), range(-5., 5.)).unwrap();
    let uv = NurbsCurve::new(
        4,
        KnotVector::bezier(4, 0., 1.).unwrap(),
        vec![
            Vec3::X,
            Vec3::new(1., 1., 0.),
            Vec3::new(-2., 0., 0.),
            Vec3::new(1., -1., 0.),
            Vec3::X,
        ],
        None,
    )
    .unwrap();
    exchange(&trim_sheet_wires(&base, &[vec![uv]]).unwrap());
    let curved = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::ZERO, Vec3::new(0.5, 0., 0.2), Vec3::X],
        None,
    )
    .unwrap();
    let line = NurbsCurve::segment(Vec3::ZERO, Vec3::X).unwrap();
    let a = ruled_sheet(
        &curved,
        &curved.transformed(&openkernel_math::Transform::translation(Vec3::Y)),
    )
    .unwrap();
    let b = ruled_sheet(
        &line,
        &line.transformed(&openkernel_math::Transform::translation(-Vec3::Y)),
    )
    .unwrap();
    assert!(sew_sheets(&[&a, &b]).is_err());
}

#[test]
fn planar_polygon_spline_trims_thicken_without_losing_concavity() {
    let base = surface_sheet(&plane(), range(-5., 5.), range(-5., 5.)).unwrap();
    let corners = [
        Vec3::ZERO,
        Vec3::new(3., 0., 0.),
        Vec3::new(3., 1., 0.),
        Vec3::new(1., 1., 0.),
        Vec3::new(1., 3., 0.),
        Vec3::new(0., 3., 0.),
    ];
    let wire = (0..corners.len())
        .map(|i| NurbsCurve::segment(corners[i], corners[(i + 1) % corners.len()]).unwrap())
        .collect();
    let sheet = trim_sheet_wires(&base, &[wire]).unwrap();
    for distance in [-2., 2.] {
        let solid = thicken_sheet(&sheet, distance).unwrap();
        assert!((mass_properties(&solid).unwrap().volume - 10.).abs() < 1e-9);
        exchange(&solid);
    }
}
