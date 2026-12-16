//! Rolling a ball round a ring edge between any two faces.
//!
//! A ring edge has no vertices, so rounding it changes nothing but the
//! edge itself: the ball touches each of the two faces along a closed
//! curve, the faces stop at those curves, and between them goes a new
//! face on the surface the ball sweeps. No tool is cut from the body or
//! joined to it, and the faces may be on any surfaces.
//!
//! The swept surface is fitted. At each place along the edge the ball's
//! centre is the point a radius from both faces in the plane across the
//! edge, and the surface there is the arc of the ball between the two
//! points where it touches. The arcs are joined into a B-surface that is
//! quadratic and rational across, so that each is a circular arc, and of
//! degree five along, on knots halved until it is within a fraction of
//! the body's precision of the arcs between those it was fitted to. Its
//! two edges are then curves of constant parameter of it, which lie in
//! the two faces to within that.

use crate::blend::{outward, solve, BlendError};
use openkernel_geom::{Curve, KnotVector, NurbsSurface, Surface};
use openkernel_math::Point3;
use openkernel_topo::{check, Body, EdgeId, FaultCode, LoopBoundary, Sense};

/// The degree of the fitted surface along the edge.
const DEGREE: usize = 5;

/// How many places along the edge the finished blend is looked at.
const PLACES: usize = 96;

type Polylines = std::collections::BTreeMap<EdgeId, Option<openkernel_topo::EdgePolyline>>;

/// Whether an edge has no vertices and a face of its own on either side.
pub(crate) fn is_ring(body: &Body, edge: EdgeId) -> bool {
    let held = body.edge(edge);
    held.ends.is_none()
        && held.curve.is_some()
        && held.fins.len() == 2
        && body.fin_face(held.fins[0]) != body.fin_face(held.fins[1])
}

/// The ball at one place along the edge: its centre, and where it
/// touches the two faces.
#[derive(Clone, Copy)]
struct Station {
    centre: Point3,
    touch: [Point3; 2],
}

struct RollSpan {
    start: f64,
    end: f64,
    from: f64,
    to: f64,
    slopes: [f64; 2],
}
impl RollSpan {
    fn parameter(&self, t: f64) -> f64 {
        let u = ((t - self.start) / (self.end - self.start)).clamp(0., 1.);
        let h = u * u * (3. - 2. * u) + self.slopes[0] * u * (1. - u).powi(2)
            - self.slopes[1] * u * u * (1. - u);
        self.from + (self.to - self.from) * h
    }
}

/// A monotone parameterization with matching speed across intersection charts.
/// Keep the original parameterization on other curves. The surrogate length
/// of each intersection chart makes both endpoint speeds one without changing
/// the rail, and retains C1 joins when fitting a rolling surface.
pub(crate) struct RollingRail {
    pub(crate) low: f64,
    pub(crate) high: f64,
    pub(crate) breaks: Vec<f64>,
    spans: Vec<RollSpan>,
}
impl RollingRail {
    pub(crate) fn new(curve: &Curve, low: f64, high: f64) -> Option<Self> {
        let basis = match curve {
            Curve::Trimmed(t) => t.basis(),
            _ => curve,
        };
        let mut breaks = curve.breaks_within(low, high);
        let mut spans = Vec::new();
        if matches!(basis, Curve::Intersection(_)) {
            let mut cuts = vec![low];
            cuts.extend(&breaks);
            cuts.push(high);
            let mut distance = 0.;
            for pair in cuts.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let left = if b == 0. {
                    -f64::from_bits(1)
                } else {
                    f64::from_bits(if b > 0. {
                        b.to_bits() - 1
                    } else {
                        b.to_bits() + 1
                    })
                };
                let speed = [curve.derivative(a).norm(), curve.derivative(left).norm()];
                if speed.iter().any(|v| !v.is_finite() || *v <= 0.) {
                    return None;
                }
                // A monotone cubic change of parameter gives the rail unit
                // speed at both ends of every chart. Its endpoint slopes are
                // <=1, so it cannot reverse or leave the original interval.
                let length = (b - a) * speed[0].min(speed[1]);
                spans.push(RollSpan {
                    start: distance,
                    end: distance + length,
                    from: a,
                    to: b,
                    slopes: speed.map(|v| length / ((b - a) * v)),
                });
                distance += length;
            }
            breaks = spans.iter().skip(1).map(|s| s.start).collect();
        }
        let (low, high) = spans.last().map_or((low, high), |s| (0., s.end));
        Some(Self {
            low,
            high,
            breaks,
            spans,
        })
    }
    pub(crate) fn parameter(&self, t: f64) -> f64 {
        if self.spans.is_empty() {
            t
        } else {
            let i = self
                .spans
                .partition_point(|s| s.start <= t)
                .saturating_sub(1);
            self.spans[i].parameter(t)
        }
    }
}

/// The body with a ring edge rounded by a ball of the given radius.
pub(crate) fn roll_ring(body: &Body, edge: EdgeId, radius: f64) -> Result<Body, BlendError> {
    roll_ring_checked(body, edge, radius, None)
}

/// A transaction over closed rings. No intermediate body escapes; the same
/// full checker runs once on the completed result. Changed trim loops are
/// checked immediately, so a later roll cannot conceal an earlier overflow.
/// On invalid final topology, replay checked prefixes to retain the original
/// offending-edge diagnostic.
pub(crate) fn roll_rings(body: &Body, edges: &[EdgeId], radius: f64) -> Result<Body, BlendError> {
    let Some(&last) = edges.last() else {
        return Ok(body.clone());
    };
    let mut result = body.clone();
    let mut polylines = Polylines::new();
    for &edge in edges {
        result = roll_ring_checked(&result, edge, radius, Some(&mut polylines))?;
    }
    if validate_ring(&result, last).is_err() {
        result = body.clone();
        for &edge in edges {
            result = roll_ring(body, edge, radius)?;
        }
    }
    Ok(result)
}

fn roll_ring_checked(
    body: &Body,
    edge: EdgeId,
    radius: f64,
    polylines: Option<&mut Polylines>,
) -> Result<Body, BlendError> {
    let unsupported = |what| BlendError::Unsupported(edge, what);
    let held = body.edge(edge);
    let &[fin_a, fin_b] = &held.fins[..] else {
        return Err(unsupported("an edge that does not join two faces"));
    };
    let faces = [body.fin_face(fin_a), body.fin_face(fin_b)];
    let old_curve = held.curve.ok_or(unsupported("a tolerant edge"))?;
    let (curve, _) = body
        .edge_curve(edge)
        .ok_or(unsupported("a tolerant edge"))?;
    let interval = body
        .edge_interval(edge)
        .ok_or(unsupported("an edge without bounds"))?;
    let (low, high) = (
        interval.start.min(interval.end),
        interval.start.max(interval.end),
    );
    let rail = RollingRail::new(curve, low, high).ok_or(BlendError::TooLarge(edge))?;
    let (low, high) = (rail.low, rail.high);
    let breaks = rail.breaks.clone();
    let parameter = |t| rail.parameter(t);
    let surface = |face| body.surface(body.face(face).surface?).def.as_basic();
    let [Some(first), Some(second)] = faces.map(surface) else {
        return Err(unsupported("a face with no surface"));
    };
    let [Some(first_way), Some(second_way)] = faces.map(|face| body.face_orientation(face)) else {
        return Err(unsupported("a face with no surface"));
    };
    let surfaces: [&Surface; 2] = [first, second];
    let signs = [first_way.sign(), second_way.sign()];

    // Convex or concave, as for any edge: the first fin keeps its face on
    // its left seen from outside, and the second face falls away from
    // the first at a convex edge and rises from it at a concave one.
    let (middle, tangent) = curve.point_and_derivative(parameter(0.5 * (low + high)));
    let way = (tangent * (interval.end - interval.start).signum())
        .normalized()
        .ok_or(unsupported("an edge with no direction"))?;
    let normal = |face| outward(body, face, middle).ok_or(unsupported("a face with no normal"));
    let normals = [normal(faces[0])?, normal(faces[1])?];
    let into_first = normals[0].cross(way * body.fin(fin_a).sense.sign());
    let rise = normals[1].dot(into_first);
    if rise.abs() <= 1e-6 {
        return Err(BlendError::Smooth(edge));
    }
    // The centre is a radius behind both faces at a convex edge and in
    // front of both at a concave one.
    let side = if rise < 0.0 { -1.0 } else { 1.0 };

    let station = |t: f64| -> Option<Station> {
        let (point, derivative) = curve.point_and_derivative(parameter(t));
        let along = derivative.normalized()?;
        let out_a = surfaces[0].normal_near(point)? * signs[0];
        let out_b = surfaces[1].normal_near(point)? * signs[1];
        let lean = 1.0 + out_a.dot(out_b);
        if lean <= 1e-9 {
            return None;
        }
        // Newton steps from where the centre would be between planes.
        let mut centre = point + (out_a + out_b) * (side * radius / lean);
        let mut settled = false;
        for _ in 0..40 {
            let mut rows = [along; 3];
            let mut rhs = [(point - centre).dot(along); 3];
            for k in 0..2 {
                let (distance, normal) = surfaces[k].distance_and_normal(centre);
                rows[k] = normal?;
                rhs[k] = side * radius * signs[k] - distance;
            }
            let step = solve(rows, rhs)?;
            centre += step;
            if !step.norm().is_finite() {
                return None;
            }
            if step.norm() <= 1e-12 * (1.0 + centre.norm()) {
                settled = true;
                break;
            }
        }
        let touch = [0, 1].map(|k| {
            let (u, v) = surfaces[k].parameters_of(centre);
            surfaces[k].point(u, v)
        });
        let fits =
            (touch.iter()).all(|q| (q.distance(centre) - radius).abs() <= 1e-9 * (1.0 + radius));
        (settled && fits).then_some(Station { centre, touch })
    };

    // The arc at each place as a quadratic with weights: the two points
    // of touch, and between them the point where the tangents there meet
    // with the cosine of half the arc's angle for its weight.
    // Fit and verification grids revisit the same stations, both across
    // sections and across refinements. Cache solved balls, not approximations
    // to neighboring balls. Bound memory without imposing a geometry limit.
    let mut cache = std::collections::BTreeMap::new();
    let mut arc = |t: f64, s: f64| -> Option<(Point3, f64)> {
        if cache.len() >= 65_536 && !cache.contains_key(&t.to_bits()) {
            cache.clear();
        }
        let held = (*cache.entry(t.to_bits()).or_insert_with(|| station(t)))?;
        let half = ((held.touch[0] - held.centre) + (held.touch[1] - held.centre)) * 0.5;
        let cosine = half.norm() / radius;
        if cosine <= 1e-3 {
            return None;
        }
        let between = held.centre * cosine + half / cosine;
        let (b0, b1, b2) = ((1.0 - s) * (1.0 - s), 2.0 * s * (1.0 - s), s * s);
        let weight = b0 + b1 * cosine + b2;
        let sum = held.touch[0] * b0 + between * b1 + held.touch[1] * b2;
        Some((sum / weight, weight))
    };

    // Knots along the edge: where its curve changes, with one slope
    // across each, and enough others to start from.
    let period = high - low;
    let mut knots: Vec<(f64, usize)> = vec![(low, DEGREE + 1), (high, DEGREE + 1)];
    // C1 basis joins retain one tangent plane across every chart. The
    // rail reparameterization above removes the chart-speed discontinuity
    // instead of hiding it in a C0 surface with mismatched normals.
    for t in breaks {
        knots.push((t, DEGREE - 1));
    }
    for k in 1..8 {
        let t = low + period * k as f64 / 8.0;
        if (knots.iter()).all(|&(held, _)| (held - t).abs() > 1e-3 * period) {
            knots.push((t, 1));
        }
    }
    knots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (values, repeats): (Vec<f64>, Vec<usize>) = knots.into_iter().unzip();
    let build = |_| unsupported("a rolled surface that could not be built");
    let along = KnotVector::from_distinct(&values, &repeats).map_err(build)?;
    let across = KnotVector::bezier(2, 0.0, 1.0).map_err(build)?;
    let size = (body.vertices())
        .map(|v| body.position(v).norm())
        .fold(1.0, f64::max);
    let tolerance = 0.2 * body.res_linear().max(1e-11 * size);
    let blend = NurbsSurface::approximating(
        (DEGREE, along),
        (2, across),
        (true, false),
        (true, false),
        tolerance,
        &mut arc,
    )
    .map_err(|_| BlendError::TooLarge(edge))?;

    // The ball has to go forwards all the way round, facing one way, and
    // touch nothing else that bounds either face.
    let mut centres = Vec::with_capacity(PLACES + 1);
    let mut facing = 0.0;
    for k in 0..PLACES {
        let t = low + period * k as f64 / PLACES as f64;
        let at = station(t).ok_or(BlendError::TooLarge(edge))?;
        let along = curve.derivative(parameter(t));
        let forwards = [0.0, 1.0]
            .iter()
            .all(|&s| blend.derivs(t, s).du.dot(along) > 0.0);
        let normal = blend.normal(t, 0.5).ok_or(BlendError::TooLarge(edge))?;
        let out = normal.dot(blend.point(t, 0.5) - at.centre) * -side;
        if !forwards || out * facing < 0.0 || out == 0.0 {
            return Err(BlendError::TooLarge(edge));
        }
        facing = out;
        centres.push(at.centre);
    }
    centres.push(centres[0]);
    let from_centres = |p: Point3| {
        (centres.windows(2))
            .map(|pair| {
                let (a, d) = (pair[0], pair[1] - pair[0]);
                let s = ((p - a).dot(d) / d.norm_squared()).clamp(0.0, 1.0);
                p.distance(a + d * s)
            })
            .fold(f64::INFINITY, f64::min)
    };
    for face in faces {
        for &ring in &body.face(face).loops {
            let LoopBoundary::Fins(fins) = &body.loop_(ring).boundary else {
                continue;
            };
            for &fin in fins {
                let other = body.fin(fin).edge;
                if other == edge {
                    continue;
                }
                let (Some((curve, _)), Some(interval)) =
                    (body.edge_curve(other), body.edge_interval(other))
                else {
                    return Err(unsupported("a face with a tolerant edge"));
                };
                let near = (0..=24)
                    .any(|k| from_centres(curve.point(interval.at(k as f64 / 24.0))) <= radius);
                if near {
                    return Err(BlendError::TooLarge(edge));
                }
            }
        }
    }

    insert_ring_checked(
        body,
        edge,
        blend,
        body.curve(old_curve).sense,
        facing,
        polylines,
    )
}

pub(crate) fn insert_ring(
    body: &Body,
    edge: EdgeId,
    blend: NurbsSurface,
    curve_sense: Sense,
    facing: f64,
) -> Result<Body, BlendError> {
    insert_ring_checked(body, edge, blend, curve_sense, facing, None)
}

fn insert_ring_checked(
    body: &Body,
    edge: EdgeId,
    blend: NurbsSurface,
    curve_sense: Sense,
    facing: f64,
    polylines: Option<&mut Polylines>,
) -> Result<Body, BlendError> {
    let unsupported = |why| BlendError::Unsupported(edge, why);
    let old_curve = body
        .edge(edge)
        .curve
        .ok_or(unsupported("a tolerant ring"))?;
    let fin_b = body.edge(edge).fins[1];
    let build = |_| unsupported("a ring that failed to close");
    // The first face keeps the edge, on the curve where the ball touches
    // it. The second gets a new ring edge where the ball touches it, and
    // the new face lies between the two.
    let rim = |s: f64| -> Result<Curve, BlendError> {
        let curve = (blend.iso_curve(true, s))
            .and_then(|curve| curve.with_periodic(true))
            .map_err(build)?;
        Ok(Curve::Nurbs(curve))
    };
    let (first_rim, second_rim) = (rim(0.0)?, rim(1.0)?);
    let mut result = body.clone();
    let (new_edge, new_face) = result.make_ring_edge_face(body.fin_face(fin_b));
    result
        .move_loop(body.fin(fin_b).loop_id, new_face)
        .map_err(|_| unsupported("a face whose loop could not be moved"))?;
    let id = result.add_curve(first_rim, curve_sense);
    result.set_edge_curve(edge, Some(id));
    result.discard_if_unused(old_curve);
    // The new edge runs the way the second face's fin ran on the old.
    let id = result.add_curve(second_rim, curve_sense * body.fin(fin_b).sense);
    result.set_edge_curve(new_edge, Some(id));
    let sense = if facing > 0.0 {
        Sense::Positive
    } else {
        Sense::Negative
    };
    let id = result.add_surface(Surface::Nurbs(blend), Sense::Positive);
    result.set_face_surface(new_face, Some(id), sense);
    if let Some(polylines) = polylines {
        // Only these two edges changed geometry or adjacent surfaces. Retain
        // exact samples of every untouched edge, including pole stops, while
        // checking all changed face outlines at the checker's resolution.
        polylines.remove(&edge);
        polylines.remove(&new_edge);
        for face in body.faces_of_edge(edge).into_iter().chain([new_face]) {
            for &l in &result.face(face).loops {
                for &fin in result.loop_(l).fins() {
                    let e = result.fin(fin).edge;
                    polylines.entry(e).or_insert_with(|| {
                        result.edge_polyline(e, f64::INFINITY, std::f64::consts::PI / 12.)
                    });
                }
            }
            if result
                .face_outline_from(face, |e| polylines.get(&e).and_then(Option::as_ref))
                .is_some_and(|outline| outline.validate().is_err())
            {
                return Err(BlendError::TooLarge(edge));
            }
        }
    } else {
        validate_ring(&result, edge)?;
    }
    Ok(result)
}

fn validate_ring(result: &Body, edge: EdgeId) -> Result<(), BlendError> {
    let unsupported = |why| BlendError::Unsupported(edge, why);
    let faults = check(result);
    if faults.iter().any(|f| f.code == FaultCode::LoopOrientation) {
        // The contact ring has crossed another trim: there is no longer
        // one region on the retained side of every loop. This is a
        // clearance overflow, not a new supported junction/cap patch.
        return Err(BlendError::TooLarge(edge));
    }
    if !faults.is_empty() {
        return Err(unsupported("a rolled edge that leaves the body invalid"));
    }
    Ok(())
}
