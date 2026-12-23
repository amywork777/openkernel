use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, ModelError, SheetGuide, SheetLoftOptions};
fn curve(points: Vec<Vec3>, weights: Vec<f64>) -> NurbsCurve {
    let degree = points.len() - 1;
    NurbsCurve::new(
        degree,
        KnotVector::bezier(degree, 0., 1.).unwrap(),
        points,
        Some(weights),
    )
    .unwrap()
}
fn guide(point: Vec3, path: &NurbsCurve, slope: f64) -> NurbsCurve {
    let p = path.points();
    let w = path.weights().unwrap();
    let end = 1. + slope;
    let weights = [w[0], (w[0] + 2. * w[1]) / 3., (2. * w[1] + w[2]) / 3., w[2]];
    let numerator = [
        p[0] * w[0],
        (p[0] * w[0] + p[1] * (2. * w[1])) / 3.,
        (p[1] * (2. * w[1]) + p[2] * w[2]) / 3.,
        p[2] * w[2],
    ];
    let scale = [
        w[0],
        (w[0] * end + 2. * w[1]) / 3.,
        (2. * w[1] * end + w[2]) / 3.,
        w[2] * end,
    ];
    curve(
        (0..4)
            .map(|i| (numerator[i] + point * scale[i]) / weights[i])
            .collect(),
        weights.to_vec(),
    )
}
fn data() -> (NurbsCurve, NurbsCurve, Vec<NurbsCurve>, Vec<NurbsCurve>) {
    let c = curve(vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y], vec![1., 0.7, 1.]);
    let d = curve(
        vec![
            Vec3::ZERO,
            Vec3::new(0.25, 0.1, 1.),
            Vec3::new(0.1, 0.3, 3.),
        ],
        vec![1., 0.8, 1.],
    );
    let sections = [0., 0.5, 1.]
        .iter()
        .map(|&v| {
            c.transformed(&Transform::scaling(Vec3::ZERO, 1. + 0.2 * v).unwrap())
                .transformed(&Transform::translation(d.point(v)))
        })
        .collect();
    let guides = [0., 0.3, 0.7, 1.]
        .iter()
        .map(|&u| guide(c.point(u), &d, 0.2))
        .collect();
    (c, d, sections, guides)
}
fn build(
    sections: &[NurbsCurve],
    stations: &[f64],
    guides: &[NurbsCurve],
    at: &[f64],
    degree: usize,
) -> Result<openkernel_topo::Body, ModelError> {
    loft_sheet(
        sections,
        &SheetLoftOptions {
            degree,
            parameters: Some(stations.to_vec()),
            guides: guides
                .iter()
                .zip(at)
                .rev()
                .map(|(curve, &parameter)| SheetGuide {
                    curve: curve.clone(),
                    parameter,
                })
                .collect(),
        },
    )
}
#[test]
fn multiple_rational_guides_retain_changing_sections_and_full_surface_jets() {
    let (profile, d, _, _) = data();
    let vs = [0., 0.5, 1.];
    for rational in [false, true] {
        let c = if rational {
            profile.clone()
        } else {
            NurbsCurve::new(
                profile.degree(),
                profile.knots().clone(),
                profile.points().to_vec(),
                None,
            )
            .unwrap()
        };
        let sections: Vec<_> = vs
            .iter()
            .map(|&v| {
                c.transformed(&Transform::scaling(Vec3::ZERO, 1. + 0.2 * v).unwrap())
                    .transformed(&Transform::translation(d.point(v)))
            })
            .collect();
        for degree in [1, 3] {
            for at in [[0., 0.3, 0.7, 1.], [0.2, 0.4, 0.6, 0.8]] {
                let guides: Vec<_> = at.iter().map(|&u| guide(c.point(u), &d, 0.2)).collect();
                let b = build(&sections, &vs, &guides, &at, degree).unwrap();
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
                    for j in 0..=64 {
                        let (u, v) = (i as f64 / 64., j as f64 / 64.);
                        let p = c.derivs(u);
                        let q = d.derivs(v);
                        let m = 1. + 0.2 * v;
                        let want = [
                            p.point * m + q.point,
                            p.d1 * m,
                            p.point * 0.2 + q.d1,
                            p.d2 * m,
                            p.d1 * 0.2,
                            q.d2,
                        ];
                        let a = s.derivs2(u, v);
                        for (a, e) in [a.first.point, a.first.du, a.first.dv, a.duu, a.duv, a.dvv]
                            .iter()
                            .zip(want)
                        {
                            assert!(a.distance(e) < 1e-8);
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn rational_guide_families_reject_varying_denominators_and_bad_constraints() {
    let (_, _, sections, guides) = data();
    let vs = [0., 0.5, 1.];
    let at = [0., 0.3, 0.7, 1.];
    let ends = [sections[0].clone(), sections[2].clone()];
    let rails = [guides[0].clone(), guides[3].clone()];
    let mut varied = ends.clone();
    varied[1] = curve(varied[1].points().to_vec(), vec![1., 0.8, 1.]);
    // These rails sit where the changed weight leaves the section fixed, so a
    // common denominator now represents this fixture exactly. Its geometry is
    // certified in sheet_unequal_weight_guides.rs; interior rails still miss.
    build(&varied, &[0., 1.], &rails, &[0., 1.], 3).unwrap();
    let mut varied = rails.clone();
    let mut w = varied[1].weights().unwrap().to_vec();
    w[1] *= 0.9;
    varied[1] = curve(varied[1].points().to_vec(), w);
    assert!(build(&ends, &[0., 1.], &varied, &[0., 1.], 3).is_err());
    let mut bad = guides.clone();
    bad[1] = bad[1].transformed(&Transform::translation(Vec3::X * 0.01));
    assert!(build(&sections, &vs, &bad, &at, 3).is_err());
    assert!(build(&sections, &[0., f64::NAN, 1.], &guides, &at, 3).is_err());
    assert!(build(&sections, &vs, &guides, &[0., 0.3, 0.3, 1.], 3).is_err());
    assert!(build(&sections, &vs, &guides, &[-0.1, 0.3, 0.7, 1.], 3).is_err());
}
