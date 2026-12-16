use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Transform, Vec3};

#[test]
fn nearest_point_converges_near_a_centre_of_curvature() {
    // Extruded parabola z=x^2. The targets sit just below its focal curve,
    // where Gauss--Newton alone converges too slowly from the sample grid.
    let surface = NurbsSurface::new(
        NurbsDirection {
            degree: 2,
            count: 3,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        },
        NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        },
        [-1., 0., 1.]
            .into_iter()
            .enumerate()
            .flat_map(|(i, x)| {
                [0., 1.].map(move |y| Vec3::new(x, y, if i == 1 { -1. } else { 1. }))
            })
            .collect(),
        None,
    )
    .unwrap();
    for x in [-0.055, 0.055] {
        let u = (x + 1.) / 2.;
        let foot = surface.point(u, 0.37);
        let normal = surface.normal(u, 0.37).unwrap();
        for distance in [0.45, 0.49] {
            let target = foot + normal * distance;
            let (a, b) = surface.parameters_of(target);
            assert!(surface.point(a, b).distance(foot) < 1e-10);
            let d = surface.derivs(a, b);
            let off = target - d.point;
            assert!(off.dot(d.du).abs() < 1e-11);
            assert!(off.dot(d.dv).abs() < 1e-11);
        }
    }
    // The result must transform with the geometry, including its scale.
    let pose = Transform::scaling(Vec3::ZERO, 0.01)
        .unwrap()
        .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.91).unwrap())
        .then(&Transform::translation(Vec3::new(2., -3., 1.)));
    let moved = surface.transformed(&pose);
    let foot = surface.point(0.5275, 0.37);
    let target = foot + surface.normal(0.5275, 0.37).unwrap() * 0.49;
    let (a, b) = moved.parameters_of(pose.point(target));
    assert!(moved.point(a, b).distance(pose.point(foot)) < 1e-11);
}
