//! Rounds the rim of a flat face whose neighbours all stand alike to it.
//!
//! The edges round a plate's top, a pocket's floor or the foot of a boss lie
//! in one plane, and the walls beyond them stand straight up from it, or all
//! lean by the same draft. There the ball that rolls along the rim keeps its
//! centre at one height, and all that is left to find is a curve in the
//! plane: the rim moved inwards by one distance. That holds whatever the rim
//! is made of, lines, arcs or splines, and wherever two sides meet, smoothly
//! or at a corner.
//!
//! Seen square to the rim every round is the same arc, so a point of it is
//! known by how far it is in from the rim and how far from the face. Rounds
//! that meet at a corner meet where both are as far in from their own sides,
//! which is also where they stop: no ball is needed in the corner, since the
//! upright between the walls stays sharp. Round a sharp inward corner they
//! run on past the ends of their sides to get there. A rim that ends at a wall runs out
//! on that wall in the same way, with the wall itself in place of the second
//! round.
//!
//! The solid is changed in place, a strip of each wall and of the face being
//! given over to the round between them, with no Boolean operation. What is
//! not of this kind is refused.

use super::{outward, surface_of, BlendError};
use crate::query::Probe;
use openkernel_geom::{
    Circle, Curve, Cylinder, Ellipse, KnotVector, Line, NurbsCurve, NurbsSurface, Plane, Sphere,
    Surface, Torus,
};
use openkernel_math::{Point3, Transform, Vec3};
use openkernel_topo::{check, Body, BodyKind, EdgeId, EntityRef, FaceId, FinId, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI};

/// Sines of angles below this are zero.
const FLAT: f64 = 1e-9;

/// The face whose rim is rounded.
struct Cap {
    face: FaceId,
    /// Out of the material.
    normal: Vec3,
    /// A point of its plane.
    origin: Point3,
}

/// A side of the cap, run along with the cap on the left.
#[derive(Clone)]
struct Side {
    edge: EdgeId,
    curve: Curve,
    /// The parameters where it starts and stops, in the way it is run.
    ends: [f64; 2],
    vertices: [VertexId; 2],
    wall: FaceId,
    normal: Vec3,
}

/// A side at a parameter.
struct Step {
    point: Point3,
    d1: Vec3,
    /// Into the cap.
    left: Vec3,
    /// How fast the side turns to the left, per length.
    bend: f64,
}

impl Side {
    fn way(&self) -> f64 {
        (self.ends[1] - self.ends[0]).signum()
    }

    fn at(&self, t: f64) -> Option<Step> {
        let bounded = matches!(self.curve, Curve::Nurbs(_));
        let (low, high) = (
            self.ends[0].min(self.ends[1]),
            self.ends[0].max(self.ends[1]),
        );
        // Beyond the end of a spline it is carried on straight, so that a
        // search may step over the end and come back.
        let held = if bounded { t.clamp(low, high) } else { t };
        let at = self.curve.derivs(held);
        let left = (self.normal.cross(at.d1) * self.way()).normalized()?;
        Some(Step {
            point: at.point + at.d1 * (t - held),
            d1: at.d1,
            left,
            bend: at.d2.dot(left) / at.d1.norm_squared(),
        })
    }

    fn fraction(&self, s: f64) -> f64 {
        self.ends[0] + s * (self.ends[1] - self.ends[0])
    }

    /// How far, in length, a parameter is beyond an end of the side.
    fn beyond(&self, t: f64, end: usize) -> f64 {
        let past = (t - self.ends[end]) * self.way() * if end == 0 { -1.0 } else { 1.0 };
        past * self.at(self.ends[end]).map_or(0.0, |s| s.d1.norm())
    }

    /// Parameters all along the side, close enough together to follow it.
    fn samples(&self) -> Vec<f64> {
        let (low, high) = (
            self.ends[0].min(self.ends[1]),
            self.ends[0].max(self.ends[1]),
        );
        let mut stops = vec![low];
        stops.extend(self.curve.breaks_within(low, high));
        stops.push(high);
        let parts = match self.curve {
            Curve::Line(_) => 24,
            _ if stops.len() > 8 => 8,
            _ => 32,
        };
        let mut all = vec![low];
        for pair in stops.windows(2) {
            all.extend(
                (1..=parts).map(|k| pair[0] + (pair[1] - pair[0]) * k as f64 / parts as f64),
            );
        }
        all
    }

    /// How far a point of the plane is from the side.
    fn distance(&self, q: Point3, samples: &[f64]) -> f64 {
        let far = |t: f64| self.curve.point(t).distance(q);
        let (low, high) = (samples[0], samples[samples.len() - 1]);
        let Some(mut best) = samples
            .iter()
            .copied()
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
        else {
            return f64::INFINITY;
        };
        let mut least = far(best);
        for _ in 0..12 {
            let at = self.curve.derivs(best);
            let gap = at.point - q;
            let slope = at.d1.norm_squared() + gap.dot(at.d2);
            if slope <= 0.0 {
                break;
            }
            let next = (best - gap.dot(at.d1) / slope).clamp(low, high);
            let found = far(next);
            if found >= least {
                break;
            }
            (best, least) = (next, found);
        }
        least
    }
}

/// How a rounded side ends.
#[derive(Clone, Copy, PartialEq)]
enum Join {
    /// The next side carries on smoothly and is rounded too.
    Smooth,
    /// The next side turns away and is rounded too.
    Mitre,
    /// The next side turns back round an inward corner and is rounded too:
    /// both rounds are carried on until they meet.
    Carried,
    /// The next side is not rounded: the round runs out on its wall.
    Stop,
}

/// A corner of the cap where a rounded side starts or stops.
struct Corner {
    vertex: VertexId,
    upright: EdgeId,
    join: Join,
    /// The sides before and after, and which of them are rounded.
    sides: [Side; 2],
    rounded: [bool; 2],
    /// Where the round leaves the upright, and where it reaches the cap.
    low: Point3,
    inner: Point3,
    /// The parameters of the two sides nearest the inner point.
    feet: [f64; 2],
}

/// What the ball does, for every side alike.
#[derive(Clone, Copy)]
struct Ball {
    radius: f64,
    normal: Vec3,
    /// Up from the cap for a hollow edge and down for a convex one: from
    /// the cap to the ball's centre.
    rise: Vec3,
    /// How far the walls lean over the cap, per length they rise.
    lean: f64,
    tolerance: f64,
}

/// How a wall stands on the cap: the way it rises, and how far it leans
/// over the cap per length it does.
#[derive(Clone, Copy)]
struct Stand {
    rise: Vec3,
    lean: f64,
}

impl Stand {
    fn like(&self, other: &Stand) -> bool {
        self.rise.dot(other.rise) > 0.0 && (self.lean - other.lean).abs() <= FLAT
    }
}

/// Seen square to the rim, with lengths in from it and up from the cap.
impl Ball {
    /// How far in from the rim the ball touches the cap, which is also how
    /// far down the wall it touches that.
    fn away(&self) -> f64 {
        self.radius * (self.lean.hypot(1.0) + self.lean)
    }

    /// How far up the ball touches the wall.
    fn height(&self) -> f64 {
        self.radius * (1.0 + self.lean / self.lean.hypot(1.0))
    }

    /// Where the arc starts on the wall, as an angle about the ball's
    /// centre. It ends on the cap at a right angle.
    fn start(&self) -> f64 {
        -self.lean.atan()
    }

    /// The point of the arc at an angle: how far in, and how far up.
    fn arc(&self, angle: f64) -> [f64; 2] {
        [
            self.away() - self.radius * angle.cos(),
            self.radius * (1.0 - angle.sin()),
        ]
    }

    /// The middle of the arc.
    fn middle(&self) -> [f64; 2] {
        self.arc(0.5 * (self.start() + FRAC_PI_2))
    }
}

/// Rounds the edges if they are rims of flat faces with walls alike, or
/// gives back the reason another way of rounding them failed.
pub(super) fn instead(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
    error: BlendError,
) -> Result<Body, BlendError> {
    if matches!(
        error,
        BlendError::BadRadius | BlendError::NotAnEdge(_) | BlendError::Smooth(_)
    ) {
        return Err(error);
    }
    match rounded(body, chosen, radius) {
        Ok(result) => Ok(result),
        // The other way did not know the shape, but the ball does not fit.
        Err(large @ BlendError::TooLarge(_)) if matches!(error, BlendError::Unsupported(..)) => {
            Err(large)
        }
        Err(_) => Err(error),
    }
}

/// Rounds rims of flat faces with walls that stand alike.
pub(super) fn rounded(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Result<Body, BlendError> {
    let first = *chosen.iter().next().ok_or(BlendError::BadRadius)?;
    if body.kind() != BodyKind::Solid {
        return Err(BlendError::Unsupported(
            first,
            "a rim of a body that is not solid",
        ));
    }
    let mut left = chosen.clone();
    let mut rims = Vec::new();
    while !left.is_empty() {
        let (cap, edges) = largest(body, &left, radius).ok_or(BlendError::Unsupported(
            *left.iter().next().expect("some are left"),
            "an edge that is not a rim between a flat face and an even wall",
        ))?;
        left.retain(|e| !edges.contains(e));
        rims.push((cap, edges));
    }
    let mut result = body.clone();
    for (cap, edges) in &rims {
        // An edge of a later rim keeps its name, but not always its length.
        result = one_rim(&result, cap, edges, radius)?;
    }
    if !check(&result).is_empty() {
        return Err(BlendError::Unsupported(
            first,
            "a rim that leaves the body invalid",
        ));
    }
    Ok(result)
}

/// The flat face with the most of the edges as rims, and those edges.
fn largest(body: &Body, edges: &BTreeSet<EdgeId>, radius: f64) -> Option<(Cap, BTreeSet<EdgeId>)> {
    let faces: BTreeSet<FaceId> = edges.iter().flat_map(|&e| body.faces_of_edge(e)).collect();
    let mut best: Option<(Cap, BTreeSet<EdgeId>)> = None;
    for face in faces {
        let Some(cap) = flat(body, face) else {
            continue;
        };
        let held: BTreeSet<EdgeId> = (edges.iter().copied())
            .filter(|&e| {
                body.faces_of_edge(e).contains(&face)
                    && side_of(body, &cap, e).is_some_and(|s| standing(body, &s, radius).is_some())
            })
            .collect();
        if held.len() > best.as_ref().map_or(0, |b| b.1.len()) {
            best = Some((cap, held));
        }
    }
    best
}

fn flat(body: &Body, face: FaceId) -> Option<Cap> {
    let Surface::Plane(Plane { point, .. }) = surface_of(body, face)? else {
        return None;
    };
    Some(Cap {
        face,
        normal: outward(body, face, *point)?,
        origin: *point,
    })
}

/// The fin of an edge on a face, if it has one there and one elsewhere.
fn fins_of(body: &Body, cap: FaceId, edge: EdgeId) -> Option<[FinId; 2]> {
    let &[a, b] = &body.edge(edge).fins[..] else {
        return None;
    };
    match (body.fin_face(a) == cap, body.fin_face(b) == cap) {
        (true, false) => Some([a, b]),
        (false, true) => Some([b, a]),
        _ => None,
    }
}

fn side_of(body: &Body, cap: &Cap, edge: EdgeId) -> Option<Side> {
    let [on_cap, on_wall] = fins_of(body, cap.face, edge)?;
    let (curve, _) = body.edge_curve(edge)?;
    let interval = body.edge_interval(edge)?;
    let [start, end] = body.edge_ends(edge)?;
    if start == end || body.edge(edge).tolerance.is_some() {
        return None;
    }
    let forwards = body.fin(on_cap).sense.is_positive();
    let (ends, vertices) = if forwards {
        ([interval.start, interval.end], [start, end])
    } else {
        ([interval.end, interval.start], [end, start])
    };
    if !(ends[0].is_finite() && ends[1].is_finite() && ends[0] != ends[1]) {
        return None;
    }
    let curve = match curve {
        Curve::Trimmed(trimmed) => trimmed.basis().clone(),
        other => other.clone(),
    };
    Some(Side {
        edge,
        curve,
        ends,
        vertices,
        wall: body.fin_face(on_wall),
        normal: cap.normal,
    })
}

/// How the wall beyond a side stands, if it stands alike all along for as
/// far as the ball reaches: it rises against the cap's normal at a convex
/// edge, and with it at a hollow one.
fn standing(body: &Body, side: &Side, radius: f64) -> Option<Stand> {
    let surface = surface_of(body, side.wall)?;
    let tolerance = body.res_linear();
    let mut stand: Option<Stand> = None;
    for t in side.samples().into_iter().step_by(2) {
        let at = side.at(t)?;
        let out = outward(body, side.wall, at.point)?;
        let across = out.dot(at.left);
        let along = out.cross(at.left).dot(side.normal);
        // A wall that lies almost flat on the cap leaves the ball no room.
        if across.abs() < 0.1 || along.abs() > 1e-6 {
            return None;
        }
        // Material beyond the edge under the cap, or beside it above.
        let rise = side.normal * across.signum();
        let lean = -out.dot(rise) / across;
        let lean = if lean.abs() <= FLAT { 0.0 } else { lean };
        let found = Stand { rise, lean };
        if stand.is_some_and(|s| !s.like(&found)) {
            return None;
        }
        let stand = *stand.get_or_insert(found);
        let height = radius * (1.0 + stand.lean / stand.lean.hypot(1.0));
        for h in [0.5 * height, height] {
            let there = at.point + stand.rise * h + at.left * (stand.lean * h);
            if surface.distance_to(there) > tolerance {
                return None;
            }
        }
    }
    stand
}

/// The parameters of two sides where points moved off them to the left, by
/// `offsets` each, are one point: found from parameters close by.
fn settle(sides: &[Side; 2], from: [f64; 2], offsets: [f64; 2]) -> Option<[f64; 2]> {
    let normal = sides[0].normal;
    let [mut s, mut t] = from;
    let mut last = f64::INFINITY;
    for _ in 0..24 {
        let (a, b) = (sides[0].at(s)?, sides[1].at(t)?);
        let shrink = [1.0 - offsets[0] * a.bend, 1.0 - offsets[1] * b.bend];
        if shrink.iter().any(|&k| k <= 0.0) {
            return None;
        }
        let gap = (b.point + b.left * offsets[1]) - (a.point + a.left * offsets[0]);
        let (u, v) = (a.d1 * shrink[0], b.d1 * shrink[1]);
        let det = u.cross(v).dot(normal);
        if det.abs() <= 1e-12 * u.norm() * v.norm() {
            return None;
        }
        let ds = gap.cross(v).dot(normal) / det;
        let dt = gap.cross(u).dot(normal) / det;
        let size = (ds * a.d1.norm()).abs().max((dt * b.d1.norm()).abs());
        if !size.is_finite() {
            return None;
        }
        s += ds;
        t += dt;
        let scale = offsets[0].max(offsets[1]) + a.point.norm() + b.point.norm();
        if size <= 4.0 * f64::EPSILON * scale || (size >= last && size <= 1e-12 * (1.0 + scale)) {
            return Some([s, t]);
        }
        last = size;
    }
    None
}

impl Corner {
    /// The point of the plane that is `away` in from the rounded sides, or
    /// out from them if that is negative, with the parameters of the sides
    /// there, followed from the corner.
    fn track(sides: &[Side; 2], rounded: [bool; 2], away: f64) -> Option<(Point3, [f64; 2])> {
        let offsets = |share: f64| rounded.map(|r| if r { away * share } else { 0.0 });
        let mut feet = [sides[0].ends[1], sides[1].ends[0]];
        let (mut reached, mut step) = (0.0, 0.25);
        while reached < 1.0 && away != 0.0 {
            let next = if reached + step >= 1.0 - 1e-12 {
                1.0
            } else {
                reached + step
            };
            match settle(sides, feet, offsets(next)) {
                Some(found) => {
                    (feet, reached) = (found, next);
                    step *= 2.0;
                }
                None => {
                    step *= 0.25;
                    if step < 1e-6 {
                        return None;
                    }
                }
            }
        }
        let which = usize::from(!rounded[0]);
        let at = sides[which].at(feet[which])?;
        Some((at.point + at.left * offsets(1.0)[which], feet))
    }

    /// The point of the crossing where the arc has come to `angle` on its
    /// way from the wall to the cap.
    fn crossing(&self, ball: &Ball, angle: f64) -> Option<Point3> {
        let [away, up] = ball.arc(angle);
        let foot = if self.join == Join::Smooth {
            let at = self.sides[0].at(self.sides[0].ends[1])?;
            at.point + at.left * away
        } else {
            Corner::track(&self.sides, self.rounded, away)?.0
        };
        Some(foot + ball.rise * up)
    }

    /// The curve from the upright to the cap between the round and what it
    /// meets at the corner.
    fn curve(&self, ball: &Ball, corner: Point3) -> Option<Curve> {
        let r = ball.radius;
        let across = self.inner - corner;
        let centre = self.inner + ball.rise * r;
        let straight = (self.sides.iter()).all(|s| matches!(s.curve, Curve::Line(_)));
        if self.join == Join::Smooth || straight {
            // The arc, stretched by how much further it is to the corner
            // than to the side. Never shorter than the radius.
            let long = across.norm() * r / ball.away();
            let x = -across.normalized()?;
            let normal = x.cross(-ball.rise).normalized()?;
            if (long - r).abs() <= 1e-3 * ball.tolerance {
                return Circle::new(centre, normal, x, r).ok().map(Curve::Circle);
            }
            return Ellipse::new(centre, normal, x, long, r)
                .ok()
                .map(Curve::Ellipse);
        }
        let start = ball.start();
        let mut parts = 8;
        while parts <= 512 {
            let angle = |k: f64| start + (FRAC_PI_2 - start) * k / parts as f64;
            let points: Vec<Point3> = (0..=parts)
                .map(|k| match k {
                    0 => Some(self.low),
                    k if k == parts => Some(self.inner),
                    k => self.crossing(ball, angle(k as f64)),
                })
                .collect::<Option<_>>()?;
            let curve = NurbsCurve::interpolate(&points, 5).ok()?;
            let close = (0..parts).all(|k| {
                self.crossing(ball, angle(k as f64 + 0.5)).is_some_and(|p| {
                    curve.point(curve.parameter_of(p)).distance(p) <= 0.1 * ball.tolerance
                })
            });
            if close {
                return Some(Curve::Nurbs(curve));
            }
            parts *= 2;
        }
        None
    }
}

/// The round along one side: its surface, which way that faces, and the
/// curves where it touches the wall and the cap.
struct Strip {
    surface: Surface,
    sense: Sense,
    on_wall: Curve,
    /// Nothing where the ball turns on the spot against the cap.
    on_cap: Option<Curve>,
}

fn strip(side: &Side, ball: &Ball) -> Result<Strip, BlendError> {
    let large = BlendError::TooLarge(side.edge);
    let odd = BlendError::Unsupported(side.edge, "a rim whose round could not be fitted");
    let bad = |_| odd.clone();
    let r = ball.radius;
    let (away, height) = (ball.away(), ball.height());
    let lift = ball.rise * r;
    // Where the ball touches the wall, from the edge.
    let touch = |left: Vec3| left * (ball.lean * height) + ball.rise * height;
    let middle = side.at(side.fraction(0.5)).ok_or(odd.clone())?;
    let [half_in, half_up] = ball.middle();
    // Away from the arc in use, so that no seam crosses it.
    let behind = |left: Vec3| (left * (away - half_in) + ball.rise * (r - half_up)) / r;
    let (surface, on_wall, on_cap): (Surface, Curve, Option<Curve>) = match &side.curve {
        Curve::Line(line) => {
            let centre = middle.point + middle.left * away + lift;
            let seam = behind(middle.left);
            (
                Cylinder::new(centre, line.direction, r, seam)
                    .map_err(bad)?
                    .into(),
                Line::new(line.point + touch(middle.left), line.direction)
                    .map_err(bad)?
                    .into(),
                Some(
                    Line::new(line.point + middle.left * away, line.direction)
                        .map_err(bad)?
                        .into(),
                ),
            )
        }
        Curve::Circle(circle) => {
            let radial = (middle.point - circle.centre)
                .normalized()
                .ok_or(odd.clone())?;
            // The ball rolls inside the circle or outside it.
            let inside = radial.dot(middle.left) < 0.0;
            let inwards = |d: f64| circle.radius + if inside { -d } else { d };
            let reach = inwards(away);
            let centre = circle.centre + lift;
            let on_wall = Circle {
                centre: circle.centre + ball.rise * height,
                radius: inwards(ball.lean * height),
                ..*circle
            };
            if reach < -ball.tolerance {
                return Err(large);
            }
            let sweep = (side.ends[1] - side.ends[0]).abs();
            if reach <= ball.tolerance {
                // The ball turns on the spot. Its poles are put level with
                // it, square to the middle of the turn and so out of use.
                if sweep >= PI - 1e-6 {
                    return Err(large);
                }
                let pole = side.normal.cross(radial);
                let ball = Sphere::new(centre, r, pole, -radial).map_err(bad)?;
                (ball.into(), on_wall.into(), None)
            } else {
                let on_cap = Circle {
                    radius: reach,
                    ..*circle
                };
                let torus = Torus::new(centre, side.normal, reach, r, -radial).map_err(bad)?;
                (torus.into(), on_wall.into(), Some(on_cap.into()))
            }
        }
        curve => {
            for t in side.samples() {
                if !side.at(t).is_some_and(|s| 1.0 - away * s.bend > 1e-6) {
                    return Err(large);
                }
            }
            let (low, high) = (
                side.ends[0].min(side.ends[1]),
                side.ends[0].max(side.ends[1]),
            );
            let (values, counts) = offset_knots(curve, low, high).ok_or(odd.clone())?;
            let along = KnotVector::from_distinct(&values, &counts).map_err(bad)?;
            let across = KnotVector::from_distinct(&[0.0, 1.0], &[3, 3]).map_err(bad)?;
            // The arc as a rational quadratic: from the wall, by the edge
            // itself, to the cap.
            let corner = (0.5 * (FRAC_PI_2 - ball.start())).cos();
            let mut value = |u: f64, v: f64| {
                let at = side.at(u)?;
                let parts = [(1.0 - v) * (1.0 - v), 2.0 * v * (1.0 - v) * corner, v * v];
                let weight: f64 = parts.iter().sum();
                let moved = (touch(at.left) * parts[0] + at.left * (away * parts[2])) / weight;
                Some((at.point + moved, weight))
            };
            let surface = NurbsSurface::approximating(
                (5, along),
                (2, across),
                (false, false),
                (true, false),
                0.1 * ball.tolerance,
                &mut value,
            )
            .map_err(bad)?;
            let on_wall = match curve {
                Curve::Nurbs(spline) if ball.lean == 0.0 => {
                    spline.transformed(&Transform::translation(lift))
                }
                _ => surface.iso_curve(true, 0.0).map_err(bad)?,
            };
            let on_cap = surface.iso_curve(true, 1.0).map_err(bad)?;
            (surface.into(), on_wall.into(), Some(on_cap.into()))
        }
    };
    // The round faces away from its ball where material was, and towards
    // the ball where the ball rolled outside the material.
    let half = middle.point + middle.left * half_in + ball.rise * half_up;
    let centre = middle.point + middle.left * away + lift;
    let (u, v) = surface.parameters_of(half);
    let natural = surface.normal(u, v).ok_or(odd)?;
    let convex = ball.rise.dot(ball.normal) < 0.0;
    let out = natural.dot(half - centre) * if convex { 1.0 } else { -1.0 };
    let sense = if out > 0.0 {
        Sense::Positive
    } else {
        Sense::Negative
    };
    Ok(Strip {
        surface,
        sense,
        on_wall,
        on_cap,
    })
}

/// Knots of degree five that can follow a curve moved sideways: where the
/// curve has a knot the moved one is smooth to one order less.
fn offset_knots(curve: &Curve, low: f64, high: f64) -> Option<(Vec<f64>, Vec<usize>)> {
    let (mut values, mut counts) = (vec![low], vec![6]);
    if let Curve::Nurbs(spline) = curve {
        let (knots, repeats) = spline.knots().distinct();
        for (&t, &m) in knots.iter().zip(&repeats) {
            if t > low && t < high {
                let smooth = spline.degree().checked_sub(m)?;
                if smooth == 0 {
                    return None;
                }
                values.push(t);
                counts.push((6usize.saturating_sub(smooth)).clamp(1, 5));
            }
        }
    }
    values.push(high);
    counts.push(6);
    Some((values, counts))
}

/// Rounds the chosen sides of one flat face.
fn one_rim(
    body: &Body,
    cap: &Cap,
    edges: &BTreeSet<EdgeId>,
    radius: f64,
) -> Result<Body, BlendError> {
    let any = *edges.iter().next().expect("a rim has an edge");
    let odd = |edge, why| BlendError::Unsupported(edge, why);
    let tolerance = body.res_linear();
    // Every side of the face, in the order of its loops.
    let mut loops: Vec<Vec<Side>> = Vec::new();
    for &l in &body.face(cap.face).loops {
        let fins = body.loop_(l).fins();
        let touched = fins.iter().any(|&f| edges.contains(&body.fin(f).edge));
        let sides: Option<Vec<Side>> = (fins.iter())
            .map(|&f| side_of(body, cap, body.fin(f).edge))
            .collect();
        match sides {
            Some(sides) if touched => loops.push(sides),
            None if touched => return Err(odd(any, "a rim with a ring or a slit in it")),
            _ => {}
        }
    }
    let mut stand: Option<Stand> = None;
    for side in loops.iter().flatten().filter(|s| edges.contains(&s.edge)) {
        let found =
            standing(body, side, radius).ok_or(odd(side.edge, "a wall that is not even"))?;
        if stand.is_some_and(|s| !s.like(&found)) {
            return Err(odd(side.edge, "a rim with walls that stand differently"));
        }
        stand.get_or_insert(found);
    }
    let stand = stand.ok_or(odd(any, "no rim"))?;
    let ball = Ball {
        radius,
        normal: cap.normal,
        rise: stand.rise,
        lean: stand.lean,
        tolerance,
    };

    let mut corners: BTreeMap<VertexId, Corner> = BTreeMap::new();
    for sides in &loops {
        for (i, next) in sides.iter().enumerate() {
            let side = &sides[(i + sides.len() - 1) % sides.len()];
            let rounded = [side, next].map(|s| edges.contains(&s.edge));
            if rounded == [false; 2] {
                continue;
            }
            let corner = corner_at(body, &ball, [side.clone(), next.clone()], rounded)?;
            if corners.insert(corner.vertex, corner).is_some() {
                return Err(odd(any, "a rim that touches itself"));
            }
        }
    }
    let mut strips: BTreeMap<EdgeId, Strip> = BTreeMap::new();
    for side in loops.iter().flatten().filter(|s| edges.contains(&s.edge)) {
        strips.insert(side.edge, strip(side, &ball)?);
        let ends = side.vertices.map(|v| &corners[&v]);
        // What is left of the side where the ball touches the cap.
        let (from, to) = (ends[0].feet[1], ends[1].feet[0]);
        let length = (to - from) * side.way();
        let turning = strips[&side.edge].on_cap.is_none();
        if turning && ends.iter().any(|c| c.join != Join::Smooth) {
            return Err(odd(side.edge, "a ball that turns on the spot at a corner"));
        }
        if !turning && (length <= 0.0 || ends[0].inner.distance(ends[1].inner) <= tolerance) {
            return Err(BlendError::TooLarge(side.edge));
        }
        // Walls that lean in over the cap get shorter as they rise.
        let left = ends[1].low - ends[0].low;
        let chord = body.position(side.vertices[1]) - body.position(side.vertices[0]);
        let shut = matches!(side.curve, Curve::Line(_)) && left.dot(chord) <= 0.0;
        if shut || left.norm() <= tolerance {
            return Err(BlendError::TooLarge(side.edge));
        }
    }
    clear(body, cap, &ball, &loops, edges, &corners, &strips)?;
    sewn(body, cap, &ball, &loops, edges, corners, strips)
}

fn corner_at(
    body: &Body,
    ball: &Ball,
    sides: [Side; 2],
    rounded: [bool; 2],
) -> Result<Corner, BlendError> {
    let edge = sides[usize::from(!rounded[0])].edge;
    let odd = |why| BlendError::Unsupported(edge, why);
    let large = BlendError::TooLarge(edge);
    let vertex = sides[1].vertices[0];
    let at = body.position(vertex);
    let around = body.edges_at(vertex);
    let others: Vec<EdgeId> = (around.iter().copied())
        .filter(|&e| e != sides[0].edge && e != sides[1].edge)
        .collect();
    let (&[upright], 3) = (&others[..], around.len()) else {
        return Err(odd("a rim's corner without one upright"));
    };
    // The upright goes the way the walls do, and further than the ball.
    let Some((Curve::Line(line), _)) = body.edge_curve(upright) else {
        return Err(odd("a rim's corner whose upright is not straight"));
    };
    let ends = body
        .edge_ends(upright)
        .ok_or(odd("an upright without ends"))?;
    let other = if ends[0] == vertex { ends[1] } else { ends[0] };
    let length = (body.position(other) - at).dot(ball.rise);
    if length <= 0.0 {
        return Err(odd("a rim's corner whose upright goes the other way"));
    }
    let height = ball.height();
    if length <= height + ball.tolerance {
        return Err(large);
    }
    let up = line.direction / line.direction.dot(ball.rise);
    let low = at + up * height;
    let (away, over) = (ball.away(), ball.lean * height);
    // The upright is where the walls meet, so this holds if they do lean
    // alike as far as the ball touches them.
    let agrees = |p: Point3| (p + ball.rise * height).distance(low) <= ball.tolerance;
    let ways = (sides[0].at(sides[0].ends[1])).zip(sides[1].at(sides[1].ends[0]));
    let (before, after) = ways.ok_or(odd("a side with no direction"))?;
    let (a, b) = (before.left, after.left);
    let turn = a.cross(b).dot(ball.normal).atan2(a.dot(b));
    // Smooth if the two sides' rounds would agree to a tolerance.
    let smooth = turn.abs() * ball.radius.max(away) <= 0.5 * ball.tolerance;
    if smooth {
        if rounded != [true; 2] {
            return Err(odd("a rim that stops where it runs on smoothly"));
        }
        let feet = [sides[0].ends[1], sides[1].ends[0]];
        let left = (a + b).normalized().unwrap_or(a);
        if !agrees(at + left * over) {
            return Err(odd("a rim's corner whose upright is off the walls"));
        }
        return Ok(Corner {
            vertex,
            upright,
            join: Join::Smooth,
            inner: at + left * away,
            sides,
            rounded,
            low,
            feet,
        });
    }
    if turn < 0.0 && rounded != [true; 2] {
        return Err(odd("a rim that stops at a sharp inward corner"));
    }
    if turn.abs() > PI - 1e-6 {
        return Err(odd("a rim that turns straight back"));
    }
    let join = if turn < 0.0 {
        Join::Carried
    } else if rounded == [true; 2] {
        Join::Mitre
    } else {
        // The round is seen in section on the wall it stops at.
        let wall = &sides[usize::from(rounded[0])];
        if !standing(body, wall, ball.radius)
            .is_some_and(|s| s.rise.dot(ball.rise) > 0.0 && s.lean == 0.0)
        {
            return Err(odd("a rim that stops at a wall that is not square"));
        }
        Join::Stop
    };
    let (inner, feet) = Corner::track(&sides, rounded, away).ok_or(large.clone())?;
    if !Corner::track(&sides, rounded, over).is_some_and(|(p, _)| agrees(p)) {
        return Err(odd("a rim's corner whose upright is off the walls"));
    }
    // Neither side may be used up. A straight side may be carried on beyond
    // the corner to reach the wall it stops at, and a straight or a round
    // one to meet the next round.
    for (k, side) in sides.iter().enumerate() {
        let used_up = side.beyond(feet[k], k) > -ball.tolerance;
        let carried = side.beyond(feet[k], 1 - k) > ball.tolerance;
        if used_up {
            return Err(large);
        }
        let may = match side.curve {
            Curve::Line(_) => matches!(join, Join::Stop | Join::Carried),
            Curve::Circle(_) => {
                join == Join::Carried && (feet[k] - side.ends[k]).abs() < 2.0 * PI - 1e-6
            }
            _ => false,
        };
        if carried && !may {
            return Err(odd("a rim that would have to be carried on past its end"));
        }
    }
    Ok(Corner {
        vertex,
        upright,
        join,
        sides,
        rounded,
        low,
        inner,
        feet,
    })
}

/// Checks that the strips given over to the round are free of anything else.
fn clear(
    body: &Body,
    cap: &Cap,
    ball: &Ball,
    loops: &[Vec<Side>],
    edges: &BTreeSet<EdgeId>,
    corners: &BTreeMap<VertexId, Corner>,
    strips: &BTreeMap<EdgeId, Strip>,
) -> Result<(), BlendError> {
    let (away, height) = (ball.away(), ball.height());
    let slack = 10.0 * ball.tolerance;
    let chosen: Vec<(&Side, Vec<f64>)> = (loops.iter().flatten())
        .filter(|s| edges.contains(&s.edge))
        .map(|s| (s, s.samples()))
        .collect();
    let level = |p: Point3| p - ball.normal * (p - cap.origin).dot(ball.normal);
    // All that stays of the cap is as far in as the ball touches it from
    // every rounded side, so its new outline is, and the old outline where
    // it is kept.
    let nearer = |q: Point3, than: f64| {
        (chosen.iter()).find(|(side, samples)| side.distance(q, samples) < than - slack)
    };
    let near = |q: Point3| nearer(q, away);
    for (side, _) in &chosen {
        if strips[&side.edge].on_cap.is_none() {
            continue;
        }
        let ends = side.vertices.map(|v| &corners[&v]);
        let (from, to) = (ends[0].feet[1], ends[1].feet[0]);
        let mut stops: Vec<f64> = side.samples();
        for (corner, foot, end) in [(ends[0], from, 0), (ends[1], to, 1)] {
            if corner.join == Join::Carried {
                stops.extend(
                    (0..8).map(|k| side.ends[end] + (foot - side.ends[end]) * f64::from(k) / 8.0),
                );
            }
        }
        stops.retain(|&t| (t - from) * side.way() > 0.0 && (to - t) * side.way() > 0.0);
        for t in stops {
            let at = side.at(t).ok_or(BlendError::TooLarge(side.edge))?;
            if near(at.point + at.left * away).is_some() {
                return Err(BlendError::TooLarge(side.edge));
            }
        }
    }
    // The new outline of the cap, side by side.
    let mut outline: Vec<(EdgeId, Vec<Point3>)> = Vec::new();
    for (side, _) in &chosen {
        let ends = side.vertices.map(|v| &corners[&v]);
        let (from, to) = (ends[0].feet[1], ends[1].feet[0]);
        let parts = match side.curve {
            Curve::Line(_) => 1,
            _ => 64,
        };
        let points: Option<Vec<Point3>> = (0..=parts)
            .map(|k| {
                let at = side.at(from + (to - from) * f64::from(k) / f64::from(parts))?;
                Some(at.point + at.left * away)
            })
            .collect();
        outline.push((side.edge, points.ok_or(BlendError::TooLarge(side.edge))?));
    }
    let crossed = |p: Point3, q: Point3| {
        let turns = |a: Point3, b: Point3, c: Point3| (b - a).cross(c - a).dot(ball.normal);
        (outline.iter()).find(|(_, points)| {
            points.windows(2).any(|w| {
                turns(p, q, w[0]) * turns(p, q, w[1]) < 0.0
                    && turns(w[0], w[1], p) * turns(w[0], w[1], q) < 0.0
            })
        })
    };
    // What the rounds take of the cap beyond the ends of their sides.
    let beyond = |q: Point3| {
        (corners.values())
            .filter(|c| c.join == Join::Carried)
            .find(|c| {
                let from = q - body.position(c.vertex);
                (0..2).all(|k| {
                    let side = &c.sides[k];
                    let ahead = if k == 0 { side.way() } else { -side.way() };
                    let end = side.at(side.ends[1 - k]);
                    let near = side.at(side.curve.parameter_of(q));
                    end.is_some_and(|end| (from.dot(end.d1) * ahead) > 0.0)
                        && near.is_some_and(|s| (q - s.point).dot(s.left) < away - slack)
                })
            })
    };
    for &l in &body.face(cap.face).loops {
        for &fin in body.loop_(l).fins() {
            let edge = body.fin(fin).edge;
            if edges.contains(&edge) {
                continue;
            }
            let line = (body.edge_polyline(edge, 0.01 * ball.radius, 0.1))
                .ok_or(BlendError::Unsupported(edge, "a face with a tolerant edge"))?;
            // An edge next to a round is cut short where the round stops.
            let cuts: Vec<(Point3, Point3)> = (corners.values())
                .filter(|c| c.join == Join::Stop && c.sides.iter().any(|s| s.edge == edge))
                .map(|c| (body.position(c.vertex), c.inner))
                .collect();
            if cuts.is_empty() {
                let flat: Vec<Point3> = line.points.iter().map(|&q| level(q)).collect();
                if let Some((edge, _)) = flat.windows(2).find_map(|w| crossed(w[0], w[1])) {
                    return Err(BlendError::TooLarge(*edge));
                }
                if let Some(corner) = flat.iter().find_map(|&q| beyond(q)) {
                    return Err(BlendError::TooLarge(corner.sides[0].edge));
                }
            }
            for q in line.points {
                let gone = (cuts.iter()).any(|&(from, to)| q.distance(from) <= to.distance(from));
                if let Some((side, _)) = near(level(q)).filter(|_| !gone) {
                    return Err(BlendError::TooLarge(side.edge));
                }
            }
        }
    }
    // Nothing else of a wall may be in the strip the round takes from it.
    let uprights: BTreeSet<EdgeId> = corners.values().map(|c| c.upright).collect();
    let mut walls: BTreeSet<FaceId> = chosen.iter().map(|(s, _)| s.wall).collect();
    for corner in corners.values() {
        walls.extend(corner.sides.iter().map(|s| s.wall));
    }
    for &wall in &walls {
        for &l in &body.face(wall).loops {
            for &fin in body.loop_(l).fins() {
                let edge = body.fin(fin).edge;
                let rim = body.faces_of_edge(edge).contains(&cap.face);
                if rim || uprights.contains(&edge) {
                    continue;
                }
                let line = (body.edge_polyline(edge, 0.01 * ball.radius, 0.1))
                    .ok_or(BlendError::Unsupported(edge, "a face with a tolerant edge"))?;
                for q in line.points {
                    let up = (q - cap.origin).dot(ball.rise);
                    if up < -slack || up > height + slack {
                        continue;
                    }
                    let reach = away.max((ball.lean * height).abs() + 2.0 * slack);
                    if let Some((side, _)) = nearer(level(q), reach) {
                        return Err(BlendError::TooLarge(side.edge));
                    }
                }
            }
        }
    }
    // Nor may any other face come between the edge and the round.
    let probe = Probe::new(body)
        .map_err(|_| BlendError::Unsupported(chosen[0].0.edge, "a body that cannot be probed"))?;
    let [half_in, reach] = ball.middle();
    for (side, _) in &chosen {
        let mut places = Vec::new();
        for k in 0..=8 {
            let at =
                (side.at(side.fraction(k as f64 / 8.0))).ok_or(BlendError::TooLarge(side.edge))?;
            places.push(at.point + at.left * half_in + ball.rise * reach);
        }
        for corner in side.vertices.map(|v| &corners[&v]) {
            if corner.join == Join::Carried {
                let middle = 0.5 * (ball.start() + FRAC_PI_2);
                places
                    .push((corner.crossing(ball, middle)).ok_or(BlendError::TooLarge(side.edge))?);
            }
        }
        for place in places {
            let found = probe.nearest(place);
            let known = |f: FaceId| f == cap.face || walls.contains(&f);
            let ours = match found.on {
                EntityRef::Face(f) => known(f),
                EntityRef::Edge(e) => body.faces_of_edge(e).into_iter().any(known),
                EntityRef::Vertex(v) => (body.edges_at(v).into_iter())
                    .any(|e| body.faces_of_edge(e).into_iter().any(known)),
                _ => false,
            };
            if !ours && found.distance < reach - slack {
                return Err(BlendError::TooLarge(side.edge));
            }
        }
    }
    Ok(())
}

/// Gives an edge a curve whose parameter grows away from the vertex `from`.
fn attach(body: &mut Body, edge: EdgeId, curve: Curve, from: VertexId) {
    let forwards = body.edge_ends(edge).is_some_and(|ends| ends[0] == from);
    let sense = if forwards {
        Sense::Positive
    } else {
        Sense::Negative
    };
    let old = body.edge(edge).curve;
    let curve = body.add_curve(curve, sense);
    body.set_edge_curve(edge, Some(curve));
    if let Some(old) = old {
        body.discard_if_unused(old);
    }
}

/// Changes the body: a new face along every rounded side.
fn sewn(
    body: &Body,
    cap: &Cap,
    ball: &Ball,
    loops: &[Vec<Side>],
    edges: &BTreeSet<EdgeId>,
    corners: BTreeMap<VertexId, Corner>,
    mut strips: BTreeMap<EdgeId, Strip>,
) -> Result<Body, BlendError> {
    let any = *edges.iter().next().expect("a rim has an edge");
    let lost = || BlendError::Unsupported(any, "a rim whose faces could not be parted");
    let mut new = body.clone();
    // The edge from `vertex` to a new vertex on `edge`, and that vertex.
    let part = |new: &mut Body, edge: EdgeId, vertex: VertexId, at: Point3| {
        let (cut, second) = new.split_edge(edge, at);
        let second = second?;
        let first = new.edge_ends(edge)?.contains(&vertex);
        Some((if first { edge } else { second }, cut))
    };
    // The fins before, of and after an edge in its loop on a face.
    let around = |new: &Body, edge: EdgeId, on_cap: bool| -> Option<[FinId; 4]> {
        let fin = fins_of(new, cap.face, edge)?[usize::from(!on_cap)];
        let ring = new.loop_(new.fin(fin).loop_id).fins();
        let (k, n) = (ring.iter().position(|&f| f == fin)?, ring.len());
        Some([
            ring[(k + 2 * n - 2) % n],
            ring[(k + n - 1) % n],
            fin,
            ring[(k + 1) % n],
        ])
    };

    // Down each upright, and across the cap from each corner.
    let mut low: BTreeMap<VertexId, (EdgeId, VertexId)> = BTreeMap::new();
    let mut inner: BTreeMap<VertexId, (EdgeId, VertexId)> = BTreeMap::new();
    for corner in corners.values() {
        let v = corner.vertex;
        low.insert(
            v,
            part(&mut new, corner.upright, v, corner.low).ok_or_else(lost)?,
        );
        if corner.join == Join::Stop {
            let next = corner.sides[usize::from(corner.rounded[0])].edge;
            // Rounds at both its ends may have cut it already.
            let held = (new.edges_at(v).into_iter())
                .find(|&e| {
                    e != corner.sides[usize::from(!corner.rounded[0])].edge
                        && new.faces_of_edge(e).contains(&cap.face)
                })
                .unwrap_or(next);
            inner.insert(v, part(&mut new, held, v, corner.inner).ok_or_else(lost)?);
        } else if strips[&corner.sides[0].edge].on_cap.is_some() {
            let fin = around(&new, corner.sides[0].edge, true).ok_or_else(lost)?[2];
            let at = new.fin(fin).loop_id;
            let made = (new.make_edge_vertex(at, Some(fin), corner.inner)).map_err(|_| lost())?;
            inner.insert(v, made);
        }
    }

    // Along each side: a strip off the wall and a strip off the cap, which
    // become one face when the edge between them goes.
    for sides in loops {
        let n = sides.len();
        let Some(first) = (0..n).find(|&i| {
            let before = &sides[(i + n - 1) % n];
            strips
                .get(&before.edge)
                .map_or(true, |s| s.on_cap.is_some())
        }) else {
            return Err(BlendError::TooLarge(any));
        };
        for side in (0..n).map(|k| &sides[(first + k) % n]) {
            let Some(strip) = strips.remove(&side.edge) else {
                continue;
            };
            let [v0, v1] = side.vertices;
            let forwards = side.way() > 0.0;
            let starts = |ends: [VertexId; 2]| ends[usize::from(!forwards)];
            let [from, _, _, to] = around(&new, side.edge, false).ok_or_else(lost)?;
            let (edge, _) = new.make_edge_face(from, to).map_err(|_| lost())?;
            attach(
                &mut new,
                edge,
                strip.on_wall,
                starts([low[&v0].1, low[&v1].1]),
            );
            let [from, _, own, to] = around(&new, side.edge, true).ok_or_else(lost)?;
            match strip.on_cap {
                Some(curve) => {
                    let (edge, _) = new.make_edge_face(from, to).map_err(|_| lost())?;
                    attach(&mut new, edge, curve, starts([inner[&v0].1, inner[&v1].1]));
                }
                None => {
                    // The ball turns on the spot: both ends of the side
                    // are joined to the one point under it.
                    let (edge, _) = new.make_edge_face(from, own).map_err(|_| lost())?;
                    inner.insert(v1, (edge, inner[&v0].1));
                }
            }
            let face = new.kill_edge_face(side.edge).map_err(|_| lost())?;
            let surface = new.add_surface(strip.surface, Sense::Positive);
            new.set_face_surface(face, Some(surface), strip.sense);
        }
    }

    // Up the upright and across the cap is now one edge at each corner.
    for corner in corners.values() {
        let ((up, foot), (across, _)) = (low[&corner.vertex], inner[&corner.vertex]);
        let heads = [up, across].map(|e| new.edge_ends(e).map(|ends| ends[1] == corner.vertex));
        if heads[0] == heads[1] {
            new.reverse_edge(across);
        }
        new.join_edges(corner.vertex).map_err(|_| lost())?;
        let edge = if new.contains(up) { up } else { across };
        let curve =
            corner
                .curve(ball, body.position(corner.vertex))
                .ok_or(BlendError::Unsupported(
                    any,
                    "a corner of a rim that could not be followed",
                ))?;
        attach(&mut new, edge, curve, foot);
    }
    Ok(new)
}
