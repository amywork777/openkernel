use openkernel_geom::Circle;
use openkernel_math::Vec3;
use openkernel_topo::{Body, BodyKind, Sense};

#[test]
fn distinct_vertices_keep_short_periodic_arcs_below_model_tolerance() {
    for scale in [0.001, 1., 1000.] {
        for sense in [Sense::Positive, Sense::Negative] {
            let mut body = Body::new(BodyKind::Wire);
            body.set_resolution(10. * scale, 0.01 * scale).unwrap();
            let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, scale).unwrap();
            let delta = 0.005 * sense.sign();
            let vertices = [1., 1. + delta].map(|t| {
                let p = body.add_point(circle.point(t));
                body.add_vertex(p)
            });
            let curve = body.add_curve(circle, sense);
            let edge = body.add_edge(Some(vertices), Some(curve));
            let span = body.edge_interval(edge).unwrap();
            assert!((span.end - span.start - delta).abs() < 1e-13);
            let closed = body.add_edge(Some([vertices[0]; 2]), Some(curve));
            let span = body.edge_interval(closed).unwrap();
            assert!((span.end - span.start - sense.sign() * std::f64::consts::TAU).abs() < 1e-13);
        }
    }
}
