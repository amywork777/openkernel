//! Guided lofts whose common denominator is a product of minimal degree.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, ModelError, SheetGuide, SheetLoftOptions};
use openkernel_topo::Body;

const MIDDLE: [f64; 5] = [0.6, 0.9, 1.2, 0.8, 0.7];
const PATH: [f64; 3] = [1., 0.8, 1.1];

fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let degree = points.len() - 1;
    let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
    NurbsCurve::new(degree, knots, points, weights).unwrap()
}
fn support(body: &Body) -> NurbsSurface {
    let face = body.faces().next().unwrap();
    let support = body.surface(body.face(face).surface.unwrap());
    let Surface::Nurbs(s) = support.def.as_basic().unwrap() else {
        panic!("spline support")
    };
    NurbsSurface::clone(s)
}
fn stations(count: usize) -> Vec<f64> {
    (0..count).map(|i| i as f64 / (count - 1) as f64).collect()
}
fn path(rational: bool) -> NurbsCurve {
    let points = vec![Vec3::ZERO, Vec3::new(0.2, -0.1, 1.5), Vec3::Z * 3.];
    bezier(points, rational.then(|| PATH.to_vec()))
}
fn arc(u: f64, w: f64) -> Vec3 {
    let b = [(1. - u) * (1. - u), 2. * u * (1. - u) * w, u * u];
    Vec3::new(b[0] + b[1], b[1] + b[2], 0.) / (b[0] + b[1] + b[2])
}
fn arcs(path: &NurbsCurve, middle: &[f64]) -> Vec<NurbsCurve> {
    let at = stations(middle.len());
    let section = |(&v, &w): (&f64, &f64)| {
        let q = path.point(v);
        let points = vec![Vec3::X + q, Vec3::X + Vec3::Y + q, Vec3::Y + q];
        bezier(points, Some(vec![1., w, 1.]))
    };
    at.iter().zip(middle).map(section).collect()
}
fn rail(path: &NurbsCurve, parameter: f64, p: Vec3) -> SheetGuide {
    let curve = path.transformed(&Transform::translation(p));
    SheetGuide { parameter, curve }
}
fn options(count: usize, degree: usize, guides: Vec<SheetGuide>) -> SheetLoftOptions {
    SheetLoftOptions {
        degree,
        parameters: Some(stations(count)),
        guides,
    }
}
fn lagrange(nodes: &[f64], i: usize, v: f64) -> f64 {
    let others = nodes.iter().enumerate().filter(|(j, _)| *j != i);
    others.map(|(_, b)| (v - b) / (nodes[i] - b)).product()
}

#[test]
fn five_denominators_with_two_rails_match_the_closed_form() {
    let at = stations(5);
    for rational in [false, true] {
        for reverse in [false, true] {
            for scale in [0.01, 1.] {
                let path = path(rational);
                let zoom = Transform::scaling(Vec3::ZERO, scale).unwrap();
                let native = |u: f64| if reverse { 1. - u } else { u };
                let sections: Vec<_> = arcs(&path, &MIDDLE)
                    .iter()
                    .map(|c| c.transformed(&zoom))
                    .map(|c| if reverse { c.reversed() } else { c })
                    .collect();
                let guides = [(0., Vec3::X), (1., Vec3::Y)]
                    .map(|(u, p)| rail(&path, native(u), p))
                    .map(|g| SheetGuide {
                        curve: g.curve.transformed(&zoom),
                        ..g
                    });
                let body = loft_sheet(&sections, &options(5, 4, guides.to_vec())).unwrap();
                assert!(openkernel_topo::check(&body).is_empty());
                let s = support(&body);
                // Ten for five quadratic denominators, and one for two rails.
                assert_eq!(s.u_degree(), 11);
                for i in 0..=48 {
                    for j in 0..=24 {
                        let (u, v) = (i as f64 / 48., j as f64 / 24.);
                        let want = (0..5).fold(path.point(v), |p, k| {
                            p + arc(native(u), MIDDLE[k]) * lagrange(&at, k, v)
                        });
                        assert!(s.point(u, v).distance(want * scale) < 1e-9);
                    }
                }
            }
        }
    }
}

#[test]
fn common_degree_is_the_sum_of_the_distinct_denominator_degrees() {
    let weights = [0.6, 0.9, 1.2, 0.8, 0.7, 1., 0.65, 1.1, 0.75];
    let path = path(false);
    for (degree, count, want) in [
        (2, 2, Some(4)),
        (2, 3, Some(6)),
        (2, 5, Some(10)),
        (2, 7, Some(14)),
        (2, 8, Some(16)),
        (2, 9, None),
        (3, 3, Some(9)),
        (3, 5, Some(15)),
        (3, 6, None),
    ] {
        let sections: Vec<_> = stations(count)
            .iter()
            .zip(weights)
            .map(|(&v, w)| {
                let q = path.point(v);
                let mut points = vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
                points.insert(1, Vec3::new(1.1, 0.4, 0.));
                points.truncate(1 + degree);
                *points.last_mut().unwrap() = Vec3::Y;
                let mut held = vec![w; degree + 1];
                (held[0], held[degree]) = (1., 1.);
                bezier(points.iter().map(|p| *p + q).collect(), Some(held))
            })
            .collect();
        let guides = vec![rail(&path, 0., Vec3::X)];
        let body = match (loft_sheet(&sections, &options(count, 2, guides)), want) {
            (Ok(body), Some(_)) => body,
            (Err(ModelError::Unsupported(e)), None) => {
                assert!(e.contains("common denominator size limit"));
                continue;
            }
            (other, _) => panic!("degree {degree}, {count} sections: {other:?}"),
        };
        let s = support(&body);
        assert_eq!(Some(s.u_degree()), want);
        for (c, v) in sections.iter().zip(stations(count)) {
            for i in 0..=64 {
                let u = i as f64 / 64.;
                assert!(s.point(u, v).distance(c.point(u)) < 1e-9);
            }
        }
    }
}

#[test]
fn control_limit_counts_every_span_of_the_product() {
    // Three quadratics over 342 spans need 6*342+1 controls, above 2048.
    let spans = 342;
    let mut knots = vec![0.; 3];
    knots.extend((1..spans).map(|i| i as f64 / spans as f64));
    knots.extend([1.; 3]);
    let sections: Vec<_> = (0..3)
        .map(|k| {
            let point = |i: usize| Vec3::new(i as f64, 0., k as f64);
            let weight = |i: usize| 1. + 0.1 * (k * (i % 2)) as f64;
            NurbsCurve::new(
                2,
                KnotVector::new(knots.clone()).unwrap(),
                (0..spans + 2).map(point).collect(),
                Some((0..spans + 2).map(weight).collect()),
            )
            .unwrap()
        })
        .collect();
    let curve = NurbsCurve::segment(Vec3::ZERO, Vec3::Z * 2.).unwrap();
    let guides = vec![SheetGuide {
        parameter: 0.,
        curve,
    }];
    let error = loft_sheet(&sections, &options(3, 2, guides)).unwrap_err();
    assert!(error.to_string().contains("common denominator size limit"));
}

#[test]
fn rails_that_leave_five_denominator_sections_are_rejected() {
    for rational in [false, true] {
        let path = path(rational);
        let sections = arcs(&path, &MIDDLE);
        let build = |guides| loft_sheet(&sections, &options(5, 4, guides));
        let ends = [rail(&path, 0., Vec3::X), rail(&path, 1., Vec3::Y)];
        build(ends.to_vec()).unwrap();
        for moved in 0..2 {
            let mut guides = ends.to_vec();
            let shift = Transform::translation(Vec3::new(0., 0., 1e-6));
            guides[moved].curve = guides[moved].curve.transformed(&shift);
            assert!(build(guides).is_err());
        }
        // An interior rail of one denominator misses the other sections.
        for w in MIDDLE {
            let inner = rail(&path, 0.5, arc(0.5, w));
            assert!(build(vec![ends[0].clone(), inner]).is_err());
        }
        assert!(build(vec![ends[0].clone(), ends[0].clone()]).is_err());
    }
}
