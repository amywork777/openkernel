use openkernel_geom::{KnotVector, Line, NurbsDirection, NurbsSurface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::mass_properties;
use openkernel_topo::{check, Body, BodyKind, Sense};

#[test]
fn a_trimmed_hairpin_wall_keeps_both_close_branches_in_its_mass() {
    for scale in [0.01, 1., 10.] {
        for oblique in [false, true] {
            let frame = if oblique {
                Frame::from_z(Vec3::new(5., -3., 2.) * scale, Vec3::new(1., 2., 3.)).unwrap()
            } else {
                Frame::world()
            };
            let at =
                |x, y, z| frame.origin() + (frame.x() * x + frame.y() * y + frame.z() * z) * scale;
            let points = [(0., 0.), (10., 0.), (10., 0.01), (4.3, 0.01)]
                .into_iter()
                .flat_map(|(x, y)| [0., 1.].map(|z| at(x, y, z)))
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
                None,
            )
            .unwrap();
            let lower = net.iso_curve(true, 0.2).unwrap();
            let upper = net.iso_curve(true, 0.8).unwrap();
            let p = [
                lower.point(0.),
                lower.point(3.),
                upper.point(3.),
                upper.point(0.),
            ];
            let mut body = Body::new(BodyKind::Sheet);
            let shell = body.add_shell(body.exterior());
            let surface = body.add_surface(net, Sense::Positive);
            let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
            let vertices = p.map(|q| {
                let q = body.add_point(q);
                body.add_vertex(q)
            });
            let a = body.add_curve(lower, Sense::Positive);
            let b = body.add_curve(upper, Sense::Positive);
            let a = body.add_edge(Some([vertices[0], vertices[1]]), Some(a));
            let b = body.add_edge(Some([vertices[3], vertices[2]]), Some(b));
            let mut line = |i: usize, j: usize| {
                let c = body.add_curve(
                    Line::new(p[i], (p[j] - p[i]).normalized().unwrap()).unwrap(),
                    Sense::Positive,
                );
                body.add_edge(Some([vertices[i], vertices[j]]), Some(c))
            };
            let right = line(1, 2);
            let left = line(3, 0);
            body.add_loop(
                face,
                &[
                    (a, Sense::Positive),
                    (right, Sense::Positive),
                    (b, Sense::Negative),
                    (left, Sense::Positive),
                ],
            )
            .unwrap();
            assert!(check(&body).is_empty(), "{:?}", check(&body));
            let m = mass_properties(&body).unwrap();
            let length = 15.71;
            let centre = at(
                (10. * 5. + 0.01 * 10. + 5.7 * 7.15) / length,
                (0.01 * 0.005 + 5.7 * 0.01) / length,
                0.5,
            );
            assert!(
                (m.area / (length * 0.6 * scale * scale) - 1.).abs() < 1e-9,
                "scale={scale} oblique={oblique} {m:?}"
            );
            assert!(
                m.centre.distance(centre) < 1e-9 * scale,
                "scale={scale} oblique={oblique} {m:?}"
            );
        }
    }
}
