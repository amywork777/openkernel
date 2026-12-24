//! Open sections swept as sheets once round closed paths.
use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{
    certify_sheet_injective, mass_properties, sheet_self_intersections, sweep_sheet, Body,
    ModelError, SheetInjectivity, SheetSweepOptions,
};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

const TOLERANCE: f64 = 1e-8;

fn supports(body: &Body) -> Vec<&NurbsSurface> {
    body.faces()
        .map(|f| {
            let id = body.face(f).surface.unwrap();
            let Some(Surface::Nurbs(s)) = body.surface(id).def.as_basic() else {
                panic!("spline")
            };
            s
        })
        .collect()
}
fn counts(b: &Body) -> [usize; 3] {
    [b.faces().count(), b.edges().count(), b.vertices().count()]
}
fn spline(points: Vec<Vec3>) -> NurbsCurve {
    let d = points.len() - 1;
    NurbsCurve::new(d, KnotVector::bezier(d, 0., 1.).unwrap(), points, None).unwrap()
}
/// An S bend, long across the plane of a flat path.
fn bend(size: f64) -> NurbsCurve {
    let p = [(-0.3, -0.2), (-0.1, 0.3), (0.1, -0.3), (0.3, 0.2)];
    spline(p.map(|(x, y)| Vec3::new(x, y, 0.) * size).to_vec())
}
fn circle(radius: f64) -> Curve {
    Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, radius)
        .unwrap()
        .into()
}
fn ellipse(a: f64, b: f64) -> Curve {
    Ellipse::new(Vec3::ZERO, Vec3::Z, Vec3::X, a, b)
        .unwrap()
        .into()
}
/// A periodic cubic with continuous curvature round a polygon of controls.
fn periodic(polygon: &[Vec3]) -> NurbsCurve {
    let n = polygon.len();
    let knots = (0..n + 7).map(|i| (i as f64 - 3.) / n as f64).collect();
    let points = (0..n + 3).map(|i| polygon[i % n]).collect();
    NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None)
        .unwrap()
        .with_periodic(true)
        .unwrap()
}
fn spatial() -> NurbsCurve {
    let points: Vec<_> = (0..9)
        .map(|i| {
            let a = TAU * i as f64 / 9.;
            Vec3::new(
                (6. + (2. * a).cos()) * a.cos(),
                5. * a.sin(),
                1.5 * (2. * a + 0.4).sin(),
            )
        })
        .collect();
    periodic(&points)
}
/// Quadratic pieces through the given controls and middle weights, each over
/// its given span: lines and arcs with one tangent and one speed.
fn pieces(start: Vec3, parts: &[(Vec3, f64, Vec3, f64)]) -> Curve {
    let (mut points, mut weights, mut values) = (vec![start], vec![1.], vec![0.]);
    for &(middle, weight, end, span) in parts {
        points.extend([middle, end]);
        weights.extend([weight, 1.]);
        values.push(values.last().unwrap() + span);
    }
    let last = values.len() - 1;
    let repeats: Vec<_> = (0..=last)
        .map(|i| if i == 0 || i == last { 3 } else { 2 })
        .collect();
    let knots = KnotVector::from_distinct(&values, &repeats).unwrap();
    NurbsCurve::new(2, knots, points, Some(weights))
        .unwrap()
        .into()
}
/// Two lines of length `2 h` and two half turns of radius `r`, from the
/// start of a line: every joint, the start too, is a jump of curvature.
fn stadium(h: f64, r: f64) -> Curve {
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.);
    let (w, s) = (FRAC_1_SQRT_2, 2_f64.sqrt() * r);
    pieces(
        v(-h, -r),
        &[
            (v(0., -r), 1., v(h, -r), 2. * h),
            (v(h + r, -r), w, v(h + r, 0.), s),
            (v(h + r, r), w, v(h, r), s),
            (v(0., r), 1., v(-h, r), 2. * h),
            (v(-h - r, r), w, v(-h - r, 0.), s),
            (v(-h - r, -r), w, v(-h, -r), s),
        ],
    )
}
fn options(x_axis: Vec3) -> SheetSweepOptions {
    SheetSweepOptions {
        x_axis,
        tolerance: TOLERANCE,
        ..Default::default()
    }
}
fn ends(path: &Curve, reverse: bool) -> (f64, f64) {
    let range = path.range().interval;
    if reverse {
        (range.high, range.low)
    } else {
        (range.low, range.high)
    }
}
/// One valid face with two rims, periodic along the path only, whose seam has
/// one point, one tangent each way and one normal.
fn band(body: &Body) -> &NurbsSurface {
    assert!(openkernel_topo::check(body).is_empty());
    assert_eq!(counts(body), [1, 2, 0]);
    let s = supports(body)[0];
    assert_eq!(s.is_periodic(), (false, true));
    let (us, vs) = (s.u_domain(), s.v_domain());
    for i in 0..=23 {
        let u = us.at(i as f64 / 23.);
        let (a, b) = (s.derivs(u, vs.low), s.derivs(u, vs.high));
        // The end itself, not the start it wraps to.
        let inside = s.derivs(u, vs.high - vs.length() * 1e-9);
        assert!(a.point.distance(b.point) < 1e-12);
        assert!(a.du.distance(b.du) < 1e-10);
        assert!(a.dv.distance(inside.dv) < 1e-5 * a.dv.norm());
        let normal = |u: Vec3, v: Vec3| u.cross(v).normalized().unwrap();
        assert!(normal(a.du, a.dv).distance(normal(inside.du, inside.dv)) < 1e-6);
    }
    s
}
fn refused(result: Result<Body, ModelError>, why: &str) {
    let text = result.expect_err("a refusal").to_string();
    assert!(text.contains(why), "{text}");
}

#[test]
fn bands_round_a_circle_are_exact_turns_in_both_directions_and_every_frame() {
    let turned = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7).unwrap();
    for scale in [0.01, 1., 40.] {
        let size = Transform::scaling(Vec3::ZERO, scale).unwrap();
        let away = Transform::translation(Vec3::new(3., -2., 1.) * scale);
        for pose in [size, size.then(&turned).then(&away)] {
            for reverse in [false, true] {
                let section = bend(1.);
                let path = circle(6.).transformed(&pose);
                let x_axis = pose.vector(Vec3::Z).normalized().unwrap();
                let options = SheetSweepOptions {
                    tolerance: TOLERANCE * scale,
                    ..options(x_axis)
                };
                // From somewhere other than the start of the circle.
                let (from, to) = if reverse {
                    (1. + TAU, 1.)
                } else {
                    (1., 1. + TAU)
                };
                let body = sweep_sheet(&section.transformed(&size), &path, from, to, &options);
                let body = body.unwrap();
                let s = band(&body);
                let side = if reverse { -1. } else { 1. };
                for i in 0..=13 {
                    for j in 0..=53 {
                        let (u, v) = (i as f64 / 13., j as f64 / 53.);
                        let q = section.point(u);
                        let (sn, cs) = (from + (to - from) * v).sin_cos();
                        let r = 6. + side * q.y;
                        let expected = pose.point(Vec3::new(r * cs, r * sn, q.x));
                        assert!(s.point(u, v).distance(expected) < options.tolerance);
                    }
                }
                // Pappus for a section symmetric about the path.
                let (length, n) = (section.over(0., 1.).unwrap(), 4000);
                let length: f64 = (0..n)
                    .map(|i| length.derivative((i as f64 + 0.5) / n as f64).norm() / n as f64)
                    .sum();
                let area = mass_properties(&body).unwrap().area / (scale * scale);
                assert!((area / (TAU * 6. * length) - 1.).abs() < 1e-6, "{area}");
            }
        }
    }
}

#[test]
fn a_frame_that_returns_turned_is_closed_in_proportion_to_the_parameter() {
    // Straight section: its two ends give the carried directions.
    let section = spline(vec![Vec3::ZERO, Vec3::X * 0.5]);
    let path = spatial();
    let mut rates = Vec::new();
    for (from, to) in [(0., 1.), (1., 0.), (0.37, 1.37), (0.37, -0.63)] {
        let curve: Curve = path.clone().into();
        let body = sweep_sheet(&section, &curve, from, to, &options(Vec3::Z)).unwrap();
        let s = band(&body);
        let x = |v: f64| (s.point(1., v) - s.point(0., v)).normalized().unwrap();
        let mut held = Vec::new();
        for i in 0..200 {
            let v = (i as f64 + 0.31) / 200.;
            let at = from + (to - from) * v;
            let d = curve.derivs(at.rem_euclid(1.));
            let along = (d.d1 * (to - from)).normalized().unwrap();
            assert!(s.point(0., v).distance(d.point) < TOLERANCE);
            assert!(x(v).dot(along).abs() < 1e-7);
            // The turn about the path that transport alone would not make.
            let h = 1e-4;
            held.push(((x(v + h) - x(v - h)) / (2. * h)).dot(along.cross(x(v))));
        }
        let mean = held.iter().sum::<f64>() / held.len() as f64;
        assert!(held.iter().all(|r| (r - mean).abs() < 1e-3), "{mean}");
        assert!(mean.abs() > 0.05 && mean.abs() < PI, "{mean}");
        rates.push(mean);
    }
    // About its own direction the path turns the same way run either way,
    // and from any start.
    assert!(
        rates.iter().all(|r| (r - rates[0]).abs() < 1e-3),
        "{rates:?}"
    );
}

#[test]
fn laws_close_with_value_and_slope_or_are_refused() {
    let (section, path) = (bend(1.), ellipse(6., 4.));
    let sweep = |twist: &[f64], scale: &[f64]| {
        let options = SheetSweepOptions {
            twist: twist.to_vec(),
            scale: scale.to_vec(),
            ..options(Vec3::Z)
        };
        sweep_sheet(&section, &path, 0., TAU, &options)
    };
    let law = |c: [f64; 4], t: f64| {
        let s = 1. - t;
        c[0] * s * s * s + 3. * c[1] * s * s * t + 3. * c[2] * s * t * t + c[3] * t * t * t
    };
    let (twist, scale) = ([0.2, 0.5, -0.1, 0.2], [1., 1.2, 0.8, 1.]);
    let body = sweep(&twist, &scale).unwrap();
    let s = band(&body);
    for i in 0..=11 {
        for j in 0..=61 {
            let (u, v) = (i as f64 / 11., j as f64 / 61.);
            let (q, d) = (section.point(u), path.derivs(TAU * v));
            let outwards = d.d1.cross(Vec3::Z).normalized().unwrap();
            let (sn, cs) = law(twist, v).sin_cos();
            let (x, y) = (q.x * cs - q.y * sn, q.x * sn + q.y * cs);
            let expected = d.point + (Vec3::Z * x + outwards * y) * law(scale, v);
            assert!(s.point(u, v).distance(expected) < TOLERANCE);
        }
    }
    band(&sweep(&[0.3], &[1.2]).unwrap());
    band(&sweep(&[0.3, 0.3], &[1.2, 1.2, 1.2]).unwrap());
    refused(sweep(&[0., 0.4], &[1.]), "must close");
    refused(sweep(&[0.], &[1., 1.3]), "must close");
    // Half a turn takes a line to itself, but not an S bend, nor its sides.
    refused(sweep(&[0., PI], &[1.]), "must close");
    refused(sweep(&[0., 0.3, 0.], &[1.]), "one slope");
    refused(sweep(&[0.], &[1., 1.1, 1.]), "one slope");
    refused(sweep(&[0., TAU], &[1.]), "whole-turn");
    refused(sweep(&[0., -2. * TAU], &[1.]), "whole-turn");
}

#[test]
fn corners_are_refused_however_slight_and_at_the_start_too() {
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.);
    let line = |a: Vec3, b: Vec3| ((a + b) * 0.5, 1., b, a.distance(b));
    let square = [v(0., -4.), v(5., -4.), v(5., 4.), v(-5., 4.), v(-5., -4.)];
    let parts: Vec<_> = (0..5)
        .map(|i| line(square[i], square[(i + 1) % 5]))
        .collect();
    // A periodic cubic opened by a slight kink where it is cut in two.
    let kinked = |angle: f64, start: bool| -> Curve {
        let whole = spatial().clamped().unwrap().with_periodic(false).unwrap();
        let cut = whole.restricted(0., 1.).unwrap();
        let mut points = cut.points().to_vec();
        let n = points.len();
        let i = if start { 0 } else { 12 };
        if !start {
            // A triple knot makes the tangent there free to turn.
            let mut c = cut.clone();
            for _ in 0..2 {
                c = c.insert_knot(4. / 9.).unwrap();
            }
            points = c.points().to_vec();
            let at = points
                .iter()
                .position(|p| p.distance(c.point(4. / 9.)) < 1e-12)
                .unwrap();
            let arm = points[at + 1] - points[at];
            points[at + 1] += Vec3::Z * (arm.norm() * angle);
            return NurbsCurve::new(3, c.knots().clone(), points, None)
                .unwrap()
                .into();
        }
        let arm = points[1] - points[i];
        points[1] += Vec3::Z * (arm.norm() * angle);
        assert!(points[0].distance(points[n - 1]) < 1e-12);
        NurbsCurve::new(3, cut.knots().clone(), points, None)
            .unwrap()
            .into()
    };
    let section = bend(0.5);
    let sweep = |path: &Curve, reverse: bool| {
        let (from, to) = ends(path, reverse);
        sweep_sheet(&section, path, from, to, &options(Vec3::Z))
    };
    for reverse in [false, true] {
        refused(sweep(&pieces(square[0], &parts), reverse), "corners");
        for start in [false, true] {
            // Without the kink the same construction is a good path.
            let smooth = sweep(&kinked(0., start), reverse).unwrap();
            assert!(openkernel_topo::check(&smooth).is_empty());
            for angle in [0.3, 1e-2, 1e-4] {
                refused(sweep(&kinked(angle, start), reverse), "corners");
            }
        }
    }
}

#[test]
fn bands_split_exactly_where_the_curvature_jumps() {
    let section = bend(1.);
    let sweep = |path: &Curve, reverse: bool, x: Vec3| {
        let (from, to) = ends(path, reverse);
        sweep_sheet(&section, path, from, to, &options(x)).unwrap()
    };
    let (h, r) = (4., 2.5);
    let turned = Transform::rotation(Vec3::ZERO, Vec3::new(1., -1., 0.5), 1.1).unwrap();
    for pose in [Transform::IDENTITY, turned] {
        for reverse in [false, true] {
            // The middle of each half turn is smooth: four faces, not six.
            let path = stadium(h, r).transformed(&pose);
            let body = sweep(&path, reverse, pose.vector(Vec3::Z));
            assert!(openkernel_topo::check(&body).is_empty());
            assert_eq!(counts(&body), [4, 12, 8]);
            let shared = body.edges().filter(|&e| body.edge(e).fins.len() == 2);
            assert_eq!(shared.count(), 4);
            let side = if reverse { -1. } else { 1. };
            for s in supports(&body) {
                let (us, vs) = (s.u_domain(), s.v_domain());
                let mut flat = [false; 2];
                for i in 0..=9 {
                    for j in 0..=31 {
                        let (u, v) = (us.at(i as f64 / 9.), vs.at(j as f64 / 31.));
                        let d = s.derivs(u, v);
                        let q = pose.inverse().point(d.point);
                        let beyond = (q.x.abs() - h).max(0.);
                        let offset = side * (beyond.hypot(q.y) - r);
                        let c = section.point(u);
                        assert!((q.z - c.x).hypot(offset - c.y) < TOLERANCE);
                        if j % 31 != 0 {
                            flat[usize::from(beyond > 1e-6)] = true;
                        }
                    }
                }
                assert_ne!(flat[0], flat[1], "a face across a joint");
            }
        }
    }
}

#[test]
fn smooth_paths_in_pieces_are_not_split_and_a_jump_at_the_start_alone_is() {
    // Four rational arcs of one circle: only the parameter is rough.
    let arcs = NurbsCurve::conic(Vec3::ZERO, Vec3::X * 6., Vec3::Y * 6.).unwrap();
    let section = bend(1.);
    for reverse in [false, true] {
        let path: Curve = arcs.clone().into();
        let (from, to) = ends(&path, reverse);
        let body = sweep_sheet(&section, &path, from, to, &options(Vec3::Z)).unwrap();
        let s = band(&body);
        let side = if reverse { -1. } else { 1. };
        for i in 0..=9 {
            for j in 0..=101 {
                let (u, v) = (i as f64 / 9., j as f64 / 101.);
                let (p, q) = (s.point(u, v), section.point(u));
                let found = Vec3::new(p.z, side * (p.x.hypot(p.y) - 6.), 0.);
                assert!(found.distance(q) < TOLERANCE);
            }
        }
        // A smooth loop with one tangent, but not one curvature, at its start.
        let v = |x: f64, y: f64| Vec3::new(x, y, 0.);
        let drop = [
            v(0., 0.),
            v(3., 0.),
            v(9., 2.),
            v(9., 9.),
            v(-6., 9.),
            v(-9., 0.),
            v(0., 0.),
        ];
        let path: Curve = spline(drop.to_vec()).into();
        let (from, to) = ends(&path, reverse);
        let body = sweep_sheet(&section, &path, from, to, &options(Vec3::Z)).unwrap();
        assert!(openkernel_topo::check(&body).is_empty());
        assert_eq!(counts(&body), [2, 6, 4]);
    }
}

#[test]
fn bends_tighter_than_the_section_reaches_are_refused_on_the_inside_only() {
    // The least radius of this ellipse is 4²/6 = 2.67.
    let path = ellipse(6., 4.);
    let reaching = |y: f64| spline(vec![Vec3::new(-0.3, 0., 0.), Vec3::new(0.3, y, 0.)]);
    let sweep = |y: f64, scale: f64, reverse: bool| {
        let (from, to) = if reverse { (TAU, 0.) } else { (0., TAU) };
        let options = SheetSweepOptions {
            scale: vec![scale],
            ..options(Vec3::Z)
        };
        sweep_sheet(&reaching(y), &path, from, to, &options)
    };
    for (reverse, inwards) in [(false, -1.), (true, 1.)] {
        band(&sweep(2.6 * inwards, 1., reverse).unwrap());
        band(&sweep(-3.5 * inwards, 1., reverse).unwrap());
        refused(sweep(2.7 * inwards, 1., reverse), "more tightly");
        refused(sweep(2.6 * inwards, 1.1, reverse), "more tightly");
    }
    // A control point may lie beyond the centre when the curve does not.
    let arch = spline(vec![
        Vec3::new(-0.5, 0., 0.),
        Vec3::new(0., -4., 0.),
        Vec3::new(0.5, 0., 0.),
    ]);
    band(&sweep_sheet(&arch, &path, 0., TAU, &options(Vec3::Z)).unwrap());
    // Half turns between lines, reached only from their own side.
    let track = stadium(4., 0.5);
    for (reverse, inwards) in [(false, -1.), (true, 1.)] {
        let (from, to) = ends(&track, reverse);
        let sweep = |y: f64| sweep_sheet(&reaching(y), &track, from, to, &options(Vec3::Z));
        refused(sweep(0.6 * inwards), "more tightly");
        assert_eq!(counts(&sweep(-0.6 * inwards).unwrap()), [4, 12, 8]);
    }
}

#[test]
fn closed_sections_and_second_turns_stay_refused() {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X * 0.4, Vec3::Y * 0.3).unwrap();
    refused(
        sweep_sheet(&ring, &circle(6.), 0., TAU, &options(Vec3::Z)),
        "closed sections",
    );
    refused(
        sweep_sheet(&bend(1.), &circle(6.), 0., 2. * TAU, &options(Vec3::Z)),
        "more than once",
    );
    let path: Curve = spatial().into();
    refused(
        sweep_sheet(&bend(0.5), &path, 0., -2., &options(Vec3::Z)),
        "more than once",
    );
    // Parallel to the start of the path, the x axis has no direction.
    refused(
        sweep_sheet(&bend(1.), &circle(6.), 0., TAU, &options(Vec3::Y)),
        "parallel",
    );
}

/// The sweep does not refuse a path that comes back through its own band:
/// that is documented, and left to the caller, with the screen.
#[test]
fn a_band_through_itself_is_left_to_the_screen_and_never_certified() {
    let section = bend(1.);
    let sweep = |path: &Curve, reverse: bool| {
        let (from, to) = ends(path, reverse);
        sweep_sheet(&section, path, from, to, &options(Vec3::Z)).unwrap()
    };
    let eight: Vec<_> = (0..12)
        .map(|i| {
            let a = TAU * (i as f64 + 0.5) / 12.;
            Vec3::new(9. * a.cos(), 6. * (2. * a).sin(), 0.)
        })
        .collect();
    for reverse in [false, true] {
        let crossed = sweep(&periodic(&eight).into(), reverse);
        band(&crossed);
        let report = sheet_self_intersections(&crossed, 0.02).unwrap();
        assert!(!report.intersections.is_empty());
        let proof = certify_sheet_injective(&crossed).unwrap();
        assert_eq!(proof, SheetInjectivity::Unresolved);
        for path in [ellipse(6., 4.), spatial().into(), stadium(4., 2.5)] {
            let report = sheet_self_intersections(&sweep(&path, reverse), 0.02).unwrap();
            assert!(report.triangles > 0 && report.intersections.is_empty());
        }
    }
}

/// Two strands of a lifted figure eight pass over each other at the origin.
/// An upright section 0.6 high makes them meet when they pass closer than
/// that, and leaves them clear when they do not: the caller's own check tells.
#[test]
fn the_callers_check_tells_a_crossing_from_a_near_miss() {
    let section = spline(vec![Vec3::X * -0.3, Vec3::X * 0.3]);
    let eight = |lift: f64| {
        let point = |i| {
            let a = TAU * (i as f64 + 0.5) / 12.;
            Vec3::new(9. * a.cos(), 6. * (2. * a).sin(), lift * a.sin())
        };
        periodic(&(0..12).map(point).collect::<Vec<_>>())
    };
    let gap = |path: &NurbsCurve| {
        let (over, under) = (path.point(0.125), path.point(0.625));
        assert!(over.x.hypot(over.y).max(under.x.hypot(under.y)) < 1e-12);
        (over.z - under.z).abs()
    };
    let unit = gap(&eight(1.));
    for (apart, crosses) in [(0., true), (0.55, true), (0.65, false), (1.5, false)] {
        let path = eight(apart / unit);
        assert!((gap(&path) - apart).abs() < 1e-12);
        for reverse in [false, true] {
            let path = path.clone().into();
            let (from, to) = ends(&path, reverse);
            let body = sweep_sheet(&section, &path, from, to, &options(Vec3::Z)).unwrap();
            band(&body);
            let report = sheet_self_intersections(&body, 0.01).unwrap();
            assert_eq!(!report.intersections.is_empty(), crosses, "{apart}");
        }
    }
}

/// Upright and slanted ribbons much narrower than their path, round a simple
/// curve in a plane. Points of one height share one offset from the path, far
/// below its radius of curvature, so no two meet. The screen reports some of
/// these, by pose and scale; a sweep that refused on it would refuse them.
#[test]
fn narrow_sound_bands_are_accepted_in_any_pose_and_scale() {
    let turned = [(2., -1., 2.), (2., 2., -1.), (-1., 2., 2.)];
    let turned = turned.map(|(x, y, z)| Vec3::new(x, y, z) / 3.);
    let polygon: Vec<_> = (0..10)
        .map(|i| {
            let (a, r) = (TAU * i as f64 / 10., 5. + 0.1 * (i * 7 % 10) as f64);
            Vec3::new(1.2 * r * a.cos(), r * a.sin(), 0.)
        })
        .collect();
    for scale in [0.01, 1., 1000.] {
        for rows in [[Vec3::X, Vec3::Y, Vec3::Z], turned] {
            let pose = Transform::from_parts(rows, scale, Vec3::new(2.7, -1.3, 0.8)).unwrap();
            let path = Curve::from(periodic(&polygon).transformed(&pose));
            for (x, y) in [(0.05, 0.), (0.04, 0.03), (0.004, 0.003)] {
                let end = Vec3::new(x, y, 0.) * scale;
                let options = SheetSweepOptions {
                    x_axis: pose.vector(Vec3::Z).normalized().unwrap(),
                    tolerance: 1e-6 * scale,
                    ..Default::default()
                };
                for reverse in [false, true] {
                    let (from, to) = ends(&path, reverse);
                    let section = spline(vec![-end, end]);
                    let body = sweep_sheet(&section, &path, from, to, &options).unwrap();
                    assert!(openkernel_topo::check(&body).is_empty());
                    assert_eq!(counts(&body), [1, 2, 0]);
                }
            }
        }
    }
}
