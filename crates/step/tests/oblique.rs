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

// The part above z=1/2 of a torus of major radius 3 and tube radius 1.
// Both edges reference the same supports. Only the chart selects the ring.
#[test]
fn horizontal_torus_charts_keep_both_branches() {
    use openkernel_geom::Torus;
    use openkernel_topo::{Body, BodyKind};
    for swapped in [false, true] {
        let mut body = Body::new(BodyKind::Solid);
        let front = body.add_shell(body.exterior());
        let region = body.add_region(true);
        let back = body.add_shell(region);
        let torus = Surface::Torus(Torus::new(Vec3::ZERO, Vec3::Z, 3., 1., Vec3::X).unwrap());
        let cap = Surface::Plane(Plane::new(Vec3::Z * 0.5, Vec3::Z, Vec3::X).unwrap());
        let wall = body.add_surface(torus.clone(), Sense::Positive);
        let bottom = body.add_surface(cap.clone(), Sense::Positive);
        let band = body.add_face(Some(wall), Sense::Positive, front, back);
        let base = body.add_face(Some(bottom), Sense::Negative, front, back);
        for outer in [true, false] {
            let use_sense = if outer {
                Sense::Positive
            } else {
                Sense::Negative
            };
            let radius = 3. + use_sense.sign() * 0.75f64.sqrt();
            let points = (0..=64)
                .map(|i| {
                    let (s, c) = (TAU * i as f64 / 64.).sin_cos();
                    Vec3::new(c * radius, s * radius, 0.5)
                })
                .collect();
            let (a, b) = if swapped {
                (&torus, &cap)
            } else {
                (&cap, &torus)
            };
            let branch = IntersectionCurve::new(a.clone(), b.clone(), points, true).unwrap();
            let p = branch.chart()[0];
            let sense = if p.point.cross(p.tangent).z > 0. {
                Sense::Positive
            } else {
                Sense::Negative
            };
            let c = body.add_curve(branch, sense);
            let edge = body.add_edge(None, Some(c));
            body.add_loop(band, &[(edge, use_sense)]).unwrap();
            body.add_loop(base, &[(edge, use_sense.flipped())]).unwrap();
        }
        let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
        let text = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
        assert_eq!(text.matches("=CIRCLE(").count(), 2);
        assert_eq!(text.matches("=TOROIDAL_SURFACE(").count(), 1);
        let b = openkernel_step::read_text(&text).unwrap().remove(0);
        let m = mass_properties(&b).unwrap();
        assert!((m.volume - 6. * PI * (PI / 3. - 3f64.sqrt() / 4.)).abs() < 1e-8);
        assert!((m.area - PI * (4. * PI + 6. * 3f64.sqrt())).abs() < 1e-8);
    }
}
