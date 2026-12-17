use openkernel_geom::{Cone, Cylinder, Plane, Sphere, Surface, Torus};
use openkernel_math::{Transform, Vec3};
#[test]
fn analytic_second_partials_match_independent_first_derivative_differences() {
    let surfaces: Vec<Surface> = vec![
        Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Cylinder::new(Vec3::ZERO, Vec3::Z, 3., Vec3::X)
            .unwrap()
            .into(),
        Cone::new(Vec3::ZERO, Vec3::Z, 2., 0.4, Vec3::X)
            .unwrap()
            .into(),
        Sphere::new(Vec3::ZERO, 4., Vec3::Z, Vec3::X)
            .unwrap()
            .into(),
        Torus::new(Vec3::ZERO, Vec3::Z, 5., 1., Vec3::X)
            .unwrap()
            .into(),
    ];
    let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(7., -3., 2.)));
    for s in surfaces {
        for pose in [Transform::IDENTITY, pose] {
            let s = s.transformed(&pose);
            for (u, v) in [(0.3, 0.2), (1.4, 0.7)] {
                let h = 1e-5;
                let jet = s.derivs2(u, v);
                let a = s.derivs(u - h, v);
                let b = s.derivs(u + h, v);
                let c = s.derivs(u, v - h);
                let d = s.derivs(u, v + h);
                assert!(jet.duu.distance((b.du - a.du) / (2. * h)) < 1e-8);
                assert!(jet.duv.distance((b.dv - a.dv) / (2. * h)) < 1e-8);
                assert!(jet.duv.distance((d.du - c.du) / (2. * h)) < 1e-8);
                assert!(jet.dvv.distance((d.dv - c.dv) / (2. * h)) < 1e-8);
            }
        }
    }
}
