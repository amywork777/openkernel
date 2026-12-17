use openkernel_geom::{Circle, Curve, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::*;

fn bezier(p: Vec<Vec3>) -> NurbsCurve {
    let d = p.len() - 1;
    NurbsCurve::new(d, KnotVector::bezier(d, 0., 1.).unwrap(), p, None).unwrap()
}

fn support(b: &Body) -> &NurbsSurface {
    let f = b.faces().next().unwrap();
    let Surface::Nurbs(s) = b
        .surface(b.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}

#[test]
fn twist_scale_sweeps_follow_analytic_motion_and_rigid_poses() {
    let section = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::new(-1., 0., 0.), Vec3::new(0., 1., 0.), Vec3::X],
        Some(vec![1., 0.7, 1.]),
    )
    .unwrap();
    let path: Curve = NurbsCurve::segment(Vec3::ZERO, Vec3::Z * 4.)
        .unwrap()
        .over(-2., 3.)
        .unwrap()
        .into();
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(3., -2., 1.)));
    for pose in [Transform::IDENTITY, pose] {
        let options = SheetSweepOptions {
            twist: vec![0., std::f64::consts::PI],
            scale: vec![1., 2.],
            x_axis: pose.vector(Vec3::X),
            tolerance: 2e-6,
        };
        let body = sweep_sheet(&section, &path.transformed(&pose), -2., 3., &options).unwrap();
        let s = support(&body);
        for i in 0..=17 {
            for j in 0..=37 {
                let (u, v) = (i as f64 / 17., j as f64 / 37.);
                let q = section.point(u);
                let (sn, cs) = (std::f64::consts::PI * v).sin_cos();
                let target = pose.point(Vec3::new(
                    (q.x * cs - q.y * sn) * (1. + v),
                    (q.x * sn + q.y * cs) * (1. + v),
                    4. * v,
                ));
                assert!(s.point(u, v).distance(target) < options.tolerance);
            }
        }
        assert!(openkernel_topo::check(&body).is_empty());
    }
}

#[test]
fn curved_sweep_transport_and_many_turn_laws_do_not_alias() {
    let section = bezier(vec![Vec3::new(-0.3, 0.2, 0.), Vec3::new(0.3, 0.2, 0.)]);
    let circle: Curve = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 6.)
        .unwrap()
        .into();
    let options = SheetSweepOptions {
        x_axis: Vec3::Z,
        tolerance: 1e-6,
        ..Default::default()
    };
    let body = sweep_sheet(&section, &circle, 0., 1.1, &options).unwrap();
    for i in 0..=37 {
        let v = i as f64 / 37.;
        let (sn, cs) = (1.1 * v).sin_cos();
        for u in [0., 0.3, 1.] {
            let q = section.point(u);
            let expected = Vec3::new((6. + q.y) * cs, (6. + q.y) * sn, q.x);
            assert!(support(&body).point(u, v).distance(expected) < options.tolerance);
        }
    }
    let path: Curve = NurbsCurve::segment(Vec3::ZERO, Vec3::Z * 4.)
        .unwrap()
        .into();
    let options = SheetSweepOptions {
        twist: vec![0., 16. * std::f64::consts::PI],
        tolerance: 1e-5,
        ..Default::default()
    };
    let body = sweep_sheet(&section, &path, 0., 1., &options).unwrap();
    for i in 0..=97 {
        let v = i as f64 / 97.;
        let (sn, cs) = (16. * std::f64::consts::PI * v).sin_cos();
        let q = section.point(0.3);
        assert!(
            support(&body).point(0.3, v).distance(Vec3::new(
                q.x * cs - q.y * sn,
                q.x * sn + q.y * cs,
                4. * v
            )) < options.tolerance
        );
    }
    for scale in [vec![], vec![1., 0.], vec![f64::NAN]] {
        assert!(sweep_sheet(
            &section,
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
