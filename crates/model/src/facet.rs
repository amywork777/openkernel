//! Tessellation: a triangle mesh of the faces of a body.
//!
//! Every edge is first turned into one polyline, which the faces on either
//! side of it share, so the mesh of a solid is watertight. Each face is then
//! triangulated in the parameter space of its surface: its loops become
//! closed rings of constraint edges, points are added inside where the
//! surface curves, and a constrained Delaunay triangulation joins them up.

mod clearance;
mod trim_crease;

use crate::cdt::Cdt;
use openkernel_geom::Surface;
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, EdgeId, EdgePolyline, FaceId, FaceOutline, OutlineLoop, VertexId};
#[cfg(feature = "rayon")]
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How closely a mesh follows the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FacetOptions {
    /// The greatest distance between a facet and the surface or curve it
    /// stands in for.
    pub chord: f64,
    /// The greatest angle, in radians, between the surface normals at
    /// neighbouring mesh points, and between neighbouring chords of an edge.
    pub angle: f64,
}

impl FacetOptions {
    pub fn new(chord: f64, angle: f64) -> FacetOptions {
        FacetOptions { chord, angle }
    }
}

impl Default for FacetOptions {
    /// A chord of a hundredth of a unit and an angle of 20 degrees.
    fn default() -> FacetOptions {
        FacetOptions {
            chord: 0.01,
            angle: 20.0_f64.to_radians(),
        }
    }
}

/// Why a body could not be tessellated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FacetError {
    /// A tolerance is zero, negative or not a number.
    BadOptions,
    /// The face has no surface, or one of its edges has no curve.
    MissingGeometry(FaceId),
    /// The face is bounded in a way the tessellator does not handle yet.
    Unsupported(FaceId, &'static str),
    /// The loops of the face cross one another in parameter space.
    Triangulation(FaceId),
    /// The tolerances ask for more facets on this face than is sensible.
    TooFine(FaceId),
}

impl fmt::Display for FacetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FacetError::BadOptions => write!(f, "facet tolerances must be positive"),
            FacetError::MissingGeometry(face) => {
                write!(f, "{face:?} or one of its edges has no geometry")
            }
            FacetError::Unsupported(face, why) => {
                write!(f, "{face:?} cannot be tessellated yet: {why}")
            }
            FacetError::Triangulation(face) => {
                write!(f, "the loops of {face:?} cross in parameter space")
            }
            FacetError::TooFine(face) => {
                write!(f, "the tolerances ask for too many facets on {face:?}")
            }
        }
    }
}

impl std::error::Error for FacetError {}

/// A triangle mesh of a body.
///
/// Triangles index into `points`, and triangles of neighbouring faces share
/// the points along the edge between them. Each triangle runs anticlockwise
/// seen from the front of its face, and carries the face normal at each of
/// its corners.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub points: Vec<Point3>,
    pub triangles: Vec<[u32; 3]>,
    /// The unit normal of the face at each corner of each triangle.
    pub normals: Vec<[Vec3; 3]>,
    /// The face each triangle belongs to.
    pub faces: Vec<FaceId>,
}

impl Mesh {
    fn corners(&self, triangle: [u32; 3]) -> [Point3; 3] {
        triangle.map(|i| self.points[i as usize])
    }

    /// The total area of the triangles.
    pub fn area(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = self.corners(t);
                0.5 * (b - a).cross(c - a).norm()
            })
            .sum()
    }

    /// The volume the triangles enclose, which means something only for a
    /// closed mesh whose triangles face outwards.
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = self.corners(t);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    /// Whether directed triangle sides balance, allowing several surface fans
    /// at a shared non-manifold edge. Unlike `is_closed`, this does not require
    /// exactly two incident triangles. It checks boundary cancellation only.
    pub fn is_balanced(&self) -> bool {
        let mut sides: BTreeMap<(u32, u32), i64> = BTreeMap::new();
        for t in &self.triangles {
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                if a == b {
                    return false;
                }
                *sides.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
        }
        sides.values().all(|&n| n == 0)
    }

    /// Whether every triangle side is matched by exactly one side of
    /// another triangle running the other way: the mesh is a closed,
    /// consistently oriented surface.
    pub fn is_closed(&self) -> bool {
        let mut sides: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for t in &self.triangles {
            for i in 0..3 {
                *sides.entry((t[i], t[(i + 1) % 3])).or_default() += 1;
            }
        }
        sides
            .iter()
            .all(|(&(a, b), &count)| count == 1 && sides.get(&(b, a)) == Some(&1))
    }
}

/// A point of a ring or of the inside of a face: its outline coordinates
/// and its point in the mesh.
#[derive(Clone, Copy)]
struct Node {
    uv: [f64; 2],
    point: u32,
}

impl Node {
    fn shifted(self, axis: usize, by: f64) -> Node {
        let mut uv = self.uv;
        uv[axis] += by;
        Node {
            uv,
            point: self.point,
        }
    }
}

/// The triangles of one face.
pub(crate) struct FaceTriangles {
    pub(crate) face: FaceId,
    pub(crate) points: Vec<u32>,
    pub(crate) normals: Vec<Option<Vec3>>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

/// How far apart points may be in each parameter, and how long a unit of
/// each parameter is in space.
struct Steps {
    h: [f64; 2],
    scale: [f64; 2],
}

/// Triangulates faces between edges that are already drawn. It reads the
/// edges and adds points of its own inside faces, so several can work on
/// different faces of one body at once.
struct Faceter<'a> {
    body: &'a Body,
    options: FacetOptions,
    /// The same edge points for all workers. Local point ids start
    /// immediately after this slice, regardless of the worker.
    shared: &'a [Point3],
    added: Vec<Point3>,
    /// The polyline of each edge that has a curve, by the index of the
    /// edge, and the mesh points along it.
    lines: &'a [Option<EdgePolyline>],
    along_edge: &'a [Vec<u32>],
    /// The triangulation of the face before, whose storage the next uses.
    spare: Option<Cdt>,
}

/// The triangles of a face, or why it has none.
type Made = Result<FaceTriangles, FacetError>;

/// What one thread hands back: its points, and for each face it took the
/// place of the face in the body, which points were added for it, and its
/// triangles.
type Part = (Vec<Point3>, Vec<(usize, Range<usize>, Made)>);

/// How many edge points and faces a body has for each thread that works
/// on it. Smaller bodies are done before more threads could start.
const WORK_A_THREAD: usize = 256;

/// The most segments a seam, a pole or a row of inside points is cut into.
const MOST_STEPS: f64 = 4096.0;

/// Tessellates every face of a body.
pub fn tessellate(body: &Body, options: &FacetOptions) -> Result<Mesh, FacetError> {
    let (points, faces) = triangulate(body, options)?;
    let mut mesh = Mesh {
        points,
        ..Mesh::default()
    };
    let count = faces.iter().map(|face| face.triangles.len()).sum();
    mesh.triangles.reserve_exact(count);
    mesh.normals.reserve_exact(count);
    mesh.faces.reserve_exact(count);
    for face in faces {
        for triangle in &face.triangles {
            let corners = triangle.map(|i| face.points[i as usize]);
            let [a, b, c] = mesh.corners(corners);
            let flat = (b - a).cross(c - a).normalized().unwrap_or(Vec3::Z);
            mesh.triangles.push(corners);
            mesh.normals
                .push(triangle.map(|i| face.normals[i as usize].unwrap_or(flat)));
            mesh.faces.push(face.face);
        }
    }
    Ok(mesh)
}

/// Triangulates every face of a body in its own parameter space, over one
/// shared set of points.
pub(crate) fn triangulate(
    body: &Body,
    options: &FacetOptions,
) -> Result<(Vec<Point3>, Vec<FaceTriangles>), FacetError> {
    if !(options.chord > 0.0 && options.angle > 0.0) {
        return Err(FacetError::BadOptions);
    }
    #[cfg(feature = "rayon")]
    let threads = rayon::current_num_threads();
    #[cfg(not(feature = "rayon"))]
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    triangulate_on(body, options, threads)
}

/// Triangulates every face of a body with at most so many threads. The
/// result does not depend on how many there are.
fn triangulate_on(
    body: &Body,
    options: &FacetOptions,
    threads: usize,
) -> Result<(Vec<Point3>, Vec<FaceTriangles>), FacetError> {
    let result = triangulate_edges(body, options, threads, false);
    if matches!(result, Err(FacetError::Triangulation(_))) {
        // A chord may cut across a neighboring trim in a surface
        // chart. Refine shared lines before numbering either face.
        return triangulate_edges(body, options, threads, true);
    }
    result
}

fn triangulate_edges(
    body: &Body,
    options: &FacetOptions,
    threads: usize,
    repair: bool,
) -> Result<(Vec<Point3>, Vec<FaceTriangles>), FacetError> {
    // The polylines of the edges are found on all threads and their
    // points numbered on one, in the order of the edges, the ends of an
    // edge being the points of its vertices.
    let edges: Vec<EdgeId> = body.edges().collect();
    let found = spread(threads, edges.len(), |i| edge_line(body, options, edges[i]));
    let slots = edges.iter().map(|e| e.index() + 1).max().unwrap_or(0);
    let mut points: Vec<Point3> = Vec::new();
    let mut at_vertex: Vec<u32> = Vec::new();
    let mut lines: Vec<Option<EdgePolyline>> = (0..slots).map(|_| None).collect();
    for (&edge, line) in edges.iter().zip(found) {
        lines[edge.index()] = line;
    }
    if repair {
        clearance::refine(body, &mut lines);
    }
    let mut along_edge: Vec<Vec<u32>> = vec![Vec::new(); slots];
    let mut vertex = |points: &mut Vec<Point3>, vertex: VertexId| {
        if at_vertex.len() <= vertex.index() {
            at_vertex.resize(vertex.index() + 1, u32::MAX);
        }
        let held = &mut at_vertex[vertex.index()];
        if *held == u32::MAX {
            points.push(body.position(vertex));
            *held = points.len() as u32 - 1;
        }
        *held
    };
    for edge in edges {
        let Some(line) = &lines[edge.index()] else {
            continue;
        };
        let last = line.points.len() - 1;
        let ends = body.edge(edge).ends;
        let mut along = Vec::with_capacity(last + 1);
        for (i, &point) in line.points.iter().enumerate() {
            let id = match ends {
                Some([start, _]) if i == 0 => vertex(&mut points, start),
                Some([_, end]) if i == last => vertex(&mut points, end),
                None if i == last => along[0],
                _ => {
                    points.push(point);
                    points.len() as u32 - 1
                }
            };
            along.push(id);
        }
        along_edge[edge.index()] = along;
    }
    let (lines, along_edge) = (&lines[..], &along_edge[..]);
    let ids: Vec<FaceId> = body.faces().collect();
    let work = points.len() + ids.len();
    let threads = threads.min(ids.len()).min(work / WORK_A_THREAD).max(1);
    // Every thread numbers the points it adds after the points of the
    // edges, as if it worked alone, and notes which it added for each face.
    let turn = AtomicUsize::new(0);
    let batch = (ids.len() / (16 * threads)).max(1);
    let worker = || Faceter {
        body,
        options: *options,
        shared: &points,
        added: Vec::new(),
        lines,
        along_edge,
        spare: None,
    };
    // A single worker already emits faces and point ids in final order.
    if threads == 1 {
        let mut faceter = worker();
        let faces = ids
            .into_iter()
            .map(|id| faceter.face(id))
            .collect::<Result<_, _>>()?;
        let added = faceter.added;
        if points.is_empty() {
            return Ok((added, faces));
        }
        points.extend(added);
        return Ok((points, faces));
    }
    let run = || {
        let mut faceter = worker();
        let mut done = Vec::new();
        loop {
            let from = turn.fetch_add(batch, Ordering::Relaxed);
            if from >= ids.len() {
                break;
            }
            for (at, &face) in ids.iter().enumerate().skip(from).take(batch) {
                let first = faceter.added.len();
                let made = faceter.face(face);
                done.push((at, first..faceter.added.len(), made));
            }
        }
        (faceter.added, done)
    };
    #[cfg(feature = "rayon")]
    let parts: Vec<Part> = (0..threads).into_par_iter().map(|_| run()).collect();
    #[cfg(not(feature = "rayon"))]
    let parts: Vec<Part> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads).map(|_| scope.spawn(run)).collect();
        running
            .into_iter()
            .map(|thread| match thread.join() {
                Ok(part) => part,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    // The faces are put together in their order in the body, each with the
    // points added for it behind those of the faces before it, which is
    // what one thread alone would have made.
    let shared = points.len();
    let mut found: Vec<Option<(usize, Range<usize>, Made)>> =
        (0..ids.len()).map(|_| None).collect();
    let mut added = Vec::with_capacity(parts.len());
    for (part, (own, done)) in parts.into_iter().enumerate() {
        added.push(own);
        for (at, own, face) in done {
            found[at] = Some((part, own, face));
        }
    }
    let mut faces = Vec::with_capacity(ids.len());
    for (&id, found) in ids.iter().zip(found) {
        let (part, own, face) = found.ok_or(FacetError::Triangulation(id))?;
        let mut face = face?;
        let (first, now) = (shared + own.start, points.len());
        points.extend_from_slice(&added[part][own]);
        if now != first {
            for point in &mut face.points {
                if *point as usize >= shared {
                    *point = (*point as usize - first + now) as u32;
                }
            }
        }
        faces.push(face);
    }
    Ok((points, faces))
}

/// Does `each` for every number below `count` on up to so many threads
/// and gives the results in order.
fn spread<T: Send>(threads: usize, count: usize, each: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = threads.min(count / WORK_A_THREAD).max(1);
    if threads == 1 {
        return (0..count).map(each).collect();
    }
    #[cfg(feature = "rayon")]
    {
        (0..count)
            .into_par_iter()
            .with_min_len(WORK_A_THREAD)
            .map(&each)
            .collect()
    }
    #[cfg(not(feature = "rayon"))]
    {
        let share = count.div_ceil(threads);
        let each = &each;
        std::thread::scope(|scope| {
            let running: Vec<_> = (0..threads)
                .map(|k| {
                    let run = (k * share).min(count)..((k + 1) * share).min(count);
                    scope.spawn(move || run.map(each).collect::<Vec<T>>())
                })
                .collect();
            let mut all = Vec::with_capacity(count);
            for thread in running {
                match thread.join() {
                    Ok(part) => all.extend(part),
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
            all
        })
    }
}

/// The crossings of a grid of so many cells each way that are not on its
/// rim, every other one of every other row first, at the widest spacing
/// that fits, then those between them at half the spacing each time. A
/// triangulation given its points in this order is never much finer in
/// one place than another, so each point disturbs few triangles; given
/// them row by row, each undoes long thin triangles left by the row
/// before. Rows are walked back and forth so that each point is near the
/// one before it.
fn coarse_to_fine(cells_u: usize, cells_v: usize) -> impl Iterator<Item = (usize, usize)> {
    let mut stride = 1;
    while 2 * stride < cells_u.max(cells_v) {
        stride *= 2;
    }
    let top = stride;
    std::iter::successors(Some(top), |&stride| (stride > 1).then_some(stride / 2)).flat_map(
        move |stride| {
            (1..cells_u.div_ceil(stride)).flat_map(move |a| {
                let i = a * stride;
                let row = 1..cells_v.div_ceil(stride);
                let back = a % 2 == 0;
                let turned = row.clone().rev().filter(move |_| back);
                (row.filter(move |_| !back).chain(turned))
                    .map(move |b| (i, b * stride))
                    .filter(move |&(i, j)| {
                        stride == top || i % (2 * stride) != 0 || j % (2 * stride) != 0
                    })
            })
        },
    )
}

/// How many segments an edge's polyline needs for the normals of the
/// curved faces beside it to turn by no more than the options allow from
/// one point to the next, going by how far they turn over the segments it
/// has.
fn segments_for_faces(
    body: &Body,
    options: &FacetOptions,
    edge: EdgeId,
    line: &EdgePolyline,
) -> usize {
    let segments = line.points.len() - 1;
    let mut worst: f64 = 0.0;
    let mut seen: [Option<FaceId>; 2] = [None; 2];
    for &fin in &body.edge(edge).fins {
        let face = body.loop_(body.fin(fin).loop_id).face;
        if seen.contains(&Some(face)) {
            continue;
        }
        seen = [seen[1], Some(face)];
        let surface = (body.face(face).surface).and_then(|s| body.surface(s).def.as_basic());
        let Some(surface) = surface.filter(|s| !matches!(s, Surface::Plane(_))) else {
            continue;
        };
        let parameter_curve = body
            .edge_curve(edge)
            .and_then(|(curve, _)| crate::mass::parameter_trace(curve, surface, body.res_linear()));
        let curve_normal = |curve: &openkernel_geom::Curve, t| {
            if let Some(uv) = parameter_curve.as_ref() {
                let (u, v) = uv.uv(t);
                surface.normal(u, v)
            } else {
                surface.normal_near(curve.point(t))
            }
        };
        // A straight spline boundary can have matching endpoint normals
        // even when the surface turns substantially in between.
        if segments == 1
            && matches!(surface, Surface::Nurbs(_))
            && matches!(
                body.edge_curve(edge),
                Some((openkernel_geom::Curve::Line(_), _))
            )
        {
            let [a, b] = [line.points[0], line.points[1]];
            let mut previous = surface.normal_near(a);
            for i in 1..=8 {
                let current = surface.normal_near(a + (b - a) * (i as f64 / 8.));
                if let (Some(n), Some(m)) = (previous, current) {
                    worst = worst.max(8. * n.cross(m).norm().atan2(n.dot(m)));
                }
                previous = current;
            }
            continue;
        }
        // Breaks on spline rails are already vertices. Measure each
        // segment from its own side so a crease cannot trigger repeated
        // uniform subdivision of the entire rail.
        if let (Surface::Nurbs(_), Some((curve @ openkernel_geom::Curve::Nurbs(_), _))) =
            (surface, body.edge_curve(edge))
        {
            if !curve.breaks().0.is_empty() {
                for pair in line.parameters.windows(2) {
                    let h = (pair[1] - pair[0]) * 1e-7;
                    let normal = |t| curve_normal(curve, t);
                    if let (Some(a), Some(b)) = (normal(pair[0] + h), normal(pair[1] - h)) {
                        worst = worst.max(a.cross(b).norm().atan2(a.dot(b)));
                    }
                }
                continue;
            }
        }
        let mut before: Option<Vec3> = None;
        for (&p, &t) in line.points.iter().zip(&line.parameters) {
            let normal = if let Some(uv) = parameter_curve.as_ref() {
                let (u, v) = uv.uv(t);
                surface.normal(u, v)
            } else {
                surface.normal_near(p)
            };
            if let (Some(a), Some(b)) = (before, normal) {
                worst = worst.max(a.cross(b).norm().atan2(a.dot(b)));
            }
            before = normal;
        }
    }
    if worst > options.angle {
        // A little over, since the turning is not even.
        ((1.1 * segments as f64 * worst / options.angle).ceil() as usize).min(100_000)
    } else {
        0
    }
}

/// The polyline of an edge, as fine as its curve and the faces beside it
/// need.
fn edge_line(body: &Body, options: &FacetOptions, edge: EdgeId) -> Option<EdgePolyline> {
    let (chord, angle) = (options.chord, options.angle);
    let mut line = body.edge_polyline(edge, chord, angle)?;
    // The faces beside the edge may turn along it faster than its own
    // curve does, as a twisted face does along a straight edge. Its
    // points are then set as close as those faces need them.
    for _ in 0..4 {
        let needed = segments_for_faces(body, options, edge, &line);
        if needed < line.points.len() {
            break;
        }
        line = body.edge_polyline_of(edge, chord, angle, needed)?;
    }
    mark_crease_ends(body, edge, &mut line);
    Some(line)
}

// Locate crease endpoints on the original edge, including inner
// trims. Both adjacent faces receive exactly the same new samples.
fn mark_crease_ends(body: &Body, edge: EdgeId, line: &mut EdgePolyline) {
    let Some((curve, _)) = body.edge_curve(edge) else {
        return;
    };
    let tol = body.res_linear();
    let mut stops = Vec::new();
    for &fin in &body.edge(edge).fins {
        let Some(id) = body.face(body.fin_face(fin)).surface else {
            continue;
        };
        let Some(surface @ Surface::Nurbs(s)) = body.surface(id).def.as_basic() else {
            continue;
        };
        let trace = crate::mass::parameter_trace(curve, surface, body.res_linear());
        let uv_at = |t| {
            trace
                .as_ref()
                .map_or_else(|| s.parameters_of(curve.point(t)), |uv| uv.uv(t))
        };
        for axis in 0..2 {
            let cuts = creases(s, axis);
            if cuts.is_empty() {
                continue;
            }
            let d = if axis == 0 {
                s.u_domain()
            } else {
                s.v_domain()
            };
            let periodic = s.is_periodic();
            let wrap = [periodic.0, periodic.1][axis];
            let parameter = |t| {
                let (u, v) = uv_at(t);
                [u, v][axis]
            };
            let lift = |x: f64, near: f64| {
                if wrap {
                    x + ((near - x) / d.length()).round() * d.length()
                } else {
                    x
                }
            };
            // The sign of the edge velocity in this parameter is
            // enough to isolate a stationary point. Multiplying by
            // the positive Gram determinant avoids division near poles.
            let sample = |t| {
                let tangent = curve.derivs(t);
                let (u, v) = uv_at(t);
                let d = s.derivs(u, v);
                let (a, b) = if axis == 0 {
                    (d.du, d.dv)
                } else {
                    (d.dv, d.du)
                };
                ([u, v][axis], tangent.d1.cross(b).dot(a.cross(b)))
            };
            let (mut before, mut velocity) = sample(line.parameters[0]);
            let eps = d.length() * 1e-10;
            // A straight edge can still turn repeatedly in UV. Probe
            // according to the two spline bases, independently of the
            // chord error. Only actual hits and separating witnesses
            // are emitted into the shared boundary.
            let across = if axis == 0 {
                s.counts().1
            } else {
                s.counts().0
            };
            let degree = curve.spline().map_or(1, |c| c.degree());
            let mut isolated = Vec::new();
            use openkernel_geom::Curve;
            let basis = match curve {
                Curve::Trimmed(c) => c.basis(),
                c => c,
            };
            let middle = 0.5 * (line.parameters[0] + line.parameters.last().unwrap());
            if let Curve::Sp(sp) = basis {
                if matches!(sp.surface(),Surface::Nurbs(net) if net==s) {
                    trim_crease::uv_hits(
                        sp,
                        axis,
                        &cuts,
                        wrap.then_some(d.length()),
                        middle,
                        &mut isolated,
                    );
                }
            } else if matches!(
                basis,
                Curve::Line(_) | Curve::Circle(_) | Curve::Ellipse(_) | Curve::Nurbs(_)
            ) {
                for &cut in &cuts {
                    if let Ok(iso) = s.iso_curve(axis == 1, cut) {
                        if let Curve::Nurbs(spline) = basis {
                            trim_crease::spatial::hits(spline, &iso, middle, tol, &mut isolated);
                        } else {
                            trim_crease::hits(basis, &iso, middle, tol, &mut isolated);
                        }
                    }
                }
            }
            let budget = (4 * across.max(degree + 1)).min(4096);
            let span = (line.parameters.last().unwrap() - line.parameters[0]).abs();
            for chord in line.parameters.windows(2) {
                let n =
                    (((chord[1] - chord[0]).abs() / span * budget as f64).ceil() as usize).max(1);
                let mut left = chord[0];
                let first = stops.len();
                stops.extend(
                    isolated
                        .iter()
                        .copied()
                        .filter(|&t| t > chord[0].min(chord[1]) && t < chord[0].max(chord[1])),
                );
                for j in 1..=n {
                    let right = if j == n {
                        chord[1]
                    } else {
                        chord[0] + (chord[1] - chord[0]) * (j as f64 / n as f64)
                    };
                    let pair = [left, right];
                    left = right;
                    let (last, next_velocity) = sample(pair[1]);
                    let after = lift(last, before);
                    if j < n
                        && cuts.iter().any(|&k| {
                            (lift(k, after) - after).abs() <= eps && (after - before).abs() > eps
                        })
                    {
                        stops.push(right);
                    }
                    let mut spans = [(pair[0], before), (pair[1], after), (pair[1], after)];
                    if velocity * next_velocity < 0. {
                        // A grazing trim has no change of sign in position.
                        // Split at the extremum so a narrow excursion across
                        // a cut can also contribute both intersections.
                        let (mut a, mut b) = (pair[0], pair[1]);
                        for _ in 0..40 {
                            let m = (a + b) * 0.5;
                            if sample(m).1 * velocity > 0. {
                                a = m;
                            } else {
                                b = m;
                            }
                        }
                        let t = (a + b) * 0.5;
                        let p = lift(parameter(t), before);
                        if cuts.iter().any(|&cut| (p - lift(cut, p)).abs() <= eps) {
                            stops.push(t);
                        }
                        spans[1] = (t, p);
                    }
                    for w in spans.windows(2) {
                        let [(lo, x), (hi, y)] = [w[0], w[1]];
                        if lo == hi {
                            continue;
                        }
                        for &cut in &cuts {
                            let k = lift(cut, (x + y) * 0.5);
                            if k <= x.min(y) + eps || k >= x.max(y) - eps {
                                continue;
                            }
                            let (mut a, mut b) = (lo, hi);
                            for _ in 0..48 {
                                let mid = (a + b) * 0.5;
                                let value = lift(parameter(mid), k);
                                if (value < k) == (x < k) {
                                    a = mid
                                } else {
                                    b = mid
                                }
                            }
                            let t = (a + b) * 0.5;
                            if (lift(parameter(t), k) - k).abs() <= eps {
                                stops.push(t);
                            }
                        }
                    }
                    before = after;
                    velocity = next_velocity;
                }
                // A chord between two hits on the same crease would
                // run along it in UV. Keep a point inside each lobe.
                let mut hits = stops[first..].to_vec();
                if hits.len() > 1 {
                    hits.sort_by(f64::total_cmp);
                    for hit in hits.windows(2) {
                        let t = (hit[0] + hit[1]) * 0.5;
                        let x = parameter(t);
                        if !cuts.iter().any(|&k| (lift(k, x) - x).abs() <= eps) {
                            stops.push(t);
                        }
                    }
                }
            }
        }
    }
    add_stops(curve, line, tol, stops);
}

fn add_stops(
    curve: &openkernel_geom::Curve,
    line: &mut EdgePolyline,
    tol: f64,
    mut stops: Vec<f64>,
) {
    if stops.is_empty() {
        return;
    }
    let start = line.parameters[0];
    let span = line.parameters[line.parameters.len() - 1] - start;
    stops.sort_by(|a, b| a.total_cmp(b));
    if span < 0. {
        stops.reverse();
    }
    let mut i = 1;
    for t in stops {
        let f = (t - start) / span;
        if !(0. < f && f < 1.) {
            continue;
        }
        while (line.parameters[i] - start) / span < f {
            i += 1;
        }
        let p = curve.point(t);
        if p.distance(line.points[i - 1]) > tol && p.distance(line.points[i]) > tol {
            line.points.insert(i, p);
            line.parameters.insert(i, t);
        }
    }
}

// A full-multiplicity interior knot allows a jump in the tangent plane.
// Rational circles also have repeated knots at the quadrants, where
// the two limiting normals agree. Leave these joins alone.
fn creases(s: &openkernel_geom::NurbsSurface, axis: usize) -> Vec<f64> {
    let (degree, knots, across) = if axis == 0 {
        (s.u_degree(), s.u_knots(), s.v_domain())
    } else {
        (s.v_degree(), s.v_knots(), s.u_domain())
    };
    let (ts, mult) = knots.distinct();
    let mut cuts = vec![];
    for i in 1..ts.len() - 1 {
        if mult[i] < degree {
            continue;
        }
        let t = ts[i];
        let h = (t - ts[i - 1]).min(ts[i + 1] - t) * 1e-8;
        if (0..=8).any(|k| {
            let a = across.at(k as f64 / 8.);
            let normal = |b| {
                if axis == 0 {
                    s.normal(b, a)
                } else {
                    s.normal(a, b)
                }
            };
            match (normal(t - h), normal(t + h)) {
                (Some(n), Some(m)) => n.distance(m) > 1e-5,
                _ => true,
            }
        }) {
            cuts.push(t);
        }
    }
    let periodic = s.is_periodic();
    if [periodic.0, periodic.1][axis] {
        let d = if axis == 0 {
            s.u_domain()
        } else {
            s.v_domain()
        };
        let h = d.length() * 1e-10;
        if (0..=8).any(|i| {
            let a = across.at(i as f64 / 8.);
            let normal = |t| {
                if axis == 0 {
                    s.normal(t, a)
                } else {
                    s.normal(a, t)
                }
            };
            matches!((normal(d.low+h),normal(d.high-h)),(Some(n),Some(m)) if n.distance(m)>1e-5)
        }) {
            cuts.push(d.low);
            cuts.sort_by(f64::total_cmp);
            cuts.dedup();
        }
    }
    cuts
}

#[derive(Clone, Copy, Default)]
struct Band {
    limits: [Option<[f64; 2]>; 2],
}

impl Band {
    fn with(mut self, axis: usize, limits: [f64; 2]) -> Self {
        self.limits[axis] = Some(limits);
        self
    }
    fn interior(self, axis: usize) -> Option<[f64; 2]> {
        let [lo, hi] = self.limits[axis]?;
        let h = (hi - lo) * 1e-10;
        Some([lo + h, hi - h])
    }

    // At a crossing choose both one-sided limits independently.
    // The point itself stays exactly on the shared curves.
    fn inside(self, uv: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|axis| {
            self.interior(axis)
                .map_or(uv[axis], |[lo, hi]| uv[axis].clamp(lo, hi))
        })
    }
}

type Contours = Vec<Vec<Node>>;

// Each trim is directed with material on its left. Keep those
// directions, closing the two halves with opposite copies of each
// occupied interval of the cut. Each side tracks its own occupied intervals.
fn divide(
    rings: Contours,
    axis: usize,
    value: f64,
    eps: f64,
    mut between: impl FnMut([f64; 2], [f64; 2]) -> Vec<Node>,
) -> Option<[Contours; 2]> {
    let mut nodes = Vec::new();
    type Links = BTreeMap<usize, Vec<usize>>;
    let mut next = [Links::new(), Links::new()];
    let mut hits = vec![];
    // Count incident trim segments on each side separately. A touch
    // contributes two on one side, a crossing one on each. A segment
    // on the cut is already sampled by its neighbouring face.
    let mut toggle = vec![];
    let mut shared = BTreeMap::new();
    for ring in rings {
        if ring.len() < 3 {
            return None;
        }
        let mut ids = vec![];
        for mut node in ring {
            let i = nodes.len();
            if (node.uv[axis] - value).abs() <= eps {
                node.uv[axis] = value;
                let key = (node.point, node.uv[1 - axis].to_bits());
                if let Some(&id) = shared.get(&key) {
                    ids.push(id);
                    continue;
                }
                shared.insert(key, i);
                hits.push(i);
            }
            ids.push(i);
            nodes.push(node);
            toggle.push(0u8);
        }
        for k in 0..ids.len() {
            let (i, j) = (ids[k], ids[(k + 1) % ids.len()]);
            let a = nodes[i].uv[axis] - value;
            let b = nodes[j].uv[axis] - value;
            // Never split an unmarked boundary on just one face.
            if a * b < 0. {
                return None;
            }
            if a == 0. && b == 0. {
                continue;
            }
            let side = usize::from(a + b > 0.);
            next[side].entry(i).or_default().push(j);
            toggle[i] ^= 1 << side;
            toggle[j] ^= 1 << side;
        }
    }
    hits.sort_by(|&i, &j| nodes[i].uv[1 - axis].total_cmp(&nodes[j].uv[1 - axis]));
    let mut occupied = 0;
    for (k, &id) in hits.iter().enumerate() {
        occupied ^= toggle[id];
        if occupied == 0 {
            continue;
        }
        let pair = [id, *hits.get(k + 1)?];
        let (mut i, j) = (pair[axis], pair[1 - axis]);
        if nodes[i].uv[1 - axis] == nodes[j].uv[1 - axis] {
            return None;
        }
        let start = nodes.len();
        if occupied == 3 {
            nodes.extend(between(nodes[i].uv, nodes[j].uv));
        }
        for end in (start..nodes.len()).chain(std::iter::once(j)) {
            if occupied & 1 != 0 {
                next[0].entry(i).or_default().push(end);
            }
            if occupied & 2 != 0 {
                next[1].entry(end).or_default().push(i);
            }
            i = end;
        }
    }
    let trace = |mut links: Links| {
        let mut rings = vec![];
        while let Some((&first, _)) = links.first_key_value() {
            let mut ring = vec![];
            let mut at = first;
            loop {
                ring.push(nodes[at]);
                let choices = links.get_mut(&at)?;
                let end = choices.pop()?;
                if choices.is_empty() {
                    links.remove(&at);
                }
                at = end;
                if at == first {
                    break;
                }
            }
            if ring.len() < 3 {
                return None;
            }
            rings.push(ring);
        }
        Some(rings)
    };
    let [left, right] = next;
    Some([trace(left)?, trace(right)?])
}

impl Faceter<'_> {
    // Split the directed trim loops at each occupied knot interval.
    // Each side has its own local normal indices and the same position
    // indices along the split. An artificial periodic seam counts twice.
    fn bands(
        &mut self,
        surface: &Surface,
        outline: &FaceOutline,
        rings: &[Vec<Node>],
        axis: usize,
        cuts: &[Vec<f64>; 2],
        parent: Band,
    ) -> Option<Vec<(Band, Steps, Contours)>> {
        let mut rim = rings.to_vec();
        let mut bounds = vec![rim
            .iter()
            .flatten()
            .map(|n| n.uv[axis])
            .fold(f64::INFINITY, f64::min)];
        let high = rim
            .iter()
            .flatten()
            .map(|n| n.uv[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        let eps = (high - bounds[0]) * 1e-9;
        bounds.extend(
            cuts[axis]
                .iter()
                .copied()
                .filter(|&x| x > bounds[0] + eps && x < high - eps)
                .collect::<Vec<_>>(),
        );
        if bounds.len() > 1024 {
            return None;
        }
        bounds.push(high);
        let mut charts = Vec::new();

        for ab in bounds.windows(2) {
            let band = parent.with(axis, [ab[0], ab[1]]);
            let steps = measure(surface, outline, &self.options, true, Some(band));
            let contour;
            if ab[1] < high {
                let value = ab[1];
                let [left, right] = divide(rim, axis, value, eps, |from, to| {
                    // Split the first family at every crossing before copying
                    // the cut into the two rims. Subsequent splits reuse
                    // those exact ids, including on nonuniform knot grids.
                    let other = 1 - axis;
                    let mut cut = vec![];
                    if axis == 0 && !cuts[other].is_empty() {
                        let (x, y) = (from[other], to[other]);
                        // A trim vertex may already be the crossing.
                        // Inversion can place it a few ulps to one side.
                        let margin = (x - y).abs() * 1e-9;
                        let mut stops = vec![x];
                        stops.extend(
                            cuts[other]
                                .iter()
                                .copied()
                                .filter(|&t| t > x.min(y) + margin && t < x.max(y) - margin),
                        );
                        stops.push(y);
                        if x > y {
                            let n = stops.len();
                            stops[1..n - 1].reverse();
                        }
                        for span in stops.windows(2) {
                            let (a, b) = (span[0], span[1]);
                            let local = band.with(other, [a.min(b), a.max(b)]);
                            let sizes = measure(surface, outline, &self.options, true, Some(local));
                            if a != x {
                                cut.push(self.surface_node(surface, outline, [value, a]));
                            }
                            cut.extend(self.between(
                                surface,
                                outline,
                                &sizes,
                                [value, a],
                                [value, b],
                            ));
                        }
                    } else {
                        cut = self.between(surface, outline, &steps, from, to);
                    }
                    cut
                })?;
                contour = left;
                rim = right;
            } else {
                contour = std::mem::take(&mut rim);
            }
            if !contour.is_empty() {
                charts.push((band, steps, contour));
            }
        }
        Some(charts)
    }

    fn add_point(&mut self, point: Point3) -> u32 {
        self.added.push(point);
        (self.shared.len() + self.added.len() - 1) as u32
    }

    fn point(&self, id: u32) -> Point3 {
        let i = id as usize;
        if i < self.shared.len() {
            self.shared[i]
        } else {
            self.added[i - self.shared.len()]
        }
    }

    fn face(&mut self, face: FaceId) -> Result<FaceTriangles, FacetError> {
        let body = self.body;
        let missing = FacetError::MissingGeometry(face);
        let (basis, outline) = body
            .face_chart_from(face, |edge| self.lines[edge.index()].as_ref())
            .ok_or(missing)?;
        let surface = basis.as_ref();
        let mut cuts = [vec![], vec![]];
        let regular = matches!(surface, Surface::Nurbs(_))
            && outline.poles == [None, None]
            && !outline.loops.is_empty();
        if let Surface::Nurbs(s) = surface {
            cuts = [creases(s, 0), creases(s, 1)];
            if outline.u_negated {
                cuts[0] = cuts[0].iter().rev().map(|x| -x).collect();
            }
        }
        let adaptive = regular && cuts.iter().all(Vec::is_empty);
        let steps = measure(surface, &outline, &self.options, adaptive, None);
        // A single polar cap has a regular disk chart, provided its rim
        // avoids the opposite pole. The rim need not be a latitude circle.
        // Radius is angular distance from the pole. A longitude grid
        // would crowd points towards its centre and add a false seam.
        let cap = match (surface, outline.loops.as_slice()) {
            (Surface::Sphere(_), [rim]) if matches!(rim.winding, [1 | -1, 0]) => {
                let sign = rim.winding[0] as f64;
                rim.points
                    .iter()
                    .all(|p| sign * p.uv[1] > -std::f64::consts::FRAC_PI_2 + 1e-8)
                    .then_some((rim, sign))
            }
            _ => None,
        };
        let rings = if let Some((rim, sign)) = cap {
            let mut ring = self.loop_nodes(rim);
            for node in &mut ring {
                let [u, v] = node.uv;
                let r = std::f64::consts::FRAC_PI_2 - sign * v;
                let (sin, cos) = (sign * u).sin_cos();
                node.uv = [r * cos, r * sin];
            }
            vec![ring]
        } else {
            self.rings(face, surface, &outline, &steps)?
        };
        // The bridge can start anywhere around the surface. Lift knots
        // into the same unwrapped parameter range as its two copies.
        for (axis, values) in cuts.iter_mut().enumerate() {
            if let Some(period) = outline.periods[axis] {
                let lo = rings
                    .iter()
                    .flatten()
                    .map(|n| n.uv[axis])
                    .fold(f64::INFINITY, f64::min);
                let hi = rings
                    .iter()
                    .flatten()
                    .map(|n| n.uv[axis])
                    .fold(f64::NEG_INFINITY, f64::max);
                *values = values
                    .iter()
                    .flat_map(|&t| {
                        let first = t + ((lo - t) / period).ceil() * period;
                        [first, first + period]
                            .into_iter()
                            .filter(move |&x| x <= hi)
                    })
                    .collect();
                values.sort_by(f64::total_cmp);
            }
        }
        if regular
            && !adaptive
            && !rings.is_empty()
            && (cuts[0].len() + 1).saturating_mul(cuts[1].len() + 1) <= 1024
        {
            let mark = self.added.len();
            let first = usize::from(cuts[0].is_empty());
            let charts = self
                .bands(surface, &outline, &rings, first, &cuts, Band::default())
                .and_then(|rows| {
                    if first == 1 || cuts[1].is_empty() {
                        return Some(rows);
                    }
                    let mut cells = vec![];
                    for (band, _, rim) in rows {
                        cells.extend(self.bands(surface, &outline, &rim, 1, &cuts, band)?);
                    }
                    Some(cells)
                });
            if let Some(bands) = charts {
                let mut result = FaceTriangles {
                    face,
                    points: vec![],
                    normals: vec![],
                    triangles: vec![],
                };
                for (band, steps, rim) in bands {
                    let chart =
                        self.chart(surface, &outline, &steps, rim, true, None, Some(band))?;
                    let base = result.points.len() as u32;
                    result.points.extend(chart.points);
                    result.normals.extend(chart.normals);
                    result
                        .triangles
                        .extend(chart.triangles.into_iter().map(|t| t.map(|i| i + base)));
                }
                return Ok(result);
            }
            self.added.truncate(mark);
        }
        self.chart(
            surface,
            &outline,
            &steps,
            rings,
            adaptive,
            cap.map(|(_, sign)| sign),
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn chart(
        &mut self,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
        rings: Vec<Vec<Node>>,
        adaptive: bool,
        cap: Option<f64>,
        band: Option<Band>,
    ) -> Made {
        let body = self.body;
        let face = outline.face;
        let edge_chord = if adaptive {
            0.9 * self.options.chord
        } else {
            self.options.chord
        };
        let surface_uv = |[x, y]: [f64; 2]| {
            let uv = if let Some(sign) = cap {
                [
                    sign * y.atan2(x),
                    sign * (std::f64::consts::FRAC_PI_2 - x.hypot(y)),
                ]
            } else {
                [x, y]
            };
            outline.surface_uv(uv)
        };

        let normal_uv = |uv| surface_uv(band.map_or(uv, |b| b.inside(uv)));
        // Number the distinct points of the rings and join them with constraints.
        let mut nodes: Vec<Node> = Vec::new();
        let mut numbered: BTreeMap<[u64; 2], u32> = BTreeMap::new();
        let mut constraints: Vec<(u32, u32)> = Vec::new();
        let mut charts: BTreeMap<u32, Vec<[f64; 2]>> = BTreeMap::new();
        for ring in &rings {
            let ids: Vec<u32> = ring
                .iter()
                .map(|node| {
                    // Incident traces can evaluate one shared endpoint a few
                    // ulps apart. A slit then appears to cross itself. Reuse
                    // only this mesh point's roundoff-equivalent chart; seam
                    // copies and distinct self-contact branches stay separate.
                    let mut node = *node;
                    let known = charts.entry(node.point).or_default();
                    if let Some(&uv) = known.iter().find(|uv| {
                        (0..2).all(|axis| {
                            (uv[axis] - node.uv[axis]).abs()
                                <= 32.
                                    * f64::EPSILON
                                    * uv[axis].abs().max(node.uv[axis].abs()).max(1.)
                        })
                    }) {
                        node.uv = uv;
                    } else {
                        known.push(node.uv);
                    }
                    *numbered
                        .entry(node.uv.map(f64::to_bits))
                        .or_insert_with(|| {
                            nodes.push(node);
                            nodes.len() as u32 - 1
                        })
                })
                .collect();
            for i in 0..ids.len() {
                let (a, b) = (ids[i], ids[(i + 1) % ids.len()]);
                if a != b {
                    constraints.push((a, b));
                }
            }
        }
        if nodes.len() < 3 {
            return Err(FacetError::Triangulation(face));
        }
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for node in &nodes {
            for axis in 0..2 {
                low[axis] = low[axis].min(node.uv[axis]);
                high[axis] = high[axis].max(node.uv[axis]);
            }
        }
        // Triangles are chosen in a plane where a unit each way is as far
        // as the surface lets mesh points be apart, so that a triangle of
        // good shape there asks as much of the surface along one
        // parameter as along the other, and is long where the surface is
        // straight. A flat face is triangulated as it lies.
        let flat = matches!(surface, Surface::Plane(_));
        let metric = [0, 1].map(|axis| {
            let unit = steps.h[axis].min(high[axis] - low[axis]);
            if !flat && unit > 0.0 && unit.is_finite() {
                1.0 / unit
            } else {
                steps.scale[axis]
            }
        });
        let scaled = |uv: [f64; 2]| [uv[0] * metric[0], uv[1] * metric[1]];
        let (low_corner, high_corner) = (scaled(low), scaled(high));
        let mut cdt = match self.spare.take() {
            Some(done) => done.again(low_corner, high_corner),
            None => Cdt::new(low_corner, high_corner),
        };
        // The triangulation numbers its points from 3, after its enclosing triangle.
        let mut node_of: Vec<u32> = vec![u32::MAX; 3];
        let mut in_cdt: Vec<u32> = Vec::with_capacity(nodes.len());
        for (i, node) in nodes.iter().enumerate() {
            let id = cdt
                .insert(scaled(node.uv))
                .ok_or(FacetError::Triangulation(face))?;
            if id as usize == node_of.len() {
                node_of.push(i as u32);
            }
            in_cdt.push(id);
        }
        for (a, b) in constraints {
            cdt.constrain(in_cdt[a as usize], in_cdt[b as usize])
                .map_err(|_| FacetError::Triangulation(face))?;
        }
        cdt.classify();

        // Points inside the face, on a grid fine enough for the surface.
        let extent = [high[0] - low[0], high[1] - low[1]];
        let count = [0, 1].map(|axis| (extent[axis] / steps.h[axis]).ceil().max(1.0));
        if count[0] * count[1] > 4.0e6 {
            return Err(FacetError::TooFine(face));
        }
        if count[0] > 1.0 && count[1] > 1.0 {
            let spacing = [0, 1].map(|axis| extent[axis] / count[axis] * metric[axis]);
            let clear = 0.3 * spacing[0].min(spacing[1]);
            for (i, j) in coarse_to_fine(count[0] as usize, count[1] as usize) {
                {
                    let uv = [
                        low[0] + extent[0] * i as f64 / count[0],
                        low[1] + extent[1] * j as f64 / count[1],
                    ];
                    let p = scaled(uv);
                    let Some((triangle, true)) = cdt.find(p) else {
                        continue;
                    };
                    let corners = cdt.corners(triangle).map(|c| cdt.point(c));
                    let crowded = (0..3).any(|k| {
                        let (a, b) = (corners[k], corners[(k + 1) % 3]);
                        distance(p, a) < clear
                            || (cdt.edge_is_constrained(triangle, k)
                                && distance_to_segment(p, a, b) < clear)
                    });
                    if crowded {
                        continue;
                    }
                    if let Some(id) = cdt.insert(p) {
                        if id as usize == node_of.len() {
                            let (su, sv) = surface_uv(uv);
                            let point = self.add_point(surface.point(su, sv));
                            node_of.push(nodes.len() as u32);
                            nodes.push(Node { uv, point });
                        }
                    }
                }
            }
        }

        // With holes, the grid can leave triangles that reach from one
        // hole to another across a curved direction. Any triangle wider
        // than the surface allows gets a point in its middle.
        if rings.len() > 1 {
            for _ in 0..48 {
                let wide: Vec<[f64; 2]> = cdt
                    .inside_triangles()
                    .filter_map(|corners| {
                        let uv = corners.map(|c| nodes[node_of[c as usize] as usize].uv);
                        let too_wide = (0..2).any(|axis| {
                            let low = uv.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
                            let high = uv.iter().map(|p| p[axis]).fold(f64::NEG_INFINITY, f64::max);
                            high - low > 2.0 * steps.h[axis]
                        });
                        too_wide.then(|| {
                            [0, 1].map(|axis| (uv[0][axis] + uv[1][axis] + uv[2][axis]) / 3.0)
                        })
                    })
                    .collect();
                if wide.is_empty() {
                    break;
                }
                for uv in wide {
                    let p = scaled(uv);
                    let Some((_, true)) = cdt.find(p) else {
                        continue;
                    };
                    if let Some(id) = cdt.insert(p) {
                        if id as usize == node_of.len() {
                            let (su, sv) = surface_uv(uv);
                            let point = self.add_point(surface.point(su, sv));
                            node_of.push(nodes.len() as u32);
                            nodes.push(Node { uv, point });
                        }
                    }
                }
            }
        }

        // A triangle with all its corners on one curved edge would be made
        // again, facing the other way, by the face across that edge, and
        // the two would close off a pocket of no volume. A point in its
        // middle keeps the triangles of this face its own. A flat face
        // has no need: it meets no other flat face along a curve, and the
        // face it does meet there takes the point.
        let mut edges_at: BTreeMap<u32, Vec<EdgeId>> = BTreeMap::new();
        for &ring in body.face(face).loops.iter().filter(|_| !flat) {
            for &fin in body.loop_(ring).fins() {
                let edge = body.fin(fin).edge;
                let along = Some(&self.along_edge[edge.index()]).filter(|along| along.len() > 2);
                for &point in along.into_iter().flatten() {
                    let held = edges_at.entry(point).or_default();
                    if !held.contains(&edge) {
                        held.push(edge);
                    }
                }
            }
        }
        if !edges_at.is_empty() {
            for _ in 0..8 {
                let pockets: Vec<[f64; 2]> = cdt
                    .inside_triangles()
                    .filter_map(|corners| {
                        let held = corners.map(|c| nodes[node_of[c as usize] as usize]);
                        let [a, b, c] = held.map(|node| edges_at.get(&node.point));
                        let shared = (a?.iter()).any(|e| {
                            b.is_some_and(|b| b.contains(e)) && c.is_some_and(|c| c.contains(e))
                        });
                        let [a, b, c] = held.map(|node| node.point);
                        (shared && a != b && b != c && c != a).then(|| {
                            [0, 1].map(|axis| {
                                (held[0].uv[axis] + held[1].uv[axis] + held[2].uv[axis]) / 3.0
                            })
                        })
                    })
                    .collect();
                if pockets.is_empty() {
                    break;
                }
                for uv in pockets {
                    let p = scaled(uv);
                    let Some((_, true)) = cdt.find(p) else {
                        continue;
                    };
                    if let Some(id) = cdt.insert(p) {
                        if id as usize == node_of.len() {
                            let (su, sv) = surface_uv(uv);
                            let point = self.add_point(surface.point(su, sv));
                            node_of.push(nodes.len() as u32);
                            nodes.push(Node { uv, point });
                        }
                    }
                }
            }
        }

        // Triangles that reach the boundary are wider than the grid, and
        // a side may cross more of the surface's bend than the options
        // allow: its ends' normals too far apart, or its middle too far
        // off the surface, which to second order is an eighth of the
        // side along the change in the normal from end to end. Such a
        // side gets a point at its middle, unless it lies along an edge,
        // whose points are shared with the next face.
        let mut normal_at: Vec<Option<Option<Vec3>>> = Vec::new();
        let refinements = if flat {
            0
        } else if adaptive {
            32
        } else {
            12
        };
        for pass in 0..=refinements {
            if flat {
                break;
            }
            normal_at.resize(nodes.len(), None);
            let mut normal = |i: u32| {
                *normal_at[i as usize].get_or_insert_with(|| {
                    let (u, v) = normal_uv(nodes[i as usize].uv);
                    surface.normal(u, v)
                })
            };
            let mut middles: BTreeMap<(u32, u32), [f64; 2]> = BTreeMap::new();
            for corners in cdt.inside_triangles() {
                let split = if let Surface::Sphere(s) = surface {
                    let points =
                        corners.map(|c| self.point(nodes[node_of[c as usize] as usize].point));
                    sphere_split(points, s.radius, self.options.chord, |k| {
                        cdt.is_constrained(corners[k], corners[(k + 1) % 3])
                    })
                } else if adaptive {
                    let ids = corners.map(|c| node_of[c as usize]);
                    let points = ids.map(|i| self.point(nodes[i as usize].point));
                    spline_split(points, ids.map(&mut normal), edge_chord, |k| {
                        cdt.is_constrained(corners[k], corners[(k + 1) % 3])
                    })
                } else {
                    None
                };
                for k in 0..3 {
                    let (a, b) = (corners[k], corners[(k + 1) % 3]);
                    let (i, j) = (node_of[a as usize], node_of[b as usize]);
                    let key = (i.min(j), i.max(j));
                    if middles.contains_key(&key) || cdt.is_constrained(a, b) {
                        continue;
                    }
                    let (Some(n), Some(m)) = (normal(i), normal(j)) else {
                        continue;
                    };
                    let turn = n.cross(m).norm().atan2(n.dot(m));
                    let (from, to) = (nodes[i as usize], nodes[j as usize]);
                    let along = self.point(to.point) - self.point(from.point);
                    if split == Some(k)
                        || turn > self.options.angle
                        || along.dot(m - n).abs() > 8.0 * edge_chord
                    {
                        let middle = [0, 1].map(|axis| 0.5 * (from.uv[axis] + to.uv[axis]));
                        middles.insert(key, middle);
                    }
                }
            }
            if middles.is_empty() {
                break;
            }
            if pass == refinements {
                if adaptive {
                    return Err(FacetError::TooFine(face));
                }
                break;
            }
            if nodes.len() + middles.len() > 4_000_000 {
                return Err(FacetError::TooFine(face));
            }
            for uv in middles.into_values() {
                let p = scaled(uv);
                let Some((_, true)) = cdt.find(p) else {
                    continue;
                };
                if let Some(id) = cdt.insert(p) {
                    if id as usize == node_of.len() {
                        let (su, sv) = surface_uv(uv);
                        let point = self.add_point(surface.point(su, sv));
                        node_of.push(nodes.len() as u32);
                        nodes.push(Node { uv, point });
                    }
                }
            }
        }

        let side = if outline.u_negated { -1.0 } else { 1.0 };
        let triangles = cdt
            .inside_triangles()
            .map(|corners| corners.map(|c| node_of[c as usize]))
            .filter(|t| {
                // A triangle with two corners at a pole is a line in space.
                let [a, b, c] = t.map(|i| nodes[i as usize].point);
                a != b && b != c && c != a
            })
            .collect();
        self.spare = Some(cdt);
        normal_at.resize(nodes.len(), None);
        Ok(FaceTriangles {
            face,
            points: nodes.iter().map(|node| node.point).collect(),
            normals: (nodes.iter().zip(normal_at))
                .map(|(node, known)| {
                    let normal = known.unwrap_or_else(|| {
                        let (u, v) = normal_uv(node.uv);
                        surface.normal(u, v)
                    });
                    normal.map(|normal| normal * side)
                })
                .collect(),
            triangles,
        })
    }

    fn loop_nodes(&self, traced: &OutlineLoop) -> Vec<Node> {
        traced
            .points
            .iter()
            .map(|p| Node {
                uv: p.uv,
                point: self.along_edge[p.edge.index()][p.index],
            })
            .collect()
    }

    fn surface_node(&mut self, surface: &Surface, outline: &FaceOutline, uv: [f64; 2]) -> Node {
        let (u, v) = outline.surface_uv(uv);
        Node {
            uv,
            point: self.add_point(surface.point(u, v)),
        }
    }

    /// The closed rings that bound the face in the plane of its outline
    /// coordinates: the outer boundary first, then the holes.
    fn rings(
        &mut self,
        face: FaceId,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
    ) -> Result<Vec<Vec<Node>>, FacetError> {
        let unsupported = |why| FacetError::Unsupported(face, why);
        let mut plain: Vec<(Vec<Node>, f64)> = Vec::new();
        let mut winders: [Vec<(Vec<Node>, i32)>; 2] = [Vec::new(), Vec::new()];
        for traced in &outline.loops {
            let mut nodes = self.loop_nodes(traced);
            if let Surface::Plane(plane) = surface {
                // Incident trims share a topological vertex even when their
                // evaluated endpoints differ within tolerance. Give its
                // shared mesh point one planar chart position as well.
                for node in &mut nodes {
                    let (u, v) = plane.parameters_of(self.point(node.point));
                    node.uv = outline.outline_uv(u, v);
                }
            }
            match traced.winding {
                [0, 0] => plain.push((nodes, traced.signed_area())),
                [w, 0] if w.abs() == 1 => winders[0].push((nodes, w)),
                [0, w] if w.abs() == 1 => winders[1].push((nodes, w)),
                _ => {
                    return Err(unsupported(
                        "a loop that winds more than once round its surface",
                    ))
                }
            }
        }
        let mut holes: Vec<Vec<Node>> = Vec::new();
        let outer = if !winders[0].is_empty() || !winders[1].is_empty() {
            let axis = match (winders[0].is_empty(), winders[1].is_empty()) {
                (false, true) => 0,
                (true, false) => 1,
                _ => return Err(unsupported("loops that wind round both ways")),
            };
            let period =
                outline.periods[axis].expect("a loop winds only round a periodic parameter");
            holes.extend(plain.into_iter().map(|(nodes, _)| nodes));
            let mut round = std::mem::take(&mut winders[axis]);
            match round.len() {
                2 if round[0].1 + round[1].1 == 0 => {
                    if round[0].1 < 0 {
                        round.swap(0, 1);
                    }
                    let (minus, plus) = (
                        round.pop().expect("two loops").0,
                        round.pop().expect("two loops").0,
                    );
                    self.bridged(surface, outline, steps, axis, period, plus, minus, &holes)?
                }
                1 if axis == 0 => {
                    let (nodes, winding) = round.pop().expect("one loop");
                    let pole = outline.poles[if winding > 0 { 1 } else { 0 }].ok_or(
                        unsupported("one loop round a surface that does not close beyond it"),
                    )?;
                    self.capped(surface, outline, steps, period, nodes, winding, pole)?
                }
                _ => return Err(unsupported("loops round the surface that do not pair up")),
            }
        } else {
            let outers = plain.iter().filter(|(_, area)| *area > 0.0).count();
            match outers {
                0 => {
                    let mut loops: Vec<Vec<Node>> =
                        plain.into_iter().map(|(nodes, _)| nodes).collect();
                    let frame = self.framed(face, surface, outline, steps, &mut loops)?;
                    holes = loops;
                    frame
                }
                1 => {
                    let at = plain
                        .iter()
                        .position(|(_, area)| *area > 0.0)
                        .expect("one outer loop");
                    let (outer, _) = plain.remove(at);
                    holes.extend(plain.into_iter().map(|(nodes, _)| nodes));
                    outer
                }
                _ => return Err(unsupported("more than one outer loop")),
            }
        };
        // Bring each hole to the copy of itself that lies inside the outer ring.
        for hole in &mut holes {
            let probe = [0, 1].map(|axis| 0.5 * (hole[0].uv[axis] + hole[1 % hole.len()].uv[axis]));
            let shifts = |axis: usize| {
                let period = outline.periods[axis];
                (-2..=2).filter_map(move |k| match period {
                    Some(period) => Some(k as f64 * period),
                    None => (k == 0).then_some(0.0),
                })
            };
            let found = shifts(0)
                .flat_map(|du| shifts(1).map(move |dv| [du, dv]))
                .find(|shift| ring_contains(&outer, [probe[0] + shift[0], probe[1] + shift[1]]));
            if let Some(shift) = found {
                for node in hole.iter_mut() {
                    node.uv = [node.uv[0] + shift[0], node.uv[1] + shift[1]];
                }
            }
        }
        let mut rings = vec![outer];
        rings.extend(holes);
        Ok(rings)
    }

    /// How many segments to cut the straight line between two outline
    /// points into so that it follows the surface.
    fn segments(steps: &Steps, from: [f64; 2], to: [f64; 2]) -> usize {
        let needed = [0, 1]
            .map(|axis| ((to[axis] - from[axis]).abs() / steps.h[axis]).ceil())
            .into_iter()
            .fold(1.0, f64::max);
        needed.min(MOST_STEPS) as usize
    }

    /// New nodes strictly between two outline points, evenly spaced.
    fn between(
        &mut self,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Vec<Node> {
        let n = Self::segments(steps, from, to);
        (1..n)
            .map(|i| {
                let t = i as f64 / n as f64;
                let uv = [
                    from[0] + t * (to[0] - from[0]),
                    from[1] + t * (to[1] - from[1]),
                ];
                self.surface_node(surface, outline, uv)
            })
            .collect()
    }

    /// Sample a smooth artificial seam before it becomes a constraint.
    /// Both copies of a periodic seam must share these same point ids;
    /// refining just one copy later would open the mesh.
    fn seam_between(
        &mut self,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Result<Vec<Node>, FacetError> {
        let smooth = matches!(surface, Surface::Nurbs(s)
            if creases(s, 0).is_empty() && creases(s, 1).is_empty());
        if !smooth {
            return Ok(self.between(surface, outline, steps, from, to));
        }
        let n = Self::segments(steps, from, to);
        let at = |t: f64| {
            if t == 0. {
                from
            } else if t == 1. {
                to
            } else {
                [0, 1].map(|axis| from[axis] + t * (to[axis] - from[axis]))
            }
        };
        let sample = |uv| {
            let (u, v) = outline.surface_uv(uv);
            (surface.point(u, v), surface.normal(u, v))
        };
        let mut pending: Vec<_> = (0..n)
            .rev()
            .map(|i| (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64), 0))
            .collect();
        let mut accepted = Vec::new();
        while let Some((a, b, depth)) = pending.pop() {
            let middle = [0, 1].map(|axis| (a[axis] + b[axis]) * 0.5);
            let (p, na) = sample(a);
            let (q, nb) = sample(b);
            let chord = q - p;
            let length = chord.norm_squared();
            let turns = |a: Option<Vec3>, b: Option<Vec3>| {
                matches!((a, b), (Some(a), Some(b))
                    if a.cross(b).norm().atan2(a.dot(b)) > self.options.angle)
            };
            let mut split = turns(na, nb);
            let mut previous = na;
            for t in [0.25, 0.5, 0.75] {
                let uv = [0, 1].map(|axis| a[axis] + t * (b[axis] - a[axis]));
                let (point, normal) = sample(uv);
                let along = if length > 0. {
                    ((point - p).dot(chord) / length).clamp(0., 1.)
                } else {
                    0.
                };
                split |= point.distance(p + chord * along) > 0.9 * self.options.chord
                    || turns(previous, normal);
                previous = normal;
            }
            split |= turns(previous, nb);
            if split {
                if depth == 32
                    || middle == a
                    || middle == b
                    || pending.len() + accepted.len() >= 65_536
                {
                    return Err(FacetError::TooFine(outline.face));
                }
                pending.push((middle, b, depth + 1));
                pending.push((a, middle, depth + 1));
            } else if b != to {
                accepted.push(b);
            }
        }
        Ok(accepted
            .into_iter()
            .map(|uv| self.surface_node(surface, outline, uv))
            .collect())
    }

    /// One ring from two loops that wind round the surface in opposite
    /// directions, joined by a cut from one to the other that the ring runs
    /// along once each way, a period apart.
    #[allow(clippy::too_many_arguments)]
    fn bridged(
        &mut self,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
        axis: usize,
        period: f64,
        plus: Vec<Node>,
        minus: Vec<Node>,
        holes: &[Vec<Node>],
    ) -> Result<Vec<Node>, FacetError> {
        let other = 1 - axis;
        // The face is on the left of the loop that winds forwards: at
        // greater `v` for a loop round `u`, at lesser `u` for one round `v`.
        let towards = if axis == 0 { 1.0 } else { -1.0 };
        // Check the actual cut in the unwrapped chart. Angular extents
        // alone reject tilted passages between staggered holes, even when
        // a diagonal seam has ample room between their boundaries.
        let clear = |a, b| {
            holes
                .iter()
                .all(|hole| seam_misses(a, b, hole, outline.periods))
        };
        // The pair of points, one on each loop, that are nearest together.
        let stride = if holes.is_empty() {
            (plus.len() / 16).max(1)
        } else {
            1
        };
        let mut best = (0, 0, [0.0, 0.0], f64::INFINITY);
        // The best pair whose cut misses the holes, if there is one.
        let mut best_clear = best;
        for i in (0..plus.len()).step_by(stride) {
            for (j, candidate) in minus.iter().enumerate() {
                let mut shift = [0.0, 0.0];
                let along = candidate.uv[axis] - plus[i].uv[axis];
                shift[axis] = -(along / period).round() * period;
                if let Some(across_period) = outline.periods[other] {
                    let across = (candidate.uv[other] - plus[i].uv[other]) * towards;
                    shift[other] = -(across / across_period).floor() * across_period * towards;
                    if outline.seams_only
                        && (across + shift[other] * towards).abs() < 1e-10 * across_period
                    {
                        shift[other] += across_period * towards;
                    }
                }
                let gap =
                    [0, 1].map(|k| (candidate.uv[k] + shift[k] - plus[i].uv[k]) * steps.scale[k]);
                let apart = gap[0].hypot(gap[1]);
                if apart < best.3 {
                    best = (i, j, shift, apart);
                }
                if apart < best_clear.3
                    && !holes.is_empty()
                    && clear(
                        plus[i].uv,
                        [candidate.uv[0] + shift[0], candidate.uv[1] + shift[1]],
                    )
                {
                    best_clear = (i, j, shift, apart);
                }
            }
        }
        let (i, j, shift, _) = if best_clear.3.is_finite() {
            best_clear
        } else {
            best
        };
        // Each loop from its chosen point all the way round.
        let unrolled = |nodes: &[Node], from: usize, winding: f64, shift: [f64; 2]| -> Vec<Node> {
            let moved = |node: &Node, extra: f64| {
                let mut uv = [node.uv[0] + shift[0], node.uv[1] + shift[1]];
                uv[axis] += extra;
                Node {
                    uv,
                    point: node.point,
                }
            };
            let mut all: Vec<Node> = nodes[from..].iter().map(|node| moved(node, 0.0)).collect();
            all.extend(
                nodes[..from]
                    .iter()
                    .map(|node| moved(node, winding * period)),
            );
            all
        };
        let lower = unrolled(&plus, i, 1.0, [0.0, 0.0]);
        let upper = unrolled(&minus, j, -1.0, shift);
        let (a, b) = (lower[0], upper[0]);
        let mut cut = self.seam_between(surface, outline, steps, a.uv, b.uv)?;
        if let Surface::Nurbs(s) = surface {
            let span = b.uv[other] - a.uv[other];
            for knot in creases(s, other) {
                let value = if other == 0 && outline.u_negated {
                    -knot
                } else {
                    knot
                };
                let t = (value - a.uv[other]) / span;
                if t > 0.
                    && t < 1.
                    && !cut
                        .iter()
                        .any(|p| (p.uv[other] - value).abs() < span.abs() * 1e-10)
                {
                    let uv = [0, 1].map(|k| a.uv[k] + t * (b.uv[k] - a.uv[k]));
                    cut.push(self.surface_node(surface, outline, uv));
                }
            }
            cut.sort_by(|p, q| (p.uv[other] * span).total_cmp(&(q.uv[other] * span)));
        }
        let mut ring = lower;
        ring.push(a.shifted(axis, period));
        ring.extend(cut.iter().map(|node| node.shifted(axis, period)));
        ring.extend(upper.iter().map(|node| node.shifted(axis, period)));
        ring.push(b);
        ring.extend(cut.iter().rev());
        Ok(ring)
    }

    /// One ring from a loop that winds round `u` and the pole beyond it:
    /// the loop, a seam up to the pole, the pole itself spread out along
    /// the edge of the parameter range, and the seam back down.
    #[allow(clippy::too_many_arguments)]
    fn capped(
        &mut self,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
        period: f64,
        nodes: Vec<Node>,
        winding: i32,
        pole: f64,
    ) -> Result<Vec<Node>, FacetError> {
        let a = nodes[0];
        let far_u = a.uv[0] + winding as f64 * period;
        let tip = self.surface_node(surface, outline, [a.uv[0], pole]).point;
        let seam = self.seam_between(surface, outline, steps, a.uv, [a.uv[0], pole])?;
        let across = ((period / steps.h[0]).ceil().min(MOST_STEPS) as usize)
            .max(nodes.len().min(8))
            .max(3);
        let mut ring = nodes;
        ring.push(Node {
            uv: [far_u, a.uv[1]],
            point: a.point,
        });
        ring.extend(seam.iter().map(|node| Node {
            uv: [far_u, node.uv[1]],
            point: node.point,
        }));
        ring.extend((0..=across).map(|k| Node {
            uv: [far_u + (a.uv[0] - far_u) * k as f64 / across as f64, pole],
            point: tip,
        }));
        ring.extend(seam.iter().rev());
        Ok(ring)
    }

    /// A ring round the whole parameter range of a closed surface, for a
    /// face with no outer loop: seams where a parameter is periodic and
    /// poles where the surface closes to a point. The loops, which are all
    /// holes, are moved to lie within it.
    fn framed(
        &mut self,
        face: FaceId,
        surface: &Surface,
        outline: &FaceOutline,
        steps: &Steps,
        loops: &mut [Vec<Node>],
    ) -> Result<Vec<Node>, FacetError> {
        let unsupported = |why| FacetError::Unsupported(face, why);
        let open = unsupported("no outer loop on a surface that is not closed");
        let crowded = unsupported("holes all the way round a closed surface");
        let u_period = outline.periods[0].ok_or(open)?;
        let base = outline.outline_uv(
            surface.u_range().interval.low,
            surface.v_range().interval.low,
        );
        let u_low = window(
            loops,
            0,
            u_period,
            if outline.u_negated {
                base[0] - u_period
            } else {
                base[0]
            },
        )
        .ok_or(crowded)?;
        let (v_low, v_high, poles) = match (outline.periods[1], outline.poles) {
            (Some(v_period), _) => {
                let v_low = window(loops, 1, v_period, base[1]).ok_or(crowded)?;
                (v_low, v_low + v_period, false)
            }
            (None, [Some(low), Some(high)]) => (low, high, true),
            _ => return Err(open),
        };
        let nu = Self::segments(steps, [u_low, v_low], [u_low + u_period, v_low]).max(3);
        let nv = Self::segments(steps, [u_low, v_low], [u_low, v_high]).max(3);
        // A pole is one vertex, not a row of aliases. Repeated pole
        // vertices let refinement create several fans on the same mesh
        // edge. Keep the first regular row below every hole so shortening
        // the parameter boundary at the pole cannot cut off a trim.
        let mut collar = [
            v_low + (v_high - v_low) / nv as f64,
            v_high - (v_high - v_low) / nv as f64,
        ];
        if poles {
            for node in loops.iter().flatten() {
                collar[0] = collar[0].min(0.5 * (v_low + node.uv[1]));
                collar[1] = collar[1].max(0.5 * (v_high + node.uv[1]));
            }
        }
        let at = |i: usize, j: usize| {
            let v = if poles && j > 0 && j < nv {
                collar[0] + (collar[1] - collar[0]) * (j - 1) as f64 / (nv - 2) as f64
            } else {
                v_low + (v_high - v_low) * j as f64 / nv as f64
            };
            [u_low + u_period * i as f64 / nu as f64, v]
        };

        // Mesh points along the bottom and up the left side. The top and
        // the right side are the same points of space.
        let corner = self.surface_node(surface, outline, at(0, 0)).point;
        let top_corner = if poles {
            self.surface_node(surface, outline, at(0, nv)).point
        } else {
            corner
        };
        let mut bottom = vec![corner; nu + 1];
        if !poles {
            for (i, point) in bottom.iter_mut().enumerate().take(nu).skip(1) {
                *point = self.surface_node(surface, outline, at(i, 0)).point;
            }
        }
        let mut left = vec![corner; nv + 1];
        left[nv] = top_corner;
        for (j, point) in left.iter_mut().enumerate().take(nv).skip(1) {
            *point = self.surface_node(surface, outline, at(0, j)).point;
        }
        let mut ring = Vec::with_capacity(2 * (nu + nv));
        if poles {
            ring.push(Node {
                uv: at(nu / 2, 0),
                point: corner,
            });
        } else {
            ring.extend((0..=nu).map(|i| Node {
                uv: at(i, 0),
                point: bottom[i],
            }));
        }
        ring.extend((1..nv).map(|j| Node {
            uv: at(nu, j),
            point: left[j],
        }));
        if poles {
            ring.push(Node {
                uv: at(nu / 2, nv),
                point: top_corner,
            });
        } else {
            ring.extend((0..=nu).rev().map(|i| Node {
                uv: at(i, nv),
                point: bottom[i],
            }));
        }
        ring.extend((1..nv).rev().map(|j| Node {
            uv: at(0, j),
            point: left[j],
        }));
        Ok(ring)
    }
}

// Whether an unwrapped seam avoids all periodic copies of a hole.
fn seam_misses(a: [f64; 2], b: [f64; 2], hole: &[Node], periods: [Option<f64>; 2]) -> bool {
    let copies = |axis: usize| {
        let low = hole
            .iter()
            .map(|p| p.uv[axis])
            .fold(f64::INFINITY, f64::min);
        let high = hole
            .iter()
            .map(|p| p.uv[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        match periods[axis] {
            Some(period) => (
                ((a[axis].min(b[axis]) - high) / period).ceil() as i32,
                ((a[axis].max(b[axis]) - low) / period).floor() as i32,
            ),
            None if a[axis].max(b[axis]) < low || a[axis].min(b[axis]) > high => (1, 0),
            None => (0, 0),
        }
    };
    let (u, v) = (copies(0), copies(1));
    for i in u.0..=u.1 {
        for j in v.0..=v.1 {
            let shift = [
                i as f64 * periods[0].unwrap_or(0.),
                j as f64 * periods[1].unwrap_or(0.),
            ];
            let a = [a[0] - shift[0], a[1] - shift[1]];
            let b = [b[0] - shift[0], b[1] - shift[1]];
            if ring_contains(hole, a) || ring_contains(hole, b) {
                return false;
            }
            for k in 0..hole.len() {
                let (p, q) = (hole[k].uv, hole[(k + 1) % hole.len()].uv);
                if (0..2).any(|axis| {
                    a[axis].max(b[axis]) < p[axis].min(q[axis])
                        || p[axis].max(q[axis]) < a[axis].min(b[axis])
                }) {
                    continue;
                }
                let (x, y) = (crate::cdt::orient(a, b, p), crate::cdt::orient(a, b, q));
                let (z, w) = (crate::cdt::orient(p, q, a), crate::cdt::orient(p, q, b));
                if !((x > 0. && y > 0.)
                    || (x < 0. && y < 0.)
                    || (z > 0. && w > 0.)
                    || (z < 0. && w < 0.))
                {
                    return false;
                }
            }
        }
    }
    true
}

/// The start of a window one period wide along `axis` that no loop
/// straddles, and moves each loop into it. Returns `None` if the loops
/// leave no gap all the way round.
fn window(loops: &mut [Vec<Node>], axis: usize, period: f64, fallback: f64) -> Option<f64> {
    if loops.is_empty() {
        return Some(fallback);
    }
    let extent = |nodes: &[Node]| {
        nodes
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), node| {
                (low.min(node.uv[axis]), high.max(node.uv[axis]))
            })
    };
    // Each loop's extent, with its low end brought into one period.
    let mut spans: Vec<(f64, f64)> = loops
        .iter()
        .map(|nodes| {
            let (low, high) = extent(nodes);
            let wrapped = low.rem_euclid(period);
            (wrapped, wrapped + (high - low))
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The widest gap between the end of everything so far and the next start.
    let mut reach = spans[0].1;
    let mut best = (
        spans[0].0 + period - spans.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max),
        spans[0].0,
    );
    for &(low, high) in &spans[1..] {
        if low - reach > best.0 {
            best = (low - reach, low);
        }
        reach = reach.max(high);
    }
    let (gap, next_start) = best;
    if gap <= 0.0 {
        return None;
    }
    let start = next_start - 0.5 * gap;
    for nodes in loops.iter_mut() {
        let (low, _) = extent(nodes);
        let shift = -((low - start) / period).floor() * period;
        for node in nodes.iter_mut() {
            node.uv[axis] += shift;
        }
    }
    Some(start)
}

/// Whether a point is inside a closed ring, by counting crossings.
fn ring_contains(ring: &[Node], p: [f64; 2]) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i].uv, ring[(i + 1) % ring.len()].uv);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if x > p[0] {
                inside = !inside;
            }
        }
    }
    inside
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    distance(p, [a[0] + t * dx, a[1] + t * dy])
}

// For a quadratic patch the absolute interpolation error is bounded
// by 4*(a*x*y + b*y*z + c*z*x) in barycentric coordinates (x,y,z),
// where a,b,c are absolute midpoint errors in units of the target.
// The edge loop handles boundary maxima. An interior maximum exists
// only when each coefficient is less than the sum of the other two.
// Solving the stationary equations then gives 4abc / (2ab+2bc+2ca-a²-b²-c²).
fn spline_split(
    points: [Point3; 3],
    normals: [Option<Vec3>; 3],
    chord: f64,
    constrained: impl Fn(usize) -> bool,
) -> Option<usize> {
    let [Some(n), Some(m), Some(p)] = normals else {
        return None;
    };
    let normals = [n, m, p];
    let errors = [0, 1, 2].map(|i| {
        let j = (i + 1) % 3;
        (points[i] - points[j]).dot(normals[i] - normals[j]).abs() / (8. * chord)
    });
    let [a, b, c] = errors;
    let largest = a.max(b).max(c);
    if largest <= 0.75
        || 2. * largest >= a + b + c
        || 4. * a * b * c <= 2. * (a * b + b * c + c * a) - (a * a + b * b + c * c)
    {
        return None;
    }
    (0..3)
        .filter(|&i| !constrained(i))
        .max_by(|&i, &j| errors[i].total_cmp(&errors[j]))
}

// For a triangle inscribed in a sphere the closest point to the
// centre is its circumcentre if acute, otherwise the longest side's
// midpoint. A radial gap d allows a squared planar radius 2rd - d².
// Work in units of the sphere radius and avoid dividing by triangle area.
fn sphere_split(
    points: [Point3; 3],
    radius: f64,
    chord: f64,
    constrained: impl Fn(usize) -> bool,
) -> Option<usize> {
    let [a, b, c] = points;
    let (u, v) = ((b - a) / radius, (c - a) / radius);
    let l = [u.norm_squared(), (v - u).norm_squared(), v.norm_squared()];
    let longest = l[0].max(l[1]).max(l[2]);
    let d = (chord / radius).min(1.);
    let limit = 4. * d * (2. - d);
    let acute = 2. * longest < l.iter().sum::<f64>();
    if longest <= limit && (!acute || l[0] * l[1] * l[2] <= limit * u.cross(v).norm_squared()) {
        return None;
    }
    (0..3)
        .filter(|&i| !constrained(i))
        .max_by(|&i, &j| l[i].total_cmp(&l[j]))
}

/// Measures how the surface bends over the part of it the face may cover,
/// and from that how far apart mesh points may be.
fn measure(
    surface: &Surface,
    outline: &FaceOutline,
    options: &FacetOptions,
    adaptive: bool,
    band: Option<Band>,
) -> Steps {
    if let Surface::Plane(_) = surface {
        return Steps {
            h: [f64::INFINITY; 2],
            scale: [1.0; 2],
        };
    }
    if let Surface::Sphere(s) = surface {
        // On the unit sphere an angular grid cell of side h has
        // diagonal at most sqrt(2) h. Its half-diagonal must fit in
        // the allowed circle. Check actual triangles after trimming.
        let d = (options.chord / s.radius).min(1.);
        let step = (2. * d * (2. - d))
            .sqrt()
            .min(options.angle / std::f64::consts::SQRT_2);
        return Steps {
            h: [step; 2],
            scale: [s.radius; 2],
        };
    }
    // The part of the parameter range to look at: the box round the loops,
    // widened to the whole of a periodic or pole-ended range, since a face
    // may reach round the surface.
    let ranges = [surface.u_range(), surface.v_range()];
    let bounds = outline.bounds();
    let window: [[f64; 2]; 2] = [0, 1].map(|axis| {
        if let Some([lo, hi]) = band.and_then(|b| b.interior(axis)) {
            return if axis == 0 && outline.u_negated {
                [-hi, -lo]
            } else {
                [lo, hi]
            };
        }
        let natural = [ranges[axis].interval.low, ranges[axis].interval.high];
        let whole = ranges[axis].periodic || (axis == 1 && outline.poles != [None, None]);
        let around = bounds.map(|b| {
            // Outline `u` may be the negative of the surface's.
            if axis == 0 && outline.u_negated {
                [-b[0][1], -b[0][0]]
            } else {
                b[axis]
            }
        });
        match around {
            Some(b) if !whole => b,
            Some(b) => [
                if natural[0].is_finite() {
                    natural[0].min(b[0])
                } else {
                    b[0]
                },
                if natural[1].is_finite() {
                    natural[1].max(b[1])
                } else {
                    b[1]
                },
            ],
            None => natural,
        }
    });
    const N: usize = 8;
    let span = [window[0][1] - window[0][0], window[1][1] - window[1][0]];
    if !(span[0].is_finite() && span[1].is_finite()) {
        return Steps {
            h: [f64::INFINITY; 2],
            scale: [1.0; 2],
        };
    }
    let cell = [span[0] / N as f64, span[1] / N as f64];
    let sample = |i: usize, j: usize| {
        let (u, v) = (
            window[0][0] + cell[0] * i as f64,
            window[1][0] + cell[1] * j as f64,
        );
        (surface.derivs(u, v), surface.normal(u, v))
    };
    let grid: Vec<Vec<_>> = (0..=N)
        .map(|i| (0..=N).map(|j| sample(i, j)).collect())
        .collect();
    // The greatest second derivatives and rates of turn of the normal.
    let (mut bend, mut twist, mut turn) = ([0.0_f64; 2], 0.0_f64, [0.0_f64; 2]);
    let mut speed = [0.0_f64; 2];
    for i in 0..=N {
        for j in 0..=N {
            let (here, normal) = &grid[i][j];
            speed[0] += here.du.norm();
            speed[1] += here.dv.norm();
            let mut compare =
                |axis: usize, there: &(openkernel_geom::SurfaceDerivs, Option<Vec3>)| {
                    if cell[axis] <= 0.0 {
                        return;
                    }
                    let (along, across) = if axis == 0 {
                        (there.0.du - here.du, there.0.dv - here.dv)
                    } else {
                        (there.0.dv - here.dv, there.0.du - here.du)
                    };
                    bend[axis] = bend[axis].max(along.norm() / cell[axis]);
                    twist = twist.max(across.norm() / cell[axis]);
                    if let (Some(a), Some(b)) = (normal, there.1) {
                        turn[axis] = turn[axis].max((b - *a).norm() / cell[axis]);
                    }
                };
            if i < N {
                compare(0, &grid[i + 1][j]);
            }
            if j < N {
                compare(1, &grid[i][j + 1]);
            }
        }
    }
    let samples = ((N + 1) * (N + 1)) as f64;
    // A flat facet over a patch of sides hu, hv strays from the surface by
    // about (|Suu| hu² + 2 |Suv| hu hv + |Svv| hv²) / 8. Sampling
    // understates the peaks a little, hence the margin.
    const MARGIN: f64 = 1.15;
    let h = [0, 1].map(|axis| {
        // Keep a mixed-derivative floor on saddles where both axial
        // bends may vanish. The local midpoint test handles the rest.
        let curvature = MARGIN
            * if adaptive {
                bend[axis].max(twist / 2.)
            } else {
                bend[axis] + twist
            };
        let for_chord = if curvature > 0.0 {
            (4.0 * options.chord / curvature).sqrt()
        } else {
            f64::INFINITY
        };
        let for_angle = if turn[axis] > 0.0 {
            options.angle / (MARGIN * turn[axis])
        } else {
            f64::INFINITY
        };
        for_chord.min(for_angle)
    });
    // The normal turns across a cell from corner to corner by as much as
    // both sides together.
    let across = (0..2)
        .map(|axis| {
            let turned = MARGIN * turn[axis] * h[axis];
            if turned.is_finite() {
                turned * turned
            } else {
                0.0
            }
        })
        .sum::<f64>()
        .sqrt();
    let h = if across > options.angle {
        h.map(|step| step * options.angle / across)
    } else {
        h
    };
    // A rational parameter can run very quickly near one end without
    // bending the whole patch there. For smooth spline charts this is
    // only a starting grid: the local triangle checks refine the bends.
    // Do not spread an endpoint's parameter acceleration over the face.
    let seed_cells = (0..2)
        .map(|axis| (span[axis] / h[axis]).ceil().max(1.))
        .product::<f64>();
    let h = if adaptive && seed_cells > 65_536. {
        [0, 1].map(|axis| h[axis].max(span[axis] / 64.))
    } else {
        h
    };
    let scale = speed.map(|total| if total > 0.0 { total / samples } else { 1.0 });
    Steps { h, scale }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block, boolean, cylinder, sphere, BooleanOp, BooleanOptions};
    use openkernel_math::Frame;

    /// A plate with holes through it and a ball standing in its top: flat
    /// faces with inner loops and curved faces with points of their own.
    fn drilled() -> Body {
        let options = BooleanOptions::default();
        let mut body = block(&Frame::at(Vec3::new(2.0, 2.0, 0.0)), 4.0, 4.0, 1.0).unwrap();
        for i in 0..4 {
            for j in 0..4 {
                if (i, j) == (1, 1) {
                    continue;
                }
                let at = Frame::at(Vec3::new(i as f64 + 0.5, j as f64 + 0.5, -1.0));
                let tool = cylinder(&at, 0.3, 3.0).unwrap();
                body = boolean(&body, &tool, BooleanOp::Subtract, &options).unwrap();
            }
        }
        let ball = sphere(&Frame::at(Vec3::new(1.5, 1.5, 1.0)), 0.4).unwrap();
        boolean(&body, &ball, BooleanOp::Unite, &options).unwrap()
    }

    #[test]
    fn any_number_of_threads_makes_the_same_mesh() {
        let body = drilled();
        let options = FacetOptions::new(1e-4, 10.0_f64.to_radians());
        let (points, faces) = triangulate_on(&body, &options, 1).unwrap();
        assert!(points.len() > 8 * WORK_A_THREAD && faces.len() > 8);
        assert!(faces.iter().any(|face| face.points.len() > 1000));
        for threads in [2, 3, 8] {
            let (others, other_faces) = triangulate_on(&body, &options, threads).unwrap();
            assert!(others == points, "{threads} threads");
            assert_eq!(other_faces.len(), faces.len());
            for (a, b) in faces.iter().zip(&other_faces) {
                assert_eq!(a.face, b.face);
                assert!(a.points == b.points, "{threads} threads, {:?}", a.face);
                assert!(a.triangles == b.triangles);
                assert!(a.normals == b.normals);
            }
        }
    }
}
