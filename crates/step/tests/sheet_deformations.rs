mod sheet_checks;
use openkernel_geom::Surface;
use openkernel_math::{Interval, Vec3};
use openkernel_model::*;
use sheet_checks::exchange;
fn spline_patch() -> Body {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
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
                    j as f64 / 3.,
                    if i == 1 && j == 2 { 0.1 } else { 0. },
                )
            })
        })
        .collect();
    let s = NurbsSurface::new(
        d.clone(),
        d,
        points,
        Some((0..16).map(|i| 1. + 0.02 * i as f64).collect()),
    )
    .unwrap();
    surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap()
}
fn nurbs(b: &Body) -> &openkernel_geom::NurbsSurface {
    let Some(Surface::Nurbs(s)) = b
        .surface(b.face(b.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
    else {
        panic!()
    };
    s
}
#[test]
fn rational_extension_retains_interior_and_boundary_two_jets() {
    let sheet = spline_patch();
    let extended =
        extend_sheet_g2(&sheet, Interval::new(-0.2, 1.2), Interval::new(-0.15, 1.3)).unwrap();
    let (a, b) = (nurbs(&sheet), nurbs(&extended));
    for i in 0..=20 {
        for j in 0..=20 {
            let (u, v) = (i as f64 / 20., j as f64 / 20.);
            let (x, y) = (a.derivs2(u, v), b.derivs2(u, v));
            for (p, q) in [
                (x.first.point, y.first.point),
                (x.first.du, y.first.du),
                (x.first.dv, y.first.dv),
                (x.duu, y.duu),
                (x.duv, y.duv),
                (x.dvv, y.dvv),
            ] {
                assert!(p.distance(q) < 1e-8);
            }
        }
    }
    for t in [0.1, 0.37, 0.8] {
        for u in [0., 1.] {
            let (x, y) = (b.derivs2(u - 1e-7, t), b.derivs2(u + 1e-7, t));
            assert!(x.duu.distance(y.duu) < 1e-5);
            assert!(x.first.du.distance(y.first.du) < 1e-5);
        }
    }
    exchange(&extended);
    let window = extend_sheet_g2(&sheet, Interval::new(0.1, 1.), Interval::new(0., 1.)).unwrap();
    let expected = trim_sheet(&sheet, Interval::new(0.1, 1.), Interval::new(0., 1.)).unwrap();
    assert!(
        (mass_properties(&window).unwrap().area - mass_properties(&expected).unwrap().area).abs()
            < 1e-10
    );
    assert_eq!(nurbs(&window).u_domain(), nurbs(&sheet).u_domain());
    exchange(&window);
    assert!(extend_sheet_g2(&sheet, Interval::new(1., 0.1), Interval::new(0., 1.)).is_err());
}
#[test]
fn variable_offset_tracks_field_and_rejects_bad_scalar_data() {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
    let sheet = spline_patch();
    let d = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let field = NurbsSurface::new(
        d.clone(),
        d.clone(),
        vec![
            Vec3::X * 0.01,
            Vec3::X * 0.04,
            Vec3::X * 0.03,
            Vec3::X * 0.08,
        ],
        None,
    )
    .unwrap();
    let result = variable_offset_sheet(&sheet, &field).unwrap();
    let (a, b) = (nurbs(&sheet), nurbs(&result));
    for i in 0..=30 {
        for j in 0..=30 {
            let (u, v) = (i as f64 / 30., j as f64 / 30.);
            let target = a.point(u, v) + a.normal(u, v).unwrap() * field.point(u, v).x;
            assert!(b.point(u, v).distance(target) < 1e-8);
        }
    }
    exchange(&result);
    let bad = NurbsSurface::new(d.clone(), d, vec![Vec3::Y; 4], None).unwrap();
    assert!(variable_offset_sheet(&sheet, &bad).is_err());
}
#[test]
fn draft_generators_keep_angle_and_reject_collapse() {
    use openkernel_geom::{Circle, NurbsCurve};
    let rail = NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.).unwrap()).unwrap();
    let angle = 0.15_f64;
    let height = 3.;
    let draft = draft_sheet(&rail, Vec3::Z, height, angle).unwrap();
    let s = nurbs(&draft);
    for i in 0..=60 {
        let u = rail.domain().low + rail.domain().length() * i as f64 / 60.;
        let a = s.point(u, 0.);
        let b = s.point(u, height);
        let generator = (b - a).normalized().unwrap();
        assert!((generator.dot(Vec3::Z) - angle.cos()).abs() < 1e-8);
        assert!((b.x.hypot(b.y) - (2. - height * angle.tan())).abs() < 1e-8);
    }
    exchange(&draft);
    assert!(draft_sheet(&rail, Vec3::Z, 20., angle).is_err());
    assert!(draft_sheet(&rail, Vec3::X, height, angle).is_err());
}
