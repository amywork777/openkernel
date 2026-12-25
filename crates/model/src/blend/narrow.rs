//! Faces too narrow for the ball.
//!
//! A ball rolled along a straight edge between two planes touches each a
//! fixed distance from the edge. Where a face is a strip between that edge
//! and another running the same way, and is narrower than that, the ball
//! never touches it: an edge tool made as if it did would end its arc on
//! the strip's plane out beyond the strip, and what it left would not be a
//! round between any two faces of the body.
//!
//! When the edge on the strip's other side is being rounded too, and the
//! ball that touches the two faces beyond the strip passes clear of it,
//! the strip is swallowed: one round runs from one outer face to the other,
//! and one tool takes both edges and the strip between them. Otherwise the
//! edge is refused as too tightly bounded for the radius.

use super::{solve, BlendError, Rolled, Shape, Wall};
use crate::sweep::{extrude, Profile, ProfileSide};
use openkernel_geom::Surface;
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, EdgeId, FaceId};
use std::collections::{BTreeMap, BTreeSet};

/// How far from parallel, as a sine, two directions that count as one may be.
const PARALLEL: f64 = 1e-9;

/// A straight edge between planes with a strip on one side.
struct Flank<'a> {
    held: &'a Rolled,
    /// The edge's ends, the first behind the second along the strip.
    ends: [Point3; 2],
    /// Which of the edge's two faces is the strip.
    strip: usize,
}

impl Flank<'_> {
    /// How far from the edge the ball touches the strip's plane.
    fn setback(&self, radius: f64) -> f64 {
        let centre = self.held.point + self.held.to_centre(radius);
        (centre
            - self.held.normals[self.strip]
                * (centre - self.held.point).dot(self.held.normals[self.strip]))
        .distance(self.held.point)
    }

    /// The way out of the material through the face beyond the edge.
    fn outer(&self) -> Vec3 {
        self.held.normals[1 - self.strip]
    }
}

fn straight(body: &Body, held: &Rolled) -> Option<[Point3; 2]> {
    let Shape::Straight { ends } = held.shape else {
        return None;
    };
    (held.walls.iter().all(|w| matches!(w, Wall::Flat))).then(|| ends.map(|v| body.position(v)))
}

/// The edge on the other side of a four-sided face from `edge`.
fn opposite(body: &Body, face: FaceId, edge: EdgeId) -> Option<EdgeId> {
    let &[ring] = &body.face(face).loops[..] else {
        return None;
    };
    let edges: Vec<EdgeId> = (body.loop_(ring).fins().iter())
        .map(|&fin| body.fin(fin).edge)
        .collect();
    let at = edges.iter().position(|&e| e == edge)?;
    (edges.len() == 4).then(|| edges[(at + 2) % 4])
}

/// What swallowing strips takes.
pub(super) struct Swallowed {
    /// A tool for each strip, with whether it is taken away or added.
    pub(super) tools: Vec<(bool, Body)>,
    /// The edges those tools deal with.
    pub(super) edges: BTreeSet<EdgeId>,
}

/// The tools for strips too narrow for the ball between two rolled edges.
pub(super) fn tools(
    body: &Body,
    rolled: &BTreeMap<EdgeId, Rolled>,
    radius: f64,
) -> Result<Swallowed, BlendError> {
    let tol = body.res_linear();
    let mut tools = Vec::new();
    let mut done = BTreeSet::new();
    for held in rolled.values() {
        let Some(ends) = straight(body, held) else {
            continue;
        };
        let Some(along) = (ends[1] - ends[0]).normalized() else {
            continue;
        };
        for strip in 0..2 {
            let face = held.faces[strip];
            let Some(across) = opposite(body, face, held.edge) else {
                continue;
            };
            let Some([a, b]) = body.edge(across).ends.map(|e| e.map(|v| body.position(v))) else {
                continue;
            };
            let straight_across = (body.edge_curve(across))
                .is_some_and(|(curve, _)| matches!(curve, openkernel_geom::Curve::Line(_)));
            let Some(way) = (b - a).normalized() else {
                continue;
            };
            if !straight_across || way.cross(along).norm() > PARALLEL {
                continue;
            }
            let apart = a - ends[0];
            let width = (apart - along * apart.dot(along)).norm();
            let near = Flank { held, ends, strip };
            let other = rolled.get(&across).and_then(|there| {
                let ends = straight(body, there)?;
                let ends = if way.dot(along) > 0.0 {
                    ends
                } else {
                    [ends[1], ends[0]]
                };
                let strip = there.faces.iter().position(|&f| f == face)?;
                Some(Flank {
                    held: there,
                    ends,
                    strip,
                })
            });
            match other {
                None => {
                    if near.setback(radius) > width + tol {
                        return Err(BlendError::TooLarge(held.edge));
                    }
                }
                Some(far) => {
                    if near.setback(radius) + far.setback(radius) <= width + tol {
                        continue;
                    }
                    if done.contains(&held.edge) || done.contains(&across) {
                        if done.contains(&held.edge) && done.contains(&across) {
                            continue;
                        }
                        return Err(BlendError::Unsupported(
                            held.edge,
                            "an edge between two faces too narrow for the ball",
                        ));
                    }
                    let tool = swallow(body, [&near, &far], face, along, radius)?;
                    tools.push((held.convex, tool));
                    done.extend([held.edge, across]);
                }
            }
        }
    }
    Ok(Swallowed { tools, edges: done })
}

/// One tool for two edges and the strip between them: out from each edge
/// to where the ball touches the face beyond it, and the ball's arc
/// between.
fn swallow(
    body: &Body,
    [near, far]: [&Flank; 2],
    strip: FaceId,
    along: Vec3,
    radius: f64,
) -> Result<Body, BlendError> {
    let tol = body.res_linear();
    let edge = near.held.edge;
    let unsupported = |what| BlendError::Unsupported(edge, what);
    if near.held.convex != far.held.convex {
        return Err(unsupported(
            "a face too narrow for the ball between a convex and a concave edge",
        ));
    }
    // Square ends: both edges begin on one plane across them and end on
    // another, and every other face at their ends lies on those planes,
    // so the tool can stop flat exactly there.
    for k in 0..2 {
        if (far.ends[k] - near.ends[k]).dot(along).abs() > tol {
            return Err(unsupported(
                "a face too narrow for the ball whose ends are not square",
            ));
        }
    }
    let sides = [
        near.held.faces[1 - near.strip],
        strip,
        far.held.faces[1 - far.strip],
    ];
    for flank in [near, far] {
        let Shape::Straight { ends } = flank.held.shape else {
            unreachable!("flanks are straight");
        };
        for vertex in ends {
            let around = body.edges_at(vertex);
            for face in around.iter().flat_map(|&e| body.faces_of_edge(e)) {
                if sides.contains(&face) {
                    continue;
                }
                let flat = (body.face(face).surface)
                    .and_then(|s| body.surface(s).def.as_basic())
                    .is_some_and(|s| matches!(s, Surface::Plane(p) if p.normal.cross(along).norm() <= PARALLEL));
                if !flat {
                    return Err(unsupported(
                        "a face too narrow for the ball whose ends are not square",
                    ));
                }
            }
        }
    }
    // The ball's centre, across the edges at their first ends: the radius
    // behind both outer faces for convex edges, in front for concave.
    let distance = if near.held.convex { -radius } else { radius };
    let (start, end) = (near.ends[0], far.ends[0]);
    let (first, second) = (near.outer(), far.outer());
    let offset = solve(
        [first, second, along],
        [distance, distance + (end - start).dot(second), 0.0],
    )
    .ok_or(BlendError::TooLarge(edge))?;
    let centre = start + offset;
    // The ball must pass clear of the strip, or it is not swallowed.
    let from_strip = offset.dot(near.held.normals[near.strip]) * distance.signum();
    if from_strip <= radius + tol {
        return Err(unsupported(
            "a face too narrow for the ball that the ball still reaches",
        ));
    }
    let touches = [centre - first * distance, centre - second * distance];
    // Each touch must be out from its own edge on its own outer face.
    for (flank, (touch, from)) in [near, far]
        .into_iter()
        .zip([(touches[0], start), (touches[1], end)])
    {
        let into = flank
            .held
            .across_faces()
            .ok_or(BlendError::TooLarge(edge))?[1 - flank.strip];
        if (touch - from).dot(into) < -tol {
            return Err(BlendError::TooLarge(edge));
        }
    }
    let outline = Profile::new(
        start,
        along,
        &[
            ProfileSide::Line { to: touches[0] },
            ProfileSide::Arc {
                to: touches[1],
                centre,
                anticlockwise: (touches[0] - centre).cross(touches[1] - centre).dot(along) > 0.0,
            },
            ProfileSide::Line { to: end },
            ProfileSide::Line { to: start },
        ],
    )?;
    let length = (near.ends[1] - near.ends[0]).dot(along);
    Ok(extrude(&outline, along * length)?)
}
