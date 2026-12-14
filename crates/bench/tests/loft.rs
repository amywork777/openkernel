//! Independent section equations for three lofts with the same centres.
use openkernel_geom::{Curve, Ellipse, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::{loft, mass_properties, LoftOptions};
use openkernel_topo::{check, compare, Body};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
enum Shape {
    Quadratic,
    Twist,
    Aligned,
}

fn wall(b: &Body) -> &NurbsSurface {
    b.surfaces()
        .find_map(|id| match b.surface(id).def.as_basic()? {
            Surface::Nurbs(s) => Some(s),
            _ => None,
        })
        .unwrap()
}

fn verify(shape: Shape, b: &Body) {
    let faults = check(b);
    assert!(faults.is_empty(), "{faults:?}");
    let s = wall(b);
    assert!(s.is_rational());
    assert_eq!(s.is_periodic(), (true, false));
    let end = Vec3::new(1., 2., 4.);
    let (volume, centre) = match shape {
        Shape::Quadratic => (41. * PI / 3., Vec3::new(122., 178., 488.) / 205.),
        Shape::Twist => (32. * PI / 3., end * (5. / 8.)),
        // With alignment the radii are 2 and 1+2t.
        Shape::Aligned => (16. * PI, end * (7. / 12.)),
    };
    for i in 0..=40 {
        let u = s.u_domain().at(i as f64 / 40.);
        let start = s.point(u, s.v_domain().low);
        let (x, y) = (start.x / 2., start.y);
        assert!((x * x + y * y - 1.).abs() < 1e-10);
        for j in 0..=16 {
            let t = j as f64 / 16.;
            let v = s.v_domain().at(t);
            let expected = match shape {
                Shape::Quadratic => {
                    Vec3::new(t + (2. + t) * x, 2. * t * t + (1. + t * t) * y, 4. * t)
                }
                Shape::Twist => start * (1. - t) + (end + Vec3::new(-2. * y, 3. * x, 0.)) * t,
                Shape::Aligned => end * t + Vec3::new(2. * x, (1. + 2. * t) * y, 0.),
            };
            let p = s.point(u, v);
            assert!(
                p.distance(expected) < 1e-10,
                "{shape:?}, {u} {v}: {p:?} vs {expected:?}"
            );
        }
    }
    let m = mass_properties(b).unwrap();
    assert!((m.volume - volume).abs() < 1e-8, "{shape:?} {m:?}");
    assert!(m.centre.distance(centre) < 1e-8, "{shape:?} {m:?}");
}

#[test]
fn explicit_station_parameters_and_both_seam_policies() {
    for shape in [Shape::Quadratic, Shape::Twist, Shape::Aligned] {
        for mask in 0..4 {
            let norm = |bit| if mask & bit == 0 { Vec3::Z } else { -Vec3::Z };
            let ellipse = |p, n, x, a, b| Curve::Ellipse(Ellipse::new(p, n, x, a, b).unwrap());
            let mut sections = vec![ellipse(Vec3::ZERO, norm(1), Vec3::X, 2., 1.)];
            let mut opts = LoftOptions::default();
            let axis = match shape {
                Shape::Quadratic => {
                    sections.push(ellipse(
                        Vec3::new(0.5, 0.5, 2.),
                        -Vec3::Z,
                        Vec3::X,
                        2.5,
                        1.25,
                    ));
                    opts.parameters = Some(vec![0., 0.5, 1.]);
                    opts.degree = 2;
                    Vec3::X
                }
                Shape::Twist => {
                    opts.align = false;
                    Vec3::Y
                }
                Shape::Aligned => Vec3::Y,
            };
            sections.push(ellipse(Vec3::new(1., 2., 4.), norm(2), axis, 3., 2.));
            let b =
                loft(&sections, &opts).unwrap_or_else(|e| panic!("{shape:?} mask {mask}: {e:?}"));
            verify(shape, &b);
            let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
            let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
            compare(&b, &copy).unwrap();
            verify(shape, &copy);
            let step = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
            let restored = openkernel_step::read_text(&step).unwrap().remove(0);
            verify(shape, &restored);
        }
    }
}

// A cubic path with deliberately uneven stations and non-unit domain.
// The interpolant through these polynomial data must reproduce them
// between stations too.
fn cubic(b: &Body) {
    assert!(check(b).is_empty());
    let s = wall(b);
    assert_eq!((s.v_domain().low, s.v_domain().high), (2., 5.));
    for j in 0..=32 {
        let t = j as f64 / 32.;
        let v = 2. + 3. * t;
        for i in 0..=48 {
            let u = s.u_domain().at(i as f64 / 48.);
            let p = s.point(u, v);
            let x = (p.x - t * t) / (2. + t.powi(3));
            let y = (p.y + 2. * t.powi(3)) / (1. + 0.5 * t * t);
            assert!((x * x + y * y - 1.).abs() < 1e-10 && (p.z - 6. * t).abs() < 1e-10);
        }
    }
    // Integral of t^k times the product of the radii.
    let moment = |k: f64| 2. / (k + 1.) + 1. / (k + 3.) + 1. / (k + 4.) + 0.5 / (k + 6.);
    let m = mass_properties(b).unwrap();
    let expected = Vec3::new(moment(2.), -2. * moment(3.), 6. * moment(1.)) / moment(0.);
    assert!((m.volume - 16. * PI).abs() < 1e-7, "{m:?}");
    assert!(
        m.centre.distance(expected) < 1e-7,
        "{m:?} expected {expected:?}"
    );
}

#[test]
fn cubic_through_seven_uneven_stations() {
    let stations = [0_f64, 0.08, 0.2, 0.45, 0.5, 0.76, 1.];
    let sections = stations.map(|t| {
        Curve::Ellipse(
            Ellipse::new(
                Vec3::new(t * t, -2. * t.powi(3), 6. * t),
                Vec3::Z,
                Vec3::X,
                2. + t.powi(3),
                1. + 0.5 * t * t,
            )
            .unwrap(),
        )
    });
    let opts = LoftOptions {
        parameters: Some(stations.iter().map(|&t| 2. + 3. * t).collect()),
        ..Default::default()
    };
    let b = loft(&sections, &opts).unwrap();
    cubic(&b);
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&text).unwrap().remove(0);
    compare(&b, &xt).unwrap();
    cubic(&xt);
    let step = openkernel_step::write_text(&xt, openkernel_step::Schema::Ap203).unwrap();
    cubic(&openkernel_step::read_text(&step).unwrap()[0]);
}
