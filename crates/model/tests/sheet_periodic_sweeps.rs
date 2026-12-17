use openkernel_geom::{Circle, Curve, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{sweep_sheet, Body, SheetSweepOptions};

fn support(body: &Body) -> &NurbsSurface {
    let f = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}

#[test]
fn rational_periodic_sweeps_keep_whole_sections_and_two_rims() {
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(3., -2., 1.)));
    for reverse in [false, true] {
        for pose in [Transform::IDENTITY, pose] {
            let section = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y * 0.7)
                .unwrap()
                .elevated(3)
                .unwrap()
                .insert_knot(0.37)
                .unwrap()
                .over(-2., 3.)
                .unwrap();
            let section = if reverse { section.reversed() } else { section };
            let before = section.clone();
            let path: Curve = NurbsCurve::segment(Vec3::ZERO, Vec3::Z * 3.)
                .unwrap()
                .into();
            let options = SheetSweepOptions {
                twist: vec![0., 0.4],
                scale: vec![1., 1.3],
                x_axis: pose.vector(Vec3::X),
                tolerance: 1e-8,
            };
            let body = sweep_sheet(&section, &path.transformed(&pose), 0., 1., &options).unwrap();
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!(
                (
                    body.faces().count(),
                    body.edges().count(),
                    body.vertices().count()
                ),
                (1, 2, 0)
            );
            let s = support(&body);
            assert_eq!(s.is_periodic(), (true, false));
            assert_eq!(section, before);
            let section = section.clamped().unwrap().over(0., 1.).unwrap();
            for j in 0..=37 {
                let v = j as f64 / 37.;
                let (sn, cs) = (0.4 * v).sin_cos();
                let place = |q: Vec3| {
                    pose.point(
                        Vec3::new(q.x * cs - q.y * sn, q.x * sn + q.y * cs, 0.) * (1. + 0.3 * v)
                            + Vec3::Z * (3. * v),
                    )
                };
                let actual = s.iso_curve(true, v).unwrap();
                let aw = actual.weights().unwrap();
                let sw = section.weights().unwrap();
                let norm = aw[0] / sw[0];
                for (i, p) in section.points().iter().enumerate() {
                    assert!(place(*p).distance(actual.points()[i]) < options.tolerance);
                    assert!((aw[i] / (sw[i] * norm) - 1.).abs() < 1e-10);
                }
                for i in 0..=63 {
                    let u = i as f64 / 63.;
                    assert!(s.point(u, v).distance(place(section.point(u))) < options.tolerance);
                }
                let a = s.derivs(0., v);
                let b = s.derivs(1., v);
                assert!(a.point.distance(b.point) < 1e-10);
                assert!(a.du.distance(b.du) < 1e-9);
                assert!(a.dv.distance(b.dv) < 1e-9);
            }
        }
    }
}

#[test]
fn periodic_section_sweeps_retain_input_and_path_rejections() {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
    let path: Curve = NurbsCurve::segment(Vec3::ZERO, Vec3::Z * 3.)
        .unwrap()
        .into();
    let closed_unmarked = ring.clone().with_periodic(false).unwrap();
    let spatial = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Z).unwrap();
    for section in [&closed_unmarked, &spatial] {
        assert!(sweep_sheet(section, &path, 0., 1., &Default::default()).is_err());
    }
    let circle: Curve = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 6.)
        .unwrap()
        .into();
    assert!(sweep_sheet(
        &ring,
        &circle,
        0.,
        std::f64::consts::TAU,
        &SheetSweepOptions {
            x_axis: Vec3::Z,
            ..Default::default()
        }
    )
    .is_err());
    for scale in [vec![], vec![1., 0.], vec![f64::NAN]] {
        assert!(sweep_sheet(
            &ring,
            &path,
            0.,
            1.,
            &SheetSweepOptions {
                scale,
                ..Default::default()
            }
        )
        .is_err());
    }
}
