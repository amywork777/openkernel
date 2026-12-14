//! Single-thread production intersections. Retain every result and check it
//! outside the timer, including branch counts and independent residuals.
use openkernel_bench::Samples;
use openkernel_geom::{
    intersect_curve_surface, intersect_surfaces, Curve, Cylinder, Line, Sphere, Surface,
    SurfaceMeeting,
};
use openkernel_math::{Interval, Vec3};
use std::{f64::consts::TAU, hint::black_box};

fn run<I, O>(name: &str, inputs: &[I], solve: impl Fn(&I) -> O, check: impl Fn(&I, &O)) {
    let batch = || {
        inputs
            .iter()
            .map(|i| solve(black_box(i)))
            .collect::<Vec<_>>()
    };
    let verify = |out: Vec<O>| {
        assert_eq!(out.len(), inputs.len());
        for (i, result) in inputs.iter().zip(out) {
            check(i, &result)
        }
    };
    verify(batch());
    let mut samples = Samples::default();
    for _ in 0..7 {
        verify(samples.time(batch))
    }
    println!("batch size {}", inputs.len());
    samples.report(name, inputs.len() as f64, "pairs");
}

fn main() {
    let ball = Surface::Sphere(Sphere::new(Vec3::ZERO, 1., Vec3::Z, Vec3::X).unwrap());
    let lines = (0..131072)
        .map(|i| {
            let offset = ((i % 4096) as f64 - 2048.) / 1024.;
            let line = Curve::Line(Line::new(Vec3::new(-400., offset, 0.), Vec3::X).unwrap());
            (line, offset)
        })
        .collect::<Vec<_>>();
    run(
        "line-sphere",
        &lines,
        |(c, _)| intersect_curve_surface(c, Interval::new(398., 402.), black_box(&ball), 1e-8),
        |(c, y), hit| {
            assert!(!hit.lies_on);
            let expected = if y.abs() < 1. {
                2
            } else if y.abs() == 1. {
                1
            } else {
                0
            };
            assert_eq!(hit.parameters.len(), expected);
            for &t in &hit.parameters {
                assert!((c.point(t).norm() - 1.).abs() < 1e-8)
            }
        },
    );
    cylinders("crossed cylinders", false, false);
    cylinders("crossed cylinders, reversed", true, false);
    cylinders("narrow cylinders", false, true);
    cylinders("narrow cylinders, reversed", true, true);
}

fn cylinders(label: &str, reverse: bool, narrow: bool) {
    let outer = Surface::Cylinder(Cylinder::new(Vec3::ZERO, Vec3::Z, 1., Vec3::X).unwrap());
    let cylinders = (0..32)
        .map(|i| {
            let r = if narrow {
                0.001 + (i as f64) * 0.00025
            } else {
                0.31 + (i as f64) * 0.004
            };
            let tube = Surface::Cylinder(
                Cylinder::new(Vec3::new(0., 0.2, 0.123), Vec3::X, r, Vec3::Y).unwrap(),
            );
            (tube, r)
        })
        .collect::<Vec<_>>();
    run(
        label,
        &cylinders,
        |(inner, _)| {
            let (first, second) = if reverse {
                (inner, &outer)
            } else {
                (&outer, inner)
            };
            intersect_surfaces(
                black_box(first),
                black_box(second),
                [Interval::new(0., TAU), Interval::new(-2., 2.)],
                1e-8,
            )
            .unwrap()
        },
        |(_, r), hit| {
            let SurfaceMeeting::Curves(curves) = hit else {
                panic!("coincident cylinders")
            };
            assert_eq!(curves.len(), 2);
            let mut sides = 0;
            for curve in curves {
                let Curve::Intersection(c) = curve else {
                    panic!("chart")
                };
                assert!(c.is_closed());
                let sign = c.chart()[0].point.x.signum();
                sides += sign as i32;
                let verify = |p: Vec3| {
                    assert_eq!(p.x.signum(), sign);
                    assert!((p.x.hypot(p.y) - 1.).abs() < 1e-8);
                    assert!(((p.y - 0.2).hypot(p.z - 0.123) - r).abs() < 1e-8);
                };
                for p in c.chart() {
                    verify(p.point)
                }
                for k in 0..64 {
                    verify(c.point(c.domain().at(k as f64 / 64.)))
                }
            }
            assert_eq!(sides, 0);
        },
    );
}
