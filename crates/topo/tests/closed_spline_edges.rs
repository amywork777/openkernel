use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Vec3;
use openkernel_topo::{Body, BodyKind, Sense};

#[test]
fn clamped_closed_splines_keep_the_whole_domain_at_the_seam_vertex() {
    for scale in [0.001, 1., 1000.] {
        for sense in [Sense::Positive, Sense::Negative] {
            let mut body = Body::new(BodyKind::Wire);
            body.set_resolution(100. * scale, 1e-9 * scale).unwrap();
            let shift = Vec3::new(4., -3., 2.) * scale;
            let points = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ZERO]
                .map(|p| shift + p * scale)
                .to_vec();
            // A corner at the join: closure does not imply a smooth periodic seam.
            let spline = NurbsCurve::new(
                1,
                KnotVector::new(vec![2., 2., 3., 4., 5., 5.]).unwrap(),
                points,
                None,
            )
            .unwrap();
            assert!(spline.is_closed());
            assert!(!spline.is_periodic());
            let interior = spline.point(3.);
            let curve = body.add_curve(spline, sense);
            let point = body.add_point(shift);
            let vertex = body.add_vertex(point);
            let edge = body.add_edge(Some([vertex; 2]), Some(curve));
            let interval = body.edge_interval(edge).unwrap();
            assert_eq!(
                (interval.start, interval.end),
                if sense.is_positive() {
                    (2., 5.)
                } else {
                    (5., 2.)
                }
            );
            let second = body.add_vertex(point);
            let distinct = body.add_edge(Some([vertex, second]), Some(curve));
            let interval = body.edge_interval(distinct).unwrap();
            assert_eq!(interval.start, interval.end);
            let point = body.add_point(interior);
            let vertex = body.add_vertex(point);
            let interior = body.add_edge(Some([vertex; 2]), Some(curve));
            let interval = body.edge_interval(interior).unwrap();
            assert_eq!(interval.start, interval.end);
        }
    }
}
