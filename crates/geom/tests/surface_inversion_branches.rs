use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Frame, Transform, Vec3};

fn hairpin(scale: f64, oblique: bool, rational: bool) -> (NurbsSurface, Vec3) {
    let frame = if oblique {
        Frame::from_z(Vec3::new(5., -3., 2.) * scale, Vec3::new(1., 2., 3.)).unwrap()
    } else {
        Frame::world()
    };
    let points = [(0., 0.), (10., 0.), (10., 0.01), (4.3, 0.01)]
        .into_iter()
        .flat_map(|(x, y)| {
            [0., 1.]
                .map(|z| frame.origin() + (frame.x() * x + frame.y() * y + frame.z() * z) * scale)
        })
        .collect();
    let net = NurbsSurface::new(
        NurbsDirection {
            degree: 1,
            count: 4,
            knots: KnotVector::new(vec![0., 0., 1., 2., 3., 3.]).unwrap(),
        },
        NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::new(vec![0., 0., 1., 1.]).unwrap(),
        },
        points,
        rational.then_some(vec![1., 1., 4., 4., 2., 2., 1., 1.]),
    )
    .unwrap();
    (net, frame.y())
}

#[test]
fn a_nearby_return_branch_cannot_capture_surface_inversion() {
    for scale in [0.01, 1., 10.] {
        for oblique in [false, true] {
            for rational in [false, true] {
                let (net, across) = hairpin(scale, oblique, rational);
                let expected = net.point(0.42, 0.37);
                for offset in [0., -0.001 * scale] {
                    let target = expected + across * offset;
                    let (u, v) = net.parameters_of(target);
                    assert!(
                        net.point(u, v).distance(expected) < 1e-10 * scale,
                        "scale={scale} oblique={oblique} rational={rational} offset={offset} uv=({u},{v}) distance={}",
                        net.point(u, v).distance(expected)
                    );
                    assert!((u - 0.42).abs() < 1e-10 && (v - 0.37).abs() < 1e-10);
                }
            }
        }
    }
}

#[test]
fn cached_patch_bounds_follow_rotations_reflections_and_scaling() {
    let (net, across) = hairpin(1., false, true);
    let expected = net.point(0.42, 0.37);
    let target = expected - across * 0.001;
    // Populate both the sample cloud and the competing control-hull cache.
    net.parameters_of(target);
    for transform in [
        Transform::rotation(Vec3::new(2., -3., 4.), Vec3::new(1., 2., 3.), 0.7).unwrap(),
        Transform::reflection(Vec3::new(2., -3., 4.), Vec3::new(1., 2., 3.)).unwrap(),
        Transform::scaling(Vec3::new(2., -3., 4.), 0.03).unwrap(),
    ] {
        let moved = net.transformed(&transform);
        let (u, v) = moved.parameters_of(transform.point(target));
        assert!(moved.point(u, v).distance(transform.point(expected)) < 1e-10);
        assert!((u - 0.42).abs() < 1e-10 && (v - 0.37).abs() < 1e-10);
    }
}
