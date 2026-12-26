//! Corners where convex and concave edges alternate round one vertex.
//!
//! Three convex and three concave straight edges between planes meet at such
//! a corner: three bars leaving the corner of a cube along its edges make
//! one. No ball touches all six faces, so the two families are rolled one
//! after the other, and the order is the caller's choice.
//!
//! The faces of such a corner lie on three planes, each convex edge run on
//! through the vertex being a concave one. The planes may cross at any
//! angles, and the corner may be of any size and face any way.
//!
//! The first family's rounds cannot run out through the faces at the vertex,
//! which face back along them. Each would stop in the plane of the other
//! two edges, where its two faces end, and run on from there until the
//! three cut each other. The second family rolls along its own edges until
//! the ball comes to one of those rounds, then between that round and the
//! face it is still on, then between two rounds, and its three strips close
//! on the ball that touches all three rounds. Where two rounds reach equally
//! far down the edge between them, as at a square corner, the ball leaves
//! both faces at once and the strip between a round and a face is not there.
//!
//! The ball cannot roll between two rounds whose axes cross at 60 degrees or
//! less. Its centre goes round an ellipse there, bent at its ends to twice
//! the radius times the sine of half that angle, and where a path bends more
//! tightly than the ball is round the strip folds over itself. Such a
//! corner is refused, as is a strip that folds anywhere else.
//!
//! What lies under the strips, the ends of the rounds and whatever they
//! would have cut from each other, is never made. Each round is stopped
//! short of the vertex, before the ball has left it, and each straight
//! blend of the second family short of where the ball comes to a round.
//! The strips' edges are then drawn on the faces they run over, and all
//! that they enclose, the vertex with it, is replaced.
//!
//! Every face and edge of the result is a plane, cylinder, sphere, line or
//! circle, apart from the strips on a round: the ball's centre there runs
//! along the crossing of a larger cylinder with a plane or with another
//! cylinder, and the surface it sweeps is fitted to within the precision of
//! the body.
use super::{analyse, blend_once_ending, descendants, solve, BlendError, Shape, Stops};
use crate::query::Probe;
use openkernel_geom::{Circle, Curve, KnotVector, Line, NurbsSurface, Sphere, Surface};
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

/// How far from one line, as a sine, an edge and the one that carries it on
/// through the corner may be.
const STRAIGHT: f64 = 1e-9;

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

    /// Where a ball of the round's radius centred at `c` touches the round
    /// from outside.
    fn touch(&self, c: Point3) -> Point3 {
        (c + self.foot(c)) * 0.5
    }

    /// Whether a surface is the round about this axis.
    fn carries(&self, surface: &Surface, radius: f64, tol: f64) -> bool {
        let Surface::Cylinder(c) = surface else {
            return false;
        };
        (c.radius - radius).abs() <= tol
            && c.axis.cross(self.axis).norm() <= STRAIGHT
            && self.foot(c.point).distance(c.point) <= tol
    }
}

struct Fan {
    vertex: VertexId,
    /// The three lines through the vertex: the convex edge along each, and
    /// the concave one that carries it on.
    lines: [[EdgeId; 2]; 3],
}

/// The vertex all the chosen edges meet at, if they are its six edges and
/// alternate in convexity between three planes.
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
    let mut faces: [Vec<FaceId>; 2] = [Vec::new(), Vec::new()];
    let mut ways: [Vec<(EdgeId, Vec3)>; 2] = [Vec::new(), Vec::new()];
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
        ways[usize::from(held.convex)].push((edge, way));
    }
    let [concave, convex] = &ways;
    if convex.len() != 3 || concave.len() != 3 {
        return None;
    }
    // Alternating: no face lies between two edges of one kind.
    let distinct = |f: &Vec<FaceId>| f.iter().collect::<BTreeSet<_>>().len() == f.len();
    if !faces.iter().all(distinct) {
        return None;
    }
    // Three planes: each convex edge, run on through the vertex, is a
    // concave one, so every face is in the plane of two of three lines.
    let mut lines = Vec::with_capacity(3);
    for &(edge, out) in convex {
        let mut on = (concave.iter()).filter(|(_, back)| (out + *back).norm() <= STRAIGHT);
        let (Some(&(other, _)), None) = (on.next(), on.next()) else {
            return None;
        };
        lines.push([edge, other]);
    }
    Some(Fan {
        vertex,
        lines: lines.try_into().ok()?,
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

/// The corner as the first family sees it: on the side of each plane its
/// edges do not leave by, all three at once, is what its rounds roll in.
struct Corner {
    at: Point3,
    /// The first family's edges, each away from the corner.
    e: [Vec3; 3],
    /// Square to the plane of the other two edges, each on its edge's side.
    m: [Vec3; 3],
    /// Where the axes of the three rounds cross.
    hub: Point3,
    radius: f64,
}

/// What the ball does on its way in along one edge of the second family,
/// between the faces of two of the first family's rounds.
struct Chain {
    /// The round that reaches further down the edge, which the ball comes
    /// to first, and the other one.
    long: usize,
    short: usize,
    /// How far from the corner along the edge the long round would leave
    /// the edge standing: nearer than that, the face beside the edge is
    /// under the round.
    reach: f64,
    /// The ball's centre where it comes to the long round, and how far from
    /// the corner along the edge that is.
    first: Point3,
    turn: f64,
    /// Its centre where it comes to the short round as well, having rolled
    /// between the long round and the face the short one is beside.
    second: Point3,
    /// Whether those two are apart.
    middle: bool,
}

impl Corner {
    fn new(body: &Body, vertex: VertexId, first: &[EdgeId; 3], radius: f64) -> Option<Corner> {
        let at = body.position(vertex);
        let mut e = [Vec3::ZERO; 3];
        for (way, &edge) in e.iter_mut().zip(first) {
            let ends = body.edge_ends(edge)?;
            let far = if ends[0] == vertex { ends[1] } else { ends[0] };
            *way = (body.position(far) - at).normalized()?;
        }
        let mut m = [Vec3::ZERO; 3];
        for i in 0..3 {
            let square = e[(i + 1) % 3].cross(e[(i + 2) % 3]).normalized()?;
            m[i] = square * square.dot(e[i]).signum();
        }
        let hub = at + solve(m, [-radius; 3])?;
        let corner = Corner {
            at,
            e,
            m,
            hub,
            radius,
        };
        // The same axes as the edges' own rounds have.
        let tol = body.res_linear();
        for (i, &edge) in first.iter().enumerate() {
            let held = analyse(body, edge).ok()?.at(body, at)?;
            let centre = at + held.to_centre(radius);
            if corner.rod(i).foot(centre).distance(centre) > tol {
                return None;
            }
        }
        Some(corner)
    }

    fn rod(&self, i: usize) -> Rod {
        Rod {
            point: self.hub,
            axis: self.e[i],
        }
    }

    fn rods(&self) -> [Rod; 3] {
        [0, 1, 2].map(|i| self.rod(i))
    }

    /// How far along the first family's edge `i` a point is from the corner,
    /// going by that edge and the other two.
    fn along(&self, i: usize, p: Point3) -> f64 {
        self.m[i].dot(p - self.at) / self.m[i].dot(self.e[i])
    }

    /// The ball's way in along the second family's edge that carries the
    /// first family's edge `k` on, in a body of resolution `tol`.
    fn chain(&self, k: usize, tol: f64) -> Result<Chain, &'static str> {
        let skew = "a corner too skew for the ball to roll round";
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let (e, m, r) = (&self.e, &self.m, self.radius);
        // A round touches the face it shares with the other round along a
        // line, which ends on this edge where the round's own plane cuts it.
        let rate = m[k].dot(e[k]);
        let stands = |other: usize| r * (1.0 - m[other].dot(m[k])) / rate;
        let (long, short) = if stands(j) >= stands(i) {
            (i, j)
        } else {
            (j, i)
        };
        let reach = stands(short);
        // The long round touches the short one's plane. A ball on that plane
        // touches the round where it stands right over the round's axis.
        let level = -r * (1.0 - 2.0 * m[short].dot(m[k]));
        let first = self.at + solve([m[short], m[long], m[k]], [r, r, level]).ok_or(skew)?;
        // And a ball on the long one's plane is over the short one's axis
        // at one point that is two radii from the long one's as well.
        let turned = e[short].dot(e[long]);
        let past = 2.0 * r * m[long].dot(e[long]) / (1.0 - turned);
        let second = self.hub + e[short] * past + m[long] * (2.0 * r);
        // Within the resolution the two rounds are come to at once. Further
        // apart than that, the strip between has to be long enough to make.
        let apart = first.distance(second);
        let middle = apart > tol;
        if middle && apart <= 256.0 * tol {
            return Err("a corner so nearly even that the ball's turn on one round is too short");
        }
        let turn = (self.at - first).dot(e[k]);
        if turn <= 64.0 * tol {
            return Err(skew);
        }
        Ok(Chain {
            long,
            short,
            reach,
            first,
            turn,
            second: if middle { second } else { first },
            middle,
        })
    }
}

fn round(body: &Body, fan: &Fan, radius: f64, order: MixedOrder) -> Result<Body, BlendError> {
    // Whether the first family adds material. The second then removes it.
    let adds = order == MixedOrder::ConcaveFirst;
    let pick = usize::from(!adds);
    let first = fan.lines.map(|line| line[1 - pick]);
    let second = fan.lines.map(|line| line[pick]);
    let unsupported = |what| BlendError::Unsupported(first[0], what);
    let tol = body.res_linear();
    let near = 64.0 * tol;
    let at = body.position(fan.vertex);
    let corner = Corner::new(body, fan.vertex, &first, radius)
        .ok_or(unsupported("a corner whose three planes do not cross"))?;
    let (e, m) = (&corner.e, &corner.m);
    let rods = corner.rods();
    let ways = "a corner too skew for the ball to roll round";
    let unswept = |why| match why {
        Unswept::Lost => BlendError::TooLarge(first[0]),
        Unswept::Folded => {
            unsupported("a corner whose rounds cross too sharply for the ball to roll between them")
        }
    };
    let chains = [
        corner.chain(0, tol).map_err(unsupported)?,
        corner.chain(1, tol).map_err(unsupported)?,
        corner.chain(2, tol).map_err(unsupported)?,
    ];

    // The ball that touches all three rounds from outside them, over the
    // corner from where their axes cross.
    let ball = settle(
        corner.hub + (at - corner.hub) * 1.4,
        rods.map(|rod| Hold::Rod(rod, 2.0 * radius)),
    )
    .ok_or(BlendError::TooLarge(first[0]))?;
    if m.iter().any(|n| n.dot(ball - at) <= 0.0) {
        return Err(unsupported(ways));
    }
    let contacts = rods.map(|rod| rod.touch(ball));

    // The strips the ball sweeps on its way in along each edge, each
    // fitted before the body is changed, and how near the plane a round
    // would end in the ball comes on that round.
    let mut low = [f64::INFINITY; 3];
    let mut mids = Vec::with_capacity(3);
    let mut creases = Vec::with_capacity(3);
    for c in &chains {
        let (long, short) = (rods[c.long], rods[c.short]);
        let mid = if c.middle {
            let under = [Under::Rod(long), Under::Plane(m[c.long], at)];
            Some(sweep(tol, under, c.first, c.second, radius).map_err(unswept)?)
        } else {
            None
        };
        let under = [Under::Rod(long), Under::Rod(short)];
        let crease = sweep(tol, under, c.second, ball, radius).map_err(unswept)?;
        let mut touches = |strip: &Swept, side: f64, round: usize| {
            for i in 0..=8 {
                let p = strip.patch.point(f64::from(i) / 8.0, side);
                low[round] = low[round].min(m[round].dot(p - at));
            }
        };
        touches(&crease, 0.0, c.long);
        touches(&crease, 1.0, c.short);
        if let Some(mid) = &mid {
            touches(mid, 0.0, c.long);
        }
        mids.push(mid);
        creases.push(crease);
    }
    if low.iter().any(|&height| height <= near) {
        return Err(unsupported(ways));
    }

    // A straight blend of the second family stops before the ball comes
    // to a round, and before the face beside its edge is under one. How
    // far before, with so much of its edge to spare: the rest of it is
    // joined on below.
    let stop = |room: f64| (0.125 * radius).min(0.5 * room);

    // The strips are joined on below without cutting, among the corner's
    // own faces and edges. Nothing else may stand where that is done, or
    // it would be left standing in the way. The place is searched as balls
    // on a grid along the three edges, which reach a little beyond it.
    let mut marks = vec![ball + (at - ball).normalized().unwrap_or(Vec3::ZERO) * radius];
    marks.extend(contacts);
    for (k, c) in chains.iter().enumerate() {
        // Where the straight blend stops at the latest.
        let ends = body
            .edge_ends(second[k])
            .ok_or(BlendError::TooLarge(second[k]))?;
        let length = ends
            .iter()
            .fold(0.0, |most: f64, &v| most.max(at.distance(body.position(v))));
        let least = c.turn.max(c.reach);
        if length - least <= near {
            return Err(BlendError::TooLarge(second[k]));
        }
        let halt = c.first - e[k] * (least - c.turn + stop(length - least));
        marks.extend([c.long, c.short].map(|i| halt - m[i] * radius));
        marks.extend([c.first - m[c.short] * radius, c.second - m[c.long] * radius]);
    }
    let size = [0, 1, 2]
        .map(|i| (marks.iter()).fold(radius, |most, &p| most.max(corner.along(i, p).abs())));
    let around: BTreeSet<EdgeId> = first.iter().chain(&second).copied().collect();
    let mut beside = BTreeSet::new();
    for &edge in &around {
        beside.extend(analyse(body, edge)?.faces);
    }
    let probe = Probe::new(body).map_err(|_| unsupported("a body that cannot be measured"))?;
    let steps = [-0.75, -0.25, 0.25, 0.75];
    let cell =
        |i: f64, j: f64, k: f64| e[0] * (i * size[0]) + e[1] * (j * size[1]) + e[2] * (k * size[2]);
    let reach = [1.0, -1.0]
        .into_iter()
        .flat_map(|j| [1.0, -1.0].map(|k| cell(0.25, 0.25 * j, 0.25 * k).norm()))
        .fold(0.0, f64::max);
    for i in steps {
        for j in steps {
            for k in steps {
                let centre = at + cell(i, j, k);
                if (probe.nearest_apart_from(centre, &beside, &around))
                    .is_some_and(|found| found.distance < reach - tol)
                {
                    return Err(BlendError::TooLarge(first[0]));
                }
            }
        }
    }

    // The first family, each round stopping half way between the vertex
    // and the nearest the ball comes to it, level with the plane of the
    // other two edges.
    let mut ends = Stops::new();
    for i in 0..3 {
        let through = at + e[i] * (0.5 * low[i] / m[i].dot(e[i]));
        ends.insert((first[i], fan.vertex), (through, -m[i]));
    }
    let mut stage = blend_once_ending(body, &first, radius, &ends)?;

    // The second family, each straight blend stopping a little short of
    // where the ball comes to a round or the face beside the edge is
    // under one, in a plane square to its edge.
    let mut ends = Stops::new();
    let mut rest = Vec::with_capacity(3);
    let mut halts = [at; 3];
    for (k, c) in chains.iter().enumerate() {
        let out = |v: VertexId| (at - stage.position(v)).dot(e[k]);
        let found: Vec<EdgeId> = descendants(body, second[k], &stage)
            .into_iter()
            .filter(|&edge| {
                (stage.edge_ends(edge)).is_some_and(|ends| {
                    ends.iter().any(|&v| at.distance(stage.position(v)) <= near)
                })
            })
            .collect();
        let (&[left], Some([a, b])) = (&found[..], found.first().and_then(|&f| stage.edge_ends(f)))
        else {
            return Err(BlendError::TooLarge(second[k]));
        };
        let (end, far) = if out(a) <= out(b) { (a, b) } else { (b, a) };
        let least = c.turn.max(c.reach);
        let room = out(far) - least;
        if room <= near {
            return Err(BlendError::TooLarge(second[k]));
        }
        halts[k] = c.first - e[k] * (least - c.turn + stop(room));
        ends.insert((left, end), (halts[k], e[k]));
        rest.push(left);
    }

    stage = blend_once_ending(&stage, &rest, radius, &ends)?;
    let stage = dock(
        stage, &corner, &chains, &halts, &mids, &creases, ball, &contacts, !adds,
    )
    .ok_or(unsupported(
        "an alternating corner whose faces do not join up",
    ))?;
    if !openkernel_topo::check(&stage).is_empty() {
        return Err(unsupported("an alternating corner that does not close"));
    }
    Ok(stage)
}

/// Which rod's round a face is on.
fn rod_of(body: &Body, face: FaceId, rods: &[Rod], radius: f64, tol: f64) -> Option<usize> {
    let surface = body.surface(body.face(face).surface?).def.as_basic()?;
    rods.iter().position(|r| r.carries(surface, radius, tol))
}

/// Something the ball's centre is held to.
#[derive(Clone, Copy)]
enum Hold {
    /// So far from a rod.
    Rod(Rod, f64),
    /// The plane through a point with a normal.
    Plane(Vec3, Point3),
}

/// The point near `start` that three things hold.
fn settle(start: Point3, holds: [Hold; 3]) -> Option<Point3> {
    let mut c = start;
    let size = holds.iter().fold(0.0, |most: f64, hold| match hold {
        Hold::Rod(_, reach) => most.max(*reach),
        Hold::Plane(..) => most,
    });
    for _ in 0..60 {
        let mut rows = [Vec3::ZERO; 3];
        let mut rhs = [0.0; 3];
        for (k, hold) in holds.iter().enumerate() {
            match *hold {
                Hold::Rod(rod, reach) => {
                    let radial = c - rod.foot(c);
                    let d = radial.norm();
                    rows[k] = radial / d;
                    rhs[k] = reach - d;
                }
                Hold::Plane(normal, through) => {
                    rows[k] = normal;
                    rhs[k] = (through - c).dot(normal);
                }
            }
        }
        let step = solve(rows, rhs)?;
        if !step.norm().is_finite() {
            return None;
        }
        c += step;
        if step.norm() <= 32.0 * f64::EPSILON * (c.norm() + size) {
            return Some(c);
        }
    }
    None
}

/// Something the ball rolls on from outside.
#[derive(Clone, Copy)]
enum Under {
    /// One of the first family's rounds.
    Rod(Rod),
    /// A flat face: the way out of it, and a point of it.
    Plane(Vec3, Point3),
}

impl Under {
    fn hold(&self, radius: f64) -> Hold {
        match *self {
            Under::Rod(rod) => Hold::Rod(rod, 2.0 * radius),
            Under::Plane(normal, through) => Hold::Plane(normal, through + normal * radius),
        }
    }

    /// The way straight out of it at the ball's centre.
    fn out(&self, c: Point3) -> Option<Vec3> {
        match *self {
            Under::Rod(rod) => (c - rod.foot(c)).normalized(),
            Under::Plane(normal, _) => Some(normal),
        }
    }

    /// How much a path of the centre that keeps the ball on it bends back
    /// toward it, going the way `along`.
    fn bend(&self, along: Vec3, radius: f64) -> f64 {
        match *self {
            Under::Rod(rod) => (1.0 - rod.axis.dot(along).powi(2)) / (2.0 * radius),
            Under::Plane(..) => 0.0,
        }
    }

    /// Where the ball centred at `c` touches it.
    fn touch(&self, c: Point3, radius: f64) -> Point3 {
        match *self {
            Under::Rod(rod) => rod.touch(c),
            Under::Plane(normal, _) => c - normal * radius,
        }
    }
}

/// How much of its length along the ball's path a strip keeps where it is
/// most drawn in, with the ball's centre at `c`. The ball's surface between
/// its two touches goes along with the centre, less far the more the path
/// bends toward it; it stands still where the path's centre of curvature is
/// on it, and past that it runs backward: nothing or less is a strip folded
/// over itself.
fn kept(under: &[Under; 2], c: Point3, radius: f64) -> Option<f64> {
    // The path is square to the way out of each thing, and its bend toward
    // each is the bend of that thing's own surface the way the path goes.
    let (first, second) = (under[0].out(c)?, under[1].out(c)?);
    let along = first.cross(second).normalized()?;
    let (a, b) = (under[0].bend(along, radius), under[1].bend(along, radius));
    let turn = solve([first, second, along], [-a, -b, 0.0])?;
    // The touches are straight in from the centre. The most any direction
    // between them has of the turn is at one of them, or along the turn's
    // part in their plane where that lies between them.
    let (p, q) = (-first, -second);
    let (a, b, between) = (p.dot(turn), q.dot(turn), p.dot(q));
    let mut most = a.max(b);
    let spread = 1.0 - between * between;
    if spread > 0.0 {
        let (x, y) = ((a - between * b) / spread, (b - between * a) / spread);
        if x > 0.0 && y > 0.0 {
            most = most.max((x * a + y * b).max(0.0).sqrt());
        }
    }
    Some(1.0 - radius * most)
}

/// Why a strip was not made.
enum Unswept {
    /// The ball could not be followed, or its strip not fitted.
    Lost,
    /// The strip would fold over itself.
    Folded,
}

/// The surface the ball sweeps as it rolls on two things, its centre going
/// from one point to another. Across the strip the first thing's contact is
/// at 0 and the second's at 1.
struct Swept {
    patch: NurbsSurface,
    /// The ball's centre half way, to tell the strip's sides apart.
    centre: Point3,
}

fn sweep(
    tol: f64,
    under: [Under; 2],
    from: Point3,
    to: Point3,
    radius: f64,
) -> Result<Swept, Unswept> {
    if folds(tol, &under, from, to, radius).ok_or(Unswept::Lost)? {
        return Err(Unswept::Folded);
    }
    fit(tol, under, from, to, radius).ok_or(Unswept::Lost)
}

/// Where the ball's centre is, a part `s` of the way along the chord of its
/// path. Stations are told apart by how far along the chord they are.
fn station(under: &[Under; 2], from: Point3, to: Point3, radius: f64, s: f64) -> Option<Point3> {
    let chord = (to - from).normalized()?;
    let distance = to.distance(from);
    settle(
        from + (to - from) * s,
        [
            under[0].hold(radius),
            under[1].hold(radius),
            Hold::Plane(chord, from + chord * (distance * s)),
        ],
    )
}

/// Whether a strip folds over itself somewhere along the ball's path, or
/// comes so near it that it bends there within what a point is told apart
/// by.
fn folds(tol: f64, under: &[Under; 2], from: Point3, to: Point3, radius: f64) -> Option<bool> {
    const STATIONS: u32 = 64;
    let kept_at = |s: f64| kept(under, station(under, from, to, radius, s)?, radius);
    let mut least = (0, f64::INFINITY);
    for i in 0..=STATIONS {
        let here = kept_at(f64::from(i) / f64::from(STATIONS))?;
        if here < least.1 {
            least = (i, here);
        }
    }
    // The least of all is beside the least of the stations.
    let mut span = [least.0.saturating_sub(1), (least.0 + 1).min(STATIONS)]
        .map(|i| f64::from(i) / f64::from(STATIONS));
    for _ in 0..48 {
        let third = (span[1] - span[0]) / 3.0;
        let (low, high) = (span[0] + third, span[1] - third);
        if kept_at(low)? < kept_at(high)? {
            span[1] = high;
        } else {
            span[0] = low;
        }
    }
    let least = least.1.min(kept_at(0.5 * (span[0] + span[1]))?);
    // Across its length a strip that keeps a part `k` of it is bent to the
    // radius r k / (1 - k).
    Some(radius * least <= 64.0 * tol * (1.0 - least))
}

fn fit(tol: f64, under: [Under; 2], from: Point3, to: Point3, radius: f64) -> Option<Swept> {
    // Stations are told apart by how far along the chord they are.
    let chord = (to - from).normalized()?;
    let distance = to.distance(from);
    let centre = |s: f64| {
        settle(
            from + (to - from) * s,
            [
                under[0].hold(radius),
                under[1].hold(radius),
                Hold::Plane(chord, from + chord * (distance * s)),
            ],
        )
    };
    let value = |s: f64, v: f64| -> Option<Point3> {
        let c = centre(s)?;
        let [p, q] = [0, 1].map(|k| (under[k].touch(c, radius) - c) / radius);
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

fn sense(forward: bool) -> Sense {
    if forward {
        Sense::Positive
    } else {
        Sense::Negative
    }
}

fn vertex_at(body: &Body, p: Point3, near: f64) -> Option<VertexId> {
    body.vertices()
        .find(|&v| body.position(v).distance(p) <= near)
}

/// The one fin of a face that leads to a vertex.
fn fin_to(body: &Body, face: FaceId, vertex: VertexId) -> Option<FinId> {
    let mut found = (body.face(face).loops.iter())
        .flat_map(|&ring| body.loop_(ring).fins().iter().copied())
        .filter(|&fin| body.fin_vertex(fin) == Some(vertex));
    match (found.next(), found.next()) {
        (Some(fin), None) => Some(fin),
        _ => None,
    }
}

/// The edge of a face through a point that has a rod's round on its other
/// side, and the face of that round.
fn edge_beside(
    body: &Body,
    face: FaceId,
    p: Point3,
    rod: &Rod,
    radius: f64,
    near: f64,
) -> Option<(EdgeId, FaceId)> {
    let tol = body.res_linear();
    for &ring in &body.face(face).loops {
        for &fin in body.loop_(ring).fins() {
            let edge = body.fin(fin).edge;
            let other = (body.edge(edge).fins.iter())
                .map(|&f| body.fin_face(f))
                .find(|&f| f != face);
            let Some(other) = other else {
                continue;
            };
            if rod_of(body, other, std::slice::from_ref(rod), radius, tol).is_none() {
                continue;
            }
            let (Some((curve, _)), Some(span)) = (body.edge_curve(edge), body.edge_interval(edge))
            else {
                continue;
            };
            let t = curve.parameter_of(p);
            let (low, high) = (span.start.min(span.end), span.start.max(span.end));
            if curve.point(t).distance(p) <= near && t >= low - near && t <= high + near {
                return Some((edge, other));
            }
        }
    }
    None
}

/// The vertex of an edge at a point of it, made if it is not there.
fn vertex_on(body: &mut Body, edge: EdgeId, p: Point3, near: f64) -> Option<VertexId> {
    let ends = body.edge_ends(edge)?;
    if let Some(&v) = (ends.iter()).find(|&&v| body.position(v).distance(p) <= near) {
        return Some(v);
    }
    Some(body.split_edge(edge, p).0)
}

/// Makes one edge of the two that a vertex joins and nothing else does.
fn join(body: &mut Body, vertex: VertexId) -> Option<()> {
    let &[a, b] = &body.edges_at(vertex)[..] else {
        return None;
    };
    // One has to end where the other begins.
    let starts = |body: &Body, edge: EdgeId| body.edge_ends(edge).map(|ends| ends[0] == vertex);
    if starts(body, a)? == starts(body, b)? {
        body.reverse_edge(b);
    }
    body.join_edges(vertex).ok()
}

/// Gives an edge a curve that runs from `from` to `to`.
fn lay(
    body: &mut Body,
    edge: EdgeId,
    curve: Curve,
    from: Point3,
    to: Point3,
    near: f64,
) -> Option<()> {
    let [a, b] = body.edge_ends(edge)?;
    let (p, q) = (body.position(a), body.position(b));
    let forward = if p.distance(from) <= near && q.distance(to) <= near {
        true
    } else if p.distance(to) <= near && q.distance(from) <= near {
        false
    } else {
        return None;
    };
    let curve = body.add_curve(curve, sense(forward));
    body.set_edge_curve(edge, Some(curve));
    Some(())
}

fn line(from: Point3, to: Point3) -> Option<Curve> {
    Some(Curve::Line(
        Line::new(from, (to - from).normalized()?).ok()?,
    ))
}

/// The lesser arc of a circle from one point to another.
fn arc(centre: Point3, from: Point3, to: Point3, radius: f64) -> Option<Curve> {
    let normal = (from - centre).cross(to - centre).normalized()?;
    let circle = Circle::new(centre, normal, (from - centre).normalized()?, radius).ok()?;
    Some(Curve::Circle(circle))
}

/// A strip's edge along one of the two things it rolls on.
fn rail(strip: &Swept, side: f64) -> Option<Curve> {
    Some(Curve::Nurbs(strip.patch.iso_curve(true, side).ok()?))
}

/// Puts a fitted strip on a face.
fn clothe(out: &mut Body, face: FaceId, strip: &Swept, fills: bool) -> Option<()> {
    let patch = &strip.patch;
    let mid = patch.point(0.5, 0.5);
    let facing = (strip.centre - mid) * if fills { 1.0 } else { -1.0 };
    let forward = patch.normal(0.5, 0.5)?.dot(facing) > 0.0;
    let surface = out.add_surface(Surface::Nurbs(patch.clone()), Sense::Positive);
    out.set_face_surface(face, Some(surface), sense(forward));
    Some(())
}

/// Joins a new edge between the vertices of a face at two points, and says
/// which of the two faces it leaves has a given edge and which has not.
fn part(
    out: &mut Body,
    face: FaceId,
    ends: [Point3; 2],
    with: EdgeId,
    near: f64,
) -> Option<(EdgeId, FaceId, FaceId)> {
    let [Some(from), Some(to)] = ends.map(|p| vertex_at(out, p, near)) else {
        return None;
    };
    let (edge, new) = out
        .make_edge_face(fin_to(out, face, from)?, fin_to(out, face, to)?)
        .ok()?;
    let holds = |face: FaceId| (out.edge(with).fins.iter()).any(|&fin| out.fin_face(fin) == face);
    match (holds(face), holds(new)) {
        (true, false) => Some((edge, face, new)),
        (false, true) => Some((edge, new, face)),
        _ => None,
    }
}

/// Puts the strips and the part of the ball between them in, in place of
/// all that their edges enclose: the flat ends the straight blends left,
/// the ends of the first family's rounds, and what of the rounds and the
/// faces lies between. `fills` says whether the strips add material.
#[allow(clippy::too_many_arguments)]
fn dock(
    mut out: Body,
    corner: &Corner,
    chains: &[Chain; 3],
    halts: &[Point3; 3],
    mids: &[Option<Swept>],
    creases: &[Swept],
    ball: Point3,
    contacts: &[Point3; 3],
    fills: bool,
) -> Option<Body> {
    let tol = out.res_linear();
    let near = 64.0 * tol;
    let (e, m, r) = (&corner.e, &corner.m, corner.radius);
    let rods = corner.rods();

    // The edges of the strips, which nothing of what they enclose crosses,
    // and the flat ends, which they enclose.
    let mut fence: BTreeSet<EdgeId> = BTreeSet::new();
    let mut flats = Vec::with_capacity(3);
    // The straight blends, each with the edge it stopped at and that
    // edge's ends.
    let mut blends = Vec::with_capacity(3);
    // Where each chain's strips come onto each round, and the round's face.
    let mut onto = [[None; 3]; 3];
    let mut rounds: [Option<FaceId>; 3] = [None; 3];
    for (k, c) in chains.iter().enumerate() {
        let (long, short) = (c.long, c.short);
        // The straight blend, and the flat end it stopped at.
        let ends = [short, long].map(|i| vertex_at(&out, halts[k] - m[i] * r, near));
        let [Some(on_short), Some(on_long)] = ends else {
            return None;
        };
        let axis = Rod {
            point: c.first,
            axis: e[k],
        };
        let blend_of = |out: &Body, edge: EdgeId| {
            (out.faces_of_edge(edge).into_iter())
                .find(|&f| rod_of(out, f, &[axis], r, tol).is_some())
        };
        let stopped = (out.edges_at(on_short).into_iter()).find(|&edge| {
            out.edge_ends(edge)
                .is_some_and(|ends| ends.contains(&on_long))
                && blend_of(&out, edge).is_some()
        })?;
        let blend = blend_of(&out, stopped)?;
        let flat = (out.faces_of_edge(stopped).into_iter()).find(|&f| f != blend)?;
        let beside = |out: &Body, vertex: VertexId| {
            let mut faces: BTreeSet<FaceId> = (out.edges_at(vertex).into_iter())
                .flat_map(|edge| out.faces_of_edge(edge))
                .filter(|&f| f != blend && f != flat)
                .collect();
            match (faces.pop_first(), faces.pop_first()) {
                (Some(face), None) => Some(face),
                _ => None,
            }
        };
        let (by_short, by_long) = (beside(&out, on_short)?, beside(&out, on_long)?);

        // The ball leaves the short round's plane where it comes to the
        // long round, on the line that round touches the plane along.
        let leaves = c.first - m[short] * r;
        let (edge, face) = edge_beside(&out, by_short, leaves, &rods[long], r, near)?;
        if rounds[long].is_some_and(|known| known != face) {
            return None;
        }
        rounds[long] = Some(face);
        let left = vertex_on(&mut out, edge, leaves, near)?;
        onto[long][k] = Some(left);
        let (run, _) = out
            .make_edge_face(
                fin_to(&out, by_short, on_short)?,
                fin_to(&out, by_short, left)?,
            )
            .ok()?;
        let from = out.position(on_short);
        lay(&mut out, run, line(from, leaves)?, from, leaves, near)?;
        fence.insert(run);

        // It leaves the long round's plane where it comes to the short
        // round, having turned along the long round if the two are apart.
        let turns = c.first - m[long] * r;
        let leaves = c.second - m[long] * r;
        let (edge, face) = edge_beside(&out, by_long, leaves, &rods[short], r, near)?;
        if rounds[short].is_some_and(|known| known != face) {
            return None;
        }
        rounds[short] = Some(face);
        let left = vertex_on(&mut out, edge, leaves, near)?;
        onto[short][k] = Some(left);
        let (run, _) = out
            .make_edge_face(
                fin_to(&out, by_long, on_long)?,
                fin_to(&out, by_long, left)?,
            )
            .ok()?;
        let from = out.position(on_long);
        if let Some(mid) = &mids[k] {
            // The new edge runs from the blend's end to where the ball
            // leaves the plane.
            let (_, turn) = out.split_edge(run, turns);
            let turn = turn?;
            lay(&mut out, turn, rail(mid, 1.0)?, turns, leaves, near)?;
            fence.insert(turn);
        }
        lay(&mut out, run, line(from, turns)?, from, turns, near)?;
        fence.insert(run);

        fence.insert(stopped);
        flats.push(flat);
        blends.push((blend, stopped, [on_short, on_long]));
    }

    // Across each round, from one chain's strips by way of the point the
    // ball in the middle touches to the other chain's.
    for i in 0..3 {
        let face = rounds[i]?;
        let (ka, kb) = ((i + 1) % 3, (i + 2) % 3);
        // The points on the way and the curve from each to the next, with
        // whether the curve runs that way.
        let mut way: Vec<Point3> = Vec::new();
        let mut legs: Vec<(Curve, bool)> = Vec::new();
        for (k, inward) in [(ka, true), (kb, false)] {
            let c = &chains[k];
            let long = c.long == i;
            let side = if long { 0.0 } else { 1.0 };
            let under = if long { m[c.short] } else { m[c.long] };
            let entry = (if long { c.first } else { c.second }) - under * r;
            let mut points = vec![entry];
            let mut curves = Vec::new();
            if let (true, Some(mid)) = (long, &mids[k]) {
                points.push(rods[i].touch(c.second));
                curves.push(rail(mid, 0.0)?);
            }
            curves.push(rail(&creases[k], side)?);
            if inward {
                way.extend(points);
                legs.extend(curves.into_iter().map(|curve| (curve, true)));
                way.push(contacts[i]);
            } else {
                way.extend(points.into_iter().rev());
                legs.extend(curves.into_iter().rev().map(|curve| (curve, false)));
            }
        }
        let (mut edge, _) = out
            .make_edge_face(
                fin_to(&out, face, onto[i][ka]?)?,
                fin_to(&out, face, onto[i][kb]?)?,
            )
            .ok()?;
        for (n, (curve, forward)) in legs.into_iter().enumerate() {
            let (from, to) = (way[n], way[n + 1]);
            let next = if n + 2 < way.len() {
                out.split_edge(edge, to).1
            } else {
                None
            };
            let (start, end) = if forward { (from, to) } else { (to, from) };
            lay(&mut out, edge, curve, start, end, near)?;
            fence.insert(edge);
            match next {
                Some(next) => edge = next,
                None if n + 2 < way.len() => return None,
                None => {}
            }
        }
    }

    // All that the fence encloses, found from the flat ends.
    let mut inside: BTreeSet<FaceId> = flats.iter().copied().collect();
    let mut queue = flats.clone();
    while let Some(face) = queue.pop() {
        for &ring in &out.face(face).loops {
            for &fin in out.loop_(ring).fins() {
                let edge = out.fin(fin).edge;
                if fence.contains(&edge) {
                    continue;
                }
                for &other in &out.edge(edge).fins {
                    let other = out.fin_face(other);
                    if inside.insert(other) {
                        queue.push(other);
                    }
                }
            }
        }
        if inside.len() > 64 {
            return None;
        }
    }
    let within = |out: &Body, edge: EdgeId| {
        (out.edge(edge).fins.iter())
            .filter(|&&fin| inside.contains(&out.fin_face(fin)))
            .count()
    };
    if fence.iter().any(|&edge| within(&out, edge) != 1) {
        return None;
    }
    // One face of it: the edges between two faces of it go first, then
    // what is left hanging is taken off from its tips.
    let mut inner: Vec<EdgeId> = (out.edges())
        .filter(|&edge| !fence.contains(&edge) && within(&out, edge) == 2)
        .collect();
    loop {
        let before = inner.len();
        inner.retain(|&edge| {
            let &[a, b] = &out.edge(edge).fins[..] else {
                return true;
            };
            if out.fin_face(a) != out.fin_face(b) {
                return out.kill_edge_face(edge).is_err();
            }
            let tip = (out.edge_ends(edge))
                .is_some_and(|ends| ends.iter().any(|&v| out.edges_at(v).len() == 1));
            !(tip && out.kill_edge_vertex(edge).is_ok())
        });
        if inner.len() == before {
            break;
        }
    }
    if !inner.is_empty() {
        return None;
    }
    let mut left = (inside.iter().copied()).filter(|&face| out.contains(face));
    let (Some(mut middle), None) = (left.next(), left.next()) else {
        return None;
    };
    if out.face(middle).loops.len() != 1 {
        return None;
    }

    // Each chain's strips are cut off it in turn, from the straight blend
    // inwards. What is left is the part of the ball between them.
    for (k, c) in chains.iter().enumerate() {
        let (long, short) = (c.long, c.short);
        let (blend, stopped, stops) = blends[k];
        // The straight blend, carried on to where the ball comes to the
        // long round.
        let ends = [c.first - m[short] * r, c.first - m[long] * r];
        let (mut last, piece, rest) = part(&mut out, middle, ends, stopped, near)?;
        lay(
            &mut out,
            last,
            arc(c.first, ends[0], ends[1], r)?,
            ends[0],
            ends[1],
            near,
        )?;
        let held = out.surface(out.face(blend).surface?);
        let (def, way) = (held.def.clone(), held.sense);
        let facing = out.face(blend).sense;
        if piece == blend {
            return None;
        }
        let kept = out.kill_edge_face(stopped).ok()?;
        let surface = out.add_surface(def, way);
        out.set_face_surface(kept, Some(surface), facing);
        // Each of its edges of contact is one edge again.
        for vertex in stops {
            join(&mut out, vertex)?;
        }
        middle = rest;
        // The strip between the long round and the face beside the short.
        if let Some(mid) = &mids[k] {
            let ends = [rods[long].touch(c.second), c.second - m[long] * r];
            let (edge, piece, rest) = part(&mut out, middle, ends, last, near)?;
            lay(
                &mut out,
                edge,
                arc(c.second, ends[0], ends[1], r)?,
                ends[0],
                ends[1],
                near,
            )?;
            clothe(&mut out, piece, mid, fills)?;
            (last, middle) = (edge, rest);
        }
        // The strip between the two rounds.
        let ends = [contacts[long], contacts[short]];
        let (edge, piece, rest) = part(&mut out, middle, ends, last, near)?;
        lay(
            &mut out,
            edge,
            arc(ball, ends[0], ends[1], r)?,
            ends[0],
            ends[1],
            near,
        )?;
        clothe(&mut out, piece, &creases[k], fills)?;
        middle = rest;
    }
    let mean = contacts.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / 3.0;
    let towards = (mean - ball).normalized()?;
    let sphere = Sphere::new(ball, r, towards.any_perpendicular()?, -towards).ok()?;
    let surface = Surface::Sphere(sphere);
    let on = ball + towards * r;
    let facing = (ball - on) * if fills { 1.0 } else { -1.0 };
    let forward = surface.normal_near(on)?.dot(facing) > 0.0;
    let surface = out.add_surface(surface, Sense::Positive);
    out.set_face_surface(middle, Some(surface), sense(forward));
    Some(out)
}
