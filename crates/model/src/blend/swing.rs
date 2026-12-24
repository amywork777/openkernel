//! Rounds that swing about a sharp edge.
//!
//! Two rounded edges of one face can meet at the end of a third edge that is
//! left sharp and is of the other kind: the top edges of an L-shaped prism
//! do, at its inside corner. The ball rolling along one of them cannot pass
//! the sharp edge's line. Where that edge stands square to the face the two
//! rounds share, the ball swings about the line instead, touching it at one
//! point and the face in a circle, until it lies in the other round. What it
//! sweeps is part of a torus with no hole, whose tube is as wide as its
//! ring: it joins the two rounds smoothly and comes to a point on the sharp
//! edge, which ends there.
//!
//! No tool is made for the corner. Each straight blend stops a little
//! short of the vertex, flat, where its end is cut like any other. The
//! faces round the vertex are then joined up afresh, without cutting: each
//! round runs on to the plane through the sharp edge square to its own
//! edge, the torus takes the place of the two flat ends, and the shared
//! face is trimmed along the circle the ball touches it in.
//!
//! A sharp edge that leans is not taken: the ball's centre would go round an
//! ellipse there, and the rounds stop flat as before.
use super::{analyse, BlendError, Rolled, Shape};
use crate::query::Probe;
use openkernel_geom::{Circle, Curve, Line, Surface, Torus};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{check, Body, EdgeId, FaceId, FinId, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};

/// How far from square to the shared face, as a sine, the sharp edge may be.
const SQUARE: f64 = 1e-9;

/// How far short of the vertex each round stops before the corner is
/// joined up, in radii.
const SHORT: f64 = 0.25;

/// A vertex two rounds swing about.
pub(super) struct Swing {
    vertex: VertexId,
    /// The two rounded edges.
    edges: [EdgeId; 2],
    corner: Point3,
    /// Along the sharp edge, away from the corner.
    down: Vec3,
    /// Along each rounded edge, away from the corner.
    along: [Vec3; 2],
    /// From the corner, in the shared face, to where each round last touches
    /// it: unit vectors.
    reach: [Vec3; 2],
    /// Whether the rounds take material away.
    convex: bool,
}

fn far_end(ends: [VertexId; 2], vertex: VertexId) -> VertexId {
    if ends[0] == vertex {
        ends[1]
    } else {
        ends[0]
    }
}

/// The vertices of `body` where two of the edges to be rounded swing about
/// a sharp one, or why the ball cannot swing at one of them. `chained` are
/// the edges that get a tool with the edges they run on into.
pub(super) fn find(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    chosen: &BTreeSet<EdgeId>,
    chained: &BTreeSet<EdgeId>,
    radius: f64,
) -> Result<Vec<Swing>, BlendError> {
    let tol = body.res_linear();
    let mut probe = None;
    let mut seen = BTreeSet::new();
    let mut swings = Vec::new();
    for held in rolled.values() {
        let Shape::Straight { ends } = held.shape else {
            continue;
        };
        for vertex in ends {
            if !seen.insert(vertex) {
                continue;
            }
            let around = body.edges_at(vertex);
            let pair: Vec<&Rolled> = around.iter().filter_map(|e| rolled.get(e)).collect();
            let sharp: Vec<EdgeId> = (around.iter().copied())
                .filter(|e| !chosen.contains(e))
                .collect();
            let (&[a, b], &[sharp]) = (&pair[..], &sharp[..]) else {
                continue;
            };
            if around.len() != 3 || a.convex != b.convex {
                continue;
            }
            let Ok(kept) = analyse(body, sharp) else {
                continue;
            };
            let (
                Shape::Straight { ends: span },
                Shape::Straight { ends: ends_a },
                Shape::Straight { ends: ends_b },
            ) = (kept.shape, a.shape, b.shape)
            else {
                continue;
            };
            if [a, b, &kept].into_iter().any(Rolled::has_round_wall) || kept.convex == a.convex {
                continue;
            }
            // The face the two rounds share, and the sharp edge's two faces
            // beyond them.
            let Some(on_a) = a.faces.iter().position(|f| b.faces.contains(f)) else {
                continue;
            };
            let shared = a.faces[on_a];
            let Some(on_b) = b.faces.iter().position(|&f| f == shared) else {
                continue;
            };
            let walls = [a.faces[1 - on_a], b.faces[1 - on_b]];
            if walls[0] == walls[1] || !walls.iter().all(|w| kept.faces.contains(w)) {
                continue;
            }
            let corner = body.position(vertex);
            let run = |ends: [VertexId; 2]| body.position(far_end(ends, vertex)) - corner;
            let (Some(down), Some(along_a), Some(along_b)) = (
                run(span).normalized(),
                run(ends_a).normalized(),
                run(ends_b).normalized(),
            ) else {
                continue;
            };
            let (Some(at_a), Some(at_b)) = (a.at(body, corner), b.at(body, corner)) else {
                continue;
            };
            if down.cross(at_a.normals[on_a]).norm() > SQUARE {
                continue;
            }
            let (Some(across_a), Some(across_b)) = (at_a.across_faces(), at_b.across_faces())
            else {
                continue;
            };
            // Across each rounded edge into its other face is along the
            // sharp edge, when that stands square to the shared face.
            if (across_a[1 - on_a] - down).norm() > SQUARE
                || (across_b[1 - on_b] - down).norm() > SQUARE
            {
                continue;
            }
            let reach = [across_a[on_a], across_b[on_b]];
            if reach[0].cross(reach[1]).norm() <= SQUARE {
                continue;
            }
            if chained.contains(&a.edge) || chained.contains(&b.edge) {
                return Err(BlendError::Unsupported(
                    a.edge,
                    "a run of blends that ends where rounds swing about a sharp edge",
                ));
            }
            // The ball touches the sharp edge one radius along it, and must
            // find nothing else of the body in its way as it swings.
            if run(span).norm() <= radius + tol {
                return Err(BlendError::TooLarge(sharp));
            }
            if probe.is_none() {
                probe = Probe::new(body).ok();
            }
            let Some(probe) = &probe else {
                return Err(BlendError::Unsupported(
                    a.edge,
                    "rounds that swing about a sharp edge of a body that cannot be measured",
                ));
            };
            let faces = BTreeSet::from([shared, walls[0], walls[1]]);
            let edges = BTreeSet::from([a.edge, b.edge, sharp]);
            if (probe.nearest_apart_from(corner, &faces, &edges))
                .is_some_and(|near| near.distance < radius - tol)
            {
                return Err(BlendError::TooLarge(a.edge));
            }
            swings.push(Swing {
                vertex,
                edges: [a.edge, b.edge],
                corner,
                down,
                along: [along_a, along_b],
                reach,
                convex: a.convex,
            });
        }
    }
    Ok(swings)
}

/// How far short of `vertex` the tool for `edge` stops, if two rounds swing
/// there.
pub(super) fn stop(swings: &[Swing], edge: EdgeId, vertex: VertexId, radius: f64) -> Option<f64> {
    (swings.iter())
        .any(|s| s.vertex == vertex && s.edges.contains(&edge))
        .then_some(SHORT * radius)
}

/// Joins the two rounds that stopped short of each swing with the part of
/// a torus the ball sweeps between them.
pub(super) fn join(body: &mut Body, swings: &[Swing], radius: f64) -> Result<(), BlendError> {
    for swing in swings {
        swing.join(body, radius).ok_or(BlendError::Unsupported(
            swing.edges[0],
            "rounds that do not stop flat either side of a sharp edge",
        ))?;
    }
    if !swings.is_empty() && !check(body).is_empty() {
        return Err(BlendError::Unsupported(
            swings[0].edges[0],
            "rounds about a sharp edge that do not close",
        ));
    }
    Ok(())
}

/// The surface of a face and which way the face looks from it.
struct Skin {
    surface: Surface,
    way: Sense,
    sense: Sense,
}

impl Skin {
    fn of(body: &Body, face: FaceId) -> Option<Skin> {
        let held = body.surface(body.face(face).surface?);
        Some(Skin {
            surface: held.def.as_basic()?.clone(),
            way: held.sense,
            sense: body.face(face).sense,
        })
    }

    fn put(self, body: &mut Body, face: FaceId) {
        let surface = body.add_surface(self.surface, self.way);
        body.set_face_surface(face, Some(surface), self.sense);
    }
}

/// One round where it stopped short of the corner: the vertices of its
/// flat end, on the rounded edge, on the shared face and on the wall, and
/// the edges of the flat end that lead from the first to the other two.
struct End {
    on_edge: VertexId,
    on_face: VertexId,
    on_wall: VertexId,
    to_face: EdgeId,
    arc: EdgeId,
    round: FaceId,
}

fn edge_between(body: &Body, a: VertexId, b: VertexId) -> Option<EdgeId> {
    let mut found = (body.edges_at(a).into_iter()).filter(|&e| {
        body.edge_ends(e)
            .is_some_and(|ends| far_end(ends, a) == b && a != b)
    });
    let edge = found.next()?;
    found.next().is_none().then_some(edge)
}

/// Makes one edge of the two that meet at a vertex, and returns it.
fn join_at(body: &mut Body, vertex: VertexId) -> Option<EdgeId> {
    let &[first, second] = &body.edges_at(vertex)[..] else {
        return None;
    };
    if body.edge_ends(first)?[1] != vertex {
        body.reverse_edge(first);
    }
    if body.edge_ends(second)?[0] != vertex {
        body.reverse_edge(second);
    }
    body.join_edges(vertex).ok()?;
    Some(first)
}

/// The one fin of a face that leads to a vertex.
fn fin_into(body: &Body, face: FaceId, vertex: VertexId) -> Option<FinId> {
    let mut found = (body.face(face).loops.iter())
        .flat_map(|&ring| body.loop_(ring).fins().iter().copied())
        .filter(|&fin| body.fin_vertex(fin) == Some(vertex));
    let fin = found.next()?;
    found.next().is_none().then_some(fin)
}

/// Splits a face with a new edge from one vertex to another. Returns the
/// edge, and the two faces: the one that holds `marker` first.
fn split(
    body: &mut Body,
    face: FaceId,
    from: VertexId,
    to: VertexId,
    marker: EdgeId,
) -> Option<(EdgeId, FaceId, FaceId)> {
    let (a, b) = (fin_into(body, face, from)?, fin_into(body, face, to)?);
    let (edge, new) = body.make_edge_face(a, b).ok()?;
    let holds = |face: FaceId| body.faces_of_edge(marker).contains(&face);
    match (holds(face), holds(new)) {
        (true, false) => Some((edge, face, new)),
        (false, true) => Some((edge, new, face)),
        _ => None,
    }
}

/// The circle about `centre` from `from` to `to`, the short way.
fn arc(centre: Point3, from: Point3, to: Point3) -> Option<Curve> {
    let (a, b) = (from - centre, to - centre);
    let circle = Circle::new(centre, a.cross(b).normalized()?, a.normalized()?, a.norm()).ok()?;
    Some(Curve::Circle(circle))
}

impl Swing {
    /// What is left of one round's end, checked to be what the tool that
    /// stopped short should have left.
    fn end(&self, body: &Body, k: usize, vertex: VertexId, radius: f64) -> Option<End> {
        let tol = body.res_linear();
        let at = |v: VertexId, p: Point3| body.position(v).distance(p) <= tol;
        let stop = self.corner + self.along[k] * (SHORT * radius);
        let on_edge = (body.edges_at(vertex).into_iter())
            .filter_map(|e| Some(far_end(body.edge_ends(e)?, vertex)))
            .find(|&v| at(v, stop))?;
        let around = body.edges_at(on_edge);
        if around.len() != 3 {
            return None;
        }
        let leading_to = |p: Point3| {
            (around.iter().copied()).find(|&e| {
                body.edge_ends(e)
                    .is_some_and(|ends| at(far_end(ends, on_edge), p))
            })
        };
        let to_face = leading_to(stop + self.reach[k] * radius)?;
        let to_wall = leading_to(stop + self.down * radius)?;
        let on_face = far_end(body.edge_ends(to_face)?, on_edge);
        let on_wall = far_end(body.edge_ends(to_wall)?, on_edge);
        if body.edges_at(on_face).len() != 3 || body.edges_at(on_wall).len() != 3 {
            return None;
        }
        // The flat end is the round's section, and its arc the ball's.
        let arc = edge_between(body, on_face, on_wall)?;
        let Some(Curve::Circle(circle)) = body.curve(body.edge(arc).curve?).def.as_basic() else {
            return None;
        };
        let centre = stop + (self.down + self.reach[k]) * radius;
        if (circle.radius - radius).abs() > tol || circle.centre.distance(centre) > tol {
            return None;
        }
        let flat = *(body.faces_of_edge(to_face).iter())
            .find(|&&f| body.faces_of_edge(to_wall).contains(&f))?;
        let &[ring] = &body.face(flat).loops[..] else {
            return None;
        };
        let &[one, other] = &body.faces_of_edge(arc)[..] else {
            return None;
        };
        if body.loop_(ring).fins().len() != 3 || (one != flat && other != flat) {
            return None;
        }
        let round = if one == flat { other } else { one };
        let Some(Surface::Cylinder(cylinder)) =
            body.surface(body.face(round).surface?).def.as_basic()
        else {
            return None;
        };
        if (cylinder.radius - radius).abs() > tol
            || cylinder.axis.cross(self.along[k]).norm() > SQUARE
        {
            return None;
        }
        Some(End {
            on_edge,
            on_face,
            on_wall,
            to_face,
            arc,
            round,
        })
    }

    fn join(&self, body: &mut Body, radius: f64) -> Option<()> {
        let tol = body.res_linear();
        let vertex = (body.vertices()).find(|&v| body.position(v).distance(self.corner) <= tol)?;
        if body.edges_at(vertex).len() != 3 {
            return None;
        }
        let ends = [
            self.end(body, 0, vertex, radius)?,
            self.end(body, 1, vertex, radius)?,
        ];
        let left = [0, 1].map(|k| edge_between(body, vertex, ends[k].on_edge));
        let [Some(left_a), Some(left_b)] = left else {
            return None;
        };
        // The face the rounds share is the one both leftover edges are on.
        let shared = *(body.faces_of_edge(left_a).iter())
            .find(|&&f| body.faces_of_edge(left_b).contains(&f))?;
        let skins = [
            Skin::of(body, shared)?,
            Skin::of(body, ends[0].round)?,
            Skin::of(body, ends[1].round)?,
        ];
        if ends[0].round == ends[1].round || ends.iter().any(|end| end.round == shared) {
            return None;
        }

        // Take each flat end and each round into the shared face, and with
        // them the edges that only they kept apart. The corner is then the
        // one vertex between the two walls and what is left of that face.
        let mut along_wall = [left_a; 2];
        for (k, end) in ends.iter().enumerate() {
            body.kill_edge_face(end.to_face).ok()?;
            join_at(body, end.on_edge)?;
            body.kill_edge_face(end.arc).ok()?;
            along_wall[k] = join_at(body, end.on_wall)?;
        }
        if body.edges_at(vertex).len() != 3 {
            return None;
        }
        let all = *(body.faces_of_edge(along_wall[0]).iter())
            .find(|&&f| body.faces_of_edge(along_wall[1]).contains(&f))?;

        // Cut the rounds off again, each along the arc of its section at
        // the corner, and then the torus between those arcs along the
        // circle on the shared face.
        let [top_a, top_b] = [ends[0].on_face, ends[1].on_face];
        let (arc_a, round_a, rest) = split(body, all, top_a, vertex, along_wall[0])?;
        let (arc_b, round_b, rest) = split(body, rest, vertex, top_b, along_wall[1])?;
        let (rim, swept, shared) = split(body, rest, top_a, top_b, arc_a)?;

        // Where everything now is: the corner goes down the sharp edge to
        // the point the ball touches it at, and the rounds' ends on the
        // shared face go to where the ball leaves each of them.
        let pole = self.corner + self.down * radius;
        let touch = self.reach.map(|way| self.corner + way * radius);
        for (v, to) in [(vertex, pole), (top_a, touch[0]), (top_b, touch[1])] {
            let point = body.vertex(v).point;
            body.set_point_position(point, to);
        }
        let centres = self
            .reach
            .map(|way| self.corner + (self.down + way) * radius);
        for (edge, curve) in [
            (arc_a, arc(centres[0], touch[0], pole)?),
            (arc_b, arc(centres[1], pole, touch[1])?),
            (rim, arc(self.corner, touch[0], touch[1])?),
        ] {
            let curve = body.add_curve(curve, Sense::Positive);
            body.set_edge_curve(edge, Some(curve));
        }
        // Each round touches its wall along a line that now ends at the
        // pole.
        for (k, edge) in along_wall.into_iter().enumerate() {
            let [from, _] = body.edge_ends(edge)?;
            let way = if from == vertex {
                self.along[k]
            } else {
                -self.along[k]
            };
            let line = Line::new(body.position(from), way).ok()?;
            let curve = body.add_curve(Curve::Line(line), Sense::Positive);
            body.set_edge_curve(edge, Some(curve));
        }

        // The torus about the sharp edge's line, its tube's centres one
        // radius from the line and one radius below the shared face. The
        // part between the rounds runs from the circle, a quarter of the
        // way round the tube, in to the point on the line.
        let turn = self.reach[0].cross(self.reach[1]);
        let angle = turn.norm().atan2(self.reach[0].dot(self.reach[1]));
        let axis = -self.down;
        let first = if turn.dot(axis) > 0.0 { 0 } else { 1 };
        let torus = Surface::Torus(Torus::new(pole, axis, radius, radius, self.reach[first]).ok()?);
        let (u, v) = (0.5 * angle, 0.75 * std::f64::consts::PI);
        let (sin, cos) = u.sin_cos();
        let spoke = self.reach[first] * cos + axis.cross(self.reach[first]) * sin;
        let out =
            (torus.point(u, v) - (pole + spoke * radius)) * if self.convex { 1.0 } else { -1.0 };
        let sense = if torus.normal(u, v)?.dot(out) > 0.0 {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let [flat, skin_a, skin_b] = skins;
        flat.put(body, shared);
        skin_a.put(body, round_a);
        skin_b.put(body, round_b);
        let surface = body.add_surface(torus, Sense::Positive);
        body.set_face_surface(swept, Some(surface), sense);
        Some(())
    }
}
