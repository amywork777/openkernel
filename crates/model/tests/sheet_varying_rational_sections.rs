//! Guided lofts whose rational sections have genuinely different denominators.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, SheetGuide, SheetLoftOptions};
use openkernel_topo::Body;

const STATIONS: [f64; 3] = [0., 0.5, 1.];
const MIDDLE: [f64; 3] = [0.55, 0.9, 1.25];
const PATH: [f64; 4] = [1., 0.8, 1.2, 1.];

fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let degree = points.len() - 1;
    let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
    NurbsCurve::new(degree, knots, points, weights).unwrap()
}
fn support(body: &Body) -> NurbsSurface {
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline support")
    };
    NurbsSurface::clone(s)
}
fn corners() -> Vec<Vec3> {
    vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y]
}
fn arc(u: f64, w: f64) -> Vec3 {
    let b = [(1. - u) * (1. - u), 2. * u * (1. - u) * w, u * u];
    Vec3::new(b[0] + b[1], b[1] + b[2], 0.) / (b[0] + b[1] + b[2])
}
fn offsets() -> Vec<Vec3> {
    vec![
        Vec3::ZERO,
        Vec3::new(0.4 / 3., -0.3 / 6., 1.),
        Vec3::new(0.4 / 3., 0.3 / 6., 2.),
        Vec3::Z * 3.,
    ]
}
fn path(weights: [f64; 4]) -> NurbsCurve {
    bezier(offsets(), Some(weights.to_vec()))
}
fn sections(path: &NurbsCurve, stations: &[f64], middle: &[f64]) -> Vec<NurbsCurve> {
    stations
        .iter()
        .zip(middle)
        .map(|(&v, &w)| {
            let q = path.point(v);
            let points = corners().iter().map(|p| *p * (1. + 0.2 * v) + q).collect();
            bezier(points, Some(vec![1., w, 1.]))
        })
        .collect()
}
// Exact degree-four product of p*(1+0.2v) and the cubic path denominator.
fn rail(p: Vec3, path: [f64; 4], rational: bool) -> NurbsCurve {
    let q = offsets();
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for i in 0..=4 {
        let t = i as f64 / 4.;
        let mut h = Vec3::ZERO;
        let mut w = 0.;
        if i < 4 {
            h += (p + q[i]) * ((1. - t) * path[i]);
            w += (1. - t) * path[i];
        }
        if i > 0 {
            h += (p * 1.2 + q[i - 1]) * (t * path[i - 1]);
            w += t * path[i - 1];
        }
        points.push(h / w);
        weights.push(w);
    }
    bezier(points, rational.then_some(weights))
}
fn options(stations: &[f64], guides: Vec<(f64, NurbsCurve)>) -> SheetLoftOptions {
    SheetLoftOptions {
        degree: 2,
        parameters: Some(stations.to_vec()),
        guides: guides
            .into_iter()
            .map(|(parameter, curve)| SheetGuide { parameter, curve })
            .collect(),
    }
}
fn blend(v: f64) -> [f64; 3] {
    [
        2. * (v - 0.5) * (v - 1.),
        4. * v * (1. - v),
        2. * v * (v - 0.5),
    ]
}

#[test]
fn varying_denominators_match_the_closed_form_cartesian_interpolant() {
    for mode in 0..4 {
        for middle in [MIDDLE, [0.9; 3]] {
            for scale in [0.01, 1.] {
                let weights = if mode == 0 || mode == 3 {
                    [1.; 4]
                } else {
                    PATH
                };
                let path = path(weights);
                let rails = [Vec3::X, Vec3::Y].map(|p| rail(p, weights, weights == PATH));
                let guides = match mode {
                    0 => vec![(0., rails[0].clone())],
                    1 => vec![(1., rails[1].clone())],
                    _ => vec![(1., rails[1].clone()), (0., rails[0].clone())],
                };
                let zoom = Transform::scaling(Vec3::ZERO, scale).unwrap();
                let guides = guides
                    .into_iter()
                    .map(|(u, c)| (u, c.transformed(&zoom)))
                    .collect();
                let supplied: Vec<_> = sections(&path, &STATIONS, &middle)
                    .iter()
                    .map(|c| c.transformed(&zoom))
                    .collect();
                let body = loft_sheet(&supplied, &options(&STATIONS, guides)).unwrap();
                assert!(openkernel_topo::check(&body).is_empty());
                let s = support(&body);
                assert_eq!(s.is_periodic(), (false, false));
                for i in 0..=48 {
                    for j in 0..=24 {
                        let (u, v) = (i as f64 / 48., j as f64 / 24.);
                        let l = blend(v);
                        let want = (0..3).fold(path.point(v), |p, k| {
                            p + arc(u, middle[k]) * (l[k] * (1. + 0.2 * STATIONS[k]))
                        });
                        assert!(s.point(u, v).distance(want * scale) < 1e-9);
                    }
                }
            }
        }
    }
}

#[test]
fn periodic_sections_with_different_denominators_keep_their_seam_and_rails() {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y)
        .unwrap()
        .over(0., 1.)
        .unwrap();
    // Raising the shoulder weights bulges each span but fixes its endpoints.
    let varied = |factor: f64, z: f64| {
        let weights = ring.weights().unwrap();
        let peak = weights.iter().copied().fold(0., f64::max);
        let weights = weights
            .iter()
            .map(|w| if *w < 0.9 * peak { w * factor } else { *w })
            .collect();
        NurbsCurve::new(
            ring.degree(),
            ring.knots().clone(),
            ring.points().to_vec(),
            Some(weights),
        )
        .unwrap()
        .with_periodic(true)
        .unwrap()
        .transformed(&Transform::translation(Vec3::Z * z))
    };
    let supplied = [varied(1., 0.), varied(0.8, 1.5), varied(1.2, 3.)];
    let line = |u: f64, rational: bool| {
        let p = supplied[0].point(u);
        let points = vec![p, p + Vec3::Z * 1.5, p + Vec3::Z * 3.];
        (u, bezier(points, rational.then(|| vec![1.; 3])))
    };
    for guides in [
        vec![line(0., false)],
        vec![line(0., true)],
        vec![line(0., false), line(0.5, false)],
        vec![line(0.5, true), line(0., false), line(1., true)],
    ] {
        let body = loft_sheet(&supplied, &options(&STATIONS, guides)).unwrap();
        assert_eq!(body.edges().count(), 2);
        assert_eq!(body.vertices().count(), 0);
        let s = support(&body);
        assert_eq!(s.is_periodic(), (true, false));
        for i in 0..=64 {
            for j in 0..=16 {
                let (u, v) = (i as f64 / 64., j as f64 / 16.);
                let l = blend(v);
                let want = (0..3).fold(Vec3::ZERO, |p, k| p + supplied[k].point(u) * l[k]);
                assert!(s.point(u, v).distance(want) < 1e-9);
            }
        }
    }
}

#[test]
fn rails_that_miss_varying_sections_or_their_complete_curve_are_rejected() {
    let path = path([1.; 4]);
    let supplied = sections(&path, &STATIONS, &MIDDLE);
    let start = rail(Vec3::X, [1.; 4], false);
    let end = rail(Vec3::Y, [1.; 4], false);
    let build = |guides| loft_sheet(&supplied, &options(&STATIONS, guides));
    build(vec![(0., start.clone()), (1., end.clone())]).unwrap();
    // An interior rail of one denominator misses the other sections.
    let radial = |w: f64| {
        let points = (0..=4).map(|i| {
            let v = i as f64 / 4.;
            start.points()[i] + (arc(0.5, w) - Vec3::X) * (1. + 0.2 * v)
        });
        bezier(points.collect(), None)
    };
    for w in MIDDLE {
        assert!(build(vec![(0.5, radial(w))]).is_err());
        assert!(build(vec![(0., start.clone()), (0.5, radial(w))]).is_err());
    }
    let shifted = start.transformed(&Transform::translation(Vec3::X * 1e-4));
    assert!(build(vec![(0., shifted)]).is_err());
    assert!(build(vec![(0., start.clone()), (0., end)]).is_err());
    assert!(build(vec![(f64::NAN, start)]).is_err());
}

#[test]
fn unguided_varying_sections_still_interpolate_homogeneously() {
    let supplied = sections(&path(PATH), &STATIONS, &MIDDLE);
    let body = loft_sheet(&supplied, &options(&STATIONS, Vec::new())).unwrap();
    let skin = NurbsSurface::skin(&supplied, Some(&STATIONS), 2).unwrap();
    let s = support(&body);
    assert_eq!((s.u_degree(), s.v_degree()), (2, 2));
    assert_eq!(s.points(), skin.points());
    assert_eq!(s.weights(), skin.weights());
}

#[test]
fn only_distinct_denominators_raise_the_section_degree() {
    let stations = [0., 0.25, 0.5, 0.75, 1.];
    let path = path([1.; 4]);
    let guide = || vec![(0., rail(Vec3::X, [1.; 4], false))];
    for (middle, degree) in [
        ([0.9; 5], 2),
        ([0.6, 0.9, 0.6, 0.9, 0.6], 4),
        ([0.6, 0.9, 1.2, 0.9, 0.7], 8),
        // Five distinct quadratic denominators: the degrees add to 5*2.
        ([0.6, 0.9, 1.2, 0.8, 0.7], 10),
    ] {
        let supplied = sections(&path, &stations, &middle);
        let s = support(&loft_sheet(&supplied, &options(&stations, guide())).unwrap());
        assert_eq!(s.u_degree(), degree);
        for (k, &v) in stations.iter().enumerate() {
            for i in 0..=64 {
                let u = i as f64 / 64.;
                assert!(s.point(u, v).distance(supplied[k].point(u)) < 1e-9);
            }
        }
    }
}

#[test]
fn excessive_distinct_denominators_are_refused_before_construction() {
    let stations: Vec<_> = (0..9).map(|i| i as f64 / 8.).collect();
    let middle: Vec<_> = stations.iter().map(|v| 0.6 + 0.1 * v).collect();
    let supplied = sections(&path([1.; 4]), &stations, &middle);
    let guides = vec![(0., rail(Vec3::X, [1.; 4], false))];
    let error = loft_sheet(&supplied, &options(&stations, guides)).unwrap_err();
    assert!(error.to_string().contains("common denominator size limit"));
    loft_sheet(&supplied, &options(&stations, Vec::new())).unwrap();
}
