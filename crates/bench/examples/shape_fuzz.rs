//! Offline sweeps, tapered lofts, spline sections, patterns and curved booleans.
//! First six arguments are millimetres; the last is a ratio or sweep angle.
use openkernel_geom::{Circle, Curve, Ellipse, NurbsCurve};
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    block, copy_under, cylinder, intersect, linear_pattern, loft, mass_properties, sphere,
    split_by_plane, subtract, sweep_along, tessellate, torus, Body, FacetOptions, LoftOptions,
    SweepOptions,
};
use openkernel_topo::check;
use std::f64::consts::PI;
#[path = "part_fuzz/exchange.rs"]
mod exchange;
fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap();
    let mut p = [0.; 7];
    for (i, v) in p.iter_mut().enumerate() {
        *v = args.next().unwrap().parse::<f64>().unwrap() * if i < 6 { 0.001 } else { 1. };
    }
    let [w, d, h, r, x, y, q] = p;
    let (body, expected, tolerance) = match kind.as_str() {
        "draft_block" | "draft_round" | "draft_bore" => {
            let angle = ((q - 1.5) * 0.12 * d / h).atan();
            let z = h * (0.5 + x / w);
            let b = if kind == "draft_block" {
                block(&Frame::world(), w, d, h).unwrap()
            } else {
                let rod = cylinder(&Frame::world(), w, h).unwrap();
                if kind == "draft_bore" {
                    subtract(&rod, &cylinder(&Frame::world(), w * 0.4, h).unwrap()).unwrap()
                } else {
                    rod
                }
            };
            let faces: Vec<_> = b.faces().filter(|&f| {
                !matches!(b.surface(b.face(f).surface.unwrap()).def.as_basic(), Some(openkernel_geom::Surface::Plane(p)) if p.normal.dot(Vec3::Z).abs()>0.9)
            }).collect();
            let plane = openkernel_geom::Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap();
            let drafted =
                openkernel_model::draft_faces(&b, &faces, &plane, Vec3::Z, angle).unwrap();
            let k = angle.tan();
            let expected = if kind == "draft_block" {
                let a = w + 2. * k * z;
                let b = d + 2. * k * z;
                a * b * h - k * (a + b) * h * h + 4. * k * k * h * h * h / 3.
            } else {
                let volume = |a: f64, k: f64| {
                    let low = a + k * z;
                    let high = low - k * h;
                    PI * h * (low * low + low * high + high * high) / 3.
                };
                volume(w, k)
                    - if kind == "draft_bore" {
                        volume(w * 0.4, -k)
                    } else {
                        0.
                    }
            };
            (drafted, expected, 1e-8)
        }
        "draft_loft" | "spline_loft" | "twisted_loft" => {
            let section = |z, scale| {
                let centre = Vec3::new(x * z / h, y * z / h, z);
                if kind == "spline_loft" {
                    Curve::Nurbs(
                        NurbsCurve::conic(centre, Vec3::X * (w * scale), Vec3::Y * (d * scale))
                            .unwrap(),
                    )
                } else {
                    Curve::Ellipse(
                        Ellipse::new(centre, Vec3::Z, Vec3::X, w * scale, d * scale).unwrap(),
                    )
                }
            };
            let ratio = if kind == "twisted_loft" {
                0.5 + r / w
            } else {
                q
            };
            let top = section(h, ratio);
            let top = if kind == "twisted_loft" {
                top.transformed(&Transform::rotation(Vec3::new(x, y, h), Vec3::Z, q).unwrap())
            } else {
                top
            };
            let b = loft(
                &[section(0., 1.), top],
                &LoftOptions {
                    align: kind != "twisted_loft",
                    ..Default::default()
                },
            )
            .unwrap();
            let cross = if kind == "twisted_loft" { q.cos() } else { 1. };
            (
                b,
                PI * w * d * h * (1. + ratio * cross + ratio * ratio) / 3.,
                1e-8,
            )
        }

        "arc_sweep" | "spline_sweep" => {
            let path = if kind == "arc_sweep" {
                Curve::Circle(Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, w).unwrap())
            } else {
                let pts: Vec<_> = (0..9)
                    .map(|i| {
                        let t = i as f64 / 8.;
                        Vec3::new(x * t * t, y * t * t * t, h * t)
                    })
                    .collect();
                Curve::Nurbs(NurbsCurve::interpolate(&pts, 3).unwrap())
            };
            let to = if kind == "arc_sweep" {
                q
            } else {
                path.range().interval.high
            };
            let from = if kind == "arc_sweep" {
                0.
            } else {
                path.range().interval.low
            };
            let frame = Frame::from_z(path.point(from), path.derivs(from).d1).unwrap();
            let section =
                Curve::Circle(Circle::new(frame.origin(), frame.z(), frame.x(), r).unwrap());
            let b = sweep_along(
                &section,
                &path,
                from,
                to,
                &SweepOptions {
                    tolerance: w * 1e-6,
                },
            )
            .unwrap();
            let length = if kind == "arc_sweep" {
                w * q
            } else {
                let n = 10000;
                (0..n)
                    .map(|i| {
                        path.point(from + (to - from) * i as f64 / n as f64)
                            .distance(path.point(from + (to - from) * (i + 1) as f64 / n as f64))
                    })
                    .sum()
            };
            (b, PI * r * r * length, 2e-5)
        }
        "sphere_pattern" => {
            let ball = sphere(&Frame::world(), w).unwrap();
            let step = q * w;
            let lens = if step < 2. * w {
                PI * (4. * w + step) * (2. * w - step).powi(2) / 12.
            } else {
                0.
            };
            let b = linear_pattern(&ball, Vec3::X * step, 3).unwrap();
            (b, 4. * PI * w.powi(3) - 2. * lens, 1e-8)
        }
        "torus_slice" => {
            let ring = torus(&Frame::world(), w, r).unwrap();
            let halves = split_by_plane(&ring, Vec3::new(x, y, 0.), Vec3::new(1., 0.3, q)).unwrap();
            let above = halves.above.unwrap();
            let below = halves.below.unwrap();
            (
                below,
                2. * PI * PI * w * r * r - mass_properties(&above).unwrap().volume,
                1e-8,
            )
        }
        "curved_cut" => {
            let ball = sphere(&Frame::world(), w).unwrap();
            let tool = cylinder(&Frame::at(Vec3::new(x, y, -2. * w)), r, 4. * w).unwrap();
            let common = intersect(&ball, &tool).unwrap();
            let b = subtract(&ball, &tool).unwrap();
            (
                b,
                4. * PI * w.powi(3) / 3. - mass_properties(&common).unwrap().volume,
                1e-8,
            )
        }
        _ => panic!("unknown family"),
    };
    assert_eq!(check(&body), []);
    let transform = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
        .unwrap()
        .then(&Transform::translation(Vec3::new(x, y, h)));
    let body = copy_under(&body, &transform);
    assert_eq!(check(&body), []);
    let m = mass_properties(&body).unwrap();
    assert!(
        (m.volume / expected - 1.).abs() < tolerance,
        "volume {} expected {expected}",
        m.volume
    );
    let mesh = tessellate(&body, &FacetOptions::new(w * 0.001, 0.16)).unwrap();
    assert!(mesh.is_closed(), "open mesh");
    assert!(
        (mesh.volume() / m.volume - 1.).abs() < 0.01,
        "mesh volume drift"
    );
    if let Some(mode) = args.next() {
        assert_eq!(mode, "exchange");
        exchange::run(body, args.next().unwrap().parse().unwrap(), h);
    } else {
        println!(
            "{} {} {} {} {}",
            m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
        );
    }
}
