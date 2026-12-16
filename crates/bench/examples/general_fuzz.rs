//! Offline general-volume, curved shell, spatial fillet and path controls.
use openkernel_geom::{Circle, Curve, Ellipse, NurbsCurve, Surface};
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    blend_variable, block, cone, copy_under, cylinder, hollow, mass_properties, sphere, subtract,
    sweep_along, tessellate, torus, unite, FacetOptions, SweepOptions,
};
use openkernel_topo::{check, Body, BodyKind, EdgeId};
use std::f64::consts::PI;
#[path = "part_fuzz/exchange.rs"]
mod exchange;
fn close(a: f64, b: f64, tol: f64) {
    assert!((a / b - 1.).abs() < tol, "{a} != {b}");
}
fn spatial_rail(w: f64, d: f64, h: f64, bend: f64) -> (Body, EdgeId) {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
    use openkernel_topo::Sense;
    let mut b = block(&Frame::world(), w, d, h).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let front = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(-Vec3::Y))
        .unwrap();
    let e = b
        .edges()
        .find(|&e| [top, front].iter().all(|f| b.faces_of_edge(e).contains(f)))
        .unwrap();
    let u = NurbsDirection {
        degree: 5,
        knots: KnotVector::from_distinct(&[0., 0.4, 1.], &[6, 1, 6]).unwrap(),
        count: 7,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    for face in [top, front] {
        let mut points = vec![];
        for i in 0..7 {
            let x = (i as f64 / 6. - 0.5) * w;
            let p = Vec3::new(
                x,
                -d / 2. + bend * d * [0., 0., 0.2, 0.0625, -0.15, 0., 0.][i],
                h + bend * h * [0., 0., 0.225, 0.3, 0.375, 0., 0.][i],
            );
            if face == top {
                points.extend([p, Vec3::new(x, d / 2., h)]);
            } else {
                points.extend([Vec3::new(x, -d / 2., 0.), p]);
            }
        }
        let net = NurbsSurface::new(u.clone(), v.clone(), points, None).unwrap();
        if face == top {
            let rail = net.iso_curve(true, 0.).unwrap();
            let sense = if b.position(b.edge_ends(e).unwrap()[0]).x < 0. {
                Sense::Positive
            } else {
                Sense::Negative
            };
            let id = b.add_curve(Curve::Nurbs(rail), sense);
            b.set_edge_curve(e, Some(id));
        }
        let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
        b.set_face_surface(face, Some(id), Sense::Positive);
    }
    assert_eq!(check(&b), []);
    (b, e)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap();
    let mut p = [0.; 7];
    for (i, v) in p.iter_mut().enumerate() {
        *v = args.next().unwrap().parse::<f64>().unwrap() * if i < 6 { 0.001 } else { 1. };
    }
    let [w, d, h, r, x, y, q] = p;
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
        .unwrap()
        .then(&Transform::translation(Vec3::new(x, y, h)));
    let moved = |b: Body| copy_under(&b, &t);
    let general = kind.starts_with("general_");
    let (body, expected, eps) = match kind.as_str() {
        "general_line" => {
            let a = moved(cylinder(&Frame::world(), w, h).unwrap());
            let b = moved(cylinder(&Frame::at(Vec3::X * 2. * w), w, h).unwrap());
            let base = moved(
                block(
                    &Frame::at(Vec3::new(w, 0., -0.1 * h)),
                    4. * w,
                    2. * w,
                    0.2 * h,
                )
                .unwrap(),
            );
            (
                unite(&unite(&a, &base).unwrap(), &b).unwrap(),
                Some((1.6 + 1.8 * PI) * w * w * h),
                1e-8,
            )
        }
        "general_bore" => {
            let a = moved(cylinder(&Frame::world(), 2. * w, h).unwrap());
            let b = moved(cylinder(&Frame::at(Vec3::new(w, 0., -h)), w, 3. * h).unwrap());
            (subtract(&a, &b).unwrap(), Some(3. * PI * w * w * h), 1e-8)
        }
        "general_cavity" => {
            let major = (3. + 0.5 * q.cos()) * w;
            let a = moved(torus(&Frame::world(), 3. * w, w).unwrap());
            let b = moved(torus(&Frame::at(Vec3::Z * 0.5 * w * q.sin()), major, 0.5 * w).unwrap());
            let result = subtract(&a, &b).unwrap();
            assert_eq!(
                result
                    .regions()
                    .filter(|&r| !result.region(r).solid)
                    .count(),
                2
            );
            (
                result,
                Some(2. * PI * PI * w * w * (3. * w - 0.25 * major)),
                1e-8,
            )
        }
        "general_vertex" => {
            let a = moved(cylinder(&Frame::at(-Vec3::Z * 2. * w), w, 4. * w).unwrap());
            let b = moved(
                cylinder(
                    &Frame::from_z(-Vec3::X * 2. * w, Vec3::X).unwrap(),
                    w,
                    4. * w,
                )
                .unwrap(),
            );
            (
                subtract(&a, &b).unwrap(),
                Some((4. * PI - 16. / 3.) * w.powi(3)),
                1e-8,
            )
        }
        "shell_sphere" | "shell_torus" | "shell_cone" => {
            let wall = r * 0.15;
            let (blank, expected) = if kind == "shell_sphere" {
                (
                    sphere(&Frame::world(), w).unwrap(),
                    4. * PI / 3. * (w.powi(3) - (w - wall).powi(3)),
                )
            } else if kind == "shell_torus" {
                (
                    torus(&Frame::world(), 3. * w, w).unwrap(),
                    6. * PI * PI * w * (w * w - (w - wall).powi(2)),
                )
            } else {
                let top = (0.4 + 0.1 * q) * w;
                let slope = (top - w) / h;
                let delta = wall * (1. + slope * slope).sqrt();
                let a = w + slope * wall - delta;
                let b = top - slope * wall - delta;
                (
                    cone(&Frame::world(), w, top, h).unwrap(),
                    PI / 3.
                        * (h * (w * w + w * top + top * top)
                            - (h - 2. * wall) * (a * a + a * b + b * b)),
                )
            };
            (
                hollow(&moved(blank), wall, &[]).unwrap(),
                Some(expected),
                1e-8,
            )
        }
        "spline_fillet" => {
            let (blank, edge) = spatial_rail(w, d, h, 0.3 + q / 4.);
            let blank = moved(blank);
            let (rail, _) = blank.edge_curve(edge).unwrap();
            let span = blank.edge_interval(edge).unwrap();
            let curvature = (0..=256)
                .map(|i| {
                    let d = rail.derivs(span.at(i as f64 / 256.));
                    d.d1.cross(d.d2).norm() / d.d1.norm().powi(3)
                })
                .fold(0., f64::max);
            // Keep the moving ball well below the rail's curvature radius.
            // Larger exploratory values correctly produced folded offsets.
            let radius = r.min(d * 0.04).min(h * 0.04).min(0.1 / curvature);
            let result = blend_variable(&blank, edge, [radius, radius * (0.5 + q / 3.)]).unwrap();
            assert!(
                mass_properties(&result).unwrap().volume < mass_properties(&blank).unwrap().volume
            );
            let mut rails = 0;
            for e in result.edges() {
                let Some((Curve::Nurbs(c), _)) = result.edge_curve(e) else {
                    continue;
                };
                let faces = result.faces_of_edge(e);
                if !faces.iter().all(|&f| {
                    matches!(
                        result
                            .surface(result.face(f).surface.unwrap())
                            .def
                            .as_basic(),
                        Some(Surface::Nurbs(_))
                    )
                }) {
                    continue;
                }
                rails += 1;
                for i in 0..=16 {
                    let pt = c.point(c.domain().at(i as f64 / 16.));
                    let normals: Vec<_> = faces
                        .iter()
                        .map(|&f| {
                            let s = result
                                .surface(result.face(f).surface.unwrap())
                                .def
                                .as_basic()
                                .unwrap();
                            let uv = s.parameters_of(pt);
                            assert!(s.point(uv.0, uv.1).distance(pt) < 2. * result.res_linear());
                            result.face_normal(f, uv.0, uv.1).unwrap()
                        })
                        .collect();
                    assert!(
                        normals[0].distance(normals[1]) < 2e-5,
                        "non-tangent blend rail"
                    );
                }
            }
            assert_eq!(rails, 2);
            (result, None, 1e-8)
        }
        "spatial_sweep" | "spatial_ellipse" => {
            let points: Vec<_> = (0..9)
                .map(|i| {
                    let s = i as f64 / 8.;
                    Vec3::new(
                        w * 0.2 * (q * s).sin() * s,
                        y * s * s + w * 0.1 * (3. * s).sin() * s,
                        h * s,
                    )
                })
                .collect();
            let path = Curve::Nurbs(NurbsCurve::interpolate(&points, 3).unwrap()).transformed(&t);
            let span = path.range().interval;
            let frame = Frame::from_z(path.point(span.low), path.derivs(span.low).d1).unwrap();
            let radius = r * 0.5;
            let minor = if kind == "spatial_ellipse" {
                radius * (0.5 + d / w * 0.4)
            } else {
                radius
            };
            let section = if kind == "spatial_ellipse" {
                Curve::Ellipse(
                    Ellipse::new(frame.origin(), frame.z(), frame.x(), radius, minor).unwrap(),
                )
            } else {
                Curve::Circle(Circle::new(frame.origin(), frame.z(), frame.x(), radius).unwrap())
            };
            let result = sweep_along(
                &section,
                &path,
                span.low,
                span.high,
                &SweepOptions {
                    tolerance: w * 1e-6,
                },
            )
            .unwrap();
            let n = 10000;
            let length: f64 = (0..n)
                .map(|i| {
                    path.point(span.at(i as f64 / n as f64))
                        .distance(path.point(span.at((i + 1) as f64 / n as f64)))
                })
                .sum();
            (result, Some(PI * radius * minor * length), 2e-5)
        }
        _ => panic!("unknown control"),
    };
    assert_eq!(check(&body), []);
    assert!(body.is_volume_boundary());
    if general {
        assert_eq!(body.kind(), BodyKind::General);
    }
    let m = mass_properties(&body).unwrap();
    assert!(m.volume > 0. && m.area > 0.);
    if let Some(v) = expected {
        close(m.volume, v, eps);
    }
    // Bound error by geometric chord distance, including thin shells whose
    // small net volume is the difference of two large enclosed volumes.
    let chord = w * 0.0005;
    let mesh = tessellate(&body, &FacetOptions::new(chord, 0.14)).unwrap();
    assert!(mesh.is_balanced(), "unbalanced mesh");
    if !general {
        assert!(mesh.is_closed());
    }
    assert!(
        (mesh.volume() - m.volume).abs() < 0.01 * m.volume + m.area * chord,
        "mesh volume exceeds chord error bound"
    );
    let reflected = copy_under(
        &body,
        &Transform::reflection(Vec3::new(x, y, h), Vec3::new(2., -1., 3.)).unwrap(),
    );
    assert_eq!(check(&reflected), []);
    let other = mass_properties(&reflected).unwrap();
    close(other.volume, m.volume, 1e-8);
    close(other.area, m.area, 1e-8);
    let text = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&text).unwrap().remove(0);
    openkernel_topo::compare(&body, &copy).unwrap();
    if general {
        let again = unite(&body, &copy).unwrap();
        close(mass_properties(&again).unwrap().volume, m.volume, 1e-8);
    }
    if let Some(mode) = args.next() {
        let seed: u64 = args.next().unwrap().parse().unwrap();
        if mode == "boundary" {
            assert!(general);
            let schema = if seed % 2 == 0 {
                openkernel_step::Schema::Ap214
            } else {
                openkernel_step::Schema::Ap242
            };
            let mut text = openkernel_step::write_general_boundary(&body, schema).unwrap();
            for _ in 0..2 {
                let copy = openkernel_step::read_general_boundary(&text)
                    .unwrap()
                    .remove(0);
                assert_eq!(check(&copy), []);
                let c = body.census();
                let d = copy.census();
                assert!(d.faces >= c.faces && d.edges >= c.edges);
                assert_eq!(d.vertices, c.vertices);
                assert_eq!(
                    body.edges()
                        .filter(|&e| body.edge(e).fins.len() > 2)
                        .count(),
                    copy.edges()
                        .filter(|&e| copy.edge(e).fins.len() > 2)
                        .count()
                );
                let got = mass_properties(&copy).unwrap();
                assert_eq!(got.volume, 0.);
                close(got.area, m.area, 1e-8);
                assert!(tessellate(&copy, &FacetOptions::new(chord, 0.14))
                    .unwrap()
                    .is_balanced());
                text = openkernel_step::write_general_boundary(&copy, schema).unwrap();
            }
            let copy = openkernel_step::read_general_boundary(&text)
                .unwrap()
                .remove(0);
            let m = mass_properties(&copy).unwrap();
            println!(
                "{} {} {} {} {}",
                copy.faces().count(),
                m.area,
                m.centre.x,
                m.centre.y,
                m.centre.z
            );
            print!("{text}");
        } else {
            assert_eq!(mode, "exchange");
            exchange::run(body, seed, w);
        }
    } else {
        println!(
            "{} {} {} {} {}",
            m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
        );
    }
}
