//! Where a curve meets a surface, and where two surfaces meet.
//!
//! Pairs of planes, cylinders, cones, spheres and tori that share an axis
//! of revolution, and a plane or a parallel cylinder against a cylinder,
//! meet in lines, circles and ellipses that are found in closed form. Axial
//! sections of a ring torus have explicit charts. For general pairs,
//! points of the intersection are found by sampling
//! the signed distance from the second surface over a window of the first
//! surface's parameters, each curve is marched from one of its points, and
//! the points are handed to an [`IntersectionCurve`], which is exact
//! wherever it is evaluated.

use crate::implicit::solve3;
use crate::touch::{settle, Contact, Touch, SINGULAR};
use crate::{
    bspline, Circle, Curve, Ellipse, IntersectionCurve, Line, NurbsSurface, Plane, Surface,
};
use openkernel_math::{Aabb, Interval, Point3, Vec3};
use std::fmt;
mod separate;
mod translated;
pub use translated::projected_spline_contacts;

/// Sines of angles below this are zero: directions are parallel.
const PARALLEL: f64 = 1e-10;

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
    if let Surface::Plane(plane) = surface {
        if let Some(found) = conic_plane(curve, span, plane, tolerance) {
            return found;
        }
    }
    if let Surface::Cylinder(c) = surface {
        if let Some(found) = transverse_circle(curve, span, c, tolerance) {
            return found;
        }
        if let Some(found) = axial_conic(curve, span, c, tolerance) {
            return found;
        }
    }
    if let Surface::Nurbs(spline) = surface {
        if clear_of_net(curve, span, spline, tolerance) {
            return CurveMeeting {
                parameters: Vec::new(),
                lies_on: false,
            };
        }
    }
    // On a torus, distance to a tangent coaxial cylinder has a double
    // zero. The two surfaces meet precisely in the equatorial plane.
    // Use its signed height to avoid splitting a tangent endpoint into
    // two distinct vertices through roundoff in the radial distance.
    if let (Curve::Intersection(branch), Surface::Cylinder(c)) = (curve, surface) {
        for support in branch.surfaces() {
            let Surface::Torus(ring) = support else {
                continue;
            };
            let eps = (32. * f64::EPSILON * ring.major_radius).min(tolerance);
            if ring.major_radius > ring.minor_radius
                && ring.axis.cross(c.axis).norm() <= 8. * f64::EPSILON
                && (ring.centre - c.point).cross(c.axis).norm() <= eps
                && ((ring.major_radius - c.radius).abs() - ring.minor_radius).abs() <= eps
            {
                let height = |t| (curve.point(t) - ring.centre).dot(ring.axis);
                let reach = |a, b| 2. * curve.point(a).distance(curve.point(b));
                let mut hit = roots(&height, &reach, span, 64, tolerance);
                // Only one of the two equatorial circles is on this cylinder.
                hit.parameters
                    .retain(|&t| surface.signed_distance(curve.point(t)).abs() <= tolerance);
                hit.lies_on &= surface.signed_distance(curve.point(span.low)).abs() <= tolerance;
                return hit;
            }
        }
    }
    let f = |t: f64| surface.signed_distance(curve.point(t));
    // The distance to a surface changes by no more than the way gone, and
    // between two samples the curve goes little further than the chord.
    let reach = |a: f64, b: f64| 2.0 * curve.point(a).distance(curve.point(b));
    let Some(spline) = curve.spline() else {
        let mut found = roots(&f, &reach, span, 64, tolerance);
        touches_at_rims(curve, span, surface, tolerance, &mut found.parameters);
        (found.parameters).dedup_by(|b, a| (*b - *a).abs() <= 1e-12 * (1.0 + a.abs()));
        return found;
    };
    // A B-curve is searched one knot span at a time, however short: the
    // curve itself, or the 2D curve of a curve drawn in a surface.
    let mut breaks = vec![span.low];
    breaks.extend(curve.breaks_within(span.low, span.high));
    breaks.push(span.high);
    let samples = 4 * (spline.degree() + 1);
    let mut parameters = Vec::new();
    let mut lies_on = true;
    for pair in breaks.windows(2) {
        let piece = roots(
            &f,
            &reach,
            Interval::new(pair[0], pair[1]),
            samples,
            tolerance,
        );
        lies_on &= piece.lies_on;
        parameters.extend(piece.parameters);
    }
    if lies_on {
        parameters.clear();
    }
    touches_at_rims(curve, span, surface, tolerance, &mut parameters);
    parameters.dedup_by(|b, a| (*b - *a).abs() <= 1e-12 * (1.0 + a.abs()));
    CurveMeeting {
        parameters,
        lies_on,
    }
}

/// Puts each place where a curve touches a spline surface at the
/// surface's edge, if the edge is where it touches.
///
/// From the distance alone a touch is found no nearer than the stretch of
/// the curve that is in the surface as nearly as is known, and that
/// stretch is as long as the square root of what rounding leaves of a
/// zero. Where an edge of the surface crosses the curve within the stretch
/// the surface stops, and the touch is there: the nearest approach of the
/// curve to the edge, which is a crossing of two curves and is found to
/// rounding. The edge of a blend's face lies in the face it runs into, and
/// every edge of that face which crosses it touches the blend's face so.
fn touches_at_rims(
    curve: &Curve,
    span: Interval,
    surface: &Surface,
    tolerance: f64,
    parameters: &mut [f64],
) {
    /// Sines of the angle between curve and surface below this are those
    /// of a curve that touches.
    const GRAZING: f64 = 1e-6;
    let Surface::Nurbs(spline) = surface else {
        return;
    };
    let known = 0.01 * tolerance;
    let on = |x: f64| surface.signed_distance(curve.point(x)).abs() <= known;
    let (periodic, closed) = (spline.is_periodic(), spline.is_closed());
    let mut rims: Option<Vec<(Curve, Interval)>> = None;
    for t in parameters.iter_mut() {
        let here = curve.derivs(*t);
        let (Some(along), Some(normal)) = (here.d1.normalized(), surface.normal_near(here.point))
        else {
            continue;
        };
        if normal.dot(along).abs() > GRAZING {
            continue;
        }
        let rims = rims.get_or_insert_with(|| {
            let (u, v) = (spline.u_domain(), spline.v_domain());
            [
                (true, v.low),
                (true, v.high),
                (false, u.low),
                (false, u.high),
            ]
            .into_iter()
            .filter(|&(along_u, _)| {
                // An edge along `u` is an end of `v`, where the
                // surface stops only if it does not come round.
                if along_u {
                    !(periodic.1 || closed.1)
                } else {
                    !(periodic.0 || closed.0)
                }
            })
            .filter_map(|(along_u, at)| {
                let rim = spline.iso_curve(along_u, at).ok()?;
                let domain = rim.domain();
                Some((Curve::Nurbs(rim), domain))
            })
            .collect()
        });
        let mut best: Option<f64> = None;
        for (rim, domain) in rims.iter() {
            let (mut x, mut s) = (*t, rim.parameter_of(here.point));
            s = s.clamp(domain.low, domain.high);
            let mut crosses = false;
            for _ in 0..20 {
                // The step that brings the two nearest each other, with
                // each taken as straight.
                let (c, r) = (curve.derivs(x), rim.derivs(s));
                let apart = c.point - r.point;
                let (a, b, d) = (c.d1.dot(c.d1), -c.d1.dot(r.d1), r.d1.dot(r.d1));
                let det = a * d - b * b;
                if det.is_nan() || det <= 1e-12 * a * d {
                    // They run the same way, and cross nowhere.
                    crosses = false;
                    break;
                }
                let (g, h) = (apart.dot(c.d1), -apart.dot(r.d1));
                let to = (
                    (x + (b * h - d * g) / det).clamp(span.low, span.high),
                    (s + (b * g - a * h) / det).clamp(domain.low, domain.high),
                );
                let moved = (to.0 - x).abs() * a.sqrt() + (to.1 - s).abs() * d.sqrt();
                (x, s) = to;
                if moved <= 4.0 * f64::EPSILON * (1.0 + c.point.norm()) {
                    crosses = true;
                    break;
                }
            }
            let there = crosses
                && curve.point(x).distance(rim.point(s)) <= known
                && (0..=4).all(|i| on(*t + (x - *t) * i as f64 / 4.0));
            if there && best.map_or(true, |held| (x - *t).abs() < (held - *t).abs()) {
                best = Some(x);
            }
        }
        if let Some(x) = best {
            *t = x;
        }
    }
    parameters.sort_by(f64::total_cmp);
}

impl Curve {
    /// A box that holds the curve over `span`, for the kinds of curve that
    /// have one at no cost: a bounded line by its ends, a circle or an
    /// ellipse by its whole round, and a B-curve by its control points.
    pub fn box_over(&self, span: Interval) -> Option<Aabb> {
        let about = |centre: Point3, reach: [f64; 3]| {
            let reach = Vec3::new(reach[0], reach[1], reach[2]);
            Aabb {
                min: centre - reach,
                max: centre + reach,
            }
        };
        let parts = |v: Vec3| [v.x, v.y, v.z];
        match self {
            Curve::Line(_) if span.length().is_finite() => {
                Aabb::from_points([self.point(span.low), self.point(span.high)])
            }
            Curve::Circle(circle) => {
                // Along an axis a circle reaches its radius times the sine
                // of the angle between the axis and its normal.
                let normal = parts(circle.normal);
                let reach = normal.map(|n| circle.radius * (1.0 - n * n).max(0.0).sqrt());
                Some(about(circle.centre, reach))
            }
            Curve::Ellipse(ellipse) => {
                let (x, y) = (ellipse.x_axis, ellipse.normal.cross(ellipse.x_axis));
                let (x, y) = (
                    parts(x * ellipse.major_radius),
                    parts(y * ellipse.minor_radius),
                );
                Some(about(ellipse.centre, [0, 1, 2].map(|k| x[k].hypot(y[k]))))
            }
            Curve::Nurbs(spline) => Aabb::from_points(spline.points().iter().copied()),
            Curve::Trimmed(trimmed) => trimmed.basis().box_over(span),
            _ => None,
        }
    }
}

/// Whether the boxes of a curve and of the control points of a spline
/// surface show that the two are further apart than `tolerance`. A
/// spline surface is within the box of its control points.
fn clear_of_net(curve: &Curve, span: Interval, surface: &NurbsSurface, tolerance: f64) -> bool {
    let (Some(held), Some(net)) = (
        curve.box_over(span),
        Aabb::from_points(surface.points().iter().copied()),
    ) else {
        return false;
    };
    let apart = |low: f64, high: f64| low - high > tolerance;
    apart(held.min.x, net.max.x)
        || apart(net.min.x, held.max.x)
        || apart(held.min.y, net.max.y)
        || apart(net.min.y, held.max.y)
        || apart(held.min.z, net.max.z)
        || apart(net.min.z, held.max.z)
}

/// Lines against planes, spheres and cylinders in closed form, and against
/// spline surfaces from their kept samples.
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
        Surface::Cone(cone) => Some(line_cone(line, cone, span, tolerance)),
        Surface::Torus(t)
            if d.cross(t.axis).norm() <= 8. * f64::EPSILON && t.major_radius > t.minor_radius =>
        {
            // The line stays in one meridian. Use the tube circle so
            // a double root lands at the equator even when the signed
            // distance rounds to zero across a short interval.
            let delta = p - t.centre;
            let radial = delta - t.axis * delta.dot(t.axis);
            let unit = radial.normalized().unwrap_or(t.x_axis);
            Some(round(delta - unit * t.major_radius, d, t.minor_radius))
        }
        Surface::Torus(t) if t.major_radius > t.minor_radius => {
            Some(line_ring(line, t, span, tolerance))
        }
        Surface::Nurbs(spline) => {
            let parameters = spline.line_meetings(p, d, span, tolerance)?;
            Some(CurveMeeting {
                parameters,
                lies_on: false,
            })
        }
        _ => None,
    }
}

/// A plane parallel to the cylinder axis cuts the cylinder in two
/// generators. Intersect a conic in that plane with each generator
/// analytically. Distance sampling can split a tangency into two roots
/// separated by the square root of a rounding error.
fn axial_conic(
    curve: &Curve,
    span: Interval,
    c: &crate::Cylinder,
    tolerance: f64,
) -> Option<CurveMeeting> {
    let (centre, normal, size) = match curve {
        Curve::Circle(a) => (a.centre, a.normal, a.radius),
        Curve::Ellipse(a) => (a.centre, a.normal, a.major_radius),
        _ => return None,
    };
    let tilt = normal.dot(c.axis).abs();
    if tilt > 8. * f64::EPSILON || tilt * size > tolerance {
        return None;
    }
    let across = normal.cross(c.axis).normalized()?;
    let offset = c.point - centre;
    let distance = offset.dot(normal).abs();
    // Leave near-tangent cutting planes to the general solver.
    if c.radius - distance <= tolerance {
        return None;
    }
    let reach = ((c.radius - distance) * (c.radius + distance)).sqrt();
    let mut parameters = Vec::new();
    for h in [offset.dot(across) - reach, offset.dot(across) + reach] {
        let plane = Plane::new(centre + across * h, across, c.axis).ok()?;
        parameters.extend(conic_plane(curve, span, &plane, tolerance)?.parameters);
    }
    parameters.sort_by(f64::total_cmp);
    Some(CurveMeeting {
        parameters,
        lies_on: false,
    })
}

/// A circle perpendicular to a cylinder axis meets its circular section on
/// their radical axis. Reuse the analytic circle/plane solver, including its
/// roundoff bound at tangency, instead of finding zeros of a double root.
fn transverse_circle(
    curve: &Curve,
    span: Interval,
    cylinder: &crate::Cylinder,
    tolerance: f64,
) -> Option<CurveMeeting> {
    let Curve::Circle(circle) = curve else {
        return None;
    };
    let tilt = circle.normal.cross(cylinder.axis).norm();
    if tilt > 8. * f64::EPSILON || tilt * circle.radius > tolerance {
        return None;
    }
    let delta = cylinder.point - circle.centre;
    let radial = delta - cylinder.axis * delta.dot(cylinder.axis);
    let distance = radial.norm();
    if distance <= tolerance {
        return None;
    }
    let normal = radial / distance;
    // Circles that touch are told by how far apart their centres are, which
    // is known to its rounding. The radical axis of a small circle and a
    // large one is found from the small one's centre as the difference of
    // two lengths the size of the large one, and what that loses can put
    // the axis clear of a circle it touches, or across it; the general
    // solver then finds a crossing in the noise, a little way from the
    // touch. The small circle touches from outside, or from within, or
    // has the large one within it.
    let (r, s) = (circle.radius, cylinder.radius);
    let slack = (32. * f64::EPSILON * (distance + r + s)).min(tolerance);
    let towards = if (distance - (r + s)).abs() <= slack {
        Some(1.)
    } else if (distance - (r - s).abs()).abs() <= slack {
        Some(if r > s { 1. } else { -1. })
    } else {
        None
    };
    if let Some(sign) = towards {
        let touch = Plane::new(
            circle.centre + normal * (sign * r),
            normal * sign,
            cylinder.axis,
        )
        .ok()?;
        return conic_plane(curve, span, &touch, tolerance);
    }
    // Factor the difference of squares before subtracting nearby radii.
    let offset = 0.5
        * (distance
            + (circle.radius - cylinder.radius) * (circle.radius + cylinder.radius) / distance);
    let plane = Plane::new(circle.centre + normal * offset, normal, cylinder.axis).ok()?;
    conic_plane(curve, span, &plane, tolerance)
}

/// The plane equation on an elliptical or circular edge is
/// a cos(t) + b sin(t) = h. At tangency, use the extremum itself:
/// evaluating signed distances near it can create a spurious short edge.
fn conic_plane(
    curve: &Curve,
    span: Interval,
    plane: &Plane,
    tolerance: f64,
) -> Option<CurveMeeting> {
    use std::f64::consts::TAU;
    let (centre, x, y) = match curve {
        Curve::Circle(c) => (c.centre, c.x_axis * c.radius, c.y_axis() * c.radius),
        Curve::Ellipse(e) => (
            e.centre,
            e.x_axis * e.major_radius,
            e.y_axis() * e.minor_radius,
        ),
        _ => return None,
    };
    let n = plane.normal;
    let (a, b, h) = (n.dot(x), n.dot(y), n.dot(plane.point - centre));
    let amplitude = a.hypot(b);
    // Leave nearly coplanar spans and multi-turn queries to the
    // general solver, which checks coincidence over the requested span.
    if amplitude <= tolerance || !(0.0..=TAU).contains(&span.length()) {
        return None;
    }
    let mut parameters = Vec::new();
    let slack = 32. * f64::EPSILON * (1. + span.low.abs().max(span.high.abs()));
    let phase = b.atan2(a);
    let mut add = |angle: f64| {
        let turn = ((span.low - angle) / TAU).round();
        for t in [angle + turn * TAU, angle + (turn + 1.) * TAU] {
            if t >= span.low - slack && t <= span.high + slack {
                parameters.push(span.clamp(t));
            }
        }
    };
    // The height is a difference of two places, each known no better than
    // its own rounding however close together they are: a circle a
    // thousandth across, thirty from the origin, is not placed to a part
    // in 10^16 of its size.
    let (p, c) = (plane.point, centre);
    let scale = n.x.abs() * (p.x.abs() + c.x.abs())
        + n.y.abs() * (p.y.abs() + c.y.abs())
        + n.z.abs() * (p.z.abs() + c.z.abs())
        + amplitude;
    let error = (32. * f64::EPSILON * scale).min(tolerance);
    if (h.abs() - amplitude).abs() <= error {
        add(if h < 0. { phase + 0.5 * TAU } else { phase });
    } else if h.abs() < amplitude {
        let delta = (h / amplitude).acos();
        add(phase - delta);
        add(phase + delta);
    } else if h.abs() - amplitude <= tolerance {
        return None;
    }
    parameters.sort_by(f64::total_cmp);
    parameters.dedup_by(|b, a| (*b - *a).abs() <= slack);
    Some(CurveMeeting {
        parameters,
        lies_on: false,
    })
}

/// Distance to the cone is convex along the line. At t = middle + x,
/// where middle is closest to the axis, it has the form
/// cos(angle) * hypot(impact, speed*x) - slope*x + constant.
/// Splitting at its minimum keeps both crossings even on a short chord.
/// Squaring the equation would also admit the opposite half of the cone.
fn line_cone(line: &Line, cone: &crate::Cone, span: Interval, tolerance: f64) -> CurveMeeting {
    let q = line.point - cone.point;
    let z = q.dot(cone.axis);
    let dz = line.direction.dot(cone.axis);
    let r = q - cone.axis * z;
    let dr = line.direction - cone.axis * dz;
    let speed = dr.norm();
    let rise = speed * cone.cos_half_angle;
    let slope = dz * cone.sin_half_angle;
    let gap = (rise - slope.abs()).abs();
    let parallel = gap <= 8. * f64::EPSILON * rise.max(slope.abs());
    let distance = |t: f64| {
        ((r + dr * t).norm() - cone.radius) * cone.cos_half_angle
            - (z + dz * t) * cone.sin_half_angle
    };
    // Rays (for instance from a chamfer) need finite bracket ends.
    // At a root, the reverse triangle inequality bounds
    // |rise - |slope|| |t| by the sum of the two initial offsets.
    let span = if span.low.is_finite() && span.high.is_finite() {
        span
    } else {
        let c = cone.cos_half_angle;
        let h = cone.radius * c + z * cone.sin_half_angle;
        let bound = if !parallel {
            (r.norm() * c + h.abs() + tolerance) / gap
        } else {
            // Parallel to a generator, the squared equation is linear.
            // Include the apex station even when the line is a ruling.
            let b = 2. * (c * c * r.dot(dr) - h * slope);
            let root = if b == 0. {
                0.
            } else {
                (h * h - c * c * r.norm_squared()) / b
            };
            root.abs().max((h / slope).abs())
        };
        // Keep the finite endpoint even for rays starting past the bound.
        let limit = 2. * bound.max(span.low).max(-span.high) + 1.;
        Interval::new(span.low.max(-limit), span.high.min(limit))
    };
    let (lo, hi) = (span.low, span.high);
    let end = if slope > 0. { hi } else { lo };
    let minimum = if speed == 0. {
        end
    } else {
        let middle = -r.dot(dr) / speed.powi(2);
        let impact = (r + dr * middle).norm();
        if parallel && impact <= tolerance && distance(middle).abs() <= tolerance {
            // A generator can share a ray with the cone. Its apex is the
            // split point when the requested span straddles both halves.
            span.clamp(middle)
        } else if rise > slope.abs() {
            let denom = ((rise - slope) * (rise + slope)).sqrt();
            span.clamp(middle + impact * slope / (speed * denom))
        } else {
            end
        }
    };
    let (a, b, m) = (distance(lo), distance(hi), distance(minimum));
    let lies_on = a.abs().max(b.abs()).max(m.abs()) <= tolerance;
    let mut parameters = Vec::new();
    if !lies_on {
        let roundoff = 16. * f64::EPSILON * (q.norm() + cone.radius + minimum.abs());
        if m < -roundoff {
            for (t, f) in [(lo, a), (hi, b)] {
                if f > 0. {
                    parameters.push(bracketed(&distance, t, minimum, f, m));
                } else if f.abs() <= tolerance && t != minimum {
                    parameters.push(t);
                }
            }
        } else if m <= tolerance {
            parameters.push(minimum);
        }
    }
    parameters.dedup_by(|b, a| *b - *a <= tolerance);
    CurveMeeting {
        parameters,
        lies_on,
    }
}

/// Isolate the roots of a line through a ring torus. Measure distance x
/// along the line from its closest point q to the torus centre, so that
/// the squared radius is q² + x². In coordinates relative to that centre,
/// the implicit equation is
/// (q² + x² - R² - r²)² + 4 R² ((q_z + x d_z)² - r²) = 0.
/// Its derivative divided by four is a depressed cubic. Partition that
/// cubic at its extrema, then the quartic at its stationary points.
/// On a ring torus the signed tube distance has the same sign as the
/// quartic and avoids subtracting nearly equal fourth powers.
fn line_ring(line: &Line, torus: &crate::Torus, span: Interval, tolerance: f64) -> CurveMeeting {
    let (big, small) = (torus.major_radius, torus.minor_radius);
    let speed = line.direction.norm();
    let d = line.direction / speed;
    let offset = line.point - torus.centre;
    let middle = -offset.dot(d);
    let q = offset + d * middle;
    let (z, slope) = (q.dot(torus.axis), d.dot(torus.axis));
    let reach = big + small;
    let mut parameters = Vec::new();
    if q.norm() > reach + tolerance
        || middle + reach + tolerance < span.low * speed
        || middle - reach - tolerance > span.high * speed
    {
        return CurveMeeting {
            parameters,
            lies_on: false,
        };
    }
    // In a plane tangent to the top or bottom of the tube, the
    // section is a single circle. At its tangent the quartic has a
    // quadruple root. Roundoff in the cubic coefficient can separate
    // its extrema by sqrt(epsilon) and create several false vertices.
    let roundoff = 32. * f64::EPSILON * reach;
    let exact = roundoff.min(tolerance);
    if slope.abs() * reach <= exact && (z.abs() - small).abs() <= exact {
        let impact = (q - torus.axis * z).norm();
        if (impact - big).abs() <= exact {
            let t = middle / speed;
            if span.low <= t && t <= span.high {
                parameters.push(t);
            }
            return CurveMeeting {
                parameters,
                lies_on: false,
            };
        }
    }
    let a = q.norm_squared() - big * big - small * small + 2. * big * big * slope * slope;
    let b = 2. * big * big * z * slope;
    let derivative = |x: f64| (x * x + a) * x + b;
    let distance = |x: f64| {
        let p = q + d * x;
        let height = p.dot(torus.axis);
        ((p - torus.axis * height).norm() - big).hypot(height) - small
    };
    // Use a strict enclosure so the ends are outside even for a line
    // through the equator. Clip to the requested span after isolation.
    let bound = 2. * reach;
    let turn = (-a / 3.).max(0.).sqrt();
    let mut cuts = vec![-bound];
    for [l, h] in [[-bound, -turn], [-turn, turn], [turn, bound]] {
        let (fl, fh) = (derivative(l), derivative(h));
        if fl == 0. || fl.is_sign_positive() != fh.is_sign_positive() {
            let root = bracketed(&derivative, l, h, fl, fh);
            if root > *cuts.last().unwrap() {
                cuts.push(root);
            }
        }
    }
    cuts.push(bound);
    let values: Vec<_> = cuts.iter().map(|&x| distance(x)).collect();
    let mut add = |x: f64| {
        let t = (middle + x) / speed;
        if span.low <= t && t <= span.high {
            parameters.push(t);
        }
    };
    for i in 1..cuts.len() {
        let (f, g) = (values[i - 1], values[i]);
        let crosses = |x: f64, y: f64| {
            x.abs() > roundoff && y.abs() > roundoff && x.is_sign_positive() != y.is_sign_positive()
        };
        if crosses(f, g) {
            add(bracketed(&distance, cuts[i - 1], cuts[i], f, g));
        } else if i + 1 < cuts.len()
            && g.abs() <= tolerance.max(roundoff)
            && !crosses(g, values[i + 1])
        {
            add(cuts[i]);
        }
    }
    parameters.dedup_by(|b, a| (*b - *a) * speed <= tolerance);
    CurveMeeting {
        parameters,
        lies_on: false,
    }
}

/// The zeros of `f` over `span`, from `samples` equal steps: crossings by
/// bracketing, and touches by following each dip towards zero. `reach`
/// bounds how much `f` can change between two parameters, so a dip that
/// cannot get to zero is not followed.
fn roots(
    f: &dyn Fn(f64) -> f64,
    reach: &dyn Fn(f64, f64) -> f64,
    span: Interval,
    samples: usize,
    tolerance: f64,
) -> CurveMeeting {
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
            let dips = a.abs() <= values[i - 1].abs() && a.abs() <= b.abs();
            if dips && a.abs() <= tolerance + reach(at(i - 1), at(i)).max(reach(at(i), at(i + 1))) {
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
    // At an end of the span there is no sample beyond it to show a dip,
    // and a curve that starts close to the surface, as a ray from a point
    // of it does, may cross twice before the next sample.
    for (end, next) in [(0, 1), (samples, samples - 1)] {
        let (a, b) = (values[end], values[next]);
        let near = a.abs() <= tolerance + reach(at(end), at(next));
        if samples < 2 || a == 0.0 || a * b <= 0.0 || a.abs() > b.abs() || !near {
            continue;
        }
        let sign = a.signum();
        let (low, high) = (at(end).min(at(next)), at(end).max(at(next)));
        let (t, least) = lowest(&|t| sign * f(t), low, high);
        if least < -tolerance {
            parameters.push(bracketed(f, at(end), t, a, sign * least));
            parameters.push(bracketed(f, t, at(next), sign * least, b));
        } else if least <= tolerance && least < a.abs() - tolerance {
            // A touch somewhere short of the end.
            parameters.push(t);
        }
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
    if fa == 0.0 {
        return a;
    }
    if fb == 0.0 {
        return b;
    }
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
    if let Some(curves) = translated::intersections(a, b, tolerance) {
        return Ok(SurfaceMeeting::Curves(curves));
    }
    if let (Surface::Nurbs(first), Surface::Nurbs(second)) = (a, b) {
        if separate::separated(first, second, tolerance) {
            return Ok(SurfaceMeeting::Curves(Vec::new()));
        }
    }
    if let (Surface::Plane(plane), Surface::Nurbs(spline))
    | (Surface::Nurbs(spline), Surface::Plane(plane)) = (a, b)
    {
        if let Some(curves) = iso_sections(plane, spline, tolerance) {
            return Ok(SurfaceMeeting::Curves(curves));
        }
    }
    if let Some(curves) = axial_torus_sections(a, b, tolerance) {
        return Ok(SurfaceMeeting::Curves(curves));
    }
    contour(a, b, window).map(SurfaceMeeting::Curves)
}

/// A plane parallel to the axis cuts a ring torus in two ovals or one, and
/// a plane through the axis in two circles.
/// Generate complete charts, independent of where a trimmed face wraps.
/// The chart only selects the branch. Evaluation uses both exact supports.
fn axial_torus_sections(a: &Surface, b: &Surface, tolerance: f64) -> Option<Vec<Curve>> {
    let (p, t) = match (a, b) {
        (Surface::Plane(p), Surface::Torus(t)) | (Surface::Torus(t), Surface::Plane(p)) => (p, t),
        _ => return None,
    };
    let (major, r) = (t.major_radius, t.minor_radius);
    if major <= r || p.normal.dot(t.axis).abs() > 8. * f64::EPSILON {
        return None;
    }
    let offset = (p.point - t.centre).dot(p.normal);
    let d = offset.abs();
    let outer = major + r;
    if d >= outer {
        return Some(Vec::new());
    }
    if d <= tolerance {
        let out = t.axis.cross(p.normal).normalized()?;
        let circle = |way: Vec3| Circle::new(t.centre + way * major, p.normal, way, r);
        return Some(vec![circle(out).ok()?.into(), circle(-out).ok()?.into()]);
    }
    if (d - (major - r)).abs() <= tolerance || outer - d <= tolerance {
        return None;
    }
    let origin = t.centre + p.normal * offset;
    let across = t.axis.cross(p.normal);
    let two = d < major - r;
    let point = |v: f64, side: f64| {
        let (s, c) = v.sin_cos();
        let (y, z) = if two {
            let rho = major + r * c;
            (side * ((rho - d) * (rho + d)).sqrt(), r * s)
        } else {
            // Substitute sin(meridian/2) = sqrt((outer-d)/(2r)) sin v.
            // The signed cosine joins both halves smoothly at y=0.
            let reach = outer - d;
            let rho = outer - reach * s * s;
            (
                c * (reach * (rho + d)).sqrt(),
                s * (reach * (2. * r - reach * s * s)).sqrt(),
            )
        };
        origin + across * y + t.axis * z
    };
    let torus = if matches!(a, Surface::Torus(_)) { a } else { b };
    let tangent = |q| torus.normal_near(q)?.cross(p.normal).normalized();
    let branch = |side| {
        // Subdivide at tight turns near the inner tangency.
        let mut chart = vec![point(0., side)];
        // Dyadic fractions of a turn close without a tiny extra chord.
        let mut v: f64 = 0.;
        while v < 1. {
            let mut end = (v + 1. / 64.).min(1.);
            let start = *chart.last()?;
            loop {
                let next = if end == 1. {
                    chart[0]
                } else {
                    point(end * std::f64::consts::TAU, side)
                };
                let chord = (next - start).normalized()?;
                let first = tangent(start)?.dot(chord);
                let last = tangent(next)?.dot(chord);
                if first.abs() > 0.998 && last * first.signum() > 0.998 {
                    chart.push(next);
                    v = end;
                    break;
                }
                end = (v + end) * 0.5;
                if end - v < 1e-12 {
                    return None;
                }
            }
        }
        IntersectionCurve::new(a.clone(), b.clone(), chart, true)
            .ok()
            .map(Curve::Intersection)
    };
    let mut curves = vec![branch(1.)?];
    if two {
        curves.push(branch(-1.)?);
    }
    Some(curves)
}

/// Where a plane cuts a spline surface along curves of constant `u` or of
/// constant `v`, when the control points show that it does: the curves
/// themselves, exactly, or none when they show that the two keep apart.
/// `None` when the control points show nothing of the kind.
///
/// Each control point has a height above the plane, and the height of the
/// surface is the same spline of those heights, each times its weight,
/// over the spline of the weights. When the weighted heights are a
/// product, one positive factor for each row of the net one way and one
/// factor for each row the other way, the height is such a product too.
/// The positive spline is never zero, so the surface is in the plane just
/// where the other one is zero, which is at fixed values of its own
/// parameter. A plane square to the axis of a spline surface of
/// revolution, a plane through that axis, and a plane across a ruled
/// surface along its rulings' far ends are all of this kind.
///
/// A plane that touches the surface without crossing it is left to the
/// general method, as is one that holds the surface.
fn iso_sections(plane: &Plane, surface: &NurbsSurface, tolerance: f64) -> Option<Vec<Curve>> {
    let (n_u, n_v) = surface.counts();
    let weight = |i: usize, j: usize| surface.weights().map_or(1.0, |w| w[i * n_v + j]);
    let height = |i: usize, j: usize| {
        weight(i, j) * (surface.points()[i * n_v + j] - plane.point).dot(plane.normal)
    };
    let all = || (0..n_u).flat_map(|i| (0..n_v).map(move |j| (i, j)));
    let lightest = all()
        .map(|(i, j)| weight(i, j))
        .fold(f64::INFINITY, f64::min);
    // A height at the surface is off by no more than the heights of the
    // control points are, over the least weight.
    let exact = 0.01 * tolerance * lightest;
    // A weighted height above this is off the plane wherever it is met.
    let clear = tolerance * lightest;
    let (pi, pj) =
        all().max_by(|&(a, b), &(c, d)| height(a, b).abs().total_cmp(&height(c, d).abs()))?;
    let pivot = height(pi, pj);
    if pivot.abs() <= clear {
        return None;
    }
    for along_u in [true, false] {
        // The positive factors along the way the curves would run, and
        // the factors across, whose spline's zeros are where they are.
        let (run, across) = if along_u { (n_u, n_v) } else { (n_v, n_u) };
        let at = |r: usize, a: usize| if along_u { height(r, a) } else { height(a, r) };
        let (pr, pa) = if along_u { (pi, pj) } else { (pj, pi) };
        let positive: Vec<f64> = (0..run).map(|r| at(r, pa) / pivot).collect();
        let factors: Vec<f64> = (0..across).map(|a| at(pr, a)).collect();
        let product = (0..run).all(|r| {
            positive[r] * pivot.abs() > clear
                && (0..across).all(|a| (at(r, a) - positive[r] * factors[a]).abs() <= exact)
        });
        if !product {
            continue;
        }
        let (degree, knots, periodic) = if along_u {
            (
                surface.v_degree(),
                surface.v_knots().as_slice(),
                surface.is_periodic().1,
            )
        } else {
            (
                surface.u_degree(),
                surface.u_knots().as_slice(),
                surface.is_periodic().0,
            )
        };
        let value = |t: f64| {
            let span = bspline::find_span(knots, degree, across, t);
            let shares = bspline::basis(knots, degree, span, t);
            (shares.iter().zip(&factors[span - degree..=span]))
                .map(|(s, f)| s * f)
                .sum::<f64>()
        };
        // Within a span the spline is a polynomial of its degree, with
        // no more zeros than that: it is looked at often enough to part
        // them. No positive factor is above one, so where the spline is
        // within `clear` of zero the surface is within tolerance of the
        // plane.
        let steps = 4 * degree + 4;
        let mut samples: Vec<(f64, f64)> = Vec::new();
        for (low, high) in bspline::spans(knots, degree, across) {
            if samples.is_empty() {
                samples.push((low, value(low)));
            }
            for step in 1..=steps {
                let t = if step == steps {
                    high
                } else {
                    low + (high - low) * step as f64 / steps as f64
                };
                samples.push((t, value(t)));
            }
        }
        let off = |k: usize| samples[k].1.abs() > clear;
        let first = (0..samples.len()).find(|&k| off(k))?;
        let last = (0..samples.len()).rfind(|&k| off(k))?;
        let mut found = Vec::new();
        // Between one sample off the plane and the next, the surface
        // crosses when they are on opposite sides. When they are on one
        // side with samples in the plane between them it touches, which
        // is not for this method.
        let mut before = first;
        for now in first + 1..=last {
            if !off(now) {
                continue;
            }
            let (a, b) = (samples[before], samples[now]);
            if a.1 * b.1 < 0.0 {
                found.push(bracketed(&value, a.0, b.0, a.1, b.1));
            } else if now > before + 1 {
                return None;
            }
            before = now;
        }
        // The ends, where samples in the plane have no sample off it on
        // one side. Round a closed surface the two ends are one place.
        let (start, end) = (samples[0], samples[samples.len() - 1]);
        if first > 0 || last + 1 < samples.len() {
            let (a, b) = (samples[last], samples[first]);
            if periodic {
                if a.1 * b.1 >= 0.0 {
                    return None;
                }
                found.push(if start.1 * b.1 < 0.0 {
                    bracketed(&value, start.0, b.0, start.1, b.1)
                } else if end.1 * a.1 < 0.0 {
                    bracketed(&value, a.0, end.0, a.1, end.1)
                } else {
                    // The two ends are one place, where the spline has
                    // one value: it is on one side by one end and on the
                    // other by the other only by the rounding of a zero.
                    start.0
                });
            } else {
                // An end of the surface is in the plane only if it is
                // there as nearly as a height is known, or the surface
                // crosses just before it. Which side of the plane so small
                // a height is on is not known: where the surface touches
                // the plane along its end, the rounding of a zero to the
                // far side would put a crossing short of the end, by the
                // square root of the rounding, that is not there.
                for (at_end, inside, there) in
                    [(start, b, first > 0), (end, a, last + 1 < samples.len())]
                {
                    if !there {
                        continue;
                    }
                    found.push(if at_end.1.abs() <= exact {
                        at_end.0
                    } else if at_end.1 * inside.1 < 0.0 {
                        bracketed(&value, at_end.0, inside.0, at_end.1, inside.1)
                    } else {
                        return None;
                    });
                }
            }
        }
        // A spline crosses zero no more often than its factors change
        // sign, so fewer crossings than that may mean that two close
        // together went unseen between samples.
        let signs: Vec<bool> = factors
            .iter()
            .filter(|f| f.abs() > clear)
            .map(|f| *f > 0.0)
            .collect();
        if found.len() < signs.windows(2).filter(|w| w[0] != w[1]).count() {
            return None;
        }
        found.sort_by(f64::total_cmp);
        let mut curves = Vec::with_capacity(found.len());
        for t in found {
            let curve = surface.iso_curve(along_u, t).ok()?;
            // A curve of no length is a point where the surface closes.
            let first = curve.points()[0];
            if curve
                .points()
                .iter()
                .all(|p| p.distance(first) <= tolerance)
            {
                return None;
            }
            curves.push(Curve::Nurbs(curve));
        }
        return Some(curves);
    }
    None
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
            // The radius grows by the tangent of the half angle per unit
            // along the cone's own axis.
            let slope = s.axis.dot(axis).signum() * s.sin_half_angle / s.cos_half_angle;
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
    // Two trims of exactly the same spline share a chart and normal.
    // Contouring a zero distance field would be singular everywhere.
    if matches!((a,b),(Surface::Nurbs(x), Surface::Nurbs(y)) if x==y) {
        return Some(SurfaceMeeting::Coincident { same_normal: true });
    }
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
        (Surface::Plane(plane), Surface::Cone(cone))
        | (Surface::Cone(cone), Surface::Plane(plane)) => {
            let cosine = plane.normal.dot(cone.axis);
            let sine = plane.normal.cross(cone.axis).norm();
            let slope = cone.sin_half_angle / cone.cos_half_angle;
            let apex = cone.point + cone.axis * cone.apex_parameter();
            if (apex - plane.point).dot(plane.normal).abs() <= tolerance {
                // A plane through the apex holds two of the cone's
                // generators, or touches the cone along one, or meets it
                // at the apex alone. A generator leaves the apex along
                // `A cos a + R sin a` for a radial direction `R`, and is
                // in the plane when that is square to the normal.
                if sine <= PARALLEL {
                    return curves(Vec::new());
                }
                let lean = (plane.normal - cone.axis * cosine) / sine;
                let side = cone.axis.cross(lean);
                let across = -cosine * cone.cos_half_angle / (sine * cone.sin_half_angle);
                if across.abs() >= 1.0 - PARALLEL {
                    return curves(Vec::new());
                }
                let along = (1.0 - across * across).sqrt();
                let generator = |sign: f64| {
                    let radial = lean * across + side * (sign * along);
                    let way = cone.axis * cone.cos_half_angle + radial * cone.sin_half_angle;
                    Line::new(apex, way.normalized()?).ok().map(Curve::from)
                };
                return curves(vec![generator(-1.0)?, generator(1.0)?]);
            }
            // A plane that crosses every generator cuts the half in use
            // in an ellipse, or misses it and cuts the other half. With
            // `x` along the axis's shadow on the plane from where the
            // axis pierces it, and `y` across, a point of the plane is
            // `x cos` from the axis and `x sin` further along it, where
            // the cone's radius is `r + k x sin`:
            // `(cos² − k² sin²) x² − 2 r k sin x + y² = r²`.
            let steep = cosine * cosine - slope * slope * sine * sine;
            if sine > PARALLEL && steep > PARALLEL {
                let height = (plane.point - cone.point).dot(plane.normal) / cosine;
                let radius = cone.radius + slope * height;
                if radius <= 0.0 {
                    return curves(Vec::new());
                }
                let pierced = cone.point + cone.axis * height;
                let shadow = (cone.axis - plane.normal * cosine) / sine;
                let centre = pierced + shadow * (radius * slope * sine / steep);
                let reach = radius * cosine.abs();
                let ellipse = Ellipse::new(
                    centre,
                    plane.normal,
                    shadow,
                    reach / steep,
                    reach / steep.sqrt(),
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
        (Surface::Cylinder(p), Surface::Cylinder(q))
            if (p.radius - q.radius).abs() <= tolerance =>
        {
            // Equal cylinders whose axes cross: every point as far from
            // one axis as from the other lies in one of the two planes
            // through the crossing that halve the angles between the
            // axes, and each plane cuts the cylinders in one ellipse.
            let cosine = p.axis.dot(q.axis);
            let between = q.point - p.point;
            let along =
                (between.dot(p.axis) - between.dot(q.axis) * cosine) / (1.0 - cosine * cosine);
            let crossing = p.point + p.axis * along;
            let off = crossing - q.point;
            if (off - q.axis * off.dot(q.axis)).norm() <= tolerance {
                let mut ellipses = Vec::with_capacity(2);
                for normal in [p.axis - q.axis, p.axis + q.axis] {
                    let normal = normal.normalized()?;
                    let tilt = normal.dot(p.axis);
                    let slope = (p.axis - normal * tilt).normalized()?;
                    let ellipse =
                        Ellipse::new(crossing, normal, slope, p.radius / tilt.abs(), p.radius);
                    ellipses.push(ellipse.ok()?.into());
                }
                return curves(ellipses);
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

/// How many cells each way the window is first sampled with.
const GRID: usize = 32;

/// How many times a cell that may hide a small loop is quartered.
const DEPTH: usize = 14;

/// The cosine of the most a curve may turn in one step along it.
const COS_TURN: f64 = 0.995;

/// How far from a touch a point of the intersection must be, as a part of
/// the least radius of curvature there, for the direction of the curve
/// through it to be known. Nearer, the surfaces lie so close together
/// that a point found on both may be as far off the curve as it is from
/// the touch.
const CLEAR: f64 = 1e-4;

/// The intersection curves of `a` and `b` that pass through a window of
/// `a`'s parameters.
///
/// Points on the curves are found first: the signed distance from `b` is
/// sampled over the window, a change of sign along a grid line gives a
/// point, and cells that could hide a loop smaller than themselves are
/// quartered until it shows. A side of the window along which the surfaces
/// touch is in `b` without crossing it, and its samples are taken to be on
/// neither side. Each curve is then followed from a point on it
/// in both directions until it closes or leaves the window, by stepping
/// along the cross product of the normals and pulling the point back onto
/// both surfaces (the marching method of Bajaj, Hoffmann, Lynch and
/// Hopcroft, 1988, and Barnhill and Kersey, 1990).
///
/// Where the surfaces touch the normals line up and there is no such
/// product. If they cross each other there, two curves pass through the
/// point. Every curve that comes to it ends at it, and is started afresh
/// from it each of the four ways the curves leave, which are known from
/// the curvatures.
fn contour(a: &Surface, b: &Surface, window: [Interval; 2]) -> Result<Vec<Curve>, IntersectError> {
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
    let mut tracer = Tracer {
        a,
        b,
        spans,
        wraps,
        periods: [ranges[0].period(), ranges[1].period()],
        size: 0.0,
        touching: [false; 4],
    };
    let seeds = tracer.seeds()?;
    let mut branches: Vec<(Vec<Point3>, bool)> = Vec::new();
    let mut touches: Vec<Touch> = Vec::new();
    for seed in seeds {
        // A finite spline's normal-distance field also vanishes on tangent
        // extensions beyond its rim. Those points are not intersection seeds.
        if !tracer.on_second_support(seed, 1e-9 * tracer.size) {
            continue;
        }
        if branches
            .iter()
            .any(|(points, _)| tracer.on_branch(points, seed))
        {
            continue;
        }
        if tracer.tangent(seed).is_err() {
            if let Some(touch) = tracer.touch_near(seed, 1e-3 * tracer.size) {
                tracer.note(&mut touches, touch);
                continue;
            }
        }
        let (points, closed) = tracer.trace(seed, &mut touches)?;
        branches.push((points, closed));
    }
    let mut next = 0;
    while let Some(&touch) = touches.get(next) {
        next += 1;
        let Contact::Crossing(ways) = touch.contact else {
            continue;
        };
        for way in ways.into_iter().flat_map(|w| [w, -w]) {
            let entry = tracer.beside(&touch, way)?;
            if !tracer.inside(tracer.parameters(entry))
                || !tracer.on_second_support(entry, 1e-10 * tracer.size)
                || (branches.iter()).any(|(points, _)| tracer.on_branch(points, entry))
            {
                continue;
            }
            let ahead = tracer.tangent(entry)?.dot(way).signum();
            let mut points = vec![touch.point, entry];
            points.extend(tracer.march(entry, ahead, &mut touches)?.0);
            branches.push((points, false));
        }
    }
    // A curve followed past a touch without a stop there would run on
    // through a vertex.
    for touch in (touches.iter()).filter(|t| matches!(t.contact, Contact::Crossing(_))) {
        let through = |points: &Vec<Point3>, closed: bool| {
            points.windows(2).enumerate().any(|(i, pair)| {
                let chord = pair[1] - pair[0];
                let s = (touch.point - pair[0]).dot(chord) / chord.norm_squared();
                let end = (s <= 0.0 && i == 0 || s >= 1.0 && i + 2 == points.len()) && !closed;
                (0.0..=1.0).contains(&s)
                    && !end
                    && (touch.point.distance(pair[0] + chord * s))
                        <= 1e-9 * tracer.size + chord.norm_squared() / touch.radius
                    && pair
                        .iter()
                        .all(|p| p.distance(touch.point) > 1e-9 * tracer.size)
            })
        };
        if branches
            .iter()
            .any(|(points, closed)| through(points, *closed))
        {
            return Err(IntersectError::Singular);
        }
    }
    let mut curves = Vec::new();
    for (points, closed) in branches {
        if points.len() < 2 || (closed && points.len() < 4) {
            continue;
        }
        let curve = IntersectionCurve::new(a.clone(), b.clone(), points, closed)
            .map_err(|_| IntersectError::Singular)?;
        curves.push(Curve::Intersection(curve));
    }
    Ok(curves)
}

/// A sample of the window: parameters on `a`, the point there and its
/// signed distance from `b`.
#[derive(Clone, Copy)]
struct Node {
    uv: [f64; 2],
    point: Point3,
    value: f64,
}

impl Node {
    fn positive(&self) -> bool {
        self.value >= 0.0
    }
}

/// Follows the intersection of two surfaces through a window of the first.
struct Tracer<'a> {
    a: &'a Surface,
    b: &'a Surface,
    spans: [Interval; 2],
    /// Whether the window goes all the way round each direction.
    wraps: [bool; 2],
    periods: [Option<f64>; 2],
    /// The size of the window in space.
    size: f64,
    /// The sides of the window along which the surfaces touch: the low
    /// and the high end of the first parameter, then of the second.
    touching: [bool; 4],
}

impl Tracer<'_> {
    fn node(&self, u: f64, v: f64) -> Node {
        let point = self.a.point(u, v);
        Node {
            uv: [u, v],
            point,
            value: self.b.signed_distance(point),
        }
    }

    fn between(&self, p: &Node, q: &Node, s: f64) -> Node {
        self.node(
            p.uv[0] + (q.uv[0] - p.uv[0]) * s,
            p.uv[1] + (q.uv[1] - p.uv[1]) * s,
        )
    }

    /// The point of the intersection on the straight line in parameters
    /// between two nodes on opposite sides of `b`.
    fn crossing(&self, p: &Node, q: &Node) -> Option<Point3> {
        if p.positive() == q.positive() || self.rimmed(p) || self.rimmed(q) {
            return None;
        }
        let s = if p.value == 0.0 {
            0.0
        } else if q.value == 0.0 {
            1.0
        } else {
            let f = |s: f64| self.between(p, q, s).value;
            bracketed(&f, 0.0, 1.0, p.value, q.value)
        };
        Some(self.between(p, q, s).point)
    }

    /// Whether a node is on a side of the window along which the surfaces
    /// touch. It is in `b`, and which side of `b` rounding puts it on tells
    /// nothing: the distance beside it grows as the square of how far off
    /// the side, so that the rounding of a zero to the far side would show
    /// a crossing short of the side that is not there.
    fn rimmed(&self, node: &Node) -> bool {
        (0..4).any(|side| {
            let span = self.spans[side / 2];
            let bound = if side % 2 == 0 { span.low } else { span.high };
            self.touching[side] && (node.uv[side / 2] - bound).abs() <= 1e-12 * span.length()
        })
    }

    /// Whether the surfaces touch at a node: it is in `b` as nearly as the
    /// ends of curves are taken to be, and the surfaces have one tangent
    /// plane there, or `a` has none.
    fn touches(&self, node: &Node) -> bool {
        node.value.abs() <= 1e-11 * self.size && self.slope(node).is_none()
    }

    /// A point on every intersection curve in the window, and usually
    /// several.
    fn seeds(&mut self) -> Result<Vec<Point3>, IntersectError> {
        let n = GRID;
        let at =
            |k: usize, i: usize| self.spans[k].low + self.spans[k].length() * i as f64 / n as f64;
        let mut nodes = Vec::with_capacity((n + 1) * (n + 1));
        for i in 0..=n {
            for j in 0..=n {
                nodes.push(self.node(at(0, i), at(1, j)));
            }
        }
        let node = |i: usize, j: usize| &nodes[i * (n + 1) + j];
        let (mut low, mut high) = (nodes[0].point, nodes[0].point);
        for held in &nodes {
            low = Vec3::new(
                low.x.min(held.point.x),
                low.y.min(held.point.y),
                low.z.min(held.point.z),
            );
            high = Vec3::new(
                high.x.max(held.point.x),
                high.y.max(held.point.y),
                high.z.max(held.point.z),
            );
        }
        self.size = low.distance(high);
        if !(self.size > 0.0 && self.size.is_finite()) {
            return Err(IntersectError::BadWindow);
        }
        // A side of the window all of whose samples touch `b` touches it
        // all along, as the end of a blend's face does the face it runs
        // into.
        for side in 0..4 {
            if self.wraps[side / 2] {
                continue;
            }
            let touching = (0..=n).all(|m| {
                self.touches(match side {
                    0 => node(0, m),
                    1 => node(n, m),
                    2 => node(m, 0),
                    _ => node(m, n),
                })
            });
            self.touching[side] = touching;
        }
        let mut seeds = Vec::new();
        for i in 0..=n {
            for j in 0..=n {
                if i < n {
                    seeds.extend(self.crossing(node(i, j), node(i + 1, j)));
                }
                if j < n {
                    seeds.extend(self.crossing(node(i, j), node(i, j + 1)));
                }
            }
        }
        let mut budget = 100_000;
        for i in 0..n {
            for j in 0..n {
                let corners = [
                    *node(i, j),
                    *node(i + 1, j),
                    *node(i + 1, j + 1),
                    *node(i, j + 1),
                ];
                self.hidden(corners, 0, &mut seeds, &mut budget)?;
            }
        }
        Ok(seeds)
    }

    /// The direction the signed distance from `b` grows in along `a`: the
    /// normal of `b` projected into the tangent plane of `a`.
    fn slope(&self, node: &Node) -> Option<Vec3> {
        let n = self.a.normal(node.uv[0], node.uv[1])?;
        let m = self.b.normal_near(node.point)?;
        let g = m - n * n.dot(m);
        let size = g.norm();
        (size > SINGULAR).then(|| g / size)
    }

    /// Looks for a loop of the intersection inside a cell whose corners are
    /// all on one side of `b`, and adds a point of any it finds.
    ///
    /// A cell cannot hold one when its corners are further from `b` than
    /// any point of the cell is from the nearest corner, because distance
    /// changes no faster than position. Nor does it hold one when
    /// the slope of the distance points much the same way all over it,
    /// because a loop surrounds a point where the slope vanishes. Any other
    /// cell is quartered.
    fn hidden(
        &self,
        corners: [Node; 4],
        depth: usize,
        seeds: &mut Vec<Point3>,
        budget: &mut usize,
    ) -> Result<(), IntersectError> {
        // Corners on a side that touches `b` are on neither side of it.
        let Some(anchor) = corners.iter().find(|c| !self.rimmed(c)) else {
            return Ok(());
        };
        let side = anchor.positive();
        if (corners.iter()).any(|c| !self.rimmed(c) && c.positive() != side) {
            // The first sampling has already taken points from its own
            // cells' sides.
            if depth > 0 {
                let found = (0..4).find_map(|k| self.crossing(&corners[k], &corners[(k + 1) % 4]));
                seeds.extend(found);
            }
            return Ok(());
        }
        let across = (corners[2].point.distance(corners[0].point))
            .max(corners[3].point.distance(corners[1].point));
        let nearest = corners
            .iter()
            .map(|c| c.value.abs())
            .fold(f64::MAX, f64::min);
        if nearest > 0.75 * across || depth == DEPTH {
            return Ok(());
        }
        let centre = self.between(&corners[0], &corners[2], 0.5);
        if centre.positive() != side {
            seeds.extend(self.crossing(anchor, &centre));
            return Ok(());
        }
        let steady = self.slope(&centre).is_some_and(|g| {
            (corners.iter())
                .all(|c| self.rimmed(c) || self.slope(c).is_some_and(|h| h.dot(g) > 0.5))
        });
        if steady {
            return Ok(());
        }
        // Beyond the rim of a spline the signed distance from it is only
        // the distance from the tangent planes of its rim, and a cell
        // that seems close to it all over may be far from all there is of
        // it.
        if corners.iter().all(|c| self.apart(c) > 0.75 * across) {
            return Ok(());
        }
        if *budget == 0 {
            // Close to each other over a whole region without crossing.
            return Err(IntersectError::Singular);
        }
        *budget -= 1;
        let mid: Vec<Node> = (0..4)
            .map(|k| self.between(&corners[k], &corners[(k + 1) % 4], 0.5))
            .collect();
        for k in 0..4 {
            let mut quarter = [corners[k], mid[k], centre, mid[(k + 3) % 4]];
            // Keep the corners in order round the cell from the lowest.
            quarter.rotate_right(k);
            self.hidden(quarter, depth + 1, seeds, budget)?;
        }
        Ok(())
    }

    /// The unit direction of the intersection at a point on it.
    fn tangent(&self, p: Point3) -> Result<Vec3, IntersectError> {
        let (Some(n), Some(m)) = (self.a.normal_near(p), self.b.normal_near(p)) else {
            return Err(IntersectError::Singular);
        };
        let t = n.cross(m);
        let sine = t.norm();
        // Where the normals line up the curve has no direction.
        if sine.is_nan() || sine < SINGULAR {
            return Err(IntersectError::Singular);
        }
        Ok(t / sine)
    }

    /// The point near `p` where the surfaces touch, if they do: it is in `b`
    /// as nearly as the ends of curves are taken to be.
    fn touch_near(&self, p: Point3, reach: f64) -> Option<Touch> {
        settle([self.a, self.b], p, reach).filter(|touch| {
            self.b.signed_distance(touch.point).abs() <= 1e-11 * self.size
                && self.on_second_support(touch.point, 1e-10 * self.size)
        })
    }

    /// Adds a touch to those found, unless it is one of them.
    fn note(&self, touches: &mut Vec<Touch>, touch: Touch) {
        let known = |held: &Touch| held.point.distance(touch.point) <= 1e-9 * self.size;
        if !touches.iter().any(known) {
            touches.push(touch);
        }
    }

    /// The point of the curve that leaves a touch one way, so close to it
    /// that a cubic between the two is the curve to rounding.
    fn beside(&self, touch: &Touch, way: Vec3) -> Result<Point3, IntersectError> {
        let anchor = touch.point + way * (1e-3 * touch.radius).min(1e-3 * self.size);
        self.pull(anchor, anchor, way)
            .ok_or(IntersectError::Singular)
    }

    /// Ends a curve that can be followed no further because it has come to
    /// where the surfaces touch: `points` were found on the way there from
    /// `seed`, with `p` the last of them and `t` the direction in which it
    /// is left.
    fn arrive(
        &self,
        seed: Point3,
        points: &mut Vec<Point3>,
        (p, t): (Point3, Vec3),
        reach: f64,
        touches: &mut Vec<Touch>,
    ) -> Result<(), IntersectError> {
        let touch = self.touch_near(p, reach).ok_or(IntersectError::Singular)?;
        let Contact::Crossing(ways) = touch.contact else {
            return Err(IntersectError::Singular);
        };
        // Close to a touch the surfaces lie so near each other that a
        // point found on both may be as far off the curve as it is from
        // the touch, and the direction found there is no better. The way
        // the curve arrives is told by the nearest point found that is
        // well clear of the touch: over the one step from there the curve
        // turns little, so it is close to an arc of a circle, which meets
        // its chord at the same angle at both ends. The direction at the
        // last point is used only where no point is clear.
        let clear = (std::iter::once(&p).chain(points.iter().rev()))
            .chain(std::iter::once(&seed))
            .find(|q| q.distance(touch.point) >= CLEAR * touch.radius);
        let arriving = clear
            .and_then(|&q| {
                let chord = (touch.point - q).normalized()?;
                let left = self.tangent(q).ok()?;
                let left = if left.dot(chord) < 0.0 { -left } else { left };
                (chord * (2.0 * chord.dot(left)) - left).normalized()
            })
            .unwrap_or(t);
        let back = (ways.into_iter())
            .flat_map(|w| [w, -w])
            .find(|w| w.dot(arriving) <= -COS_TURN)
            .ok_or(IntersectError::Singular)?;
        // The points found close to the touch are known the less well the
        // closer they are, and say nothing the touch does not.
        let entry = self.beside(&touch, back)?;
        let clear = 1.5 * entry.distance(touch.point);
        while (points.last()).is_some_and(|q| q.distance(touch.point) <= clear) {
            points.pop();
        }
        points.extend([entry, touch.point]);
        self.note(touches, touch);
        Ok(())
    }

    /// Pulls a point onto both surfaces within the plane through `anchor`
    /// across `direction`.
    fn pull(&self, start: Point3, anchor: Point3, direction: Vec3) -> Option<Point3> {
        let mut p = start;
        let mut known = false;
        for _ in 0..40 {
            let rows = [self.a.normal_near(p)?, self.b.normal_near(p)?, direction];
            let residual = [
                -self.a.signed_distance(p),
                -self.b.signed_distance(p),
                (anchor - p).dot(direction),
            ];
            let step = solve3(rows, residual)?;
            p += step;
            if !step.norm().is_finite() {
                return None;
            }
            let rest = 1e-14 * (1.0 + p.norm());
            if step.norm() <= rest {
                return Some(p);
            }
            known = step.norm() * rows[0].cross(rows[1]).norm() <= rest;
        }
        // Where the surfaces all but touch, the rounding of a distance moves
        // the point by that over the sine of the angle between them, and the
        // steps never come to rest closer than that.
        known.then_some(p)
    }

    /// The parameters of a point on `a`, with a periodic one brought next
    /// to the window.
    fn parameters(&self, p: Point3) -> [f64; 2] {
        let (u, v) = self.a.parameters_of(p);
        let mut uv = [u, v];
        for (k, x) in uv.iter_mut().enumerate() {
            if let Some(period) = self.periods[k] {
                let middle = self.spans[k].at(0.5);
                *x -= period * ((*x - middle) / period).round();
            }
        }
        uv
    }

    /// Whether parameters are strictly inside the window.
    fn inside(&self, uv: [f64; 2]) -> bool {
        (0..2).all(|k| self.wraps[k] || (uv[k] > self.spans[k].low && uv[k] < self.spans[k].high))
    }

    /// Where the intersection leaves the window, on its way from
    /// parameters inside to parameters outside.
    fn exit(&self, from: [f64; 2], mut to: [f64; 2]) -> Option<Point3> {
        // A wrapped coordinate can jump by a full period while another
        // coordinate leaves its window. Interpolate the local continuation,
        // not the jump across the seam, to seed the boundary root solve.
        for k in 0..2 {
            if self.wraps[k] {
                if let Some(period) = self.periods[k] {
                    let shift = ((from[k] - to[k]) / period).round() * period;
                    to[k] += shift;
                }
            }
        }
        // The side of the window that is reached first.
        let mut first: Option<(f64, usize, f64)> = None;
        for k in 0..2 {
            if self.wraps[k] {
                continue;
            }
            let bound = if to[k] <= self.spans[k].low {
                self.spans[k].low
            } else if to[k] >= self.spans[k].high {
                self.spans[k].high
            } else {
                continue;
            };
            let s = if to[k] == from[k] {
                0.0
            } else {
                ((bound - from[k]) / (to[k] - from[k])).clamp(0.0, 1.0)
            };
            if first.map_or(true, |held| s < held.0) {
                first = Some((s, k, bound));
            }
        }
        let (s, k, bound) = first?;
        let other = 1 - k;
        let along = |w: f64| {
            let mut uv = [0.0; 2];
            uv[k] = bound;
            uv[other] = w;
            self.node(uv[0], uv[1])
        };
        // The zero of the distance along that side, by the secant rule.
        let mut w0 = from[other] + (to[other] - from[other]) * s;
        let start = along(w0);
        let mut f0 = start.value;
        let mut w1 = w0 + 1e-4 * self.spans[other].length();
        // The rule stalls once the distances are down to rounding, which
        // is as near as it gets: the nearest point it saw will do.
        let mut best = (f0.abs(), start.point);
        for _ in 0..60 {
            let held = along(w1);
            if held.value.abs() < best.0 {
                best = (held.value.abs(), held.point);
            }
            if held.value == 0.0 || (w1 - w0).abs() <= 1e-15 * (1.0 + w1.abs()) {
                return Some(held.point);
            }
            if held.value == f0 {
                break;
            }
            let next = w1 - held.value * (w1 - w0) / (held.value - f0);
            (w0, f0, w1) = (w1, held.value, next);
            if !w1.is_finite() {
                break;
            }
        }
        (best.0 <= 1e-11 * self.size).then_some(best.1)
    }

    /// How far a node is from `b`. Its signed distance from a spline is
    /// measured along the spline's normal, which is nothing all over the
    /// tangent planes of the spline's rim although the spline itself ends
    /// there: from a spline it is the distance to the nearest point the
    /// spline has, which is never less.
    fn apart(&self, node: &Node) -> f64 {
        let Surface::Nurbs(n) = self.b else {
            return node.value.abs();
        };
        let (u, v) = n.parameters_of(node.point);
        n.point(u, v).distance(node.point).max(node.value.abs())
    }

    fn on_second_support(&self, p: Point3, tolerance: f64) -> bool {
        let Surface::Nurbs(n) = self.b else {
            return true;
        };
        let (u, v) = n.parameters_of(p);
        n.point(u, v).distance(p) <= tolerance
    }

    // Linearize only to detect a possible crossing of the second chart's
    // rim. The endpoint itself is solved on that rim and checked on both
    // supports; no extrapolated tangent-plane point becomes an endpoint.
    fn second_exit(&self, from: Point3, predicted: Point3, step: f64) -> Option<Point3> {
        let Surface::Nurbs(n) = self.b else {
            return None;
        };
        if n.is_periodic() != (false, false) {
            return None;
        }
        let (u, v) = n.parameters_of(predicted);
        let d = n.derivs(u, v);
        let r = predicted - d.point;
        let (aa, ab, bb) = (d.du.dot(d.du), d.du.dot(d.dv), d.dv.dot(d.dv));
        let det = aa * bb - ab * ab;
        if det <= 0. || !det.is_finite() {
            return None;
        }
        let to = [
            u + (r.dot(d.du) * bb - r.dot(d.dv) * ab) / det,
            v + (r.dot(d.dv) * aa - r.dot(d.du) * ab) / det,
        ];
        let reverse = Tracer {
            a: self.b,
            b: self.a,
            spans: [n.u_domain(), n.v_domain()],
            wraps: [false; 2],
            periods: [None; 2],
            size: self.size,
            touching: [false; 4],
        };
        if reverse.inside(to) {
            return None;
        }
        let from_uv = reverse.parameters(from);
        let p = reverse.exit(from_uv, to)?;
        let tolerance = 1e-10 * self.size;
        let (u, v) = self.a.parameters_of(p);
        if self.a.point(u, v).distance(p) > tolerance
            || !self.on_second_support(p, tolerance)
            || p.distance(from) > 1.5 * step
            || (p - from).dot(predicted - from) < -tolerance * step
        {
            return None;
        }
        Some(p)
    }

    /// Follows the curve from `seed` one way until it comes back to the
    /// seed, leaves the window or comes to where the surfaces touch.
    /// Returns the points after the seed and whether the curve closed.
    fn march(
        &self,
        seed: Point3,
        way: f64,
        touches: &mut Vec<Touch>,
    ) -> Result<(Vec<Point3>, bool), IntersectError> {
        let mut points: Vec<Point3> = Vec::new();
        let initial_tangent = self.tangent(seed)? * way;
        let (mut p, mut t) = (seed, initial_tangent);
        let mut uv = self.parameters(p);
        let mut h = self.size / GRID as f64;
        for _ in 0..200_000 {
            // Shorten the step until the curve turns little over it.
            let (q, tq, to) = loop {
                if h < 1e-9 * self.size {
                    self.arrive(seed, &mut points, (p, t), 1e-5 * self.size, touches)?;
                    return Ok((points, false));
                }
                let predicted = p + t * h;
                if h <= 1e-4 * self.size {
                    if let Some(last) = self.second_exit(p, predicted, h) {
                        if last.distance(p) > 1e-9 * h {
                            points.push(last);
                        }
                        return Ok((points, false));
                    }
                }
                let ahead = self.parameters(predicted);
                let leaving = !self.inside(ahead) && h <= 0.05 * self.size;
                let found = (self.pull(predicted, predicted, t))
                    .filter(|q| q.distance(predicted) <= 0.25 * h)
                    .filter(|q| self.on_second_support(*q, 1e-10 * self.size));
                if let Some(q) = found {
                    // Past the window's edge the surfaces may come to an
                    // end, which is no fault of the curve.
                    let tq = match self.tangent(q) {
                        Ok(tq) => Some(tq * way),
                        Err(_) if leaving => None,
                        Err(_) => {
                            let reach = (4.0 * h).max(1e-5 * self.size);
                            self.arrive(seed, &mut points, (p, t), reach, touches)?;
                            return Ok((points, false));
                        }
                    };
                    if let Some(tq) = tq.filter(|tq| tq.dot(t) >= COS_TURN) {
                        break (Some(q), tq, self.parameters(q));
                    }
                }
                // A curve that seems about to leave may turn back first,
                // as beside a saddle where two branches all but touch, so
                // it is taken to leave only when followed to the edge or
                // when the step is too short for it to turn in.
                if leaving && h <= 1e-4 * self.size {
                    break (None, t, ahead);
                }
                h *= 0.5;
            };
            let Some(q) = q.filter(|_| self.inside(to)) else {
                let last = self.exit(uv, to).ok_or(IntersectError::Singular)?;
                if last.distance(p) > 1e-9 * h {
                    points.push(last);
                }
                return Ok((points, false));
            };
            // Back at the start: the seed lies between this point and the last.
            let reach = 1.01 * q.distance(p);
            // Nearby branches can pass the seed in the opposite direction.
            // Closing also requires the same oriented tangent as at the seed.
            if !points.is_empty()
                && t.dot(initial_tangent) >= COS_TURN
                && tq.dot(initial_tangent) >= COS_TURN
                && (seed - p).dot(t) > 0.0
                && (seed - q).dot(tq) <= 0.0
                && seed.distance(p) <= reach
                && seed.distance(q) <= reach
            {
                if seed.distance(p) <= 1e-3 * h {
                    points.pop();
                }
                return Ok((points, true));
            }
            points.push(q);
            if tq.dot(t) > 0.5 * (1.0 + COS_TURN) {
                h = (1.6 * h).min(self.size / 8.0);
            }
            (p, t, uv) = (q, tq, to);
        }
        Err(IntersectError::Singular)
    }

    /// The whole curve through `seed`: its points in order and whether it
    /// is closed, in which case the last point repeats the first.
    fn trace(
        &self,
        seed: Point3,
        touches: &mut Vec<Touch>,
    ) -> Result<(Vec<Point3>, bool), IntersectError> {
        let (forward, closed) = self.march(seed, 1.0, touches)?;
        let mut points = vec![seed];
        if closed {
            points.extend(forward);
            points.push(seed);
            return Ok((points, true));
        }
        let (mut backward, _) = self.march(seed, -1.0, touches)?;
        backward.reverse();
        backward.push(seed);
        backward.extend(forward);
        Ok((backward, false))
    }

    /// Whether a point of the intersection is on a curve already followed.
    fn on_branch(&self, points: &[Point3], seed: Point3) -> bool {
        points.windows(2).any(|pair| {
            let chord = pair[1] - pair[0];
            let length = chord.norm();
            if length == 0.0 {
                return false;
            }
            let along = ((seed - pair[0]).dot(chord) / (length * length)).clamp(0.0, 1.0);
            let foot = pair[0] + chord * along;
            if seed.distance(foot) > 0.3 * length {
                return false;
            }
            // The curve's own point level with the seed is the seed.
            (self.pull(foot, seed, chord / length))
                .is_some_and(|on| on.distance(seed) <= 1e-6 * length)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cone, Cylinder, Plane, Sphere, Torus};
    use std::f64::consts::{FRAC_PI_4, PI, TAU};

    #[test]
    fn periodic_seam_exit_keeps_the_nearby_boundary_root() {
        use openkernel_math::Frame;
        for scale in [0.001, 1., 100.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -2., 4.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                for sign in [-1., 1.] {
                    let a: Surface = Cylinder::new(frame.origin(), frame.z(), scale, frame.x())
                        .unwrap()
                        .into();
                    let b: Surface = Plane::new(
                        frame.point(0., 0., scale),
                        (frame.y() + frame.z() * (0.5 * sign)).normalized().unwrap(),
                        frame.x(),
                    )
                    .unwrap()
                    .into();
                    let tracer = Tracer {
                        a: &a,
                        b: &b,
                        spans: [Interval::new(0., TAU), Interval::new(0., scale)],
                        wraps: [true, false],
                        periods: [Some(TAU), None],
                        size: 3. * scale,
                        touching: [false; 4],
                    };
                    let angle = 0.1_f64;
                    let from = [
                        (sign * angle).rem_euclid(TAU),
                        scale * (1. - 2. * angle.sin()),
                    ];
                    let to = [
                        (-sign * angle).rem_euclid(TAU),
                        scale * (1. + 2. * angle.sin()),
                    ];
                    let found = tracer.exit(from, to).unwrap();
                    assert!(found.distance(frame.point(scale, 0., scale)) < 1e-10 * scale);
                    assert!(a.signed_distance(found).abs() < 1e-10 * scale);
                    assert!(b.signed_distance(found).abs() < 1e-10 * scale);
                }
            }
        }
    }

    #[test]
    fn thin_closed_intersections_do_not_close_on_the_opposite_branch() {
        use openkernel_math::Frame;
        for scale in [0.1, 1.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -2., 4.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                for ratio in [10., 100., 1000.] {
                    for gap in [0.1, 0.3, 0.6, 0.9] {
                        let r = 0.01 * scale;
                        let radius = r * ratio;
                        let a: Surface = Cylinder::new(frame.origin(), frame.x(), r, frame.z())
                            .unwrap()
                            .into();
                        let b: Surface = Sphere::new(
                            frame.point(0., 0., radius + gap * r),
                            radius,
                            frame.z(),
                            frame.x(),
                        )
                        .unwrap()
                        .into();
                        let reach = 2. * (2. * radius * r).sqrt();
                        let window = [Interval::new(-1.7, 1.7), Interval::new(-reach, reach)];
                        let found = curves(&a, &b, window);
                        assert_eq!(
                            found.len(),
                            1,
                            "scale={scale} tilted={tilted} ratio={ratio} gap={gap}"
                        );
                        assert!(found[0].range().periodic);
                        assert_on_both(&found, &a, &b);
                        // Both ends of the long axis and both sides of the
                        // narrow waist must belong to the same closed loop.
                        let x = ((1. - gap) * r * (2. * radius - (1. - gap) * r)).sqrt();
                        let z = (r * r + 2. * radius * gap * r + (gap * r).powi(2))
                            / (2. * (radius + gap * r));
                        let y = ((r - z) * (r + z)).sqrt();
                        for p in [
                            frame.point(x, 0., r),
                            frame.point(-x, 0., r),
                            frame.point(0., y, z),
                            frame.point(0., -y, z),
                        ] {
                            assert!(
                                found[0].distance_to(p) < 1e-6 * r,
                                "scale={scale} tilted={tilted} ratio={ratio} gap={gap}"
                            );
                        }
                    }
                }
            }
        }
    }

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
    fn transverse_circles_keep_tangencies_and_nearby_secants_distinct() {
        use openkernel_math::Transform;
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 2.2801373138903593)
            .unwrap()
            .then(&Transform::translation(Vec3::new(0.125, 0.124, 0.83)));
        for size in [0.004, 0.2833553287867539, 2.] {
            let ring = Curve::Circle(Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2. * size).unwrap())
                .transformed(&pose);
            for (shift, count) in [(0., 1), (1e-7, 2), (-1e-7, 0)] {
                let wall = Surface::Cylinder(
                    Cylinder::new(Vec3::X * (size + shift), Vec3::Z, size, Vec3::X).unwrap(),
                )
                .transformed(&pose);
                let hits = intersect_curve_surface(&ring, Interval::new(-0.5, 0.5), &wall, TOL);
                assert!(!hits.lies_on);
                assert_eq!(hits.parameters.len(), count, "size={size} shift={shift}");
                for t in hits.parameters {
                    assert!(wall.signed_distance(ring.point(t)).abs() < TOL);
                }
            }
        }
    }

    #[test]
    fn a_small_circle_touching_a_large_cylinder_has_one_contact_where_they_touch() {
        // The section of a ball of radius r resting against a groove or a
        // boss of radius 5, far from the origin, as a round's tool is
        // against the face it runs out on: the centres are 5 + r apart, or
        // 5 - r within a hole. The radical axis is r from the ball's
        // centre, found as a difference of lengths near 5.
        let axis = Vec3::new(5., 0., 30.);
        let wall = Surface::Cylinder(Cylinder::new(axis, Vec3::Y, 5., Vec3::X).unwrap());
        for k in 0..400 {
            let r = 0.0005 * 1.02_f64.powi(k);
            for apart in [5. + r, 5. - r] {
                let centre = axis + Vec3::new(0.6, 0., -0.8) * apart;
                let ball = Curve::Circle(Circle::new(centre, Vec3::Y, Vec3::X, r).unwrap());
                let hits = intersect_curve_surface(&ball, Interval::new(0., TAU), &wall, TOL);
                assert!(!hits.lies_on);
                assert_eq!(hits.parameters.len(), 1, "r={r} apart={apart}");
                let touch = axis + (centre - axis).normalized().unwrap() * 5.;
                let found = ball.point(hits.parameters[0]);
                assert!(found.distance(touch) < 1e-12, "r={r} apart={apart}");
            }
        }
    }

    #[test]
    fn axial_arc_keeps_tangent_ends_and_close_secants_distinct() {
        let centre = Vec3::new(-2.45, -3.45, 0.55);
        let arc = Curve::Circle(Circle::new(centre, Vec3::Y, -Vec3::Z, 0.55).unwrap());
        let cuts = |r| {
            let wall = Surface::Cylinder(
                Cylinder::new(centre + Vec3::X * 5.45, -Vec3::X, r, -Vec3::Y).unwrap(),
            );
            intersect_curve_surface(&arc, Interval::new(0., PI), &wall, 1e-9).parameters
        };
        assert_eq!(cuts(0.5499999999999998), vec![0., PI]);
        let hits = cuts(0.55 - 1e-7);
        assert_eq!(hits.len(), 2);
        assert!(hits[0] > 0. && hits[1] < PI && (hits[0] + hits[1] - PI).abs() < 1e-10);
    }

    #[test]
    fn a_line_tangent_at_the_tube_crown_has_one_contact() {
        let ring = Surface::Torus(
            Torus::new(Vec3::new(2., -1., 0.35), Vec3::Z, 0.65, 0.35, Vec3::X).unwrap(),
        );
        for z in [0., 0.7] {
            for d in [Vec3::X, -Vec3::X] {
                let line = Curve::Line(Line::new(Vec3::new(2., -1.65, z), d).unwrap());
                for interval in [Interval::new(0., 4.), Interval::new(-3., 3.)] {
                    let hit = intersect_curve_surface(&line, interval, &ring, TOL);
                    assert_eq!(hit.parameters, [0.]);
                    assert!(!hit.lies_on);
                }
            }
        }
        // A chord of the same circle has two double roots.
        let line = Curve::Line(Line::new(Vec3::new(2., -1.64, 0.), Vec3::X).unwrap());
        let hits = intersect_curve_surface(&line, Interval::new(-1., 1.), &ring, TOL);
        assert_eq!(hits.parameters.len(), 2);
        for (t, sign) in hits.parameters.into_iter().zip([-1., 1.]) {
            assert!((t - sign * (0.65_f64.powi(2) - 0.64_f64.powi(2)).sqrt()).abs() < 1e-10);
        }
    }

    #[test]
    fn long_rays_resolve_both_sides_of_a_thin_tube() {
        let ring = Surface::Torus(Torus::new(Vec3::ZERO, Vec3::Z, 3., 0.0001, Vec3::X).unwrap());
        let line = Curve::Line(Line::new(Vec3::X * (-701.), Vec3::X).unwrap());
        let hits = intersect_curve_surface(&line, Interval::new(0., 1493.), &ring, 1e-10);
        assert_eq!(hits.parameters.len(), 4, "{:?}", hits.parameters);
        for (&x, expected) in hits
            .parameters
            .iter()
            .zip([697.9999, 698.0001, 703.9999, 704.0001])
        {
            assert!((x - expected).abs() < 1e-10);
        }
        let hit = intersect_curve_surface(&line, Interval::new(698., 702.), &ring, 1e-10);
        assert_eq!(hit.parameters.len(), 1);
        assert!((hit.parameters[0] - 698.0001).abs() < 1e-10);
    }

    #[test]
    fn oblique_torus_secants_and_tangent_roots() {
        let torus = Surface::Torus(Torus::new(Vec3::ZERO, Vec3::Z, 3., 1., Vec3::X).unwrap());
        let direction = Vec3::new(1., 0., 0.1).normalized().unwrap();
        for (point, dir, n) in [
            (Vec3::ZERO, direction, 4),
            (Vec3::Y * 2., Vec3::X, 3),
            (Vec3::Y * 4., Vec3::X, 1),
            (Vec3::Z, Vec3::X, 2),
            (Vec3::Y * 4.00001, Vec3::X, 0),
            (Vec3::ZERO, Vec3::Z, 0),
        ] {
            let line = Curve::Line(Line::new(point, dir).unwrap());
            let hits = intersect_curve_surface(&line, Interval::new(-8., 9.), &torus, 1e-10);
            assert_eq!(hits.parameters.len(), n, "{point:?} {:?}", hits.parameters);
            assert!(hits.parameters.windows(2).all(|w| w[1] > w[0]));
            for x in hits.parameters {
                assert!(torus.signed_distance(line.point(x)).abs() < 1e-11);
            }
        }
    }
    #[test]
    fn axial_torus_sections_close_across_trim_windows() {
        let ring = Surface::Torus(Torus::new(Vec3::Y, Vec3::X, 0.008, 0.002, Vec3::Z).unwrap());
        for (offset, count) in [
            (-0.005, 2),
            (0.005999, 2),
            (0.006001, 1),
            (0.009, 1),
            (0.011, 0),
        ] {
            let plane = Surface::Plane(Plane::new(Vec3::Z * offset, Vec3::Z, Vec3::X).unwrap());
            for (a, b) in [(&ring, &plane), (&plane, &ring)] {
                let sections = curves(a, b, [Interval::new(0., 0.1); 2]);
                assert_eq!(sections.len(), count);
                assert!(sections.iter().all(|c| c.range().period().is_some()));
                assert_on_both(&sections, a, b);
            }
        }
    }

    #[test]
    fn a_ray_from_a_surface_that_dips_through_it_crosses_twice() {
        // From a point of a ring a ray goes into the tube and out again
        // 0.07 on, long before the second of the samples along it. Both
        // crossings are found, the one at the start included.
        let ring: Surface = Torus::new(Point3::ZERO, Vec3::Z, 3.0, 1.0, Vec3::X)
            .unwrap()
            .into();
        let from = Point3::new(-1.48350409868902, -3.531318341471293, 0.5573564644464182);
        assert!(ring.signed_distance(from).abs() < 1e-14);
        let along = Vec3::new(0.577_215_664_9, 0.301_529_995_7, 0.693_847_180_6)
            .normalized()
            .unwrap();
        let ray: Curve = Line::new(from, along).unwrap().into();
        for reach in [30.0, 7.0, 1.0] {
            let found = intersect_curve_surface(&ray, Interval::new(-2e-8, reach), &ring, TOL);
            assert!(!found.lies_on);
            assert_eq!(found.parameters.len(), 2, "{:?}", found.parameters);
            assert!(found.parameters[0].abs() < 1e-12);
            assert!((found.parameters[1] - 0.073_525_914_480_635).abs() < 1e-9);
            // And the same ray the other way, where the dip is at the far end.
            let back: Curve = Line::new(ray.point(reach), -along).unwrap().into();
            let found =
                intersect_curve_surface(&back, Interval::new(0.0, reach + 2e-8), &ring, TOL);
            assert_eq!(found.parameters.len(), 2, "{:?}", found.parameters);
            assert!((found.parameters[1] - reach).abs() < 1e-12);
        }
    }

    #[test]
    fn planes_cut_cones_in_generators_and_ellipses() {
        // A cone leaning in space, a quarter as wide as it is long.
        let axis = Vec3::new(1.0, -2.0, 2.0) / 3.0;
        let x = axis.any_perpendicular().unwrap();
        let y = axis.cross(x);
        let held = Cone::new(Vec3::new(0.5, 1.0, -2.0), axis, 0.75, 0.25f64.atan(), x).unwrap();
        let apex = held.point + axis * held.apex_parameter();
        let cone: Surface = held.into();
        let plane = |point: Point3, normal: Vec3| -> Surface {
            let normal = normal.normalized().unwrap();
            Plane::new(point, normal, normal.any_perpendicular().unwrap())
                .unwrap()
                .into()
        };

        // Through the apex and the axis, and through the apex aslant:
        // two generators, each leaving the apex into the half in use.
        for normal in [x, y * 0.6 + x * 0.8, x + axis * 0.2, y - axis * 0.24] {
            let through = plane(apex, normal);
            for found in [curves(&through, &cone, WIDE), curves(&cone, &through, WIDE)] {
                assert_eq!(found.len(), 2, "{normal:?}");
                for curve in &found {
                    let Curve::Line(line) = curve else {
                        panic!("expected a line, found {curve:?}");
                    };
                    assert!(line.point.distance(apex) < 1e-12);
                    assert!(line.direction.dot(axis) > 0.0);
                    for t in [0.5, 1.0, 7.0] {
                        let p = curve.point(t);
                        assert!(cone.signed_distance(p).abs() < 1e-12);
                        assert!(through.signed_distance(p).abs() < 1e-12);
                    }
                }
                let apart = found[0]
                    .derivs(0.0)
                    .d1
                    .cross(found[1].derivs(0.0).d1)
                    .norm();
                assert!(apart > 1e-3, "the generators are two");
            }
        }
        // Through the apex but outside the cone, touching it along one
        // generator, or square to the axis: nothing but the apex or a
        // touch, so no curve.
        for normal in [axis, axis + x * 0.5, axis + x * 4.0] {
            assert_eq!(curves(&plane(apex, normal), &cone, WIDE), [], "{normal:?}");
        }

        // Across the half in use: one ellipse, longest along the slope.
        for (along, normal) in [(1.0, axis + x * 0.5), (3.0, axis * 0.8 - y * 0.9 + x * 0.3)] {
            let across = plane(apex + axis * along, normal);
            for found in [curves(&across, &cone, WIDE), curves(&cone, &across, WIDE)] {
                assert_eq!(found.len(), 1);
                let Curve::Ellipse(ellipse) = &found[0] else {
                    panic!("expected an ellipse, found {:?}", found[0]);
                };
                assert!(ellipse.major_radius > ellipse.minor_radius);
                for i in 0..64 {
                    let p = found[0].point(i as f64 * 0.1);
                    assert!(cone.signed_distance(p).abs() < 1e-12);
                    assert!(across.signed_distance(p).abs() < 1e-12);
                    assert!((p - apex).dot(axis) > 0.0, "on the half in use");
                }
            }
            // The same plane beyond the apex cuts only the other half.
            let beyond = plane(apex - axis * along, normal);
            assert_eq!(curves(&beyond, &cone, WIDE), []);
        }
    }

    /// A spline surface of revolution about `z`: part of a tube of radius
    /// one whose middle circle has radius three.
    fn turned() -> NurbsSurface {
        let arc = Circle::new(Point3::new(3.0, 0.0, 0.0), Vec3::Y, Vec3::X, 1.0).unwrap();
        let profile = crate::NurbsCurve::arc(&arc, -1.0, 2.0).unwrap();
        NurbsSurface::revolve(&profile, Point3::ZERO, Vec3::Z).unwrap()
    }

    fn splines(found: &[Curve]) -> Vec<&crate::NurbsCurve> {
        found
            .iter()
            .map(|curve| match curve {
                Curve::Nurbs(spline) => spline,
                other => panic!("expected a spline, found {other:?}"),
            })
            .collect()
    }

    #[test]
    fn planes_square_to_the_axis_cut_a_turned_spline_in_exact_rings() {
        let surface = Surface::Nurbs(turned());
        // The tube is at height -sin t for t from -1 to 2: one ring at
        // 0.3, two at -0.95, and none at 2.
        for (height, count) in [(0.3, 1), (-0.95, 2), (2.0, 0), (-0.5, 1)] {
            let plane: Surface = Plane::new(Point3::new(0.4, -0.2, height), Vec3::Z, Vec3::X)
                .unwrap()
                .into();
            for found in [
                curves(&plane, &surface, WIDE),
                curves(&surface, &plane, WIDE),
            ] {
                assert_eq!(found.len(), count, "{height}");
                for ring in splines(&found) {
                    assert!(ring.is_periodic());
                    let radius = ring.point(0.0).cross(Vec3::Z).norm();
                    assert!(((radius - 3.0).powi(2) + height * height - 1.0).abs() < 1e-12);
                    for i in 0..=64 {
                        let p = ring.point(TAU * i as f64 / 64.0);
                        assert!((p.z - height).abs() < 1e-13, "{}", p.z - height);
                        assert!((p.x.hypot(p.y) - radius).abs() < 1e-13);
                    }
                }
            }
        }
    }

    #[test]
    fn planes_through_the_axis_cut_a_turned_spline_in_exact_meridians() {
        let surface = Surface::Nurbs(turned());
        // At no angle the meridians are at knots and at the seam.
        for angle in [0.0, 0.4, FRAC_PI_4, 2.0, PI] {
            let across = Vec3::new(-f64::sin(angle), f64::cos(angle), 0.0);
            let plane: Surface = Plane::new(Point3::new(0.0, 0.0, 0.7), across, Vec3::Z)
                .unwrap()
                .into();
            let found = curves(&plane, &surface, WIDE);
            assert_eq!(found.len(), 2, "{angle}");
            let mut sides = Vec::new();
            for meridian in splines(&found) {
                assert!(!meridian.is_periodic());
                let domain = meridian.domain();
                for i in 0..=64 {
                    let p = meridian.point(domain.at(i as f64 / 64.0));
                    assert!(p.dot(across).abs() < 1e-13);
                    assert!(((p.x.hypot(p.y) - 3.0).powi(2) + p.z * p.z - 1.0).abs() < 1e-12);
                }
                let middle = meridian.point(domain.at(0.5));
                sides.push(middle.dot(Vec3::new(across.y, -across.x, 0.0)) > 0.0);
            }
            assert_ne!(sides[0], sides[1], "{angle}");
        }
    }

    #[test]
    fn exact_sections_are_found_only_where_the_net_shows_them() {
        let surface = turned();
        let plane = |point: Point3, normal: Vec3| {
            let x_axis = if normal.cross(Vec3::X).norm() > 0.5 {
                Vec3::X
            } else {
                Vec3::Y
            };
            let x_axis = (x_axis - normal * x_axis.dot(normal)).normalized().unwrap();
            Plane::new(point, normal, x_axis).unwrap()
        };
        // A plane at a slant, one off the axis, and one that touches the
        // tube along its lowest ring are left to the general method.
        let slant = Vec3::new(0.3, 0.0, 1.0).normalized().unwrap();
        assert!(iso_sections(&plane(Point3::ZERO, slant), &surface, TOL).is_none());
        assert!(iso_sections(&plane(Point3::new(0.0, 0.5, 0.0), Vec3::Y), &surface, TOL).is_none());
        assert!(
            iso_sections(&plane(Point3::new(0.0, 0.0, -1.0), Vec3::Z), &surface, TOL).is_none()
        );
        assert!(iso_sections(&plane(Point3::new(0.0, 0.0, 0.3), Vec3::Z), &surface, TOL).is_some());

        // A ruled patch between two lines, of which the first is in the
        // plane of no `x`. Planes across it cut it along a ruling.
        let rule = |x: f64, z: f64| {
            crate::NurbsCurve::segment(Point3::new(x, 0.0, 0.0), Point3::new(x, 1.0, z)).unwrap()
        };
        let patch = NurbsSurface::skin(&[rule(0.0, 0.5), rule(1.0, 0.7)], None, 1).unwrap();
        let across = |x: f64| plane(Point3::new(x, 0.3, 0.1), Vec3::X);
        let found = iso_sections(&across(0.25), &patch, TOL).unwrap();
        assert_eq!(found.len(), 1);
        for i in 0..=8 {
            let p = found[0].point(found[0].range().interval.at(i as f64 / 8.0));
            assert!((p.x - 0.25).abs() < 1e-15);
        }
        assert_eq!(iso_sections(&across(1.5), &patch, TOL).unwrap().len(), 0);
        // The end of the patch is its section only when it is in the
        // plane as nearly as a height is known: a little off, the plane is
        // not shown to cut it.
        let end = iso_sections(&across(0.0), &patch, TOL).unwrap();
        assert_eq!(end.len(), 1);
        assert!(end[0].point(0.5).x.abs() < 1e-15);
        assert!(iso_sections(&across(-0.5 * TOL), &patch, TOL).is_none());
        assert_eq!(
            iso_sections(&across(0.5 * TOL), &patch, TOL).unwrap().len(),
            1
        );
    }

    #[test]
    fn a_strip_that_touches_a_plane_along_its_end_meets_it_there() {
        // A strip whose section is a conic from one plane through the
        // origin to another, leaving each along it: the strip touches
        // each plane along an end and is nowhere else in it. Turned about,
        // the heights of its ends round to either side of nothing.
        for turn in 0..48 {
            for (spread, weight) in [(1.1, 1.0), (2.0, 0.5), (2.6, 2.0)] {
                let angle = 0.131 * turn as f64;
                let way = |a: f64| Vec3::new(a.cos(), a.sin(), 0.0);
                let ends = [way(angle) * 3.0, way(angle + spread) * 1.7];
                let rise = Vec3::new(0.0, 0.0, 12.0);
                let direction = |degree: usize, count: usize| crate::NurbsDirection {
                    degree,
                    knots: crate::KnotVector::bezier(degree, 0.0, 1.0).unwrap(),
                    count,
                };
                let strip = NurbsSurface::new(
                    direction(2, 3),
                    direction(1, 2),
                    [ends[0], Point3::ZERO, ends[1]]
                        .iter()
                        .flat_map(|&p| [p, p + rise])
                        .collect(),
                    Some(vec![1.0, 1.0, weight, weight, 1.0, 1.0]),
                )
                .unwrap();
                for (k, end) in ends.iter().enumerate() {
                    let along = end.normalized().unwrap();
                    let normal = Vec3::Z.cross(along);
                    let plane = Plane::new(*end * 4.0, normal, along).unwrap();
                    let found = iso_sections(&plane, &strip, TOL)
                        .unwrap_or_else(|| panic!("{turn} {spread} {k}"));
                    assert_eq!(found.len(), 1, "{turn} {spread} {k}");
                    for i in 0..=4 {
                        let p = found[0].point(found[0].range().interval.at(i as f64 / 4.0));
                        let off = (p - *end).cross(Vec3::Z).norm();
                        assert!(off < 1e-14, "{turn} {spread} {k}: {off:e}");
                    }
                    // A line in that plane that comes out from under the
                    // strip touches it where it crosses the strip's end,
                    // and is found there and not the root of a rounding
                    // away: half way up the end, and at its two corners.
                    for (height, lean) in [(5.0, 1.0_f64), (0.0, 0.0), (12.0, 0.6)] {
                        let across = along * lean.cos() + Vec3::Z * lean.sin();
                        let line =
                            Line::new(*end + Vec3::Z * height - across * 1.3, across).unwrap();
                        let span = Interval::new(0.0, 3.1);
                        let met =
                            intersect_curve_surface(&line.into(), span, &strip.clone().into(), TOL);
                        assert!(!met.lies_on, "{turn} {spread} {k} {height}");
                        assert_eq!(met.parameters.len(), 1, "{turn} {spread} {k} {height}");
                        let off = (met.parameters[0] - 1.3).abs();
                        assert!(off < 1e-13, "{turn} {spread} {k} {height}: {off:e}");
                    }
                }
            }
        }
    }

    #[test]
    fn lines_meet_spline_surfaces_where_looking_along_them_finds() {
        // A turned surface, and a wavy one skinned through three curves.
        let wave = |y: f64, lift: f64| {
            let at = |x: f64| Point3::new(x, y, lift * (1.3 * x).sin());
            crate::NurbsCurve::interpolate(&[at(-2.0), at(-1.0), at(0.0), at(1.0), at(2.0)], 3)
                .unwrap()
        };
        let skinned =
            NurbsSurface::skin(&[wave(-1.5, 0.4), wave(0.0, -0.6), wave(1.5, 0.5)], None, 2)
                .unwrap();
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        let mut met = [0, 0];
        let mut settled = 0;
        for (which, spline) in [turned(), skinned].into_iter().enumerate() {
            let surface = Surface::Nurbs(spline.clone());
            for _ in 0..90 {
                let start = Point3::new(5.0 * random(), 5.0 * random(), 2.0 * random());
                let aim = Point3::new(3.5 * random(), 3.5 * random(), random());
                let Some(direction) = (aim - start).normalized() else {
                    continue;
                };
                let span = Interval::new(-1.0, 12.0);
                let Some(direct) = spline.line_meetings(start, direction, span, TOL) else {
                    continue;
                };
                settled += 1;
                for &t in &direct {
                    let p = start + direction * t;
                    assert!(
                        surface.signed_distance(p).abs() < 1e-9,
                        "{start:?} {direction:?}"
                    );
                }
                let line: Curve = Line::new(start, direction).unwrap().into();
                let f = |t: f64| surface.signed_distance(line.point(t));
                let reach = |a: f64, b: f64| 2.0 * line.point(a).distance(line.point(b));
                // Past an edge of the surface the signed distance is zero
                // in the plane that touches the surface at the edge: only
                // the zeros at the surface itself are meetings.
                let looked: Vec<f64> = (roots(&f, &reach, span, 128, TOL).parameters.into_iter())
                    .filter(|&t| {
                        let p = line.point(t);
                        let (u, v) = spline.parameters_of(p);
                        spline.point(u, v).distance(p) < 1e-7
                    })
                    .collect();
                assert_eq!(
                    direct.len(),
                    looked.len(),
                    "{start:?} {direction:?} {direct:?} {looked:?}"
                );
                for (a, b) in direct.iter().zip(&looked) {
                    assert!((a - b).abs() < 1e-6, "{start:?} {direction:?}");
                }
                met[which] += direct.len();
            }
        }
        assert!(
            met[0] > 30 && met[1] > 30 && settled > 170,
            "{met:?} {settled}"
        );
    }

    #[test]
    fn curve_boxes_hold_their_curves() {
        let tilt = Vec3::new(0.3, -0.5, 0.8).normalized().unwrap();
        let along = tilt.cross(Vec3::X).normalized().unwrap();
        let centre = Point3::new(1.0, -2.0, 0.5);
        let circle: Curve = Circle::new(centre, tilt, along, 1.7).unwrap().into();
        let ellipse: Curve = Ellipse::new(centre, tilt, along, 2.5, 0.75).unwrap().into();
        let line: Curve = Line::new(centre, tilt).unwrap().into();
        let spline: Curve =
            crate::NurbsCurve::arc(&Circle::new(centre, tilt, along, 1.7).unwrap(), 0.2, 2.9)
                .unwrap()
                .into();
        for (curve, span) in [
            (&circle, Interval::new(0.0, TAU)),
            (&ellipse, Interval::new(0.0, TAU)),
            (&line, Interval::new(-3.0, 4.5)),
            (&spline, spline.range().interval),
        ] {
            let held = curve.box_over(span).unwrap();
            let mut touched = [false; 6];
            for i in 0..=2000 {
                let p = curve.point(span.at(i as f64 / 2000.0));
                assert!(held.contains(p, 1e-12), "{curve:?}");
                let gaps = [
                    p.x - held.min.x,
                    held.max.x - p.x,
                    p.y - held.min.y,
                    held.max.y - p.y,
                    p.z - held.min.z,
                    held.max.z - p.z,
                ];
                for (side, gap) in touched.iter_mut().zip(gaps) {
                    *side |= gap < 1e-4;
                }
            }
            // The boxes of whole circles, ellipses and lines are tight.
            if !matches!(curve, Curve::Nurbs(_)) {
                assert_eq!(touched, [true; 6], "{curve:?}");
            }
        }
        assert!(line.box_over(Interval::new(0.0, f64::INFINITY)).is_none());

        // A curve whose box is clear of a spline surface's does not meet
        // it, and one that goes through it is still found.
        let surface = Surface::Nurbs(turned());
        let far: Curve = Line::new(Point3::new(4.5, -9.0, 0.0), Vec3::Y)
            .unwrap()
            .into();
        let span = Interval::new(0.0, 18.0);
        let none = intersect_curve_surface(&far, span, &surface, TOL);
        assert!(none.parameters.is_empty() && !none.lies_on);
        let through: Curve = Line::new(Point3::new(3.5, -9.0, 0.0), Vec3::Y)
            .unwrap()
            .into();
        assert_eq!(
            intersect_curve_surface(&through, span, &surface, TOL)
                .parameters
                .len(),
            2
        );
    }

    #[test]
    fn lines_meet_only_the_positive_half_of_a_cone() {
        let cone: Surface = Cone::new(Vec3::ZERO, Vec3::Z, 1., 0.5_f64.atan(), Vec3::X)
            .unwrap()
            .into();
        let hits = |p: Vec3, d: Vec3, lo, hi| {
            let line = Line::new(p, d.normalized().unwrap()).unwrap().into();
            intersect_curve_surface(&line, Interval::new(lo, hi), &cone, TOL)
        };
        // Starting on a small section, both crossings precede the second sample.
        let h = hits(Vec3::new(-0.001, 0., -1.998), Vec3::X, 0., 100.);
        assert_eq!(h.parameters.len(), 2, "{h:?}");
        assert!(h.parameters[0].abs() < 1e-13 && (h.parameters[1] - 0.002).abs() < 1e-13);
        let tangent = hits(Vec3::new(-3., 1., 0.), Vec3::X, 0., 10.);
        assert_eq!(tangent.parameters, vec![3.]);
        assert!(hits(-4. * Vec3::Z, Vec3::X, -3., 3.).parameters.is_empty());
        let axial = hits(2. * Vec3::X, Vec3::Z, -10., 10.);
        assert_eq!(axial.parameters.len(), 1);
        assert!((axial.parameters[0] - 2.).abs() < 1e-13);
        let apex = hits(Vec3::ZERO, Vec3::Z, -10., 10.);
        assert_eq!(apex.parameters.len(), 1);
        assert!((apex.parameters[0] + 2.).abs() < 1e-13);
        let generator = Vec3::X + 2. * Vec3::Z;
        assert!(hits(Vec3::X, generator, -1., 9.).lies_on);
        let partial = hits(Vec3::X, generator, -5., 5.);
        assert!(!partial.lies_on && partial.parameters.len() == 1);
        assert!((partial.parameters[0] + 5_f64.sqrt()).abs() < 1e-13);
        // An oblique tangent, with its nearest point to the axis elsewhere.
        let d = (generator + Vec3::Y).normalized().unwrap();
        for sign in [-1., 1.] {
            let hit = hits(Vec3::X - sign * 12. * d, sign * d, 0., 30.);
            assert_eq!(hit.parameters.len(), 1);
            assert!((hit.parameters[0] - 12.).abs() < 1e-13);
        }
        let ray = hits(-2. * Vec3::X, Vec3::X, 0., f64::INFINITY);
        assert_eq!(ray.parameters, vec![1., 3.]);
        let axial_ray = hits(2. * Vec3::X, Vec3::Z, 0., f64::INFINITY);
        assert_eq!(axial_ray.parameters.len(), 1);
        assert!((axial_ray.parameters[0] - 2.).abs() < 1e-13);
        assert!(hits(Vec3::X, generator, 100., f64::INFINITY).lies_on);
        let parallel = hits(Vec3::ZERO, generator, -5., 5.);
        assert_eq!(parallel.parameters.len(), 1);
        assert!((parallel.parameters[0] + 5_f64.sqrt() / 2.).abs() < 1e-13);
    }

    #[test]
    fn tilted_cone_secants_recover_both_known_points_in_either_direction() {
        let origin = Vec3::new(70., -130., 15.);
        let axis = Vec3::new(-2., 3., 1.).normalized().unwrap();
        let across = axis.cross(Vec3::X).normalized().unwrap();
        for angle in [0.03, 0.65, 1.45] {
            let cone: Surface = Cone::new(origin, axis, 0.2, angle, across).unwrap().into();
            let a = cone.point(0.3, 0.1);
            for turn in [0.01, 0.7, 3.] {
                let b = cone.point(0.3 + turn, 1.2);
                for (p, q) in [(a, b), (b, a)] {
                    let d = (q - p).normalized().unwrap();
                    let line = Line::new(p - 100. * d, d).unwrap().into();
                    let span = Interval::new(0., f64::INFINITY);
                    let hit = intersect_curve_surface(&line, span, &cone, TOL);
                    assert_eq!(hit.parameters.len(), 2, "{angle} {turn} {hit:?}");
                    for (t, point) in hit.parameters.into_iter().zip([p, q]) {
                        // Input rounding moves a grazing root along the ray
                        // by the position error divided by the normal speed.
                        let normal_speed = cone.normal_near(point).unwrap().dot(d).abs();
                        let error = 4. * f64::EPSILON * (origin.norm() + t) / normal_speed;
                        assert!(line.point(t).distance(point) < TOL.max(error));
                        assert!(cone.signed_distance(line.point(t)).abs() < 1e-12);
                    }
                }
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
    fn ellipse_plane_touches_and_short_chords_across_a_seam() {
        let curve = Curve::Ellipse(Ellipse::new(Vec3::ZERO, Vec3::Z, Vec3::X, 3., 1.).unwrap());
        let at = -0.31_f64;
        let n = Vec3::new(at.cos() / 3., at.sin(), 0.).normalized().unwrap();
        let plane = |d| Surface::Plane(Plane::new(curve.point(at) - n * d, n, Vec3::Z).unwrap());
        for shift in [-TAU, 0., TAU] {
            let t = at + shift;
            let span = Interval::new(t - 0.5, t + 0.5);
            let hit = intersect_curve_surface(&curve, span, &plane(0.), TOL);
            assert_eq!(hit.parameters.len(), 1);
            assert!((hit.parameters[0] - t).abs() < 1e-13);
            let chord = intersect_curve_surface(&curve, span, &plane(1e-9), TOL);
            assert_eq!(chord.parameters.len(), 2);
            assert!(chord.parameters[0] < t && chord.parameters[1] > t);
            for u in chord.parameters {
                assert!(plane(1e-9).signed_distance(curve.point(u)).abs() < 1e-13);
            }
        }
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
        // A diametral line meets the ring four times.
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
    fn a_curve_that_comes_to_a_touch_ends_there_whatever_its_last_steps_say() {
        // The round of a rim, a ring, and the round of an upright edge
        // that ends on the rim, a cylinder of the same radius with its
        // axis through the ring's spine. They touch at the two points
        // level with the spine that are nearest to the ring's axis and
        // farthest from it, and cross along two loops through both: four
        // curves, each from one touch to the other. Beside a touch the
        // two lie so close together that the last steps of a curve on its
        // way there tell nothing of its direction.
        for (major, r) in [(6.614943, 0.810943), (3.397, 0.3), (6.3887, 0.5847)] {
            for turn in [0.0, 0.2764, 1.0, 2.5, 4.0_f64] {
                let name = format!("ring {major}, radius {r}, turned {turn}");
                let out = Vec3::new(turn.cos(), turn.sin(), 0.0);
                let centre = Vec3::new(16.669, -1.0, 7.703057);
                let spine = centre + out * major;
                let ring: Surface = Torus::new(centre, Vec3::Z, major, r, Vec3::X)
                    .unwrap()
                    .into();
                let rod: Surface = Cylinder::new(spine - Vec3::Z * spine.z, Vec3::Z, r, -Vec3::Y)
                    .unwrap()
                    .into();
                let touches = [spine - out * r, spine + out * r];
                let window = [
                    Interval::new(0.0, TAU),
                    Interval::new(spine.z - 2.0 * r, spine.z + 2.0 * r),
                ];
                let found = contour(&rod, &ring, window).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(found.len(), 4, "{name}");
                for curve in &found {
                    let Curve::Intersection(curve) = curve else {
                        panic!("{name}: expected an intersection curve");
                    };
                    assert!(!curve.is_closed(), "{name}");
                    let domain = curve.domain();
                    let ends = [curve.point(domain.low), curve.point(domain.high)];
                    let at = |k: usize, end: usize| ends[end].distance(touches[k]) < 1e-9;
                    assert!(
                        at(0, 0) && at(1, 1) || at(1, 0) && at(0, 1),
                        "{name}: {ends:?}"
                    );
                    for i in 0..=200 {
                        let p = curve.point(domain.at(f64::from(i) / 200.0));
                        assert!(rod.signed_distance(p).abs() < 1e-11, "{name}");
                        assert!(ring.signed_distance(p).abs() < 1e-11, "{name}");
                    }
                }
            }
        }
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
        // Equal cylinders meet in two ellipses that cross each other.
        let twin: Surface = Cylinder::new(Vec3::ZERO, Vec3::X, 1.0, Vec3::Y)
            .unwrap()
            .into();
        let window = [Interval::new(0.0, TAU), Interval::new(-2.0, 2.0)];
        let found = curves(&upright, &twin, window);
        assert!(matches!(found[..], [Curve::Ellipse(_), Curve::Ellipse(_)]));
        assert_on_both(&found, &upright, &twin);
    }

    #[test]
    fn nearly_equal_crossing_cylinders_are_followed_out_of_the_window() {
        // The saddles of two cylinders that all but touch, in a window
        // that one of them leaves through a side it was first met on.
        let origin = Vec3::new(-2.0, -3.0, 9.0);
        let s = 0.5_f64.sqrt();
        let outer: Surface = Cylinder::new(origin, Vec3::X, 1.0, Vec3::new(0.0, -s, s))
            .unwrap()
            .into();
        let window = [
            Interval::new(-0.8168140909333462, 0.8168140909333462),
            Interval::new(-0.080000001, 4.080000001),
        ];
        for radius in [0.99, 0.999] {
            let inner: Surface = Cylinder::new(origin, Vec3::Y, radius, Vec3::new(-s, 0.0, s))
                .unwrap()
                .into();
            let found = curves(&outer, &inner, window);
            assert!(!found.is_empty());
            assert_on_both(&found, &outer, &inner);
        }
    }

    /// A rod standing in the hole of a ring, touching it `gap` short of the
    /// one point where the hole is tangent to it, seen turned about.
    fn rod_in_ring(gap: f64, turn: f64) -> [Surface; 2] {
        let axis = Vec3::new(turn.sin(), 0.3 * turn, turn.cos())
            .normalized()
            .unwrap();
        let x = axis.any_perpendicular().unwrap();
        let foot = Vec3::new(3.0, -7.0, 11.0) * turn;
        let rod = Cylinder::new(foot, axis, 36.0, x).unwrap();
        let ring = Torus::new(foot + x * (46.0 + gap) + axis * 23.0, axis, 12.5, 2.5, x).unwrap();
        [rod.into(), ring.into()]
    }

    #[test]
    fn a_rod_that_touches_a_ring_at_one_point_cuts_it_in_two_loops_through_it() {
        for turn in [0.0, 0.7, 2.1] {
            let [rod, ring] = rod_in_ring(0.0, turn);
            let (Surface::Torus(t), Surface::Cylinder(c)) = (&ring, &rod) else {
                unreachable!()
            };
            let at = t.centre - c.x_axis * 10.0;
            let turnaround = Interval::new(0.0, TAU);
            let found = curves(&ring, &rod, [turnaround, turnaround]);
            assert_eq!(found.len(), 2);
            assert_on_both(&found, &ring, &rod);
            for curve in &found {
                let Curve::Intersection(held) = curve else {
                    panic!("a general curve")
                };
                assert_eq!(held.ends_where_surfaces_touch(), [true; 2]);
                let domain = held.domain();
                for t in [domain.low, domain.high] {
                    assert!(held.point(t).distance(at) < 1e-12);
                }
                // The slope the curvatures give, and a steady direction on
                // the way out from the point.
                let slope = ((1.0_f64 / 20.0 + 1.0 / 72.0) * 5.0).sqrt();
                let direction = |t: f64| held.derivs(t).d1.normalized().unwrap();
                let out = direction(domain.low);
                let along = out.dot(c.axis).abs();
                assert!((along - slope / (1.0 + slope * slope).sqrt()).abs() < 1e-10);
                for i in 1..200 {
                    let t = domain.low + domain.length() * 1e-5 * 1.06_f64.powi(i);
                    if t > domain.low + 0.01 * domain.length() {
                        break;
                    }
                    let p = held.point(t);
                    assert!(ring.signed_distance(p).abs() < 1e-13 * 60.0);
                    assert!(rod.signed_distance(p).abs() < 1e-13 * 60.0);
                    assert!(direction(t).distance(out) < 0.2 * p.distance(at) + 1e-9);
                }
            }
        }
    }

    #[test]
    fn a_rod_just_clear_of_the_touch_cuts_the_ring_in_one_loop_or_two() {
        let turnaround = Interval::new(0.0, TAU);
        for gap in [1e-3, 1e-5, 1e-6, 1e-7, 1e-9, 1e-11] {
            let [rod, ring] = rod_in_ring(gap, 0.0);
            assert_eq!(curves(&ring, &rod, [turnaround; 2]).len(), 1, "{gap}");
            let [rod, ring] = rod_in_ring(-gap, 0.0);
            assert_eq!(curves(&ring, &rod, [turnaround; 2]).len(), 2, "-{gap}");
        }
    }

    #[test]
    fn loops_far_smaller_than_the_window_are_found() {
        // A thin cylinder through a wide one, off its axis: two small
        // closed curves where it goes in and comes out, whichever surface
        // the window is on.
        let wide: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 1.0, Vec3::X)
            .unwrap()
            .into();
        let window = [Interval::new(0.0, TAU), Interval::new(-2.0, 2.0)];
        for radius in [0.4, 0.01, 0.001, 1e-5] {
            let thin: Surface = Cylinder::new(Vec3::new(0.0, 0.2, 0.123), Vec3::X, radius, Vec3::Y)
                .unwrap()
                .into();
            for (first, second) in [(&wide, &thin), (&thin, &wide)] {
                let found = curves(first, second, window);
                assert_eq!(found.len(), 2, "radius {radius}");
                let mut sides = Vec::new();
                for curve in &found {
                    let Curve::Intersection(curve) = curve else {
                        panic!("expected an intersection curve");
                    };
                    assert!(curve.is_closed());
                    let side = curve.chart()[0].point.x.signum();
                    sides.push(side);
                    let domain = curve.domain();
                    for i in 0..128 {
                        let p = curve.point(domain.at(i as f64 / 128.0));
                        assert_eq!(p.x.signum(), side);
                        assert!(wide.signed_distance(p).abs() < 1e-12);
                        assert!(thin.signed_distance(p).abs() < 1e-12);
                    }
                }
                sides.sort_by(f64::total_cmp);
                assert_eq!(sides, [-1.0, 1.0]);
            }
        }
        // A small sphere poking through a plane-like part of a torus, a
        // pair with no closed form.
        let torus: Surface = Torus::new(Vec3::ZERO, Vec3::Z, 3.0, 1.0, Vec3::X)
            .unwrap()
            .into();
        let on = torus.point(0.07, 0.1);
        let ball: Surface = Sphere::new(on, 0.004, Vec3::Z, Vec3::X).unwrap().into();
        let window = [Interval::new(0.0, TAU), Interval::new(0.0, TAU)];
        let found = curves(&torus, &ball, window);
        assert_eq!(found.len(), 1);
        assert_on_both(&found, &torus, &ball);
        // Surfaces that stay apart give nothing.
        let out = on + torus.normal(0.07, 0.1).unwrap() * 0.0041;
        let away: Surface = Sphere::new(out, 0.004, Vec3::Z, Vec3::X).unwrap().into();
        assert!(curves(&torus, &away, window).is_empty());
    }
}
