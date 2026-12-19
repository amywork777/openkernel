//! Rolling strips, shared vertex balls and G1 seam continuations.
//!
//! Offset supports determine common endpoint balls. Compatible higher-valence
//! supports share one ball; convex planar or spherical supports may split a
//! vertex in the inward parallel core. Mixed corners roll their smaller
//! convexity group first, then continue strips across the new smooth seams.

mod curved;
mod law;
mod mixed;
mod polyhedral;
mod smooth;
mod split;
use super::{contact_parameters, solve, BlendError};
pub use law::{blend_setback_network, blend_variable_network};
use law::{Law, Radii};
use openkernel_geom::{KnotVector, NurbsSurface, Sphere, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{
    Action, Body, BodyKind, EdgeId, EntityRef, Event, FaceId, LoopBoundary, Owner, Sense, VertexId,
};
use smooth::{is_smooth_seam, smooth_corner};
use std::collections::{BTreeMap, BTreeSet};

/// Recognize accurate closed networks and continuations over smooth seams.
/// Ordinary planar corners retain their exact analytic construction.
pub(super) fn try_round(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Option<std::result::Result<Body, BlendError>> {
    if let Some(result) = polyhedral::try_round(body, chosen, radius) {
        return Some(result);
    }
    if let Some(result) = curved::try_round(body, chosen, radius) {
        return Some(result.or_else(|original| {
            split::round(body, chosen, radius, &BTreeSet::new()).map_err(|_| original)
        }));
    }
    if body.kind() != BodyKind::Solid || chosen.len() < 2 {
        return None;
    }
    let mut vertices = BTreeSet::new();
    let mut curved = false;
    for &e in chosen {
        let held = body.edge(e);
        if held.tolerance.is_some() || held.fins.len() != 2 || held.curve.is_none() {
            return None;
        }
        let ends = held.ends?;
        vertices.extend(ends);
        for &fin in &held.fins {
            let f = body.fin_face(fin);
            let s = support(body, f).ok()?;
            curved |= !matches!(s, Surface::Plane(_));
        }
    }
    if !curved
        || vertices.iter().any(|&v| {
            body.vertex(v).tolerance.is_some() || body.edges_at(v).len() < 3 || {
                let around = body.edges_at(v);
                let absent: Vec<_> = around.iter().filter(|e| !chosen.contains(e)).collect();
                !(absent.is_empty()
                    || around.len() == 3 && absent.len() == 1 && is_smooth_seam(body, *absent[0]))
            }
        })
    {
        return None;
    }
    // Preserve exact analytic rims (for example rounded-rectangle lips).
    if chosen.iter().all(|&e| super::analyse(body, e).is_ok())
        && vertices
            .iter()
            .all(|&v| body.edges_at(v).iter().any(|e| !chosen.contains(e)))
    {
        return None;
    }
    let edge = *chosen.first()?;
    if vertices.iter().any(|&v| {
        let sides: Vec<_> = body
            .edges_at(v)
            .iter()
            .filter_map(|&e| inspect(body, e).ok().map(|e| e.side))
            .collect();
        sides
            .first()
            .is_some_and(|first| sides.iter().any(|s| s != first))
    }) {
        return Some(mixed::round(body, chosen, radius));
    }
    Some(
        round(body, &Radii::constant(body, chosen, radius))
            .or_else(|original| {
                split::round(body, chosen, radius, &BTreeSet::new()).map_err(|_| original)
            })
            .map_err(|e| match e {
                Failure::Unsupported(why) => BlendError::Unsupported(edge, why),
                Failure::Overflow => BlendError::TooLarge(edge),
            }),
    )
}

type Result<T> = std::result::Result<T, Failure>;
#[derive(Debug)]
enum Failure {
    Unsupported(&'static str),
    Overflow,
}
impl From<&'static str> for Failure {
    fn from(s: &'static str) -> Self {
        Self::Unsupported(s)
    }
}
fn need<T>(value: Option<T>, why: &'static str) -> Result<T> {
    value.ok_or(Failure::Unsupported(why))
}
fn support(body: &Body, f: FaceId) -> Result<&Surface> {
    need(
        body.face(f)
            .surface
            .and_then(|s| body.surface(s).def.as_basic()),
        "support",
    )
}
#[derive(Clone)]
struct Corner {
    centre: Vec3,
    contacts: BTreeMap<FaceId, Vec3>,
    side: f64,
    radius: f64,
    seam: Option<(EdgeId, [FaceId; 2])>,
}
#[derive(Clone, Copy)]
struct Edge {
    faces: [FaceId; 2],
    ends: [VertexId; 2],
    side: f64,
}
struct Strip {
    edge: Edge,
    patch: NurbsSurface,
    sense: Sense,
}

/// Rails ordered in the source edge's positive direction. Face ownership is
/// local to a segment, so a later G1 handoff need not relabel the whole edge.
#[derive(Clone, Copy)]
struct RailSegment {
    faces: [FaceId; 2],
    edges: [EdgeId; 2],
}

impl RailSegment {
    fn on_face(&self, face: FaceId) -> Option<EdgeId> {
        self.faces
            .iter()
            .position(|&f| f == face)
            .map(|i| self.edges[i])
    }
}

/// Expand in source-fin traversal order, preserving each segment's local
/// ownership guard. A handoff to another face still needs explicit surgery.
fn ordered_rails(
    segments: &[RailSegment],
    face: FaceId,
    sense: Sense,
) -> Result<Vec<(EdgeId, Sense)>> {
    if segments.is_empty() {
        return Err("empty rail chain".into());
    }
    let mut edges = segments
        .iter()
        .map(|segment| Ok((need(segment.on_face(face), "rail face ownership")?, sense)))
        .collect::<Result<Vec<_>>>()?;
    if sense == Sense::Negative {
        edges.reverse();
    }
    Ok(edges)
}

/// Associate each source fin with all of its replacement loop fins. Ranges
/// must partition the new loop exactly; never silently truncate history.
fn descendant_fins<T: Copy>(
    ranges: &[(T, std::ops::Range<usize>)],
    new_fins: &[T],
) -> Result<Vec<(T, Vec<T>)>> {
    let mut next = 0;
    let mut descendants = Vec::with_capacity(ranges.len());
    for (source, range) in ranges {
        if range.start != next || range.end <= range.start || range.end > new_fins.len() {
            return Err("replacement fin partition".into());
        }
        descendants.push((*source, new_fins[range.clone()].to_vec()));
        next = range.end;
    }
    if next != new_fins.len() {
        return Err("unmapped replacement fins".into());
    }
    Ok(descendants)
}

fn inspect(body: &Body, e: EdgeId) -> Result<Edge> {
    let [a, b] = *<&[_; 2]>::try_from(body.edge(e).fins.as_slice()).map_err(|_| "fins")?;
    let faces = [body.fin_face(a), body.fin_face(b)];
    let ends = need(body.edge_ends(e), "ring")?;
    let span = need(body.edge_interval(e), "span")?;
    let curve = need(body.edge_curve(e), "curve")?.0;
    let (p, d) = curve.point_and_derivative(span.at(0.5));
    let normals = faces.map(|f| {
        support(body, f)
            .ok()
            .and_then(|s| s.normal_near(p))
            .map(|n| n * body.face_orientation(f).unwrap().sign())
    });
    let [Some(na), Some(nb)] = normals else {
        return Err("normal".into());
    };
    let along = need((d * (span.end - span.start)).normalized(), "tangent")?;
    let rise = nb.dot(na.cross(along * body.fin(a).sense.sign()));
    if rise.abs() < 1e-6 {
        return Err("smooth".into());
    }
    Ok(Edge {
        faces,
        ends,
        side: if rise < 0. { -1. } else { 1. },
    })
}

fn corner(body: &Body, v: VertexId, faces: &BTreeSet<FaceId>, side: f64, r: f64) -> Result<Corner> {
    corner_at(body, body.position(v), faces, side, r)
}

fn corner_at(
    body: &Body,
    start: Vec3,
    faces: &BTreeSet<FaceId>,
    side: f64,
    r: f64,
) -> Result<Corner> {
    let fs: Vec<_> = faces.iter().copied().collect();
    if fs.len() < 3 {
        return Err("at least three supports required".into());
    }
    let surfaces: Vec<_> = fs
        .iter()
        .map(|&f| support(body, f))
        .collect::<Result<_>>()?;
    let signs: Vec<_> = fs
        .iter()
        .map(|&f| body.face_orientation(f).unwrap().sign())
        .collect();
    let mut c = start;
    for _ in 0..40 {
        let mut ns = vec![Vec3::ZERO; fs.len()];
        let mut rhs = vec![0.; fs.len()];
        for i in 0..fs.len() {
            let (d, n) = surfaces[i].distance_and_normal(c);
            ns[i] = need(n, "corner normal")? * signs[i];
            rhs[i] = side * r - d * signs[i];
        }
        let step = if fs.len() == 3 {
            solve([ns[0], ns[1], ns[2]], [rhs[0], rhs[1], rhs[2]])
        } else {
            let mut rows = [Vec3::ZERO; 3];
            let mut b = [0.; 3];
            for (n, r) in ns.iter().zip(rhs) {
                for (i, x) in [n.x, n.y, n.z].into_iter().enumerate() {
                    rows[i] += *n * x;
                    b[i] += r * x;
                }
            }
            solve(rows, b)
        }
        .ok_or(Failure::Overflow)?;
        if !step.norm().is_finite() {
            return Err(Failure::Overflow);
        }
        c += step;
        if step.norm() < (body.res_linear() * 1e-6).max(32. * f64::EPSILON * c.norm().max(r)) {
            break;
        }
    }
    let mut contacts = BTreeMap::new();
    for i in 0..fs.len() {
        let (u, v) = contact_parameters(surfaces[i], c);
        let p = surfaces[i].point(u, v);
        if (p.distance(c) - r).abs() > 0.01 * body.res_linear()
            || (surfaces[i].distance_and_normal(c).0 * signs[i] - side * r).abs()
                > 0.01 * body.res_linear()
        {
            return Err(Failure::Overflow);
        }
        contacts.insert(fs[i], p);
    }
    Ok(Corner {
        centre: c,
        contacts,
        side,
        radius: r,
        seam: None,
    })
}

fn strip(
    body: &Body,
    id: EdgeId,
    e: Edge,
    corners: &BTreeMap<VertexId, Corner>,
    law: Law,
    centre_guide: Option<&split::Trace>,
    constraints: Option<&BTreeSet<FaceId>>,
) -> Result<Strip> {
    let curve = need(body.edge_curve(id), "curve")?.0;
    let span = need(body.edge_interval(id), "span")?;
    let surfaces = [support(body, e.faces[0])?, support(body, e.faces[1])?];
    let signs = e.faces.map(|f| body.face_orientation(f).unwrap().sign());
    let centres = e.ends.map(|v| corners[&v].centre);
    let chord = centres[1] - centres[0];
    let chord_axis = chord.normalized();
    let transverse = chord_axis.filter(|axis| {
        (centre_guide.is_some() || e.ends.iter().any(|v| corners[v].seam.is_some()))
            && (0..=64).all(|i| {
                curve.derivative(span.at(i as f64 / 64.)).dot(*axis) * (span.end - span.start) > 0.
            })
    });
    if centre_guide.is_some() && transverse.is_none() {
        return Err("nontransverse section guide".into());
    }
    let mut ts = [0.; 2];
    for i in 0..2 {
        let centre = corners[&e.ends[i]].centre;
        if transverse.is_some() || corners[&e.ends[i]].seam.is_some() {
            ts[i] = span.at(i as f64);
            continue;
        }
        let mut t = curve.parameter_of(centre);
        if let Some(period) = curve.range().period() {
            t += ((span.at(i as f64) - t) / period).round() * period;
        }
        for _ in 0..12 {
            let d = curve.derivs(t);
            let f = (centre - d.point).dot(d.d1);
            let df = (centre - d.point).dot(d.d2) - d.d1.norm_squared();
            let speed = d.d1.norm();
            if !speed.is_finite() || speed == 0. || df.abs() <= 1e-12 * speed * speed {
                return Err(Failure::Overflow);
            }
            let step = f / df;
            t -= step;
            if step.abs() * speed < 1e-6 * body.res_linear() {
                break;
            }
        }
        ts[i] = t;
    }
    // A short split edge can magnify a few parameter ulps into a large
    // fractional overrun. Judge endpoint roundoff in model space instead.
    for (i, t) in ts.iter_mut().enumerate() {
        let fraction = (*t - span.start) / (span.end - span.start);
        if (i == 0 && fraction < 0.) || (i == 1 && fraction > 1.) {
            let end = span.at(i as f64);
            if curve.point(*t).distance(curve.point(end)) > body.res_linear() {
                return Err(Failure::Overflow);
            }
            *t = end;
        }
    }
    if (ts[1] - ts[0]) * (span.end - span.start) <= 0. {
        return Err(Failure::Overflow);
    }
    let shift = [0, 1].map(|i| {
        let p = curve.point(ts[i]);
        (corners[&e.ends[i]].centre - p).dot(curve.derivative(ts[i]).normalized().unwrap())
    });
    let rail = crate::rolled::RollingRail::new(curve, ts[0].min(ts[1]), ts[0].max(ts[1]))
        .ok_or(Failure::Overflow)?;
    let domain = if ts[1] > ts[0] {
        [rail.low, rail.high]
    } else {
        [rail.high, rail.low]
    };
    let parameter = |u: f64| rail.parameter(domain[0] + (domain[1] - domain[0]) * u);
    let mut knots = vec![0.];
    knots.extend(
        rail.breaks
            .iter()
            .map(|t| (t - domain[0]) / (domain[1] - domain[0])),
    );
    knots.push(1.);
    knots.sort_by(f64::total_cmp);
    let measure = (!matches!(law, Law::Constant(_))).then(|| {
        law::Measure::new(
            curve,
            ts,
            &knots.iter().map(|&u| parameter(u)).collect::<Vec<_>>(),
        )
    });
    let total = measure.as_ref().map_or(1., |m| m.total);
    let distance_at = |t| measure.as_ref().map_or(0., |m| m.at(t));
    law.check(total)?;
    for distance in law.breaks(total) {
        let (mut low, mut high) = (0., 1.);
        for _ in 0..48 {
            let middle = (low + high) * 0.5;
            if distance_at(parameter(middle)) < distance {
                low = middle;
            } else {
                high = middle;
            }
        }
        knots.push((low + high) * 0.5);
    }
    knots.sort_by(f64::total_cmp);
    knots.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let mut multiplicities = vec![4; knots.len()];
    multiplicities[0] = 6;
    *multiplicities.last_mut().unwrap() = 6;
    let along =
        KnotVector::from_distinct(&knots, &multiplicities).map_err(|_| Failure::Overflow)?;
    let station = |u: f64| -> Option<(Vec3, [Vec3; 2], f64)> {
        let t = parameter(u);
        let distance = distance_at(t);
        let (r, dr) = law.at(distance, total);
        let x = if measure.is_some() {
            distance / total
        } else {
            u
        };
        let blend = x.powi(3) * (10. + x * (-15. + 6. * x));
        let offset = shift[0] + (shift[1] - shift[0]) * blend;
        let offset_rate = (shift[1] - shift[0]) * 30. * x.powi(2) * (1. - x).powi(2) / total;
        let (p, d) = curve.point_and_derivative(t);
        let rail_tangent = d.normalized()?;
        // On short arcs crossing smooth seams, sweeping parallel section
        // planes between the endpoint balls avoids a folded station map.
        // Long/non-monotone rails retain their local normal planes.
        let along = transverse.unwrap_or(rail_tangent);
        let plane_point = if transverse.is_some() {
            centres[0].lerp(centres[1], x)
        } else {
            p
        };
        let plane_offset = if transverse.is_some() { 0. } else { offset };
        let na = surfaces[0].normal_near(p)? * signs[0];
        let nb = surfaces[1].normal_near(p)? * signs[1];
        let lean = 1. + na.dot(nb);
        if lean <= 1e-9 {
            return None;
        }
        let c = if let Some(trace) = centre_guide {
            trace.at(body, x)?
        } else {
            let mut c = if transverse.is_some() {
                plane_point
            } else {
                p + (na + nb) * (e.side * r / lean)
            };
            for _ in 0..40 {
                let mut ns = [along; 3];
                let mut rhs = [(plane_point - c).dot(along) + plane_offset; 3];
                for i in 0..2 {
                    let (d, n) = surfaces[i].distance_and_normal(c);
                    ns[i] = n?;
                    rhs[i] = e.side * r * signs[i] - d;
                }
                let step = solve(ns, rhs)?;
                if !step.norm().is_finite() {
                    return None;
                }
                c += step;
                if step.norm()
                    < (body.res_linear() * 1e-6).max(32. * f64::EPSILON * c.norm().max(r))
                {
                    break;
                }
            }
            c
        };
        if let Some(fs) = constraints {
            for &f in fs {
                let d = support(body, f).ok()?.signed_distance(c)
                    * body.face_orientation(f)?.sign()
                    + r;
                if !d.is_finite() || d > 0.01 * body.res_linear() {
                    return None;
                }
            }
        }
        let contacts = surfaces.map(|s| {
            let (u, v) = contact_parameters(s, c);
            s.point(u, v)
        });
        if !contacts.iter().enumerate().all(|(i, p)| {
            (p.distance(c) - r).abs() < 0.01 * body.res_linear()
                && (surfaces[i].distance_and_normal(c).0 * signs[i] - e.side * r).abs()
                    < 0.01 * body.res_linear()
        }) {
            return None;
        }
        if dr == 0. {
            return Some((c, contacts, r));
        }
        // Characteristic circle of the moving spheres. A great-circle arc
        // about C is tangent only for constant radius; its displaced centre
        // H and smaller radius are essential for variable-radius contacts.
        // Obtain geometric curvature from the supports, not finite
        // differences across the intersection curve's parameter charts.
        let curvature = solve(
            [na, nb, rail_tangent],
            [
                normal_curvature(surfaces[0], p, rail_tangent)? * signs[0],
                normal_curvature(surfaces[1], p, rail_tangent)? * signs[1],
                0.,
            ],
        )?;
        let tangent = transverse.unwrap_or(rail_tangent * (ts[1] - ts[0]).signum());
        let normals = [
            surfaces[0].normal_near(c)? * signs[0],
            surfaces[1].normal_near(c)? * signs[1],
            tangent,
        ];
        let velocity = solve(
            normals,
            [
                e.side * dr,
                e.side * dr,
                if transverse.is_some() {
                    chord.norm() / total
                } else {
                    1. - (c - p).dot(curvature) + offset_rate * (ts[1] - ts[0]).signum()
                },
            ],
        )?;
        let speed2 = velocity.norm_squared();
        if !speed2.is_finite() || speed2 <= dr * dr {
            return None;
        }
        Some((
            c - velocity * (r * dr / speed2),
            contacts,
            r * (1. - dr * dr / speed2).sqrt(),
        ))
    };
    // Adjacent fitted supports agree within the body tolerance, rather than
    // bit-for-bit. Join their shared endpoint sections continuously instead
    // of inserting endpoint point jumps that fitting resolves with tiny knots.
    let section = |(c, touch, r): (Vec3, [Vec3; 2], f64), v: f64| {
        let half = ((touch[0] - c) + (touch[1] - c)) * 0.5;
        let cosine = half.norm() / r;
        if cosine <= 1e-3 {
            return None;
        }
        let between = c * cosine + half / cosine;
        let (b0, b1, b2) = ((1. - v).powi(2), 2. * v * (1. - v), v * v);
        Some((
            touch[0] * b0 + between * b1 + touch[1] * b2,
            b0 + b1 * cosine + b2,
        ))
    };
    // At a G1 seam, constrained projection onto a bounded fitted support
    // can clamp an infinitesimal contact excursion to its boundary. Continue
    // the regular one-sided section through that sub-resolution layer.
    let guard = (32. * body.res_linear() / chord.norm()).clamp(64. * f64::EPSILON, 1e-3);
    // All six continuation stations must stay in the same smooth
    // rail/radius-law span. Limit continuation to the same small fraction
    // of that span as of the whole rail: short setbacks have large higher
    // derivatives, even when all sample stations precede the first knot.
    let guards = [
        guard.min(knots[1] * 1e-3),
        guard.min((1. - knots[knots.len() - 2]) * 1e-3),
    ];
    let mut cache = BTreeMap::new();
    let mut raw = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        if cache.len() >= 65_536 && !cache.contains_key(&u.to_bits()) {
            cache.clear();
        }
        let ball = (*cache.entry(u.to_bits()).or_insert_with(|| station(u)))?;
        section(ball, v)
    };
    let mut regular = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        let end = if u < guards[0] && corners[&e.ends[0]].seam.is_some() {
            Some(0.)
        } else if u > 1. - guards[1] && corners[&e.ends[1]].seam.is_some() {
            Some(1.)
        } else {
            None
        };
        let Some(end) = end else {
            return raw(u, v);
        };
        let guard = guards[end as usize];
        let sign = if end == 0. { 1. } else { -1. };
        let x = (u - end) * sign / guard;
        let mut result = (Vec3::ZERO, 0.);
        // Quintic continuation retains the endpoint derivatives of the
        // variable/setback radius laws, including very short transitions.
        for i in 0..6 {
            let factor = (0..6)
                .filter(|&j| j != i)
                .map(|j| (x - (j + 1) as f64) / (i as f64 - j as f64))
                .product::<f64>();
            let p = raw(end + sign * guard * (i + 1) as f64, v)?;
            result.0 += p.0 * factor;
            result.1 += p.1 * factor;
        }
        Some(result)
    };
    let desired = e.ends.map(|v| {
        let c = &corners[&v];
        (c.centre, e.faces.map(|f| c.contacts[&f]), c.radius)
    });
    for (i, &ball) in desired.iter().enumerate() {
        for j in 0..=16 {
            let a = regular(i as f64, j as f64 / 16.).ok_or(Failure::Overflow)?;
            let b = section(ball, j as f64 / 16.).ok_or(Failure::Overflow)?;
            if (a.0 / a.1).distance(b.0 / b.1) > 0.75 * body.res_linear() {
                return Err(Failure::Overflow);
            }
        }
    }
    let mut arc = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        let (mut weighted, mut weight) = regular(u, v)?;
        let blend = u.powi(3) * (10. + u * (-15. + 6. * u));
        for (i, factor) in [1. - blend, blend].into_iter().enumerate() {
            let a = regular(i as f64, v)?;
            let b = section(desired[i], v)?;
            weighted += (b.0 - a.0) * factor;
            weight += (b.1 - a.1) * factor;
        }
        (weight > 0.).then_some((weighted / weight, weight))
    };
    let patch = NurbsSurface::approximating(
        (5, along),
        (2, KnotVector::bezier(2, 0., 1.).unwrap()),
        (false, false),
        (true, false),
        (0.1 * body.res_linear()).min(
            e.ends
                .iter()
                .map(|v| corners[v].radius)
                .fold(f64::INFINITY, f64::min)
                * 1e-8,
        ),
        &mut arc,
    )
    .map_err(|_| Failure::Overflow)?;
    let p = patch.point(0.5, 0.);
    let n = need(surfaces[0].normal_near(p), "support normal")? * signs[0];
    let facing = need(patch.normal(0.5, 0.), "patch normal")?.dot(n);
    let sense = if facing > 0. {
        Sense::Positive
    } else {
        Sense::Negative
    };
    let mut samples: Vec<_> = (0..=64).map(|i| i as f64 / 64.).collect();
    for i in 0..2 {
        if corners[&e.ends[i]].seam.is_some() {
            for fraction in [0.25, 0.5, 1., 2.] {
                samples.push(if i == 0 {
                    guards[i] * fraction
                } else {
                    1. - guards[i] * fraction
                });
            }
        }
    }
    for u in samples {
        let along = transverse.unwrap_or_else(|| curve.derivative(parameter(u)) * (ts[1] - ts[0]));
        for v in [0., 0.5, 1.] {
            if patch.derivs(u, v).du.dot(along) <= 0. {
                return Err(Failure::Overflow);
            }
        }
        for (j, s) in surfaces.iter().enumerate() {
            let p = patch.point(u, j as f64);
            let n = need(s.normal_near(p), "contact normal")? * signs[j];
            if s.distance_to(p).abs() > body.res_linear()
                || need(patch.normal(u, j as f64), "strip normal")?.dot(n) * sense.sign()
                    < 1. - 2e-10
            {
                return Err(Failure::Overflow);
            }
        }
    }
    Ok(Strip {
        edge: e,
        patch,
        sense,
    })
}

fn round(body: &Body, radii: &Radii) -> Result<Body> {
    let chosen: BTreeSet<_> = radii.edges.keys().copied().collect();
    let mut edges = BTreeMap::new();
    let mut vertices = BTreeMap::<VertexId, Vec<EdgeId>>::new();
    for &e in &chosen {
        let info = inspect(body, e)?;
        for v in info.ends {
            vertices.entry(v).or_default().push(e);
        }
        edges.insert(e, info);
    }
    let mut corners = BTreeMap::new();
    for (&v, incident) in &vertices {
        if incident.len() == 2 {
            corners.insert(
                v,
                smooth_corner(body, v, incident, &edges, radii.vertices[&v])?,
            );
            continue;
        }
        if incident.len() < 3 || body.edges_at(v).len() != incident.len() {
            return Err("complete vertex network required".into());
        }
        let side = edges[&incident[0]].side;
        if incident.iter().any(|e| edges[e].side != side) {
            return Err("mixed corner".into());
        }
        let faces: BTreeSet<_> = incident.iter().flat_map(|e| edges[e].faces).collect();
        if faces.len() != incident.len()
            || faces.iter().any(|f| {
                incident
                    .iter()
                    .filter(|e| edges[e].faces.contains(f))
                    .count()
                    != 2
            })
        {
            return Err("one cyclic face fan required".into());
        }
        corners.insert(v, corner(body, v, &faces, side, radii.vertices[&v])?);
    }
    assemble(
        body,
        radii,
        edges,
        corners,
        &BTreeMap::new(),
        &BTreeMap::new(),
    )
}

fn assemble(
    body: &Body,
    radii: &Radii,
    edges: BTreeMap<EdgeId, Edge>,
    corners: BTreeMap<VertexId, Corner>,
    centre_guides: &BTreeMap<EdgeId, split::Trace>,
    constraints: &BTreeMap<EdgeId, BTreeSet<FaceId>>,
) -> Result<Body> {
    let chosen: BTreeSet<_> = edges.keys().copied().collect();
    let mut vertices = BTreeMap::<VertexId, Vec<EdgeId>>::new();
    for (&e, info) in &edges {
        for v in info.ends {
            vertices.entry(v).or_default().push(e);
        }
    }
    let mut strips = BTreeMap::new();
    for (&e, &info) in &edges {
        strips.insert(
            e,
            strip(
                body,
                e,
                info,
                &corners,
                radii.edges[&e],
                centre_guides.get(&e),
                constraints.get(&e),
            )?,
        );
    }

    // Adjacent strips must agree with each other across a reused section,
    // not merely approximate their individual support normals.
    for (&v, c) in corners.iter().filter(|(_, c)| c.seam.is_some()) {
        let incident = &vertices[&v];
        let [a, b] = [&strips[&incident[0]], &strips[&incident[1]]];
        let ends = [a, b].map(|s| if s.edge.ends[0] == v { 0. } else { 1. });
        let reverse =
            c.contacts[&a.edge.faces[0]].distance(c.contacts[&b.edge.faces[0]]) > body.res_linear();
        for i in 0..=32 {
            let t = i as f64 / 32.;
            let na = need(a.patch.normal(ends[0], t), "seam normal")? * a.sense.sign();
            let nb = need(
                b.patch.normal(ends[1], if reverse { 1. - t } else { t }),
                "seam normal",
            )? * b.sense.sign();
            if na.distance(nb) > 2e-5 {
                return Err(Failure::Overflow);
            }
        }
    }

    let mut images = BTreeMap::<EntityRef, Vec<EntityRef>>::new();
    let mut out = Body::new(BodyKind::Solid);
    out.set_resolution(body.res_size(), body.res_linear())
        .unwrap();
    let mut regions = BTreeMap::new();
    regions.insert(body.exterior(), out.exterior());
    for region in body.regions() {
        if region != body.exterior() {
            regions.insert(region, out.add_region(body.region(region).solid));
        }
    }
    let mut shells = BTreeMap::new();
    for shell in body.shells() {
        shells.insert(shell, out.add_shell(regions[&body.shell(shell).region]));
    }
    let mut surfaces = BTreeMap::new();
    for s in body.surfaces() {
        let old = body.surface(s);
        surfaces.insert(s, out.add_surface(old.def.clone(), old.sense));
    }
    let mut faces = BTreeMap::new();
    for f in body.faces() {
        let old = body.face(f);
        faces.insert(
            f,
            out.add_face(
                old.surface.map(|s| surfaces[&s]),
                old.sense,
                shells[&old.front_shell],
                shells[&old.back_shell],
            ),
        );
    }
    for (&a, &b) in &regions {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &shells {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &surfaces {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &faces {
        images.insert(a.into(), vec![b.into()]);
    }
    let mut vs = BTreeMap::new();
    for v in body.vertices() {
        if !corners.contains_key(&v) {
            let p = out.add_point(body.position(v));
            let new = out.add_vertex(p);
            out.set_vertex_tolerance(new, body.vertex(v).tolerance)
                .unwrap();
            vs.insert(v, new);
            images.insert(v.into(), vec![new.into()]);
            images
                .entry(body.vertex(v).point.into())
                .or_default()
                .push(p.into());
        }
    }
    let mut contacts = BTreeMap::new();
    for (&v, c) in &corners {
        let mut seam_vertex = None;
        for (&f, &position) in &c.contacts {
            let shared = c.seam.is_some_and(|(_, fs)| fs.contains(&f));
            let new = if let Some(v) = seam_vertex.filter(|_| shared) {
                v
            } else {
                let p = out.add_point(position);
                let new = out.add_vertex(p);
                images.entry(v.into()).or_default().push(new.into());
                images
                    .entry(body.vertex(v).point.into())
                    .or_default()
                    .push(p.into());
                if shared {
                    seam_vertex = Some(new);
                    vs.insert(v, new);
                }
                new
            };
            contacts.insert((v, f), new);
        }
    }
    let mut old_edges = BTreeMap::new();
    for e in body.edges() {
        if chosen.contains(&e) {
            continue;
        }
        let old = body.edge(e);
        let curve = if let Some(c) = old.curve {
            let held = body.curve(c);
            let def = if let Some(openkernel_geom::Curve::Trimmed(trim)) = held.def.as_basic() {
                let ends = need(old.ends, "bounded retained edge")?;
                let span = need(body.edge_interval(e), "retained edge interval")?;
                let positions = ends.map(|v| out.position(vs[&v]));
                let moved = [0, 1].map(|i| {
                    positions[i].distance(trim.basis().point(span.at(i as f64))) > body.res_linear()
                });
                if !moved.iter().any(|x| *x) {
                    held.def.clone()
                } else {
                    if !is_smooth_seam(body, e)
                        || (0..2).any(|i| {
                            moved[i]
                                && !corners
                                    .get(&ends[i])
                                    .is_some_and(|c| c.seam.is_some_and(|(edge, _)| edge == e))
                        })
                    {
                        return Err("unrecognized moved trim".into());
                    }
                    let mut ts = [0.; 2];
                    for i in 0..2 {
                        ts[i] = trim.basis().parameter_of(positions[i]);
                        if let Some(period) = trim.basis().range().period() {
                            ts[i] += ((span.at(i as f64) - ts[i]) / period).round() * period;
                        }
                        if !ts[i].is_finite()
                            || trim.basis().point(ts[i]).distance(positions[i]) > body.res_linear()
                        {
                            return Err("retained trim endpoint off basis".into());
                        }
                        let bounded =
                            ts[i].clamp(span.start.min(span.end), span.start.max(span.end));
                        if trim.basis().point(bounded).distance(positions[i]) > body.res_linear() {
                            return Err("retained seam extension".into());
                        }
                        ts[i] = bounded;
                    }
                    if (ts[1] - ts[0]) * (span.end - span.start) <= 0. {
                        return Err(Failure::Overflow);
                    }
                    for i in 0..=32 {
                        let p = trim.basis().point(ts[0] + (ts[1] - ts[0]) * i as f64 / 32.);
                        for f in body.faces_of_edge(e) {
                            let d = support(body, f)?.signed_distance(p);
                            if !d.is_finite() || d.abs() > body.res_linear() {
                                return Err("retained seam leaves supports".into());
                            }
                        }
                    }
                    openkernel_geom::TrimmedCurve::new(
                        trim.basis().clone(),
                        ts[0].min(ts[1]),
                        ts[0].max(ts[1]),
                    )
                    .map_err(|_| Failure::Overflow)?
                    .into()
                }
            } else {
                held.def.clone()
            };
            Some(out.add_curve(def, held.sense))
        } else {
            None
        };
        let new = out.add_edge(old.ends.map(|ends| ends.map(|v| vs[&v])), curve);
        out.set_edge_tolerance(new, old.tolerance).unwrap();
        old_edges.insert(e, new);
        images.insert(e.into(), vec![new.into()]);
        if let (Some(a), Some(b)) = (old.curve, curve) {
            images.entry(a.into()).or_default().push(b.into());
        }
    }
    let mut rails = BTreeMap::<EdgeId, Vec<RailSegment>>::new();
    let mut arcs = BTreeMap::<VertexId, Vec<(openkernel_topo::EdgeId, Sense)>>::new();
    let mut shared_arcs = BTreeMap::new();
    for (&id, s) in &strips {
        let e = s.edge;
        let mut rail_ids = Vec::new();
        for j in 0..2 {
            let c = out.add_curve(s.patch.iso_curve(true, j as f64).unwrap(), Sense::Positive);
            let edge = out.add_edge(Some(e.ends.map(|v| contacts[&(v, e.faces[j])])), Some(c));
            rail_ids.push(edge);
            images.entry(id.into()).or_default().push(edge.into());
            images
                .entry(body.edge(id).curve.unwrap().into())
                .or_default()
                .push(c.into());
        }
        rails.insert(
            id,
            vec![RailSegment {
                faces: e.faces,
                edges: [rail_ids[0], rail_ids[1]],
            }],
        );
        let mut cross = Vec::new();
        let mut cross_senses = Vec::new();
        for i in 0..2 {
            let vertex = e.ends[i];
            let pair = e.faces.map(|f| contacts[&(vertex, f)]);
            let (edge, sense) = if let Some(&edge) = shared_arcs.get(&vertex) {
                let sense = if out.edge_ends(edge) == Some(pair) {
                    Sense::Positive
                } else {
                    Sense::Negative
                };
                (edge, sense)
            } else {
                let c = out.add_curve(s.patch.iso_curve(false, i as f64).unwrap(), Sense::Positive);
                let edge = out.add_edge(Some(pair), Some(c));
                if corners[&vertex].seam.is_some() {
                    shared_arcs.insert(vertex, edge);
                }
                (edge, Sense::Positive)
            };
            cross.push(edge);
            cross_senses.push(sense);
        }
        let support = body.face(e.faces[0]);
        let surf = out.add_surface(s.patch.clone(), Sense::Positive);
        let f = out.add_face(
            Some(surf),
            s.sense,
            shells[&support.front_shell],
            shells[&support.back_shell],
        );
        let start = body.edge(id).fins[0];
        let invert = body.fin(start).sense == Sense::Positive;
        let mut ring = vec![
            (rail_ids[0], Sense::Positive),
            (cross[1], cross_senses[1]),
            (rail_ids[1], Sense::Negative),
            (cross[0], cross_senses[0] * Sense::Negative),
        ];
        if invert {
            ring.reverse();
            for (_, sense) in &mut ring {
                *sense = if *sense == Sense::Positive {
                    Sense::Negative
                } else {
                    Sense::Positive
                };
            }
        }
        for (i, &arc) in cross.iter().enumerate() {
            if corners[&e.ends[i]].seam.is_some() {
                continue;
            }
            let sense = ring.iter().find(|(e, _)| *e == arc).unwrap().1;
            arcs.entry(e.ends[i]).or_default().push((
                arc,
                if sense == Sense::Positive {
                    Sense::Negative
                } else {
                    Sense::Positive
                },
            ));
        }
        out.add_loop(f, &ring)
            .map_err(|_| Failure::Unsupported("strip loop"))?;
    }
    for f in body.faces() {
        for &l in &body.face(f).loops {
            let loop_id = match &body.loop_(l).boundary {
                LoopBoundary::Vertex(v) => {
                    out.add_vertex_loop(faces[&f], *need(vs.get(v), "an isolated selected vertex")?)
                }
                LoopBoundary::Fins(fins) => {
                    let mut ring = Vec::new();
                    let mut ranges = Vec::with_capacity(fins.len());
                    for &h in fins {
                        let fin = body.fin(h);
                        let start = ring.len();
                        if chosen.contains(&fin.edge) {
                            ring.extend(ordered_rails(&rails[&fin.edge], f, fin.sense)?);
                        } else {
                            ring.push((old_edges[&fin.edge], fin.sense));
                        }
                        ranges.push((h, start..ring.len()));
                    }
                    let new = out
                        .add_loop(faces[&f], &ring)
                        .map_err(|_| Failure::Unsupported("wall loop"))?;
                    let new_fins = out.loop_(new).fins().to_vec();
                    for (a, descendants) in descendant_fins(&ranges, &new_fins)? {
                        images.insert(a.into(), descendants.iter().map(|&b| b.into()).collect());
                        if !chosen.contains(&body.fin(a).edge) {
                            if let Some(c) = body.fin(a).curve {
                                let held = body.curve(c);
                                for b in descendants {
                                    let curve = out.add_curve(held.def.clone(), held.sense);
                                    out.set_fin_curve(b, Some(curve));
                                    images.entry(c.into()).or_default().push(curve.into());
                                }
                            }
                        }
                    }
                    new
                }
            };
            images.insert(l.into(), vec![loop_id.into()]);
        }
    }
    for (&old, &new) in &shells {
        let shell = body.shell(old);
        for e in &shell.wire_edges {
            out.add_wire_edge(new, old_edges[e]);
        }
        out.set_acorn_vertex(new, shell.vertex.map(|v| vs[&v]));
    }
    for (&v, c) in &corners {
        if c.seam.is_some() {
            continue;
        }
        let middle = need(
            c.contacts
                .values()
                .map(|p| *p - c.centre)
                .fold(Vec3::ZERO, |a, b| a + b)
                .normalized(),
            "cap middle",
        )?;
        let axis = need(middle.any_perpendicular(), "cap axis")?;
        let sphere =
            Sphere::new(c.centre, c.radius, axis, -middle).map_err(|_| Failure::Overflow)?;
        let surf = out.add_surface(sphere, Sense::Positive);
        let source = body.face(*c.contacts.keys().next().unwrap());
        let f = out.add_face(
            Some(surf),
            if c.side < 0. {
                Sense::Positive
            } else {
                Sense::Negative
            },
            shells[&source.front_shell],
            shells[&source.back_shell],
        );
        let mut remaining = arcs[&v].clone();
        let mut ring = vec![remaining.remove(0)];
        let ends = |edge, sense| {
            let [a, b] = out.edge_ends(edge).unwrap();
            if sense == Sense::Positive {
                [a, b]
            } else {
                [b, a]
            }
        };
        while !remaining.is_empty() {
            let &(e, s) = ring.last().unwrap();
            let end = ends(e, s)[1];
            let i = need(
                remaining.iter().position(|&(e, s)| ends(e, s)[0] == end),
                "cap arc order",
            )?;
            ring.push(remaining.remove(i));
        }
        out.add_loop(f, &ring)
            .map_err(|_| Failure::Unsupported("cap loop"))?;
    }
    annotate(body, &mut out, &images);
    let faults = openkernel_topo::check(&out);
    if !faults.is_empty() {
        return Err(Failure::Overflow);
    }
    Ok(out)
}

/// Preserve ownership and the existing split policy when edges and vertices
/// become several contacts. New strips and caps have no invented attributes.
pub(super) fn annotate(
    source: &Body,
    out: &mut Body,
    images: &BTreeMap<EntityRef, Vec<EntityRef>>,
) {
    let mut defs = BTreeMap::new();
    let mut copy = |out: &mut Body, id, owners: &[Owner]| {
        let attr = source.attribute(id);
        let def = source.attribute_def(attr.def);
        let owners = match (owners.len() > 1, def.action(Event::Split)) {
            (true, Action::Delete) => return,
            (true, Action::Propagate) | (false, _) => owners,
            (true, _) => &owners[..1],
        };
        let Some(def) = *defs
            .entry(attr.def)
            .or_insert_with(|| out.add_attribute_def(def.clone()).ok())
        else {
            return;
        };
        for &owner in owners {
            let _ = out.add_attribute(def, owner, attr.fields.clone());
        }
    };
    for &id in source.attributes_of(Owner::Body) {
        copy(out, id, &[Owner::Body]);
    }
    for (&from, to) in images {
        let owners: Vec<_> = to
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(Owner::Entity)
            .collect();
        for &id in source.attributes_of(from) {
            copy(out, id, &owners);
        }
    }
    for g in source.groups() {
        let held = source.group(g);
        let new = out.add_group(held.kind);
        for member in &held.members {
            for &image in images.get(member).into_iter().flatten() {
                let _ = out.add_to_group(new, image);
            }
        }
        for &id in source.attributes_of(g) {
            copy(out, id, &[Owner::Group(new)]);
        }
    }
}

/// Signed normal curvature of a unit world-space tangent. Analytic supports
/// avoid chart-dependent finite differences; free-form supports use their
/// rational second partials and the first fundamental form.
fn normal_curvature(s: &Surface, p: Vec3, t: Vec3) -> Option<f64> {
    let k = match s {
        Surface::Plane(_) => 0.,
        Surface::Sphere(s) => -1. / s.radius,
        Surface::Cylinder(s) => -(1. - t.dot(s.axis).powi(2)) / s.radius,
        Surface::Cone(s) => {
            let radial = p - s.point - s.axis * (p - s.point).dot(s.axis);
            let around = s.axis.cross(radial.normalized()?);
            -s.cos_half_angle * t.dot(around).powi(2) / radial.norm()
        }
        Surface::Torus(s) => {
            let (u, v) = s.parameters_of(p);
            let d = s.derivs(u, v);
            let rho = s.major_radius + s.minor_radius * v.cos();
            -rho.signum()
                * (v.cos() / rho * t.dot(d.du.normalized()?).powi(2)
                    + t.dot(d.dv.normalized()?).powi(2) / s.minor_radius)
        }
        Surface::Nurbs(s) => {
            let (u, v) = s.parameters_of(p);
            let d = s.derivs2(u, v);
            let a = d.first.du;
            let b = d.first.dv;
            let aa = a.norm_squared();
            let bb = b.norm_squared();
            let ab = a.dot(b);
            let det = aa * bb - ab * ab;
            if det <= 1e-18 * aa * bb {
                return None;
            }
            d.normal_curvature(
                (bb * a.dot(t) - ab * b.dot(t)) / det,
                (aa * b.dot(t) - ab * a.dot(t)) / det,
            )?
        }
        _ => return None,
    };
    k.is_finite().then_some(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{Cone, Cylinder, NurbsDirection, Plane, Torus};
    #[test]
    fn segmented_rails_follow_fin_sense_and_keep_local_face_guards() {
        let mut body = Body::new(BodyKind::Solid);
        let shell = body.add_shell(body.exterior());
        let faces: Vec<_> = (0..3)
            .map(|_| body.add_face(None, Sense::Positive, shell, shell))
            .collect();
        let edges: Vec<_> = (0..6).map(|_| body.add_edge(None, None)).collect();
        let segments: Vec<_> = (0..3)
            .map(|i| RailSegment {
                faces: [faces[0], faces[1]],
                edges: [edges[2 * i], edges[2 * i + 1]],
            })
            .collect();
        for (face, offset) in [(faces[0], 0), (faces[1], 1)] {
            for sense in [Sense::Positive, Sense::Negative] {
                let mut expected: Vec<_> = (0..3).map(|i| (edges[2 * i + offset], sense)).collect();
                if sense == Sense::Negative {
                    expected.reverse();
                }
                assert_eq!(ordered_rails(&segments, face, sense).unwrap(), expected);
            }
        }
        assert!(ordered_rails(&[], faces[0], Sense::Positive).is_err());
        assert!(ordered_rails(&segments, faces[2], Sense::Positive).is_err());
        let mut handoff = segments.clone();
        handoff[1].faces[0] = faces[2];
        for sense in [Sense::Positive, Sense::Negative] {
            assert!(ordered_rails(&handoff, faces[0], sense).is_err());
        }
    }

    #[test]
    fn replacement_fin_history_keeps_every_descendant_in_order() {
        let ranges = [(1, 0..2), (2, 2..3), (3, 3..6)];
        assert_eq!(
            descendant_fins(&ranges, &[10, 11, 12, 13, 14, 15]).unwrap(),
            vec![(1, vec![10, 11]), (2, vec![12]), (3, vec![13, 14, 15])]
        );
        assert!(descendant_fins::<u32>(&[], &[]).unwrap().is_empty());
    }

    #[test]
    fn replacement_fin_history_rejects_missing_overlapping_or_empty_ranges() {
        for ranges in [
            vec![(1, 0..1)],
            vec![(1, 1..3)],
            vec![(1, 0..2), (2, 1..3)],
            vec![(1, 0..0), (2, 0..3)],
            vec![(1, 0..4)],
        ] {
            assert!(descendant_fins(&ranges, &[10, 11, 12]).is_err());
        }
    }

    #[test]
    fn conical_corner_uses_normal_contacts_not_axial_projection() {
        for scale in [0.1, 1., 10.] {
            let cone = Cone::new(Vec3::ZERO, Vec3::Z, 3. * scale, 0.3, Vec3::X).unwrap();
            let foot = cone.derivs(0.7, 2. * scale).point;
            let r = 0.1 * scale;
            let centre = foot - cone.normal(0.7, 2. * scale).unwrap() * r;
            let vertex = Vec3::new(
                centre.x + r,
                centre.y + r,
                ((centre.x + r).hypot(centre.y + r) - cone.radius) * cone.cos_half_angle
                    / cone.sin_half_angle,
            );
            let surfaces: [Surface; 3] = [
                cone.into(),
                Plane::new(centre + Vec3::X * r, Vec3::X, Vec3::Y)
                    .unwrap()
                    .into(),
                Plane::new(centre + Vec3::Y * r, Vec3::Y, Vec3::Z)
                    .unwrap()
                    .into(),
            ];
            let mut body = Body::new(BodyKind::Solid);
            let void = body.add_shell(body.exterior());
            let region = body.add_region(true);
            let solid = body.add_shell(region);
            let faces = surfaces
                .into_iter()
                .map(|s| {
                    let s = body.add_surface(s, Sense::Positive);
                    body.add_face(Some(s), Sense::Positive, void, solid)
                })
                .collect();
            let p = body.add_point(vertex);
            let v = body.add_vertex(p);
            let ball = corner(&body, v, &faces, -1., r).unwrap();
            assert!(ball.centre.distance(centre) < 0.01 * body.res_linear());
            for (f, p) in ball.contacts {
                let s = support(&body, f).unwrap();
                assert!(s.distance_to(p) < 0.01 * body.res_linear());
                assert!((p.distance(ball.centre) - r).abs() < 0.01 * body.res_linear());
                let n = s.normal_near(p).unwrap();
                assert!((p - ball.centre - n * r).norm() < 0.01 * body.res_linear());
            }
        }
    }

    #[test]
    fn support_curvature_matches_normal_variation() {
        let dir = || NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        };
        let rational = NurbsSurface::new(
            dir(),
            dir(),
            vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::new(1., 1., 1.)],
            Some(vec![1., 1.3, 0.8, 1.2]),
        )
        .unwrap();
        let surfaces: Vec<Surface> = vec![
            Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
            Cylinder::new(Vec3::ZERO, Vec3::Z, 7., Vec3::X)
                .unwrap()
                .into(),
            Sphere::new(Vec3::ZERO, 8., Vec3::Z, Vec3::X)
                .unwrap()
                .into(),
            Cone::new(Vec3::ZERO, Vec3::Z, 4., 0.4, Vec3::X)
                .unwrap()
                .into(),
            Torus::new(Vec3::ZERO, Vec3::Z, 10., 2., Vec3::X)
                .unwrap()
                .into(),
            rational.into(),
        ];
        for s in surfaces {
            for (u, v) in [(0.2, 0.3), (0.6, 0.7)] {
                let d = s.derivs(u, v);
                let t = d.du + d.dv * 0.37;
                let h = 1e-5;
                let dn = (s.normal(u + h, v + 0.37 * h).unwrap()
                    - s.normal(u - h, v - 0.37 * h).unwrap())
                    / (2. * h);
                let expected = -dn.dot(t) / t.norm_squared();
                let actual = normal_curvature(&s, d.point, t.normalized().unwrap()).unwrap();
                assert!((actual - expected).abs() < 1e-8, "{actual} vs {expected}");
            }
        }
    }
}
