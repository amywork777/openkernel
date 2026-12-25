//! Corners where convex and concave edges alternate round one vertex.
//!
//! Three convex and three concave straight edges between planes meet at such
//! a corner: three bars leaving the corner of a cube along its edges make
//! one. No ball touches all six faces, so the two families are rolled one
//! after the other, and the order is the caller's choice.
//!
//! Only corners whose faces lie on three planes at right angles are taken
//! here, whatever their size and whichever way they face. At a skew corner
//! the first family's rounds would have to stop on a slant, which the
//! straight blends do not do yet, so such a corner is left to be refused.
//!
//! The first family's rounds cannot run out through the faces at the vertex,
//! which face back along them. They run on through the vertex instead until
//! they cut each other, in three creases that meet at a point. The second
//! family then rolls along what is left of its own edges and on along those
//! creases, between two of the first family's rounds, and its three strips
//! close on the ball that touches all three rounds.
//!
//! Every face and edge of the result is a plane, cylinder, sphere, line,
//! circle or ellipse, apart from the three strips between two cylinders: the
//! ball's centre there runs along the crossing of two larger cylinders, and
//! the surface it sweeps is fitted to within the precision of the body.
use super::{analyse, blend_once, descendants, solve, BlendError, Shape};
use crate::query::Probe;
use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsSurface, Sphere, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, EdgeId, FaceId, FinId, Sense, VertexId};
use std::collections::BTreeSet;

/// Which edges are rolled first where convex and concave edges alternate
/// round a vertex. The family rolled second runs smoothly over the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixedOrder {
    /// Round the convex edges off, then fill the concave ones in. The
    /// middle of the corner is a hollow part of a sphere.
    ConvexFirst,
    /// Fill the concave edges in, then round the convex ones off. The
    /// middle of the corner is a raised part of a sphere.
    ConcaveFirst,
}

/// How far from square, as a sine, the edges at a corner may be.
const SQUARE: f64 = 1e-9;

/// The axis of one of the first family's rounds.
#[derive(Clone, Copy)]
struct Rod {
    point: Point3,
    axis: Vec3,
}

impl Rod {
    fn foot(&self, p: Point3) -> Point3 {
        self.point + self.axis * (p - self.point).dot(self.axis)
    }

    /// Whether a surface is the round about this axis.
    fn carries(&self, surface: &Surface, radius: f64, tol: f64) -> bool {
        let Surface::Cylinder(c) = surface else {
            return false;
        };
        (c.radius - radius).abs() <= tol
            && c.axis.cross(self.axis).norm() <= SQUARE
            && self.foot(c.point).distance(c.point) <= tol
    }
}

struct Fan {
    vertex: VertexId,
    convex: Vec<EdgeId>,
    concave: Vec<EdgeId>,
}

/// The vertex all the chosen edges meet at, if they are its six edges and
/// alternate in convexity between planes.
fn fan(body: &Body, chosen: &BTreeSet<EdgeId>) -> Option<Fan> {
    if chosen.len() != 6 {
        return None;
    }
    let first = *chosen.first()?;
    let vertex = body
        .edge_ends(first)?
        .into_iter()
        .find(|&v| body.edges_at(v).iter().all(|e| chosen.contains(e)))?;
    let around = body.edges_at(vertex);
    if around.len() != 6 {
        return None;
    }
    let (mut convex, mut concave) = (Vec::new(), Vec::new());
    let mut faces: [Vec<FaceId>; 2] = [Vec::new(), Vec::new()];
    let mut ways: [Vec<Vec3>; 2] = [Vec::new(), Vec::new()];
    for edge in around {
        let held = analyse(body, edge).ok()?;
        let Shape::Straight { ends } = held.shape else {
            return None;
        };
        if held.has_round_wall() {
            return None;
        }
        let far = if ends[0] == vertex { ends[1] } else { ends[0] };
        let way = (body.position(far) - body.position(vertex)).normalized()?;
        faces[usize::from(held.convex)].extend(held.faces);
        ways[usize::from(held.convex)].push(way);
        if held.convex {
            convex.push(edge);
        } else {
            concave.push(edge);
        }
    }
    if convex.len() != 3 || concave.len() != 3 {
        return None;
    }
    // Alternating: no face lies between two edges of one kind.
    let distinct = |f: &Vec<FaceId>| f.iter().collect::<BTreeSet<_>>().len() == f.len();
    // Square: the faces lie on three planes at right angles, so each
    // round's edge, run on through the vertex, is an edge of the other
    // kind, and a round stopped flat at the vertex stops on the third
    // plane. A skew corner needs rounds that stop on a slant.
    let [inward, outward] = &ways;
    let square = (0..3).all(|i| outward[i].dot(outward[(i + 1) % 3]).abs() <= SQUARE)
        && (outward.iter()).all(|&out| {
            inward
                .iter()
                .filter(|&&back| (out + back).norm() <= SQUARE)
                .count()
                == 1
        });
    (faces.iter().all(distinct) && square).then_some(Fan {
        vertex,
        convex,
        concave,
    })
}

/// Rounds the six edges of an alternating corner, or `None` if the edges
/// are not such a corner.
pub(super) fn try_round(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
    order: MixedOrder,
) -> Option<Result<Body, BlendError>> {
    let fan = fan(body, chosen)?;
    Some(round(body, &fan, radius, order))
}

fn round(body: &Body, fan: &Fan, radius: f64, order: MixedOrder) -> Result<Body, BlendError> {
    // Whether the first family adds material. The second then removes it.
    let adds = order == MixedOrder::ConcaveFirst;
    let (first, second) = if adds {
        (&fan.concave, &fan.convex)
    } else {
        (&fan.convex, &fan.concave)
    };
    let unsupported = |what| BlendError::Unsupported(first[0], what);
    let tol = body.res_linear();
    let corner = body.position(fan.vertex);

    // The rounds are run on and joined up below without cutting, all
    // within one radius of the corner along each of its three directions.
    // Nothing but the corner's own faces and edges may stand in that cube,
    // or it would be left standing in the way. The cube is searched as
    // balls on a grid, which reach a little beyond it.
    let around: BTreeSet<EdgeId> = first.iter().chain(second).copied().collect();
    let mut beside = BTreeSet::new();
    let mut axes = Vec::with_capacity(3);
    for &edge in &around {
        let held = analyse(body, edge)?;
        beside.extend(held.faces);
        if let (true, Shape::Straight { ends }) = (held.convex, held.shape) {
            let far = ends[usize::from(ends[0] == fan.vertex)];
            axes.extend((body.position(far) - corner).normalized());
        }
    }
    let &[x, y, z] = &axes[..] else {
        return Err(unsupported("an edge of no length"));
    };
    let probe = Probe::new(body).map_err(|_| unsupported("a body that cannot be measured"))?;
    let steps = [-0.75, -0.25, 0.25, 0.75].map(|step| step * radius);
    let reach = 0.25 * 3f64.sqrt() * radius;
    for i in steps {
        for j in steps {
            for k in steps {
                let centre = corner + x * i + y * j + z * k;
                if (probe.nearest_apart_from(centre, &beside, &around))
                    .is_some_and(|near| near.distance < reach - tol)
                {
                    return Err(BlendError::TooLarge(first[0]));
                }
            }
        }
    }

    // The first family, each round stopping flat at the vertex.
    let mut stage = blend_once(body, first, radius)?;

    // Past the vertex each round carries on until it meets the other two.
    let mut rods = Vec::with_capacity(3);
    for &edge in first {
        let held = analyse(body, edge)?;
        let Shape::Straight { ends } = held.shape else {
            return Err(unsupported("an edge that is not straight"));
        };
        let far = if ends[0] == fan.vertex {
            ends[1]
        } else {
            ends[0]
        };
        let on = (corner - body.position(far))
            .normalized()
            .ok_or(BlendError::TooLarge(edge))?;
        let held = held
            .at(body, corner)
            .ok_or(unsupported("a face with no normal"))?;
        rods.push(Rod {
            point: corner + held.to_centre(radius),
            axis: on,
        });
    }
    extend(&mut stage, corner, &rods, radius).ok_or(unsupported(
        "rounds that do not stop flat at an alternating corner",
    ))?;

    // The second family along what is left of its straight edges. Each
    // stops flat where its edge now ends and a crease begins.
    let mut rest = Vec::with_capacity(3);
    for &edge in second {
        let found = descendants(body, edge, &stage);
        let [one] = found[..] else {
            return Err(BlendError::TooLarge(edge));
        };
        rest.push(one);
    }
    stage = blend_once(&stage, &rest, radius)?;

    // The creases between the first family's rounds, and where they meet.
    let found = creases(&stage, &rods, radius, tol);
    let [a, b, c] = found[..] else {
        return Err(unsupported(
            "rounds that do not cut each other in three creases",
        ));
    };
    let meet = (stage.edge_ends(a.edge).into_iter().flatten())
        .find(|v| {
            [b, c]
                .iter()
                .all(|k| stage.edge_ends(k.edge).is_some_and(|e| e.contains(v)))
        })
        .ok_or(unsupported("creases that do not meet at a point"))?;
    let top = stage.position(meet);

    // The ball that touches all three rounds from outside them.
    let away = (rods.iter())
        .filter_map(|r| (top - r.foot(top)).normalized())
        .fold(Vec3::ZERO, |sum, v| sum + v)
        .normalized()
        .ok_or(unsupported("rounds with no common side"))?;
    let all: Vec<&Rod> = rods.iter().collect();
    let ball = settle(top + away * radius, &all, None, 2.0 * radius)
        .ok_or(BlendError::TooLarge(first[0]))?;
    let contacts: Vec<Point3> = rods.iter().map(|r| (ball + r.foot(ball)) * 0.5).collect();

    // The strips the ball sweeps on its way from the end of each straight
    // blend to the middle, each fitted before the body is changed.
    let found = [a, b, c];
    let mut strips = Vec::with_capacity(3);
    for crease in found {
        let pair = crease.rods.map(|k| rods[k]);
        strips.push(
            sweep(&stage, crease.edge, meet, pair, ball, radius)
                .ok_or(BlendError::TooLarge(first[0]))?,
        );
    }
    let stage = dock(
        stage, found, &strips, &rods, meet, ball, &contacts, radius, !adds,
    )
    .ok_or(unsupported(
        "an alternating corner whose faces do not join up",
    ))?;
    if !openkernel_topo::check(&stage).is_empty() {
        return Err(unsupported("an alternating corner that does not close"));
    }
    Ok(stage)
}

/// Runs the three rounds on from where they stopped flat at the corner
/// until they cut each other.
///
/// Each flat end is the round's section, between its arc and the two
/// edges of the other kind it stopped on, and the three share those edges
/// and the corner. Past the corner the rounds cross in three arcs of
/// ellipses that meet at one point, so each flat end becomes more of its
/// round, each shared edge the crease between two rounds, and the corner
/// the point where the creases meet. Nothing is cut: the faces, edges and
/// vertex are already joined up the right way.
fn extend(stage: &mut Body, corner: Point3, rods: &[Rod], radius: f64) -> Option<()> {
    let tol = stage.res_linear();
    let vertex = stage
        .vertices()
        .find(|&v| stage.position(v).distance(corner) <= tol)?;
    // The axes cross at one point, and the creases meet on the corner's
    // side of it, one radius from each axis.
    let hub = rods[0].foot(rods[1].point);
    if rods.iter().any(|r| r.foot(hub).distance(hub) > tol) {
        return None;
    }
    let all: Vec<&Rod> = rods.iter().collect();
    let top = settle(hub + (corner - hub) * 0.75, &all, None, radius)?;

    let shared = stage.edges_at(vertex);
    if shared.len() != 3 {
        return None;
    }
    let mut ends: Vec<FaceId> = shared
        .iter()
        .flat_map(|&e| stage.faces_of_edge(e))
        .collect();
    ends.sort();
    ends.dedup();
    if ends.len() != 3 {
        return None;
    }
    for end in ends {
        let &[ring] = &stage.face(end).loops[..] else {
            return None;
        };
        let arcs: Vec<EdgeId> = (stage.loop_(ring).fins().iter())
            .map(|&fin| stage.fin(fin).edge)
            .filter(|e| !shared.contains(e))
            .collect();
        let &[arc] = &arcs[..] else {
            return None;
        };
        let faces = stage.faces_of_edge(arc);
        let round = *faces.iter().find(|&&f| f != end)?;
        rod_of(stage, round, rods, radius, tol)?;
        let held = stage.surface(stage.face(round).surface?);
        let (def, way) = (held.def.clone(), held.sense);
        let sense = stage.face(round).sense;
        let kept = stage.kill_edge_face(arc).ok()?;
        let surface = stage.add_surface(def, way);
        stage.set_face_surface(kept, Some(surface), sense);
    }
    for edge in shared {
        let [a, b] = stage.edge_ends(edge)?;
        let begin = stage.position(if a == vertex { b } else { a });
        // The crease is half the crossing of two equal cylinders: an
        // ellipse about the point their axes cross at, through the end
        // the two rounds already share.
        let major = (begin - hub).normalized()?;
        let rise = top - hub;
        let minor = (rise - major * rise.dot(major)).normalized()?;
        let crease =
            Ellipse::new(hub, major.cross(minor), major, begin.distance(hub), radius).ok()?;
        let at = rise
            .dot(minor)
            .atan2(rise.dot(major) * radius / begin.distance(hub));
        if crease.point(at).distance(top) > tol {
            return None;
        }
        for face in stage.faces_of_edge(edge) {
            let rod = rods[rod_of(stage, face, rods, radius, tol)?];
            let mid = crease.point(0.5 * at);
            if (rod.foot(mid).distance(mid) - radius).abs() > tol {
                return None;
            }
        }
        let curve = stage.add_curve(Curve::Ellipse(crease), sense(b == vertex));
        stage.set_edge_curve(edge, Some(curve));
    }
    let point = stage.vertex(vertex).point;
    stage.set_point_position(point, top);
    Some(())
}

#[derive(Clone, Copy)]
struct Crease {
    edge: EdgeId,
    rods: [usize; 2],
}

/// Which rod's round a face is on.
fn rod_of(body: &Body, face: FaceId, rods: &[Rod], radius: f64, tol: f64) -> Option<usize> {
    let surface = body.surface(body.face(face).surface?).def.as_basic()?;
    rods.iter().position(|r| r.carries(surface, radius, tol))
}

/// The edges between two different rounds of the first family.
fn creases(body: &Body, rods: &[Rod], radius: f64, tol: f64) -> Vec<Crease> {
    body.edges()
        .filter_map(|edge| {
            let &[f, g] = &body.faces_of_edge(edge)[..] else {
                return None;
            };
            let i = rod_of(body, f, rods, radius, tol)?;
            let j = rod_of(body, g, rods, radius, tol)?;
            (i != j).then_some(Crease { edge, rods: [i, j] })
        })
        .collect()
}

/// A point at distance `reach` from each rod, and on the plane through
/// `gauge.1` with normal `gauge.0` when two rods are given.
fn settle(
    start: Point3,
    rods: &[&Rod],
    gauge: Option<(Vec3, Point3)>,
    reach: f64,
) -> Option<Point3> {
    let mut c = start;
    for _ in 0..60 {
        let mut rows = [Vec3::ZERO; 3];
        let mut rhs = [0.0; 3];
        let mut k = 0;
        for rod in rods {
            let radial = c - rod.foot(c);
            let d = radial.norm();
            *rows.get_mut(k)? = radial / d;
            rhs[k] = reach - d;
            k += 1;
        }
        if let Some((normal, through)) = gauge {
            *rows.get_mut(k)? = normal;
            rhs[k] = (through - c).dot(normal);
            k += 1;
        }
        if k != 3 {
            return None;
        }
        let step = solve(rows, rhs)?;
        if !step.norm().is_finite() {
            return None;
        }
        c += step;
        if step.norm() <= 32.0 * f64::EPSILON * (c.norm() + reach) {
            return Some(c);
        }
    }
    None
}

/// The surface the ball sweeps as it rolls between two rounds from the
/// far end of a crease, where a straight blend stopped, to the middle,
/// where it touches the third round as well. Across the strip the first
/// round's contact is at 0 and the second's at 1.
struct Swept {
    patch: NurbsSurface,
    /// The ball's centre half way, to tell the strip's sides apart.
    centre: Point3,
}

fn sweep(
    body: &Body,
    edge: EdgeId,
    meet: VertexId,
    rods: [Rod; 2],
    ball: Point3,
    radius: f64,
) -> Option<Swept> {
    let tol = body.res_linear();
    let [a, b] = body.edge_ends(edge)?;
    let far = if a == meet { b } else { a };
    // The ball where the crease begins, in the plane square to the crease:
    // the straight blend that stopped there left its section in that plane.
    let (curve, _) = body.edge_curve(edge)?;
    let span = body.edge_interval(edge)?;
    let begin = body.position(far);
    let along = curve
        .derivs(if far == a { span.start } else { span.end })
        .d1
        .normalized()?;
    let out = (rods.iter())
        .filter_map(|r| (begin - r.foot(begin)).normalized())
        .fold(Vec3::ZERO, |sum, v| sum + v)
        .normalized()?;
    let pair = [&rods[0], &rods[1]];
    let reach = 2.0 * radius;
    let first = settle(begin + out * radius, &pair, Some((along, begin)), reach)?;
    // Stations are told apart by how far along the chord they are.
    let chord = (ball - first).normalized()?;
    let distance = ball.distance(first);
    let centre = |s: f64| {
        settle(
            first + (ball - first) * s,
            &pair,
            Some((chord, first + chord * (distance * s))),
            reach,
        )
    };
    let value = |s: f64, v: f64| -> Option<Point3> {
        let c = centre(s)?;
        let [p, q] = [0, 1].map(|k| ((c + rods[k].foot(c)) * 0.5 - c) / radius);
        let angle = p.dot(q).clamp(-1.0, 1.0).acos();
        let sine = angle.sin();
        if sine < 1e-9 {
            return None;
        }
        Some(c + (p * ((1.0 - v) * angle).sin() + q * (v * angle).sin()) * (radius / sine))
    };
    let knots = || KnotVector::new([vec![0.0; 7], vec![1.0; 7]].concat()).ok();
    // Every station is exact, so the fit can be as close as the radius
    // asks: a strip this far off its ball turns its normals by some twenty
    // times as much over the radius, and they are to agree with the rounds'
    // to one part in ten million.
    let fit = (0.1 * tol).min(1e-9 * radius);
    let patch = NurbsSurface::approximating(
        (6, knots()?),
        (6, knots()?),
        (false, false),
        (true, true),
        fit,
        &mut |s, v| Some((value(s, v)?, 1.0)),
    )
    .ok()?;
    Some(Swept {
        patch,
        centre: centre(0.5)?,
    })
}

/// The fins of the loop a fin is in, turned so that it comes first.
fn ring_from(body: &Body, fin: FinId) -> Option<Vec<FinId>> {
    let mut ring = body.loop_(body.fin(fin).loop_id).fins().to_vec();
    let at = ring.iter().position(|&f| f == fin)?;
    ring.rotate_left(at);
    Some(ring)
}

fn sense(forward: bool) -> Sense {
    if forward {
        Sense::Positive
    } else {
        Sense::Negative
    }
}

/// Puts the three strips and the part of the ball between them in, in
/// place of the creases, the parts of the rounds between each crease and
/// where the ball touched, and the flat ends the straight blends left.
/// `fills` says whether the strips add material.
#[allow(clippy::too_many_arguments)]
fn dock(
    mut out: Body,
    creases: [Crease; 3],
    strips: &[Swept],
    rods: &[Rod],
    meet: VertexId,
    ball: Point3,
    contacts: &[Point3],
    radius: f64,
    fills: bool,
) -> Option<Body> {
    let tol = out.res_linear();
    let near = |p: Point3, q: Point3| p.distance(q) <= 64.0 * tol;
    // Each round loses what lies between its two creases and the two
    // lines of contact, which meet where the ball in the middle touches it.
    let mut flats: Vec<EdgeId> = Vec::with_capacity(6);
    let mut stations = Vec::with_capacity(3);
    for crease in creases {
        let [a, b] = out.edge_ends(crease.edge)?;
        stations.push(if a == meet { b } else { a });
    }
    for (i, rod) in rods.iter().enumerate() {
        let on: Vec<usize> = (0..3).filter(|&j| creases[j].rods.contains(&i)).collect();
        let &[j, k] = &on[..] else {
            return None;
        };
        let face = (out.faces_of_edge(creases[j].edge).into_iter())
            .find(|&f| rod_of(&out, f, &[*rod], radius, tol) == Some(0))?;
        // The two creases follow each other round this face, in one
        // order or the other, with a flat end's edge either side.
        let fin_on = |out: &Body, edge: EdgeId| {
            (out.edge(edge).fins.iter().copied()).find(|&f| out.fin_face(f) == face)
        };
        let (fj, fk) = (
            fin_on(&out, creases[j].edge)?,
            fin_on(&out, creases[k].edge)?,
        );
        let ring = ring_from(&out, fj)?;
        let n = ring.len();
        if n < 6 {
            return None;
        }
        // p is the crease met first going round, q the second.
        let (p, q, start) = if ring[1] == fk {
            (j, k, 0)
        } else if ring[n - 1] == fk {
            (k, j, n - 1)
        } else {
            return None;
        };
        let at = |offset: usize| ring[(start + n + offset - 2) % n];
        let (before, flat_p, flat_q) = (at(0), at(1), at(4));
        flats.extend([out.fin(flat_p).edge, out.fin(flat_q).edge]);
        let (contact, _) = out.make_edge_face(before, flat_q).ok()?;
        let (_, second) = out.split_edge(contact, contacts[i]);
        for (edge, crease, forward) in [(contact, p, true), (second?, q, false)] {
            let side = creases[crease].rods.iter().position(|&r| r == i)?;
            let rail = strips[crease].patch.iso_curve(true, side as f64).ok()?;
            let [from, to] = out.edge_ends(edge)?;
            let (low, high) = if forward { (from, to) } else { (to, from) };
            if !near(out.position(low), rail.point(0.0))
                || !near(out.position(high), rail.point(1.0))
            {
                return None;
            }
            let curve = out.add_curve(Curve::Nurbs(rail), sense(forward));
            out.set_edge_curve(edge, Some(curve));
        }
    }
    // One face out of the three parts of the rounds and the three flat
    // ends. Two creases join the parts and the third is left hanging from
    // the meeting point; at the end of each crease one edge of the flat
    // end joins it on and the other is left hanging.
    out.kill_edge_face(creases[0].edge).ok()?;
    let mut face = out.kill_edge_face(creases[1].edge).ok()?;
    out.kill_edge_vertex(creases[2].edge).ok()?;
    for &station in &stations {
        let at: Vec<EdgeId> = (flats.iter().copied())
            .filter(|&e| out.contains(e) && out.edge_ends(e).is_some_and(|v| v.contains(&station)))
            .collect();
        let &[joins, hangs] = &at[..] else {
            return None;
        };
        face = out.kill_edge_face(joins).ok()?;
        out.kill_edge_vertex(hangs).ok()?;
    }
    // Each strip is cut off along the arc of the ball between its two
    // contacts. What is left is the part of the ball between the strips.
    let facing = |centre: Point3, at: Point3| (centre - at) * if fills { 1.0 } else { -1.0 };
    for (j, crease) in creases.iter().enumerate() {
        let patch = &strips[j].patch;
        // The arc the straight blend left at the far end of this strip.
        let (low, high) = (patch.point(0.0, 0.0), patch.point(0.0, 1.0));
        let arc = (out
            .loop_(*out.face(face).loops.first()?)
            .fins()
            .iter()
            .copied())
        .find(|&f| {
            let Some([a, b]) = out.edge_ends(out.fin(f).edge) else {
                return false;
            };
            let (p, q) = (out.position(a), out.position(b));
            near(p, low) && near(q, high) || near(p, high) && near(q, low)
        })?;
        let ring = ring_from(&out, arc)?;
        let n = ring.len();
        if n < 5 {
            return None;
        }
        let (edge, strip) = out.make_edge_face(ring[n - 2], ring[1]).ok()?;
        let [from, to] = out.edge_ends(edge)?;
        let (p, q) = (out.position(from), out.position(to));
        if !crease
            .rods
            .iter()
            .all(|&r| near(p, contacts[r]) || near(q, contacts[r]))
        {
            return None;
        }
        let normal = (p - ball).cross(q - ball).normalized()?;
        let circle = Circle::new(ball, normal, (p - ball).normalized()?, radius).ok()?;
        let curve = out.add_curve(Curve::Circle(circle), Sense::Positive);
        out.set_edge_curve(edge, Some(curve));
        let mid = patch.point(0.5, 0.5);
        let forward = patch.normal(0.5, 0.5)?.dot(facing(strips[j].centre, mid)) > 0.0;
        let surface = out.add_surface(Surface::Nurbs(patch.clone()), Sense::Positive);
        out.set_face_surface(strip, Some(surface), sense(forward));
    }
    let mean = contacts.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / 3.0;
    let middle = (mean - ball).normalized()?;
    let sphere = Sphere::new(ball, radius, middle.any_perpendicular()?, -middle).ok()?;
    let surface = Surface::Sphere(sphere);
    let at = ball + middle * radius;
    let forward = surface.normal_near(at)?.dot(facing(ball, at)) > 0.0;
    let surface = out.add_surface(surface, Sense::Positive);
    out.set_face_surface(face, Some(surface), sense(forward));
    Some(out)
}
