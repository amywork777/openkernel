//! The arrangement of two bodies: every vertex and every piece of edge
//! that either body's faces are bounded by or cut along.
//!
//! Each pair of faces that could meet has its surfaces intersected, and
//! the curves clipped to both faces. The ends of what is left, with the
//! bodies' own vertices, are merged into the arrangement's vertices. Every
//! edge is split at the vertices on it, and every clipped curve that is
//! not already a piece of an edge becomes a piece of its own.

use super::prepare::{EdgeData, Prepared, Where};
use super::BooleanError;
use openkernel_geom::{intersect_curve_surface, intersect_surfaces, Curve, SurfaceMeeting};
use openkernel_math::{Interval, Point3};
use openkernel_topo::{EdgeId, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A stretch of curve between two vertices, or a whole closed curve.
pub(crate) struct Piece {
    pub curve: Arc<Curve>,
    /// The parameter at the first end and at the second.
    pub span: (f64, f64),
    /// The vertices at the ends. `None` for a closed curve with no vertex.
    pub ends: Option<[usize; 2]>,
    /// Whether the piece lies where the two bodies' boundaries meet.
    pub cut: bool,
    /// The edges the piece is part of, each with the index of its body.
    pub sources: Vec<(usize, EdgeId)>,
}

/// A piece taken in one direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Use {
    pub piece: usize,
    pub forward: bool,
}

impl Use {
    pub fn reversed(self) -> Use {
        Use {
            piece: self.piece,
            forward: !self.forward,
        }
    }
}

#[derive(Default)]
pub(crate) struct Arrangement {
    pub vertices: Vec<Point3>,
    /// How far the points merged into each vertex were from it.
    pub spread: Vec<f64>,
    /// Whether each vertex was a vertex of one of the bodies.
    pub original: Vec<bool>,
    pub pieces: Vec<Piece>,
    /// For each body and each of its faces, the loops as uses of pieces.
    pub loops: [Vec<Vec<Vec<Use>>>; 2],
    /// For each body and face, the vertices of its isolated loops.
    pub isolated: [Vec<Vec<usize>>; 2],
    /// For each body and face, the pieces that cross the face's interior.
    pub interior: [Vec<BTreeSet<usize>>; 2],
    /// For each body and face, the faces of the other body on the same
    /// surface, and whether the surfaces' natural normals agree.
    pub coincident: [Vec<Vec<(usize, bool)>>; 2],
    /// For each body, the vertex each of its vertices became.
    pub vertex_of: [BTreeMap<VertexId, usize>; 2],
}

impl Piece {
    pub fn interval(&self) -> Interval {
        Interval::new(self.span.0.min(self.span.1), self.span.0.max(self.span.1))
    }

    /// The parameter at the start of a use and the direction it leaves in.
    pub fn start(&self, forward: bool) -> (f64, f64) {
        let along = if self.span.1 >= self.span.0 {
            1.0
        } else {
            -1.0
        };
        if forward {
            (self.span.0, along)
        } else {
            (self.span.1, -along)
        }
    }

    /// The parameter of the point of the piece nearest to `p` and its
    /// distance, for a point near the piece.
    pub fn nearest(&self, p: Point3) -> (f64, f64) {
        let interval = self.interval();
        let mut t = self.curve.parameter_of(p);
        if let Some(period) = self.curve.range().period() {
            t = interval.low + (t - interval.low).rem_euclid(period);
        }
        if t > interval.high {
            let (low, high) = (
                self.curve.point(interval.low).distance(p),
                self.curve.point(interval.high).distance(p),
            );
            return if low <= high {
                (interval.low, low)
            } else {
                (interval.high, high)
            };
        }
        (t, self.curve.point(t).distance(p))
    }

    pub fn midpoint(&self) -> Point3 {
        self.curve.point(0.5 * (self.span.0 + self.span.1))
    }
}

/// A clipped stretch of an intersection curve, inside or on both faces.
struct Segment {
    curve: Arc<Curve>,
    span: (f64, f64),
    /// A whole closed curve that meets no edge.
    ring: bool,
    faces: [usize; 2],
    /// Whether it lies along the boundary of each face.
    on: [bool; 2],
}

/// The pairs of faces, one from each body, whose boxes overlap: a sweep
/// along x over both lists sorted by where they start.
fn overlapping(bodies: [&Prepared; 2], margin: f64) -> Vec<(usize, usize)> {
    let sorted = |body: &Prepared| {
        let mut order: Vec<usize> = (0..body.faces.len()).collect();
        order.sort_by(|&i, &j| {
            body.faces[i]
                .bounds
                .min
                .x
                .total_cmp(&body.faces[j].bounds.min.x)
        });
        order
    };
    let orders = [sorted(bodies[0]), sorted(bodies[1])];
    let mut pairs = Vec::new();
    // Every overlapping pair has one box that starts within the other.
    for k in 0..2 {
        let (these, those) = (bodies[k], bodies[1 - k]);
        for &i in &orders[k] {
            let a = &these.faces[i].bounds;
            let from =
                orders[1 - k].partition_point(|&j| those.faces[j].bounds.min.x < a.min.x - margin);
            for &j in &orders[1 - k][from..] {
                let b = &those.faces[j].bounds;
                if b.min.x > a.max.x + margin {
                    break;
                }
                if (1..3).all(|d| a.min[d] <= b.max[d] + margin && b.min[d] <= a.max[d] + margin) {
                    pairs.push(if k == 0 { (i, j) } else { (j, i) });
                }
            }
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// The parameters of `curve` at those of `points` that are on it.
fn parameters_on(curve: &Curve, points: &[Point3], tolerance: f64) -> Vec<f64> {
    points
        .iter()
        .filter_map(|&p| {
            let t = curve.parameter_of(p);
            (curve.point(t).distance(p) <= tolerance).then_some(t)
        })
        .collect()
}

pub(crate) fn arrange(bodies: [&Prepared; 2], tolerance: f64) -> Result<Arrangement, BooleanError> {
    // One distance decides everything: points this close are one point,
    // and surfaces this close all over are one surface.
    let merge = tolerance;
    let mut arrangement = Arrangement::default();
    for (k, body) in bodies.iter().enumerate() {
        let faces = body.faces.len();
        arrangement.interior[k] = vec![BTreeSet::new(); faces];
        arrangement.coincident[k] = vec![Vec::new(); faces];
    }

    // ---- Intersection curves, clipped to both faces ---------------------
    // Where each edge meets the surface of each face of the other body.
    let mut hits: [BTreeMap<(EdgeId, usize), Vec<Point3>>; 2] = [BTreeMap::new(), BTreeMap::new()];
    let mut segments: Vec<Segment> = Vec::new();
    for (fa, fb) in overlapping(bodies, merge) {
        let faces = [fa, fb];
        let surfaces = [bodies[0].faces[fa].surface, bodies[1].faces[fb].surface];
        let meeting = intersect_surfaces(surfaces[0], surfaces[1], bodies[0].window(fa), tolerance)
            .map_err(BooleanError::Intersection)?;
        let curves = match meeting {
            SurfaceMeeting::Coincident { same_normal } => {
                arrangement.coincident[0][fa].push((fb, same_normal));
                arrangement.coincident[1][fb].push((fa, same_normal));
                continue;
            }
            SurfaceMeeting::Curves(curves) => curves,
        };
        if curves.is_empty() {
            continue;
        }
        // Everywhere a boundary of either face could cross a curve.
        let mut candidates: Vec<Point3> = Vec::new();
        for k in 0..2 {
            let (body, other) = (bodies[k], bodies[1 - k]);
            for &(edge, _) in &body.faces[faces[k]].fins {
                let data = &body.edges[&edge];
                let found = hits[k].entry((edge, faces[1 - k])).or_insert_with(|| {
                    let meeting = intersect_curve_surface(
                        data.curve,
                        data.interval(),
                        other.faces[faces[1 - k]].surface,
                        tolerance,
                    );
                    meeting
                        .parameters
                        .into_iter()
                        .map(|t| data.curve.point(t))
                        .collect()
                });
                candidates.extend(found.iter().copied());
                if let Some(ends) = data.ends {
                    candidates.extend(ends.map(|v| body.body.position(v)));
                }
            }
        }
        for curve in curves {
            let curve = Arc::new(curve);
            let range = curve.range();
            let mut cuts = parameters_on(&curve, &candidates, merge);
            let period = range.period();
            if period.is_none() && range.interval.length().is_finite() {
                cuts.extend([range.interval.low, range.interval.high]);
            }
            cuts.sort_by(f64::total_cmp);
            let apart =
                |a: f64, b: f64| (b - a).abs() * curve.derivs(0.5 * (a + b)).d1.norm() > merge;
            cuts.dedup_by(|b, a| !apart(*a, *b));
            if let (Some(period), [first, .., last]) = (period, &cuts[..]) {
                if !apart(*last, *first + period) {
                    cuts.pop();
                }
            }
            let mut spans: Vec<(f64, f64, bool)> =
                cuts.windows(2).map(|w| (w[0], w[1], false)).collect();
            match (period, cuts.first(), cuts.last()) {
                (Some(period), Some(&first), Some(&last)) => {
                    spans.push((last, first + period, false))
                }
                (Some(period), _, _) => {
                    let low = range.interval.low;
                    spans.push((low, low + period, true));
                }
                _ => {}
            }
            for (from, to, ring) in spans {
                let middle = curve.point(0.5 * (from + to));
                let places = [bodies[0].locate(fa, middle), bodies[1].locate(fb, middle)];
                if places.contains(&Where::Outside) {
                    continue;
                }
                segments.push(Segment {
                    curve: curve.clone(),
                    span: (from, to),
                    ring,
                    faces,
                    on: places.map(|w| w == Where::Boundary),
                });
            }
        }
    }

    // ---- Vertices: the bodies' own and the ends of the segments ---------
    let mut points: Vec<Point3> = Vec::new();
    let mut own: [Vec<VertexId>; 2] = [Vec::new(), Vec::new()];
    for k in 0..2 {
        own[k] = bodies[k].body.vertices().collect();
        points.extend(own[k].iter().map(|&v| bodies[k].body.position(v)));
    }
    let originals = points.len();
    for segment in segments.iter().filter(|s| !s.ring) {
        points.push(segment.curve.point(segment.span.0));
        points.push(segment.curve.point(segment.span.1));
    }
    let cluster = merge_points(&points, merge, &mut arrangement);
    arrangement.original = vec![false; arrangement.vertices.len()];
    for &c in &cluster[..originals] {
        arrangement.original[c] = true;
    }
    let mut vertex_of: [BTreeMap<VertexId, usize>; 2] = [BTreeMap::new(), BTreeMap::new()];
    let mut next = 0;
    for k in 0..2 {
        for &v in &own[k] {
            vertex_of[k].insert(v, cluster[next]);
            next += 1;
        }
    }
    let mut segment_ends: Vec<Option<[usize; 2]>> = Vec::with_capacity(segments.len());
    for segment in &segments {
        if segment.ring {
            segment_ends.push(None);
        } else {
            segment_ends.push(Some([cluster[next], cluster[next + 1]]));
            next += 2;
        }
    }

    // ---- Edges split at the vertices on them ----------------------------
    let mut splits: [BTreeMap<EdgeId, BTreeSet<usize>>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for (segment, ends) in segments.iter().zip(&segment_ends) {
        let Some(ends) = ends else { continue };
        for k in 0..2 {
            let body = bodies[k];
            for &(edge, _) in &body.faces[segment.faces[k]].fins {
                let data = &body.edges[&edge];
                for &vertex in ends {
                    let own_end = data
                        .ends
                        .is_some_and(|ends| ends.iter().any(|v| vertex_of[k][v] == vertex));
                    if own_end {
                        continue;
                    }
                    let nearest = data.nearest(arrangement.vertices[vertex]);
                    if nearest.distance <= merge.max(data.tolerance) && !nearest.at_end {
                        splits[k].entry(edge).or_default().insert(vertex);
                    }
                }
            }
        }
    }
    let mut by_ends: BTreeMap<Option<(usize, usize)>, Vec<usize>> = BTreeMap::new();
    let key = |ends: Option<[usize; 2]>| ends.map(|[a, b]| (a.min(b), a.max(b)));
    let mut edge_pieces: [BTreeMap<EdgeId, Vec<Use>>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for k in 0..2 {
        for (&edge, data) in &bodies[k].edges {
            let pieces = split_edge(
                data,
                data.ends.map(|ends| ends.map(|v| vertex_of[k][&v])),
                splits[k].get(&edge),
                &arrangement.vertices,
            );
            let mut ids = Vec::with_capacity(pieces.len());
            for mut piece in pieces {
                piece.sources.push((k, edge));
                // An edge of one body lying along an edge of the other is
                // one piece.
                let twin = by_ends.get(&key(piece.ends)).and_then(|held| {
                    held.iter()
                        .copied()
                        .find(|&id| same_piece(&arrangement.pieces[id], &piece, merge))
                });
                let used = match twin {
                    Some(id) => {
                        let held = &mut arrangement.pieces[id];
                        held.cut = true;
                        held.sources.push((k, edge));
                        // The other body's edge may run the other way.
                        let forward = match (held.ends, piece.ends) {
                            (Some([a, b]), Some([c, _])) if a != b => a == c,
                            _ => {
                                let middle = piece.midpoint();
                                let (t, _) = held.nearest(middle);
                                let way = |p: &Piece, t: f64| {
                                    p.curve.derivs(t).d1 * (p.span.1 - p.span.0).signum()
                                };
                                way(held, t).dot(way(&piece, 0.5 * (piece.span.0 + piece.span.1)))
                                    > 0.0
                            }
                        };
                        Use { piece: id, forward }
                    }
                    None => {
                        by_ends
                            .entry(key(piece.ends))
                            .or_default()
                            .push(arrangement.pieces.len());
                        arrangement.pieces.push(piece);
                        Use {
                            piece: arrangement.pieces.len() - 1,
                            forward: true,
                        }
                    }
                };
                ids.push(used);
            }
            edge_pieces[k].insert(edge, ids);
        }
    }

    // ---- Segments become pieces, unless an edge is already there --------
    for (segment, &ends) in segments.iter().zip(&segment_ends) {
        let piece = Piece {
            curve: segment.curve.clone(),
            span: segment.span,
            ends,
            cut: true,
            sources: Vec::new(),
        };
        if let Some([a, b]) = ends {
            // Too short to be anything but one vertex.
            if a == b && piece.midpoint().distance(arrangement.vertices[a]) <= merge {
                continue;
            }
        }
        let twin = by_ends.get(&key(ends)).and_then(|held| {
            held.iter()
                .copied()
                .find(|&id| same_piece(&arrangement.pieces[id], &piece, merge))
        });
        let id = match twin {
            Some(id) => {
                arrangement.pieces[id].cut = true;
                id
            }
            None => {
                by_ends
                    .entry(key(ends))
                    .or_default()
                    .push(arrangement.pieces.len());
                arrangement.pieces.push(piece);
                arrangement.pieces.len() - 1
            }
        };
        for k in 0..2 {
            if !segment.on[k] {
                arrangement.interior[k][segment.faces[k]].insert(id);
            }
        }
    }

    // ---- The loops of every face in terms of pieces ---------------------
    for k in 0..2 {
        let body = bodies[k];
        for face in &body.faces {
            let mut loops = Vec::new();
            let mut isolated = Vec::new();
            for &loop_id in &body.body.face(face.id).loops {
                let held = body.body.loop_(loop_id);
                if let Some(vertex) = held.isolated_vertex() {
                    isolated.push(vertex_of[k][&vertex]);
                    continue;
                }
                let mut uses = Vec::new();
                for &fin in held.fins() {
                    let fin = body.body.fin(fin);
                    let pieces = &edge_pieces[k][&fin.edge];
                    if fin.sense.is_positive() {
                        uses.extend(pieces.iter().copied());
                    } else {
                        uses.extend(pieces.iter().rev().map(|used| used.reversed()));
                    }
                }
                loops.push(uses);
            }
            arrangement.loops[k].push(loops);
            arrangement.isolated[k].push(isolated);
        }
    }
    // A piece on a face's own boundary does not also cross the face.
    for k in 0..2 {
        for (face, loops) in arrangement.loops[k].iter().enumerate() {
            for used in loops.iter().flatten() {
                arrangement.interior[k][face].remove(&used.piece);
            }
        }
    }
    arrangement.vertex_of = vertex_of;
    Ok(arrangement)
}

/// Merges points closer together than `radius` into vertices, the earliest
/// point of each group giving the position. Returns the vertex of each
/// point.
fn merge_points(points: &[Point3], radius: f64, arrangement: &mut Arrangement) -> Vec<usize> {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&i, &j| points[i].x.total_cmp(&points[j].x));
    let mut parent: Vec<usize> = (0..points.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for (at, &i) in order.iter().enumerate() {
        for &j in &order[at + 1..] {
            if points[j].x - points[i].x > radius {
                break;
            }
            if points[i].distance(points[j]) <= radius {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                // The earliest point leads its group.
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut vertex: Vec<Option<usize>> = vec![None; points.len()];
    let mut cluster = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let lead = root(&mut parent, i);
        let id = *vertex[lead].get_or_insert_with(|| {
            arrangement.vertices.push(points[lead]);
            arrangement.spread.push(0.0);
            arrangement.vertices.len() - 1
        });
        arrangement.spread[id] = arrangement.spread[id].max(points[i].distance(points[lead]));
        cluster.push(id);
    }
    cluster
}

/// The pieces of an edge between its ends and the vertices on it.
fn split_edge(
    data: &EdgeData,
    ends: Option<[usize; 2]>,
    splits: Option<&BTreeSet<usize>>,
    vertices: &[Point3],
) -> Vec<Piece> {
    let curve = Arc::new(data.curve.clone());
    let (start, end) = data.span;
    let along = if end >= start { 1.0 } else { -1.0 };
    let mut stops: Vec<(f64, usize)> = splits
        .into_iter()
        .flatten()
        .map(|&vertex| (data.nearest(vertices[vertex]).parameter, vertex))
        .collect();
    stops.sort_by(|a, b| ((a.0 - start) * along).total_cmp(&((b.0 - start) * along)));
    match ends {
        Some([first, last]) => {
            stops.insert(0, (start, first));
            stops.push((end, last));
        }
        None => match stops.first() {
            // A ring edge with vertices on it now starts at the first.
            Some(&(t, vertex)) => stops.push((t + (end - start), vertex)),
            None => {
                return vec![Piece {
                    curve,
                    span: (start, end),
                    ends: None,
                    cut: false,
                    sources: Vec::new(),
                }]
            }
        },
    }
    stops
        .windows(2)
        .map(|pair| Piece {
            curve: curve.clone(),
            span: (pair[0].0, pair[1].0),
            ends: Some([pair[0].1, pair[1].1]),
            cut: false,
            sources: Vec::new(),
        })
        .collect()
}

/// Whether two pieces with the same ends are the same stretch of curve.
fn same_piece(a: &Piece, b: &Piece, tolerance: f64) -> bool {
    let near = |piece: &Piece, p: Point3| {
        let (t, distance) = piece.nearest(p);
        let interval = piece.interval();
        distance <= tolerance && t >= interval.low && t <= interval.high
    };
    if a.ends.is_none() {
        // Rings: three points of each on the other.
        return [0.1, 0.4, 0.7].iter().all(|&s| {
            let at = |piece: &Piece| {
                piece
                    .curve
                    .point(piece.span.0 + s * (piece.span.1 - piece.span.0))
            };
            near(a, at(b)) && near(b, at(a))
        });
    }
    near(a, b.midpoint()) && near(b, a.midpoint())
}
