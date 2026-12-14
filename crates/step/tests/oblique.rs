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

// Base radius 3 at z=0 and apex z=6. Substituting z=4+x/2 into
// x²+y²=(3-z/2)² gives 15x²+8x+16y²=16.
#[test]
fn oblique_cone_cap_preserves_the_removed_pyramid_moments() {
    for reversed in [false, true] {
        for slope in [-0.5, 0., 0.5] {
            let mut body = openkernel_model::cone(&Frame::world(), 3., 1., 4.).unwrap();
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
            let normal = Vec3::new(-slope, 0., 1.).normalized().unwrap();
            let plane = Surface::Plane(Plane::new(4. * Vec3::Z, normal, Vec3::Y).unwrap());
            let surface = body.add_surface(plane.clone(), Sense::Positive);
            body.set_face_surface(cap, Some(surface), Sense::Positive);
            let (x0, rx, ry) = if slope == 0. {
                (0., 1., 1.)
            } else {
                (-8. * slope / 15., 16. / 15., 4. / 15f64.sqrt())
            };
            let centre = Vec3::new(x0, 0., 4. + slope * x0);
            let samples = (0..=64)
                .map(|k| {
                    let (s, c) = (TAU * k as f64 / 64.).sin_cos();
                    centre + Vec3::new(c * rx, s * ry, slope * c * rx)
                })
                .collect();
            let (a, b) = if reversed {
                (plane, side)
            } else {
                (side, plane)
            };
            let branch = IntersectionCurve::new(a, b, samples, true).unwrap();
            let p = branch.chart()[0];
            let sense = if (p.point - centre).cross(p.tangent).dot(normal) > 0. {
                Sense::Positive
            } else {
                Sense::Negative
            };
            let c = body.add_curve(branch, sense);
            body.set_edge_curve(edge, Some(c));
            let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
            let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
            let text = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
            assert_eq!(text.matches("=ELLIPSE(").count(), usize::from(slope != 0.));
            let part = openkernel_step::read_text(&text).unwrap().remove(0);
            let m = mass_properties(&part).unwrap();
            let full = 18. * PI;
            let removed = PI * rx * ry * 2. / 3.;
            let moment = Vec3::Z * 1.5 * full - (Vec3::Z * 6. + centre * 3.) * (removed / 4.);
            assert!((m.volume - (full - removed)).abs() < 1e-8, "{m:?}");
            assert!(m.centre.distance(moment / (full - removed)) < 1e-8, "{m:?}");
        }
    }
}
