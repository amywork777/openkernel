//! Offline general-volume, curved shell, spatial fillet and path controls.
use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    blend_variable, block, cone, copy_under, cylinder, hollow, loft, mass_properties, sphere,
    subtract, sweep_along, tessellate, torus, unite, FacetOptions, LoftOptions, SweepOptions,
};
use openkernel_topo::{check, Body, BodyKind, EdgeId};
use std::f64::consts::PI;
#[path = "part_fuzz/exchange.rs"]
mod exchange;
fn close(a: f64, b: f64, tol: f64) {
    assert!((a / b - 1.).abs() < tol, "{a} != {b}");
}
fn spatial_rail(w: f64, d: f64, h: f64, bend: f64, rational: bool, cubic: bool) -> (Body, EdgeId) {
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
        degree: if cubic { 3 } else { 5 },
        knots: if cubic {
            KnotVector::from_distinct(&[0., 0.2, 0.5, 0.8, 1.], &[4, 1, 1, 1, 4]).unwrap()
        } else {
            KnotVector::from_distinct(&[0., 0.4, 1.], &[6, 1, 6]).unwrap()
        },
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
        let weights = rational.then(|| {
            (0..7)
                .flat_map(|i| {
                    [if cubic {
                        [0.4, 1.8, 0.7, 2.2, 0.6, 1.3, 0.8][i]
                    } else {
                        0.7 + 0.15 * (i % 4) as f64
                    }; 2]
                })
                .collect()
        });
        let net = NurbsSurface::new(u.clone(), v.clone(), points, weights).unwrap();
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

fn lobed(z: f64, size: f64, amplitude: f64) -> NurbsCurve {
    let points = (0..15)
        .map(|i| {
            let a = 2. * PI * ((i + 11) % 12) as f64 / 12.;
            let r = size * (1. + amplitude * (3. * a).cos());
            Vec3::new(r * a.cos(), r * a.sin(), z)
        })
        .collect();
    let knots = KnotVector::new((0..19).map(|i| i as f64 - 3.).collect()).unwrap();
    NurbsCurve::new(3, knots, points, None).unwrap()
}

fn area_length(c: &NurbsCurve) -> (f64, f64) {
    let chords = |n: usize| {
        (0..n).fold((0., 0.), |(a, l), i| {
            let p = c.point(c.domain().at(i as f64 / n as f64));
            let q = c.point(c.domain().at((i + 1) as f64 / n as f64));
            (a + p.cross(q).z * 0.5, l + p.distance(q))
        })
    };
    let (a, b) = (chords(10000), chords(20000));
    ((4. * b.0 - a.0).abs() / 3., (4. * b.1 - a.1) / 3.)
}

fn main() {
    let mut last = std::time::Instant::now();
    let mut mark = |name: &str| {
        eprintln!("phase {name} {:.9}", last.elapsed().as_secs_f64());
        last = std::time::Instant::now();
    };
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
        "slotted_sleeve" => {
            let blank = cylinder(&Frame::world(), w, 2. * w).unwrap();
            let bore = cylinder(&Frame::at(-Vec3::Z * w), 0.8 * w, 4. * w).unwrap();
            let mut sleeve = subtract(&blank, &bore).unwrap();
            let count = 12 + (q * 4.).floor() as usize;
            let lean = 0.55 + 0.1 * q.sin();
            for i in 0..count {
                let a = q + i as f64 * 2. * PI / count as f64;
                let radial = Vec3::new(a.cos(), a.sin(), 0.);
                let along = Vec3::Z * (1. - lean * lean).sqrt() + Vec3::Z.cross(radial) * lean;
                let frame = Frame::new(
                    radial * 0.9 * w + Vec3::Z * w - along * 0.6 * w,
                    along,
                    radial,
                )
                .unwrap();
                let tool = block(&frame, 0.6 * w, (0.04 + 0.01 * q.cos()) * w, 1.2 * w).unwrap();
                sleeve = subtract(&sleeve, &tool).unwrap();
            }
            (moved(sleeve), None, 1e-8)
        }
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
        "shell_spline"
        | "shell_spline_open"
        | "shell_spline_taper"
        | "shell_spline_tube"
        | "shell_spline_taper_open" => {
            let outline = lobed(0., w, 0.04 + 0.02 * q);
            let (area, length) = area_length(&outline);
            let taper = kind.starts_with("shell_spline_taper");
            let top_scale = if taper { 0.7 + q * 0.05 } else { 1. };
            let blank = loft(
                &[
                    Curve::Nurbs(outline),
                    Curve::Nurbs(lobed(h, w * top_scale, 0.04 + 0.02 * q)),
                ],
                &LoftOptions::default(),
            )
            .unwrap();
            let top = blank
                .faces()
                .find(|&f| {
                    blank
                        .face_normal(f, 0., 0.)
                        .is_some_and(|n| n.dot(Vec3::Z) > 1. - 1e-10)
                })
                .unwrap();
            let open = kind.ends_with("open");
            let tube = kind == "shell_spline_tube";
            let wall = r * 0.1;
            let expected = (!taper).then_some(
                area * h
                    - (area - length * wall + PI * wall * wall)
                        * (h - if tube {
                            0.
                        } else if open {
                            wall
                        } else {
                            2. * wall
                        }),
            );
            mark("setup");
            let openings: Vec<_> = blank
                .faces()
                .filter(|&f| {
                    (open && f == top)
                        || (tube
                            && blank
                                .face_normal(f, 0., 0.)
                                .is_some_and(|n| n.dot(Vec3::Z).abs() > 1. - 1e-10))
                })
                .collect();
            let result = hollow(&moved(blank), wall, &openings).unwrap();
            (result, expected, 1e-5)
        }
        "loft_eccentric" | "loft_lobed" | "loft_reversed" => {
            // A homothetic quadratic section law, interpolated exactly by
            // the cubic skin. Lateral translation does not change volume.
            let amplitude = 0.1 + 0.1 * q;
            let outline = lobed(0., w, 0.05);
            let area = if kind == "loft_lobed" {
                area_length(&outline).0
            } else {
                PI * w * d
            };
            let mut sections: Vec<_> = (0..=4)
                .map(|i| {
                    let s = i as f64 / 4.;
                    let scale = 1. + amplitude * s * (1. - s);
                    let centre = Vec3::new(x * s * s, y * s, h * s);
                    if kind == "loft_lobed" {
                        Curve::Nurbs(lobed(0., w * scale, 0.05))
                            .transformed(&Transform::translation(centre))
                    } else {
                        Curve::Ellipse(
                            Ellipse::new(centre, Vec3::Z, Vec3::X, w * scale, d * scale).unwrap(),
                        )
                    }
                })
                .collect();
            if kind == "loft_reversed" {
                sections.reverse();
            }
            let result = loft(
                &sections,
                &LoftOptions {
                    parameters: Some((0..=4).map(|i| i as f64 / 4.).collect()),
                    ..Default::default()
                },
            )
            .unwrap();
            (
                moved(result),
                Some(area * h * (1. + amplitude / 3. + amplitude * amplitude / 30.)),
                1e-8,
            )
        }
        "spline_fillet"
        | "spline_fillet_rational"
        | "spline_fillet_reverse"
        | "spline_fillet_cubic"
        | "spline_fillet_cubic_rational"
        | "spline_fillet_tapered" => {
            let (blank, edge) = spatial_rail(
                w,
                d,
                h,
                0.3 + q / 4.,
                kind.ends_with("rational"),
                kind.contains("cubic"),
            );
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
            let mut radii = if kind == "spline_fillet_tapered" {
                [radius * 0.2, radius * (1.5 + q / 2.)]
            } else {
                [radius, radius * (0.5 + q / 3.)]
            };
            if kind == "spline_fillet_reverse" {
                radii.reverse();
            }
            mark("setup");
            let result = blend_variable(&blank, edge, radii).unwrap();
            mark("blend");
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
        "spatial_sweep"
        | "spatial_ellipse"
        | "spatial_helix"
        | "spatial_helix_ellipse"
        | "spatial_partial"
        | "spatial_reverse"
        | "spatial_closed"
        | "spatial_closed_ellipse"
        | "spatial_closed_lobed"
        | "spatial_rational"
        | "spatial_inflection"
        | "spatial_inflection_ellipse"
        | "spatial_helix_reverse" => {
            let helix = kind.starts_with("spatial_helix");
            let ellipse = kind.ends_with("ellipse");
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
            let points = if kind.starts_with("spatial_inflection") {
                (0..17)
                    .map(|i| {
                        let s = i as f64 / 16.;
                        Vec3::new(
                            w * 0.08 * (2. * PI * s).sin(),
                            w * 0.04 * (4. * PI * s).sin(),
                            h * s,
                        )
                    })
                    .collect()
            } else if helix {
                (0..25)
                    .map(|i| {
                        let s = i as f64 / 24.;
                        let a = (1. + q * 0.15) * 2. * PI * s;
                        Vec3::new(w * a.cos(), w * a.sin(), h * s)
                    })
                    .collect()
            } else {
                points
            };
            let closed = kind.starts_with("spatial_closed");
            let path = if kind == "spatial_rational" {
                NurbsCurve::new(
                    3,
                    KnotVector::from_distinct(&[0., 0.25, 0.5, 0.75, 1.], &[4, 1, 1, 1, 4])
                        .unwrap(),
                    (0..7)
                        .map(|i| {
                            let s = i as f64 / 6.;
                            Vec3::new(w * 0.1 * (q * s).sin(), y * s * s, h * s)
                        })
                        .collect(),
                    Some(vec![1., 0.7, 1.3, 0.8, 1.4, 0.9, 1.]),
                )
                .unwrap()
            } else if closed {
                let points = (0..19)
                    .map(|i| {
                        let a = 2. * PI * (i % 16) as f64 / 16.;
                        Vec3::new(
                            w * a.cos(),
                            w * a.sin(),
                            w * (0.1 * q * (2. * a).sin() + 0.08 * a.cos()),
                        )
                    })
                    .collect();
                NurbsCurve::new(
                    3,
                    KnotVector::new((0..23).map(|i| i as f64 - 3.).collect()).unwrap(),
                    points,
                    None,
                )
                .unwrap()
            } else {
                NurbsCurve::interpolate(&points, 3).unwrap()
            };
            let path = Curve::Nurbs(path).transformed(&t);
            let span = path.range().interval;
            let (from, to) = match kind.as_str() {
                "spatial_partial" => (span.at(0.13), span.at(0.87)),
                "spatial_reverse" | "spatial_helix_reverse" => (span.high, span.low),
                _ => (span.low, span.high),
            };
            let at = |s| from + (to - from) * s;
            let frame = Frame::from_z(
                path.point(from),
                path.derivs(from).d1 * (to - from).signum(),
            )
            .unwrap();
            let radius = r * 0.5;
            let minor = if ellipse {
                radius * (0.5 + d / w * 0.4)
            } else {
                radius
            };
            let mut section_area = PI * radius * minor;
            let section = if kind.ends_with("lobed") {
                let local = lobed(0., radius, 0.1);
                section_area = area_length(&local).0;
                Curve::Nurbs(
                    NurbsCurve::new(
                        3,
                        local.knots().clone(),
                        local
                            .points()
                            .iter()
                            .map(|p| frame.origin() + frame.x() * p.x + frame.y() * p.y)
                            .collect(),
                        None,
                    )
                    .unwrap(),
                )
            } else if ellipse {
                Curve::Ellipse(
                    Ellipse::new(frame.origin(), frame.z(), frame.x(), radius, minor).unwrap(),
                )
            } else {
                Curve::Circle(Circle::new(frame.origin(), frame.z(), frame.x(), radius).unwrap())
            };
            mark("setup");
            let result = sweep_along(
                &section,
                &path,
                from,
                to,
                &SweepOptions {
                    tolerance: w * 1e-6,
                },
            )
            .unwrap();
            mark("sweep");
            let n = 10000;
            let length: f64 = (0..n)
                .map(|i| {
                    path.point(at(i as f64 / n as f64))
                        .distance(path.point(at((i + 1) as f64 / n as f64)))
                })
                .sum();
            (result, Some(section_area * length), 2e-5)
        }
        _ => panic!("unknown control"),
    };
    mark("construction");
    assert_eq!(check(&body), []);
    mark("topology");
    assert!(body.is_volume_boundary());
    if general {
        assert_eq!(body.kind(), BodyKind::General);
    }
    let m = mass_properties(&body).unwrap();
    assert!(m.volume > 0. && m.area > 0.);
    if let Some(v) = expected {
        if kind.starts_with("shell_spline") {
            // The fitted normal offset is accurate to body resolution.
            assert!(
                (m.volume - v).abs() <= 1e-7 * v + 2. * m.area * body.res_linear(),
                "spline shell volume {} expected {v}",
                m.volume
            );
        } else {
            close(m.volume, v, eps);
        }
    }
    mark("mass");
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
    mark("mesh");
    let reflected = copy_under(
        &body,
        &Transform::reflection(Vec3::new(x, y, h), Vec3::new(2., -1., 3.)).unwrap(),
    );
    assert_eq!(check(&reflected), []);
    let other = mass_properties(&reflected).unwrap();
    close(other.volume, m.volume, 1e-8);
    close(other.area, m.area, 1e-8);
    mark("reflection");
    let text = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&text).unwrap().remove(0);
    openkernel_topo::compare(&body, &copy).unwrap();
    if general {
        let again = unite(&body, &copy).unwrap();
        close(mass_properties(&again).unwrap().volume, m.volume, 1e-8);
    }
    mark("xt");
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
            mark("exchange");
        }
    } else {
        println!(
            "{} {} {} {} {}",
            m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
        );
    }
}
