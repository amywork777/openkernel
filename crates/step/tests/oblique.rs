//! The sloping cap z=4+x/2 cuts a radius-two cylinder in a full ellipse.
use openkernel_geom::{Curve, IntersectionCurve, Plane, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cylinder, mass_properties};
use openkernel_topo::Sense;
use std::f64::consts::{PI, TAU};
#[test]
fn sloping_cap_preserves_ellipse_and_edge_direction_in_either_chart_order() {
    for reversed in [false, true] {
        let mut body = cylinder(&Frame::world(), 2., 4.).unwrap();
        let cap = body
            .faces()
            .find(|&f| body.face_normal(f, 0., 0.) == Some(Vec3::Z))
            .unwrap();
        let edge = body.fin(body.loop_(body.face(cap).loops[0]).fins()[0]).edge;
        let wall = body
            .faces_of_edge(edge)
            .into_iter()
            .find(|&f| f != cap)
            .unwrap();
        let side = body
            .surface(body.face(wall).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
            .clone();
        let normal = Vec3::new(-1., 0., 2.).normalized().unwrap();
        let plane = Surface::Plane(Plane::new(4. * Vec3::Z, normal, Vec3::Y).unwrap());
        let surface = body.add_surface(plane.clone(), Sense::Positive);
        body.set_face_surface(cap, Some(surface), Sense::Positive);
        let samples = (0..=64)
            .map(|k| {
                let (s, c) = (TAU * k as f64 / 64.).sin_cos();
                Vec3::new(2. * c, 2. * s, 4. + c)
            })
            .collect();
        let (first, second) = if reversed {
            (plane, side)
        } else {
            (side, plane)
        };
        let branch = IntersectionCurve::new(first, second, samples, true).unwrap();
        let start = branch.chart()[0];
        let sense = if (start.point - Vec3::Z * 4.)
            .cross(start.tangent)
            .dot(normal)
            > 0.
        {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let c = body.add_curve(branch, sense);
        body.set_edge_curve(edge, Some(c));
        let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
        let text = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
        assert_eq!(text.matches("=ELLIPSE(").count(), 1);
        let result = openkernel_step::read_text(&text).unwrap().remove(0);
        assert!(result
            .edges()
            .any(|e| matches!(result.edge_curve(e), Some((Curve::Ellipse(_), _)))));
        let m = mass_properties(&result).unwrap();
        assert!((m.volume - 16. * PI).abs() < 1e-8);
        assert!((m.area - (20. + 2. * 5f64.sqrt()) * PI).abs() < 1e-8);
        assert!(m.centre.distance(Vec3::new(0.125, 0., 65. / 32.)) < 1e-8);
    }
}
