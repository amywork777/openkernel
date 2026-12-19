use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::network_sheet;
fn curve(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let p = points.len() - 1;
    NurbsCurve::new(p, KnotVector::bezier(p, 0., 1.).unwrap(), points, weights).unwrap()
}
fn data() -> (NurbsCurve, Vec<NurbsCurve>, Vec<NurbsCurve>) {
    let c = curve(
        vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
        Some(vec![1., 0.7, 1.]),
    );
    let sections = [0., 0.5, 1.]
        .iter()
        .map(|&v| {
            c.transformed(&Transform::scaling(Vec3::ZERO, 1. + 0.1 * v + 0.2 * v * v).unwrap())
                .transformed(&Transform::translation(Vec3::Z * (3. * v)))
        })
        .collect();
    let guides = [0., 0.5, 1.]
        .iter()
        .map(|&u| {
            let p = c.point(u);
            let a = 0.2 + 0.1 * u;
            curve(
                vec![
                    p,
                    p * (1. + 0.1 / 3.) + Vec3::Z + Vec3::Y * (a / 6.),
                    p * (1. + 0.4 / 3.) + Vec3::Z * 2. - Vec3::Y * (a / 6.),
                    p * 1.3 + Vec3::Z * 3.,
                ],
                None,
            )
        })
        .collect();
    (c, sections, guides)
}
#[test]
fn rational_networks_retain_both_curve_families_and_parameter_directions() {
    let (c, sections, guides) = data();
    let at = [0., 0.5, 1.];
    for swap in [false, true] {
        let b = if swap {
            network_sheet(&guides, &at, &sections, &at)
        } else {
            network_sheet(&sections, &at, &guides, &at)
        }
        .unwrap();
        assert!(openkernel_topo::check(&b).is_empty());
        assert_eq!(b.edges().count(), 4);
        let f = b.faces().next().unwrap();
        let Surface::Nurbs(s) = b
            .surface(b.face(f).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!("spline")
        };
        assert!(s.weights().is_some());
        for i in 0..=64 {
            for j in 0..=32 {
                let (u, v) = (i as f64 / 64., j as f64 / 32.);
                let p = c.derivs(u);
                let (m, dm) = (1. + 0.1 * v + 0.2 * v * v, 0.1 + 0.4 * v);
                let (f, df, ddf) = (
                    v * (v - 0.5) * (v - 1.),
                    3. * v * v - 3. * v + 0.5,
                    6. * v - 3.,
                );
                let a = 0.2 + 0.1 * u;
                let expected = [
                    p.point * m + Vec3::Z * (3. * v) + Vec3::Y * (a * f),
                    p.d1 * m + Vec3::Y * (0.1 * f),
                    p.point * dm + Vec3::Z * 3. + Vec3::Y * (a * df),
                    p.d2 * m,
                    p.d1 * dm + Vec3::Y * (0.1 * df),
                    p.point * 0.4 + Vec3::Y * (a * ddf),
                ];
                let d = if swap {
                    s.derivs2(v, u)
                } else {
                    s.derivs2(u, v)
                };
                let actual = if swap {
                    [d.first.point, d.first.dv, d.first.du, d.dvv, d.duv, d.duu]
                } else {
                    [d.first.point, d.first.du, d.first.dv, d.duu, d.duv, d.dvv]
                };
                for (a, e) in actual.iter().zip(expected) {
                    assert!(a.distance(e) < 1e-8);
                }
            }
        }
    }
}
#[test]
fn rational_networks_check_weights_crossings_and_parameters() {
    let (_, sections, guides) = data();
    let at = [0., 0.5, 1.];
    let mut bad = sections.clone();
    bad[1] = curve(bad[1].points().to_vec(), Some(vec![1., 0.8, 1.]));
    assert!(network_sheet(&bad, &at, &guides, &at).is_err());
    let rational_guides: Vec<_> = guides
        .iter()
        .map(|g| curve(g.points().to_vec(), Some(vec![1.; g.points().len()])))
        .collect();
    let body = network_sheet(&sections, &at, &rational_guides, &at).unwrap();
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(surface) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    for (family, along_u) in [(&sections, true), (&rational_guides, false)] {
        for (curve, &station) in family.iter().zip(&at) {
            let actual = surface.iso_curve(along_u, station).unwrap();
            for i in 0..=128 {
                let t = i as f64 / 128.;
                let (a, e) = (actual.derivs(t), curve.derivs(t));
                for (a, e) in [(a.point, e.point), (a.d1, e.d1), (a.d2, e.d2)] {
                    assert!(a.distance(e) < 1e-8);
                }
            }
        }
    }
    let mut bad = guides.clone();
    bad[1] = bad[1].transformed(&Transform::translation(Vec3::Y * 0.01));
    assert!(network_sheet(&sections, &at, &bad, &at).is_err());
    assert!(network_sheet(&sections, &at, &guides, &[0., 0., 1.]).is_err());
    assert!(network_sheet(&sections, &[0., f64::NAN, 1.], &guides, &at).is_err());
}
