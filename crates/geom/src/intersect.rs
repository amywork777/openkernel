//! Where a curve meets a surface, and where two surfaces meet.
//!
//! Pairs of planes, cylinders, cones, spheres and tori that share an axis
//! of revolution, and a plane or a parallel cylinder against a cylinder,
//! meet in lines, circles and ellipses that are found in closed form. Every
//! other pair is contoured: the signed distance from the second surface is
//! sampled over a window of the first surface's parameters, and the zero
//! contour is handed to an [`IntersectionCurve`], which is exact wherever
//! it is evaluated.

use crate::{Circle, Curve, Ellipse, IntersectionCurve, Line, Surface};
use openkernel_math::{Interval, Point3, Vec3};
use std::collections::BTreeMap;
use std::fmt;

/// Sines of angles below this are zero: directions are parallel.
const PARALLEL: f64 = 1e-10;

/// Surfaces whose normals make an angle with a sine below this are
/// touching, as far as following their intersection goes.
const SINGULAR: f64 = 1e-7;

/// Where a curve meets a surface over a span of its parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveMeeting {
    /// The parameters of the points in common, increasing.
    pub parameters: Vec<f64>,
    /// The whole span lies on the surface. `parameters` is then empty.
    pub lies_on: bool,
}

/// How two surfaces meet.
#[derive(Clone, Debug, PartialEq)]
pub enum SurfaceMeeting {
    /// The two are the same surface. `same_normal` tells whether their
    /// natural normals agree.
    Coincident { same_normal: bool },
    /// The curves where the surfaces cross. Lines are unbounded, circles
    /// and ellipses whole, and contoured curves end where they leave the
    /// window. Places where the surfaces only touch are not reported.
    Curves(Vec<Curve>),
}

/// Why an intersection could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntersectError {
    /// The surfaces touch or cross themselves along the intersection, so
    /// it has no single direction there.
    Singular,
    /// The window of parameters to search is empty or unbounded.
    BadWindow,
}

impl fmt::Display for IntersectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IntersectError::Singular => write!(f, "the surfaces touch along their intersection"),
            IntersectError::BadWindow => write!(f, "the parameter window is empty or unbounded"),
        }
    }
}

impl std::error::Error for IntersectError {}

// ---- Curve against surface ----------------------------------------------

/// The points of `curve` over `span` that are on `surface`.
///
/// Points closer together along the curve than `tolerance` are reported
/// once, and so is a point where the curve touches the surface without
/// crossing it.
pub fn intersect_curve_surface(
    curve: &Curve,
    span: Interval,
    surface: &Surface,
    tolerance: f64,
) -> CurveMeeting {
    if let Curve::Line(line) = curve {
        if let Some(found) = line_surface(line, span, surface, tolerance) {
            return found;
        }
    }
    let f = |t: f64| surface.signed_distance(curve.point(t));
    let Curve::Nurbs(nurbs) = curve else {
        return roots(&f, span, 64, tolerance);
    };
    // A B-curve is searched one knot span at a time, however short.
    let mut breaks = vec![span.low];
    let (knots, _) = nurbs.knots().distinct();
    breaks.extend(knots.into_iter().filter(|&k| k > span.low && k < span.high));
    breaks.push(span.high);
    let samples = 4 * (nurbs.degree() + 1);
    let mut parameters = Vec::new();
    let mut lies_on = true;
    for pair in breaks.windows(2) {
        let piece = roots(&f, Interval::new(pair[0], pair[1]), samples, tolerance);
        lies_on &= piece.lies_on;
        parameters.extend(piece.parameters);
    }
    if lies_on {
        parameters.clear();
    }
    parameters.dedup_by(|b, a| (*b - *a).abs() <= 1e-12 * (1.0 + a.abs()));
    CurveMeeting {
        parameters,
        lies_on,
    }
}

/// Lines against planes, spheres and cylinders, in closed form.
fn line_surface(
    line: &Line,
    span: Interval,
    surface: &Surface,
    tolerance: f64,
) -> Option<CurveMeeting> {
    let (p, d) = (line.point, line.direction);
    let inside = |t: f64| t >= span.low && t <= span.high;
    // Where the line `offset + t d` is at distance r from the origin. The
    // nearest point is found first, so that a start far along the line
    // costs no accuracy.
    let round = |offset: Vec3, d: Vec3, r: f64| -> CurveMeeting {
        let mut parameters = Vec::new();
        let a = d.norm_squared();
        if a <= PARALLEL * PARALLEL {
            // Along the axis of a cylinder: on it everywhere or nowhere.
            return CurveMeeting {
                parameters,
                lies_on: (offset.norm() - r).abs() <= tolerance,
            };
        }
        let middle = -offset.dot(d) / a;
        let nearest = (offset + d * middle).norm();
        if (nearest - r).abs() <= tolerance {
            if inside(middle) {
                parameters.push(middle);
            }
        } else if nearest < r {
            let half = ((r - nearest) * (r + nearest) / a).sqrt();
            parameters.extend(
                [middle - half, middle + half]
                    .into_iter()
                    .filter(|&t| inside(t)),
            );
        }
        CurveMeeting {
            parameters,
            lies_on: false,
        }
    };
    match surface {
        Surface::Plane(plane) => {
            let (height, slope) = ((p - plane.point).dot(plane.normal), d.dot(plane.normal));
            let far = height + slope * span.low;
            let near = height + slope * span.high;
            if far.abs() <= tolerance && near.abs() <= tolerance {
                return Some(CurveMeeting {
                    parameters: Vec::new(),
                    lies_on: true,
                });
            }
            let mut parameters = Vec::new();
            if slope != 0.0 {
                let t = -height / slope;
                if inside(t) {
                    parameters.push(t);
                }
            }
            Some(CurveMeeting {
                parameters,
                lies_on: false,
            })
        }
        Surface::Sphere(sphere) => Some(round(p - sphere.centre, d, sphere.radius)),
        Surface::Cylinder(cylinder) => {
            let across = |v: Vec3| v - cylinder.axis * v.dot(cylinder.axis);
            Some(round(
                across(p - cylinder.point),
                across(d),
                cylinder.radius,
            ))
        }
        _ => None,
    }
}

/// The zeros of `f` over `span`, from `samples` equal steps: crossings by
/// bracketing, and touches by following each dip towards zero.
fn roots(f: &dyn Fn(f64) -> f64, span: Interval, samples: usize, tolerance: f64) -> CurveMeeting {
    let at = |i: usize| span.low + span.length() * i as f64 / samples as f64;
    let values: Vec<f64> = (0..=samples).map(|i| f(at(i))).collect();
    if values.iter().all(|v| v.abs() <= tolerance) {
        return CurveMeeting {
            parameters: Vec::new(),
            lies_on: true,
        };
    }
    let mut parameters: Vec<f64> = Vec::new();
    for i in 0..samples {
        let (a, b) = (values[i], values[i + 1]);
        if a == 0.0 {
            parameters.push(at(i));
        } else if a * b < 0.0 {
            parameters.push(bracketed(f, at(i), at(i + 1), a, b));
        }
        // A dip towards zero with no change of sign: a touch, or two
        // crossings between samples.
        if i > 0 && a != 0.0 && values[i - 1] * a > 0.0 && a * b > 0.0 {
            let sign = a.signum();
            if a.abs() <= values[i - 1].abs() && a.abs() <= b.abs() {
                let (t, least) = lowest(&|t| sign * f(t), at(i - 1), at(i + 1));
                if least.abs() <= tolerance {
                    parameters.push(t);
                } else if least < 0.0 {
                    parameters.push(bracketed(f, at(i - 1), t, values[i - 1], sign * least));
                    parameters.push(bracketed(f, t, at(i + 1), sign * least, b));
                }
            }
        }
    }
    if values[samples] == 0.0 {
        parameters.push(at(samples));
    }
    parameters.sort_by(f64::total_cmp);
    parameters.dedup_by(|b, a| (*b - *a).abs() <= 1e-12 * (1.0 + a.abs()));
    CurveMeeting {
        parameters,
        lies_on: false,
    }
}

/// The zero of `f` between `a` and `b`, where it has values `fa` and `fb`
/// of opposite sign: false position with the Illinois correction, which
/// keeps the bracket and so cannot leave it.
fn bracketed(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64, mut fa: f64, mut fb: f64) -> f64 {
    let mut side = 0;
    for _ in 0..200 {
        let mut t = (a * fb - b * fa) / (fb - fa);
        if !(t > a.min(b) && t < a.max(b)) {
            t = 0.5 * (a + b);
        }
        let ft = f(t);
        if ft == 0.0 || (b - a).abs() <= 4.0 * f64::EPSILON * (a.abs() + b.abs()) {
            return t;
        }
        if ft * fb < 0.0 {
            (a, fa) = (b, fb);
            side = 0;
        } else {
            if side == 1 {
                fa *= 0.5;
            }
            side = 1;
        }
        (b, fb) = (t, ft);
    }
    0.5 * (a + b)
}

/// The lowest point of `f` between `a` and `b` by golden section, and its
/// value there.
fn lowest(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    const RATIO: f64 = 0.618_033_988_749_894_9;
    let (mut c, mut d) = (b - RATIO * (b - a), a + RATIO * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..80 {
        if fc < fd {
            (b, d, fd) = (d, c, fc);
            c = b - RATIO * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + RATIO * (b - a);
            fd = f(d);
        }
    }
    let t = 0.5 * (a + b);
    (t, f(t))
}

// ---- Surface against surface --------------------------------------------

/// How surfaces `a` and `b` meet.
///
/// `window` is the part of `a`'s parameter space to search, `[u, v]`. It
/// is used only for pairs that have to be contoured, and must then be
/// bounded. A window as wide as a period is searched all the way round.
pub fn intersect_surfaces(
    a: &Surface,
    b: &Surface,
    window: [Interval; 2],
    tolerance: f64,
) -> Result<SurfaceMeeting, IntersectError> {
    if let Some(found) = closed_form(a, b, tolerance) {
        return Ok(found);
    }
    let mut cells = 48;
    loop {
        match contour(a, b, window, cells) {
            Ok(curves) => return Ok(SurfaceMeeting::Curves(curves)),
            // A chart too coarse for its curve looks like a singular one.
            Err(IntersectError::Singular) if cells < 192 => cells *= 2,
            Err(error) => return Err(error),
        }
    }
}

/// The half-plane section of a surface of revolution: a line or a circle
/// in coordinates (distance from the axis, height along it).
#[derive(Clone, Copy, Debug)]
enum Profile {
    Line {
        point: [f64; 2],
        direction: [f64; 2],
    },
    Circle {
        centre: [f64; 2],
        radius: f64,
    },
}

/// The profile of `surface` about the axis through `origin` along `axis`,
/// if it is a surface of revolution about that axis.
fn profile(surface: &Surface, origin: Point3, axis: Vec3, tolerance: f64) -> Option<Profile> {
    let height = |p: Point3| (p - origin).dot(axis);
    let off_axis = |p: Point3| {
        let d = p - origin;
        (d - axis * d.dot(axis)).norm()
    };
    let along = |direction: Vec3| direction.cross(axis).norm() <= PARALLEL;
    match surface {
        Surface::Plane(s) => along(s.normal).then(|| Profile::Line {
            point: [0.0, height(s.point)],
            direction: [1.0, 0.0],
        }),
        Surface::Cylinder(s) => {
            (along(s.axis) && off_axis(s.point) <= tolerance).then_some(Profile::Line {
                point: [s.radius, 0.0],
                direction: [0.0, 1.0],
            })
        }
        Surface::Cone(s) => (along(s.axis) && off_axis(s.point) <= tolerance).then(|| {
            // The radius falls by the tangent of the half angle per unit
            // along the cone's own axis.
            let slope = -s.axis.dot(axis).signum() * s.sin_half_angle / s.cos_half_angle;
            let length = slope.hypot(1.0);
            Profile::Line {
                point: [s.radius, height(s.point)],
                direction: [slope / length, 1.0 / length],
            }
        }),
        Surface::Sphere(s) => (off_axis(s.centre) <= tolerance).then(|| Profile::Circle {
            centre: [0.0, height(s.centre)],
            radius: s.radius,
        }),
        Surface::Torus(s) => {
            (along(s.axis) && off_axis(s.centre) <= tolerance).then(|| Profile::Circle {
                centre: [s.major_radius, height(s.centre)],
                radius: s.minor_radius,
            })
        }
        Surface::Nurbs(_) => None,
    }
}

/// Where two profiles cross, or `None` if they are the same profile.
fn profile_crossings(a: Profile, b: Profile, tolerance: f64) -> Option<Vec<[f64; 2]>> {
    let sub = |p: [f64; 2], q: [f64; 2]| [p[0] - q[0], p[1] - q[1]];
    let dot = |p: [f64; 2], q: [f64; 2]| p[0] * q[0] + p[1] * q[1];
    let cross = |p: [f64; 2], q: [f64; 2]| p[0] * q[1] - p[1] * q[0];
    let on_line = |point: [f64; 2], direction: [f64; 2], s: f64| {
        [point[0] + direction[0] * s, point[1] + direction[1] * s]
    };
    match (a, b) {
        (
            Profile::Line { point, direction },
            Profile::Line {
                point: other,
                direction: way,
            },
        ) => {
            let sine = cross(direction, way);
            if sine.abs() <= PARALLEL {
                let apart = cross(sub(other, point), direction).abs();
                return (apart > tolerance).then(Vec::new);
            }
            let s = cross(sub(other, point), way) / sine;
            Some(vec![on_line(point, direction, s)])
        }
        (Profile::Line { point, direction }, Profile::Circle { centre, radius })
        | (Profile::Circle { centre, radius }, Profile::Line { point, direction }) => {
            let to_centre = sub(centre, point);
            let (foot, apart) = (dot(to_centre, direction), cross(to_centre, direction).abs());
            if apart >= radius - tolerance {
                return Some(Vec::new());
            }
            let half = (radius * radius - apart * apart).sqrt();
            Some(vec![
                on_line(point, direction, foot - half),
                on_line(point, direction, foot + half),
            ])
        }
        (
            Profile::Circle { centre, radius },
            Profile::Circle {
                centre: other,
                radius: size,
            },
        ) => {
            let between = sub(other, centre);
            let apart = dot(between, between).sqrt();
            if apart <= tolerance {
                return ((radius - size).abs() > tolerance).then(Vec::new);
            }
            // Outside each other, or one inside the other, or touching.
            if apart >= radius + size - tolerance || apart <= (radius - size).abs() + tolerance {
                return Some(Vec::new());
            }
            let way = [between[0] / apart, between[1] / apart];
            let foot = (apart * apart + radius * radius - size * size) / (2.0 * apart);
            let half = (radius * radius - foot * foot).max(0.0).sqrt();
            let base = on_line(centre, way, foot);
            let side = [-way[1], way[0]];
            Some(vec![on_line(base, side, -half), on_line(base, side, half)])
        }
    }
}

/// Whether the natural normals of two coincident surfaces agree.
fn same_normal(a: &Surface, b: &Surface) -> bool {
    // Any point away from a pole or apex will do.
    let (u, v) = match a {
        Surface::Cone(s) => (0.3, s.apex_parameter() + 1.0),
        _ => (
            a.u_range().interval.clamp(0.3),
            a.v_range().interval.clamp(0.4),
        ),
    };
    let point = a.point(u, v);
    match (a.normal(u, v), b.normal_near(point)) {
        (Some(n), Some(m)) => n.dot(m) > 0.0,
        _ => true,
    }
}

/// The meeting of two surfaces when it can be written down directly.
fn closed_form(a: &Surface, b: &Surface, tolerance: f64) -> Option<SurfaceMeeting> {
    let coincident = || SurfaceMeeting::Coincident {
        same_normal: same_normal(a, b),
    };
    let curves = |curves: Vec<Curve>| Some(SurfaceMeeting::Curves(curves));
    match (a, b) {
        (Surface::Plane(p), Surface::Plane(q)) => {
            let along = p.normal.cross(q.normal);
            let Some(direction) = along.normalized().filter(|_| along.norm() > PARALLEL) else {
                let apart = (q.point - p.point).dot(p.normal).abs();
                return if apart <= tolerance {
                    Some(coincident())
                } else {
                    curves(Vec::new())
                };
            };
            // Move within the first plane, square to the line, onto the
            // second plane.
            let across = direction.cross(p.normal);
            let point =
                p.point + across * ((q.point - p.point).dot(q.normal) / across.dot(q.normal));
            return curves(vec![Line::new(point, direction).ok()?.into()]);
        }
        (Surface::Plane(plane), Surface::Cylinder(cylinder))
        | (Surface::Cylinder(cylinder), Surface::Plane(plane)) => {
            let cosine = plane.normal.dot(cylinder.axis);
            let sine = plane.normal.cross(cylinder.axis).norm();
            if cosine.abs() <= PARALLEL {
                // The plane runs along the cylinder: two rulings, or none.
                let height = (cylinder.point - plane.point).dot(plane.normal);
                if height.abs() >= cylinder.radius - tolerance {
                    return curves(Vec::new());
                }
                let foot = cylinder.point - plane.normal * height;
                let side = cylinder.axis.cross(plane.normal).normalized()?;
                let half = (cylinder.radius * cylinder.radius - height * height).sqrt();
                let ruling = |s: f64| {
                    Line::new(foot + side * s, cylinder.axis)
                        .ok()
                        .map(Curve::from)
                };
                return curves(vec![ruling(-half)?, ruling(half)?]);
            }
            if sine > PARALLEL {
                // A slanted cut: an ellipse centred where the axis
                // pierces the plane, long along the slope.
                let centre = cylinder.point
                    + cylinder.axis * ((plane.point - cylinder.point).dot(plane.normal) / cosine);
                let slope = (cylinder.axis - plane.normal * cosine).normalized()?;
                let ellipse = Ellipse::new(
                    centre,
                    plane.normal,
                    slope,
                    cylinder.radius / cosine.abs(),
                    cylinder.radius,
                );
                return curves(vec![ellipse.ok()?.into()]);
            }
        }
        (Surface::Cylinder(p), Surface::Cylinder(q)) if p.axis.cross(q.axis).norm() <= PARALLEL => {
            let between = q.point - p.point;
            let between = between - p.axis * between.dot(p.axis);
            let apart = between.norm();
            if apart > tolerance {
                // Parallel cylinders: the rulings through the points where
                // their circular sections cross.
                let (r, s) = (p.radius, q.radius);
                if apart >= r + s - tolerance || apart <= (r - s).abs() + tolerance {
                    return curves(Vec::new());
                }
                let way = between / apart;
                let foot = (apart * apart + r * r - s * s) / (2.0 * apart);
                let half = (r * r - foot * foot).max(0.0).sqrt();
                let side = p.axis.cross(way);
                let ruling = |h: f64| {
                    Line::new(p.point + way * foot + side * h, p.axis)
                        .ok()
                        .map(Curve::from)
                };
                return curves(vec![ruling(-half)?, ruling(half)?]);
            }
        }
        _ => {}
    }
    // A shared axis of revolution.
    let own_axis = |s: &Surface| match s {
        Surface::Cylinder(s) => Some((s.point, s.axis)),
        Surface::Cone(s) => Some((s.point, s.axis)),
        Surface::Torus(s) => Some((s.centre, s.axis)),
        _ => None,
    };
    let (origin, axis) = match (a, b) {
        (Surface::Sphere(s), Surface::Sphere(t)) => match (t.centre - s.centre).normalized() {
            Some(axis) if s.centre.distance(t.centre) > tolerance => (s.centre, axis),
            _ => (s.centre, s.axis),
        },
        (Surface::Sphere(s), Surface::Plane(p)) | (Surface::Plane(p), Surface::Sphere(s)) => {
            (s.centre, p.normal)
        }
        _ => own_axis(a).or_else(|| own_axis(b))?,
    };
    let first = profile(a, origin, axis, tolerance)?;
    let second = profile(b, origin, axis, tolerance)?;
    let Some(crossings) = profile_crossings(first, second, tolerance) else {
        return Some(coincident());
    };
    let x_axis = axis.any_perpendicular()?;
    let circles = crossings
        .into_iter()
        .filter(|&[radius, _]| radius > tolerance)
        .filter_map(|[radius, height]| {
            Circle::new(origin + axis * height, axis, x_axis, radius)
                .ok()
                .map(Curve::from)
        })
        .collect();
    curves(circles)
}

/// The zero contour of the signed distance from `b` over a window of
/// `a`'s parameters, as intersection curves.
fn contour(
    a: &Surface,
    b: &Surface,
    window: [Interval; 2],
    cells: usize,
) -> Result<Vec<Curve>, IntersectError> {
    let ranges = [a.u_range(), a.v_range()];
    let mut spans = window;
    let mut wraps = [false; 2];
    for k in 0..2 {
        let natural = ranges[k].interval;
        match ranges[k].period() {
            Some(period) if spans[k].length() >= period * (1.0 - 1e-9) => {
                spans[k] = Interval::new(spans[k].low, spans[k].low + period);
                wraps[k] = true;
            }
            Some(_) => {}
            None => {
                spans[k] = Interval::new(
                    spans[k].low.max(natural.low),
                    spans[k].high.min(natural.high),
                );
            }
        }
        if !(spans[k].length() > 0.0 && spans[k].length().is_finite()) {
            return Err(IntersectError::BadWindow);
        }
    }
    if let Surface::Cone(cone) = a {
        // Keep off the apex, where there is no normal.
        let apex = cone.apex_parameter();
        spans[1].low = spans[1].low.max(apex + 1e-6 * (1.0 + apex.abs()));
    }
    let n = cells;
    // Grid nodes: a wrapped direction has no last column.
    let counts = [
        if wraps[0] { n } else { n + 1 },
        if wraps[1] { n } else { n + 1 },
    ];
    let parameter = |k: usize, i: usize| spans[k].low + spans[k].length() * i as f64 / n as f64;
    let f = |u: f64, v: f64| b.signed_distance(a.point(u, v));
    let mut values = vec![0.0; counts[0] * counts[1]];
    for i in 0..counts[0] {
        for j in 0..counts[1] {
            values[i * counts[1] + j] = f(parameter(0, i), parameter(1, j));
        }
    }
    let node = |i: usize, j: usize| (i % counts[0]) * counts[1] + (j % counts[1]);
    let value = |i: usize, j: usize| values[node(i, j)];
    // A crossing on a grid edge, named by its lower node and direction.
    type EdgeKey = (usize, usize);
    let mut crossings: BTreeMap<EdgeKey, Point3> = BTreeMap::new();
    let mut crossing = |i: usize, j: usize, k: usize| -> EdgeKey {
        let key = (node(i, j), k);
        crossings.entry(key).or_insert_with(|| {
            let (u, v) = (parameter(0, i), parameter(1, j));
            let (i2, j2) = if k == 0 { (i + 1, j) } else { (i, j + 1) };
            let (fa, fb) = (value(i, j), value(i2, j2));
            if k == 0 {
                let u2 = parameter(0, i + 1);
                let t = bracketed(&|t| f(t, v), u, u2, fa, fb);
                a.point(t, v)
            } else {
                let v2 = parameter(1, j + 1);
                let t = bracketed(&|t| f(u, t), v, v2, fa, fb);
                a.point(u, t)
            }
        });
        key
    };
    // Each cell joins the crossings on its sides in pairs.
    let mut links: BTreeMap<EdgeKey, Vec<EdgeKey>> = BTreeMap::new();
    let positive = |x: f64| x >= 0.0;
    for i in 0..n {
        for j in 0..n {
            let corners = [
                value(i, j),
                value(i + 1, j),
                value(i + 1, j + 1),
                value(i, j + 1),
            ];
            // Sides in order: bottom, right, top, left.
            let sides = [(i, j, 0), (i + 1, j, 1), (i, j + 1, 0), (i, j, 1)];
            let cut: Vec<usize> = (0..4)
                .filter(|&s| positive(corners[s]) != positive(corners[(s + 1) % 4]))
                .collect();
            if cut.len() == 4 {
                // All four sides cut: two branches too close to tell
                // apart at this step, or one crossing itself.
                return Err(IntersectError::Singular);
            }
            for pair in cut.chunks(2) {
                if let [s, t] = *pair {
                    let (p, q) = (sides[s], sides[t]);
                    let (p, q) = (crossing(p.0, p.1, p.2), crossing(q.0, q.1, q.2));
                    links.entry(p).or_default().push(q);
                    links.entry(q).or_default().push(p);
                }
            }
        }
    }
    // Walk the links into chains, open ones first from their ends.
    let mut seen: BTreeMap<EdgeKey, bool> = links.keys().map(|&k| (k, false)).collect();
    let mut starts: Vec<EdgeKey> = links
        .iter()
        .filter(|(_, next)| next.len() == 1)
        .map(|(&k, _)| k)
        .collect();
    starts.extend(links.keys().copied());
    let cell = (spans[0].length() / n as f64, spans[1].length() / n as f64);
    let step = {
        let d = a.derivs(spans[0].at(0.5), spans[1].at(0.5));
        (d.du.norm() * cell.0).min(d.dv.norm() * cell.1)
    };
    let mut curves = Vec::new();
    for start in starts {
        if seen[&start] {
            continue;
        }
        let mut chain = vec![start];
        seen.insert(start, true);
        let closed = loop {
            let last = *chain.last().expect("a chain has a start");
            match links[&last].iter().find(|k| !seen[k]) {
                Some(&next) => {
                    seen.insert(next, true);
                    chain.push(next);
                }
                None => break chain.len() > 2 && links[&last].contains(&start),
            }
        };
        let mut points: Vec<Point3> = Vec::with_capacity(chain.len() + 1);
        for key in &chain {
            let p = crossings[key];
            // Where the normals line up the curve has no direction.
            let sine = match (a.normal_near(p), b.normal_near(p)) {
                (Some(n), Some(m)) => n.cross(m).norm(),
                _ => 0.0,
            };
            if sine < SINGULAR {
                return Err(IntersectError::Singular);
            }
            // Crossings either side of a grid node can all but coincide.
            if points.last().map_or(true, |q| q.distance(p) > 1e-3 * step) {
                points.push(p);
            }
        }
        if closed {
            if points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 1e-3 * step {
                points.pop();
            }
            points.push(points[0]);
        }
        if points.len() < 2 || (closed && points.len() < 4) {
            continue;
        }
        let curve = IntersectionCurve::new(a.clone(), b.clone(), points, closed)
            .map_err(|_| IntersectError::Singular)?;
        curves.push(Curve::Intersection(curve));
    }
    Ok(curves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cone, Cylinder, Plane, Sphere, Torus};
    use std::f64::consts::{FRAC_PI_4, PI, TAU};

    const TOL: f64 = 1e-8;
    const WIDE: [Interval; 2] = [Interval::new(-10.0, 10.0), Interval::new(-10.0, 10.0)];

    fn curves(a: &Surface, b: &Surface, window: [Interval; 2]) -> Vec<Curve> {
        match intersect_surfaces(a, b, window, TOL).unwrap() {
            SurfaceMeeting::Curves(curves) => curves,
            other => panic!("expected curves, found {other:?}"),
        }
    }

    /// Every curve lies on both surfaces all along a span of its parameter.
    fn assert_on_both(found: &[Curve], a: &Surface, b: &Surface) {
        for curve in found {
            let range = curve.range().interval;
            let span = Interval::new(range.low.max(-3.0), range.high.min(3.0));
            for i in 0..=50 {
                let p = curve.point(span.at(i as f64 / 50.0));
                assert!(a.signed_distance(p).abs() < 1e-12, "{curve:?}");
                assert!(b.signed_distance(p).abs() < 1e-12, "{curve:?}");
            }
        }
    }

    #[test]
    fn a_line_meets_planes_spheres_and_cylinders_exactly() {
        let line: Curve = Line::new(Vec3::new(-5.0, 0.3, 0.2), Vec3::X)
            .unwrap()
            .into();
        let span = Interval::new(0.0, 10.0);
        let plane: Surface = Plane::new(Vec3::X, Vec3::X, Vec3::Y).unwrap().into();
        let hit = intersect_curve_surface(&line, span, &plane, TOL);
        assert_eq!(hit.parameters, vec![6.0]);
        let sphere: Surface = Sphere::new(Vec3::ZERO, 1.0, Vec3::Z, Vec3::X)
            .unwrap()
            .into();
        let hit = intersect_curve_surface(&line, span, &sphere, TOL);
        let half = (1.0_f64 - 0.09 - 0.04).sqrt();
        assert!((hit.parameters[0] - (5.0 - half)).abs() < 1e-14);
        assert!((hit.parameters[1] - (5.0 + half)).abs() < 1e-14);
        let cylinder: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X)
            .unwrap()
            .into();
        let hit = intersect_curve_surface(&line, span, &cylinder, TOL);
        let half = (1.0_f64 - 0.09).sqrt();
        assert!((hit.parameters[0] - (5.0 - half)).abs() < 1e-14 && hit.parameters.len() == 2);
        // Touching counts once; lying on the surface is said so.
        let grazing: Curve = Line::new(Vec3::new(-5.0, 1.0, 0.0), Vec3::X)
            .unwrap()
            .into();
        assert_eq!(
            intersect_curve_surface(&grazing, span, &sphere, TOL).parameters,
            vec![5.0]
        );
        let ruling: Curve = Line::new(Vec3::X, Vec3::Z).unwrap().into();
        assert!(intersect_curve_surface(&ruling, span, &cylinder, TOL).lies_on);
        let inlaid: Curve = Line::new(Vec3::X, Vec3::Z).unwrap().into();
        assert!(intersect_curve_surface(&inlaid, span, &plane, TOL).lies_on);
    }

    #[test]
    fn curved_edges_meet_surfaces_at_every_crossing_and_touch() {
        let circle: Curve = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0)
            .unwrap()
            .into();
        let turn = Interval::new(0.0, TAU);
        let plane: Surface = Plane::new(Vec3::X * 0.5, Vec3::X, Vec3::Y).unwrap().into();
        let hit = intersect_curve_surface(&circle, turn, &plane, TOL);
        assert_eq!(hit.parameters.len(), 2);
        assert!((hit.parameters[0] - PI / 3.0).abs() < 1e-14);
        assert!((hit.parameters[1] - 5.0 * PI / 3.0).abs() < 1e-14);
        // Two crossings closer together than the sampling step.
        let near: Surface = Plane::new(Vec3::X * (1.0 - 1e-5), Vec3::X, Vec3::Y)
            .unwrap()
            .into();
        let hit = intersect_curve_surface(&circle, Interval::new(-1.0, 1.0), &near, TOL);
        assert_eq!(hit.parameters.len(), 2);
        assert!((hit.parameters[1] - (1.0_f64 - 1e-5).acos()).abs() < 1e-11);
        // A touch.
        let tangent: Surface = Plane::new(Vec3::X, Vec3::X, Vec3::Y).unwrap().into();
        let hit = intersect_curve_surface(&circle, Interval::new(-1.0, 1.0), &tangent, TOL);
        assert_eq!(hit.parameters.len(), 1);
        assert!(hit.parameters[0].abs() < 1e-3);
        // A torus against a line needs the general search: four crossings.
        let torus: Surface = Torus::new(Vec3::ZERO, Vec3::Z, 2.0, 0.5, Vec3::X)
            .unwrap()
            .into();
        let line: Curve = Line::new(Vec3::new(-5.0, 0.1, 0.1), Vec3::X)
            .unwrap()
            .into();
        let hit = intersect_curve_surface(&line, Interval::new(0.0, 10.0), &torus, TOL);
        assert_eq!(hit.parameters.len(), 4);
        for t in hit.parameters {
            assert!(torus.signed_distance(line.point(t)).abs() < 1e-13);
        }
    }

    #[test]
    fn planes_meet_in_a_line_or_coincide() {
        let floor: Surface = Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into();
        let wall: Surface = Plane::new(Vec3::X * 2.0, Vec3::X, Vec3::Y).unwrap().into();
        let found = curves(&floor, &wall, WIDE);
        assert_eq!(found.len(), 1);
        assert_on_both(&found, &floor, &wall);
        let lid: Surface = Plane::new(Vec3::Z, Vec3::Z, Vec3::X).unwrap().into();
        assert!(curves(&floor, &lid, WIDE).is_empty());
        let under: Surface = Plane::new(Vec3::Y, -Vec3::Z, Vec3::X).unwrap().into();
        assert_eq!(
            intersect_surfaces(&floor, &under, WIDE, TOL).unwrap(),
            SurfaceMeeting::Coincident { same_normal: false }
        );
    }

    #[test]
    fn a_plane_cuts_a_cylinder_in_a_circle_rulings_or_an_ellipse() {
        let cylinder: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X)
            .unwrap()
            .into();
        let across: Surface = Plane::new(Vec3::Z * 0.5, Vec3::Z, Vec3::X).unwrap().into();
        let found = curves(&across, &cylinder, WIDE);
        assert!(matches!(found[..], [Curve::Circle(_)]));
        assert_on_both(&found, &across, &cylinder);
        let along: Surface = Plane::new(Vec3::X * 0.6, Vec3::X, Vec3::Y).unwrap().into();
        let found = curves(&cylinder, &along, WIDE);
        assert!(matches!(found[..], [Curve::Line(_), Curve::Line(_)]));
        assert_on_both(&found, &along, &cylinder);
        let slanted: Surface = Plane::new(
            Vec3::ZERO,
            Vec3::new(0.0, FRAC_PI_4.sin(), FRAC_PI_4.cos()),
            Vec3::X,
        )
        .unwrap()
        .into();
        let found = curves(&slanted, &cylinder, WIDE);
        assert!(matches!(found[..], [Curve::Ellipse(_)]));
        assert_on_both(&found, &slanted, &cylinder);
        let clear: Surface = Plane::new(Vec3::X * 2.0, Vec3::X, Vec3::Y).unwrap().into();
        assert!(curves(&cylinder, &clear, WIDE).is_empty());
    }

    #[test]
    fn surfaces_on_one_axis_meet_in_circles() {
        let (z, x) = (Vec3::Z, Vec3::X);
        let sphere: Surface = Sphere::new(Vec3::ZERO, 1.0, z, x).unwrap().into();
        let other: Surface = Sphere::new(Vec3::new(0.8, 0.3, 0.2), 0.7, z, x)
            .unwrap()
            .into();
        let found = curves(&sphere, &other, WIDE);
        assert_eq!(found.len(), 1);
        assert_on_both(&found, &sphere, &other);
        let cylinder: Surface = Cylinder::new(Vec3::Z * 5.0, -z, 0.6, x).unwrap().into();
        let found = curves(&sphere, &cylinder, WIDE);
        assert_eq!(found.len(), 2);
        assert_on_both(&found, &sphere, &cylinder);
        let cone: Surface = Cone::new(Vec3::ZERO, z, 0.5, 0.4, x).unwrap().into();
        let found = curves(&cone, &sphere, WIDE);
        assert_eq!(found.len(), 2);
        assert_on_both(&found, &cone, &sphere);
        let torus: Surface = Torus::new(Vec3::ZERO, z, 1.0, 0.3, x).unwrap().into();
        let plane: Surface = Plane::new(Vec3::Z * 0.1, z, x).unwrap().into();
        let found = curves(&torus, &plane, WIDE);
        assert_eq!(found.len(), 2);
        assert_on_both(&found, &torus, &plane);
        let found = curves(&torus, &cone, WIDE);
        assert_on_both(&found, &torus, &cone);
        assert_eq!(
            intersect_surfaces(&cylinder, &cylinder.clone(), WIDE, TOL).unwrap(),
            SurfaceMeeting::Coincident { same_normal: true }
        );
        // An off-axis sphere touches nothing in closed form here.
        let far: Surface = Sphere::new(Vec3::X * 5.0, 1.0, z, x).unwrap().into();
        assert!(curves(&sphere, &far, WIDE).is_empty());
    }

    #[test]
    fn parallel_cylinders_meet_in_rulings() {
        let a: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X)
            .unwrap()
            .into();
        let b: Surface = Cylinder::new(Vec3::X * 1.2, -Vec3::Z, 0.5, Vec3::X)
            .unwrap()
            .into();
        let found = curves(&a, &b, WIDE);
        assert!(matches!(found[..], [Curve::Line(_), Curve::Line(_)]));
        assert_on_both(&found, &a, &b);
    }

    #[test]
    fn crossing_cylinders_are_contoured() {
        let upright: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X)
            .unwrap()
            .into();
        let across: Surface = Cylinder::new(Vec3::ZERO, Vec3::X, 0.5, Vec3::Y)
            .unwrap()
            .into();
        // All the way round the upright cylinder: two closed saddles.
        let window = [Interval::new(0.0, TAU), Interval::new(-1.0, 1.0)];
        let found = curves(&upright, &across, window);
        assert_eq!(found.len(), 2);
        for curve in &found {
            let Curve::Intersection(curve) = curve else {
                panic!("expected an intersection curve");
            };
            assert!(curve.is_closed());
            let domain = curve.domain();
            for i in 0..200 {
                let p = curve.point(domain.at(i as f64 / 200.0));
                assert!(upright.signed_distance(p).abs() < 1e-13);
                assert!(across.signed_distance(p).abs() < 1e-13);
            }
        }
        // Through a window on the small cylinder the curves are open and
        // end on the window's edge.
        let window = [Interval::new(0.2, 1.2), Interval::new(-2.0, 2.0)];
        let found = curves(&across, &upright, window);
        assert_eq!(found.len(), 2);
        for curve in &found {
            let Curve::Intersection(curve) = curve else {
                panic!("expected an intersection curve");
            };
            assert!(!curve.is_closed());
            let (u, _) = across.parameters_of(curve.chart()[0].point);
            assert!((u - 0.2).abs() < 1e-12 || (u - 1.2).abs() < 1e-12);
        }
        // Equal cylinders cross themselves where the saddles meet.
        let twin: Surface = Cylinder::new(Vec3::ZERO, Vec3::X, 1.0, Vec3::Y)
            .unwrap()
            .into();
        let window = [Interval::new(0.0, TAU), Interval::new(-2.0, 2.0)];
        assert_eq!(
            intersect_surfaces(&upright, &twin, window, TOL),
            Err(IntersectError::Singular)
        );
    }
}
