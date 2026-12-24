//! Questions asked of a body without changing it: is a point inside it,
//! where does a ray pass through it, and which point of it is nearest to
//! some other point.
//!
//! A [`Probe`] is a body made ready for such questions. Making one costs a
//! box round every face, so a caller with many questions keeps the probe
//! and asks them of it. The free functions make a probe for one question.

mod index;

use crate::boolean::prepare::{Containment, EdgeData, Prepared, Where};
use crate::boolean::BooleanError;
use openkernel_geom::{intersect_curve_surface, Curve, Line, Surface};
use openkernel_math::{Aabb, Interval, Point3, Vec3};
use openkernel_topo::{Body, EdgeId, EdgeInterval, EdgePolyline, EntityRef, FaceId, FinId};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Why a question could not be answered.
#[derive(Clone, Debug, PartialEq)]
pub enum QueryError {
    /// The body has no faces.
    NoFaces,
    /// A face or an edge has no geometry of its own, or a face is unbounded.
    MissingGeometry,
    /// The direction of a ray has no length.
    NoDirection,
    /// Every ray tried from the point grazed a face or passed through an
    /// edge, so the point could not be placed.
    Undecided,
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::NoFaces => write!(f, "the body has no faces"),
            QueryError::MissingGeometry => {
                write!(
                    f,
                    "a face or edge has no geometry of its own or is unbounded"
                )
            }
            QueryError::NoDirection => write!(f, "the direction of the ray has no length"),
            QueryError::Undecided => write!(f, "the point could not be placed"),
        }
    }
}

impl std::error::Error for QueryError {}

impl From<BooleanError> for QueryError {
    fn from(error: BooleanError) -> QueryError {
        match error {
            BooleanError::NotSolid => QueryError::NoFaces,
            BooleanError::Unclassified => QueryError::Undecided,
            _ => QueryError::MissingGeometry,
        }
    }
}

/// Where a point is relative to a solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enclosure {
    Inside,
    Outside,
    /// On the boundary, on this face. A point on an edge or at a vertex is
    /// on each of the faces there, and one of them is named.
    On(FaceId),
}

/// A place where a ray meets a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// How far along the ray, in the length of its direction made a unit.
    pub distance: f64,
    pub point: Point3,
    pub face: FaceId,
    /// The normal of the face at the point, which on a solid looks out of
    /// it: the ray goes in where this opposes its direction. `None` where
    /// the surface has no normal, as at the apex of a cone.
    pub normal: Option<Vec3>,
}

/// The point of a body nearest to some point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    pub point: Point3,
    pub distance: f64,
    /// What the point is on: a face, or an edge or a vertex of one.
    pub on: EntityRef,
}

/// The points of two bodies that are nearest to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Separation {
    /// How far apart the bodies' faces, edges and vertices are at their
    /// nearest. Nothing where they meet.
    pub distance: f64,
    /// The point of the first body and what it is on, with `distance`
    /// from that point to the second body.
    pub first: Nearest,
    /// The same for the second body.
    pub second: Nearest,
}

/// How two solids lie to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// Nothing of either is in or on the other.
    Apart,
    /// Their boundaries meet and nothing is inside both: a ball resting
    /// on a block.
    Touching,
    /// Some volume is inside both.
    Overlapping,
    /// The first is inside the second, clear of its boundary.
    FirstInside,
    /// The second is inside the first, clear of its boundary.
    SecondInside,
}

/// A body made ready for questions.
pub struct Probe<'a> {
    prepared: Prepared<'a>,
    index: index::Index,
    traces: RefCell<BTreeMap<FinId, EdgePolyline>>,
}

/// What a point of a body is on, with the parameters that place it there.
enum Place<'a> {
    /// A face by its index, at these parameters of its surface.
    Face(usize, &'a Surface, [f64; 2]),
    /// An edge, at this parameter of its curve.
    Edge(&'a Curve, Interval, f64),
    /// A vertex, or anything else that does not move.
    Fixed(Point3),
}

impl Place<'_> {
    /// The point at parameters moved by `by`, and how it moves with each.
    fn at(&self, by: &[f64]) -> (Point3, Vec<Vec3>) {
        match self {
            Place::Face(_, surface, [u, v]) => {
                let d = surface.derivs(u + by[0], v + by[1]);
                (d.point, vec![d.du, d.dv])
            }
            Place::Edge(curve, _, t) => {
                let d = curve.derivs(t + by[0]);
                (d.point, vec![d.d1])
            }
            Place::Fixed(point) => (*point, Vec::new()),
        }
    }

    fn freedom(&self) -> usize {
        match self {
            Place::Face(..) => 2,
            Place::Edge(..) => 1,
            Place::Fixed(_) => 0,
        }
    }
}

impl<'a> Probe<'a> {
    /// Makes a body ready. Its faces need surfaces and its edges curves.
    pub fn new(body: &'a Body) -> Result<Probe<'a>, QueryError> {
        let prepared = Prepared::new(body, body.res_linear())?;
        Ok(Probe {
            prepared,
            index: index::Index::default(),
            traces: RefCell::default(),
        })
    }

    /// The body the questions are asked of.
    pub fn body(&self) -> &'a Body {
        self.prepared.body
    }

    /// A box that holds the body.
    pub fn bounds(&self) -> Aabb {
        self.prepared.bounds
    }

    /// Whether a point is inside the solid, outside it or on its boundary,
    /// to within the body's linear resolution. Inside is the side the
    /// faces look away from, so a point in a void of the solid is outside.
    pub fn contains(&self, p: Point3) -> Result<Enclosure, QueryError> {
        Ok(match self.prepared.contains(p)? {
            Containment::Inside => Enclosure::Inside,
            Containment::Outside => Enclosure::Outside,
            Containment::On(face) => Enclosure::On(self.prepared.faces[face].id),
        })
    }

    /// Every place a ray from `origin` along `direction` meets the body,
    /// nearest first, the origin included if it is on the body.
    ///
    /// A ray through an edge or a vertex meets each face there, and is
    /// given one hit for the place, on one of them. A ray that only
    /// touches a curved face has a hit where it touches. A face the ray
    /// lies in gives no hits of its own: the ray is seen to enter and
    /// leave it by the faces round it.
    pub fn ray(&self, origin: Point3, direction: Vec3) -> Result<Vec<RayHit>, QueryError> {
        let prepared = &self.prepared;
        let direction = direction.normalized().ok_or(QueryError::NoDirection)?;
        let line: Curve = Line::new(origin, direction)
            .map_err(|_| QueryError::NoDirection)?
            .into();
        let near = 2.0 * prepared.tolerance;
        let reach = prepared.bounds.min.distance(prepared.bounds.max)
            + origin.distance(prepared.bounds.min.lerp(prepared.bounds.max, 0.5));
        let span = Interval::new(-near, reach);
        let mut hits: Vec<RayHit> = Vec::new();
        let candidates = self
            .index
            .repeated(prepared)
            .map(|tree| tree.along(origin, direction, near));
        let count = candidates.as_ref().map_or(prepared.faces.len(), Vec::len);
        for i in 0..count {
            let index = candidates.as_ref().map_or(i, |indices| indices[i]);
            let face = &prepared.faces[index];
            if box_along_ray(origin, direction, &face.bounds, near).is_none() {
                continue;
            }
            let meeting = intersect_curve_surface(&line, span, face.surface, prepared.tolerance);
            if meeting.lies_on {
                continue;
            }
            for t in meeting.parameters {
                let point = line.point(t);
                if prepared.locate(index, point) == Where::Outside {
                    continue;
                }
                let normal = face.surface.normal_near(point);
                hits.push(RayHit {
                    distance: t.max(0.0),
                    point,
                    face: face.id,
                    normal: normal.map(|n| n * face.orientation.sign()),
                });
            }
        }
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        // One hit for each place.
        hits.dedup_by(|b, a| b.distance - a.distance <= near);
        Ok(hits)
    }

    /// The point of the body nearest to `p`: of its faces, edges and
    /// vertices, whether the body is a solid or a sheet. A point inside a
    /// solid has the nearest point of the solid's boundary.
    ///
    /// For a tolerant edge with separate trims, both
    /// face traces participate. A trim can be nearer than the common
    /// edge used for faceting.
    ///
    /// Where several points are equally near, as round the axis of a
    /// cylinder, one of them is given. On a spline surface the search is
    /// from a spread of starting points over the face, and finds the
    /// nearest point unless the surface comes almost as close elsewhere.
    pub fn nearest(&self, p: Point3) -> Nearest {
        self.nearest_with_vertices(p, true)
    }

    /// Nearest surface or bounded trim point, excluding stored tolerant vertices.
    /// A tolerant topological vertex may lie between its incident face traces;
    /// `nearest` includes that vertex, while this query measures the traces.
    pub fn nearest_trim(&self, p: Point3) -> Nearest {
        self.nearest_with_vertices(p, false)
    }

    /// The point of the body nearest to `p` that is neither inside one of
    /// `faces` nor on one of `edges`: how near the rest of the body comes.
    /// Nothing if those are all there is of it.
    pub(crate) fn nearest_apart_from(
        &self,
        p: Point3,
        faces: &BTreeSet<FaceId>,
        edges: &BTreeSet<EdgeId>,
    ) -> Option<Nearest> {
        self.nearest_in_order(p, self.by_box(p), true, Some((faces, edges)))
    }

    /// The faces by how near their boxes are to `p`.
    fn by_box(&self, p: Point3) -> Vec<(f64, usize)> {
        let mut order: Vec<(f64, usize)> = (self.prepared.faces.iter().enumerate())
            .map(|(index, face)| (distance_to_box(&face.bounds, p), index))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        order
    }

    fn nearest_with_vertices(&self, p: Point3, vertices: bool) -> Nearest {
        let prepared = &self.prepared;
        let found = if let Some(tree) = self.index.repeated(prepared) {
            self.nearest_in_order(p, tree.nearest(prepared, p), vertices, None)
        } else {
            self.nearest_in_order(p, self.by_box(p), vertices, None)
        };
        found.expect("a prepared body has a face, and a face has a point")
    }

    fn nearest_in_order(
        &self,
        p: Point3,
        order: impl IntoIterator<Item = (f64, usize)>,
        vertices: bool,
        apart_from: Option<(&BTreeSet<FaceId>, &BTreeSet<EdgeId>)>,
    ) -> Option<Nearest> {
        let prepared = &self.prepared;
        let mut best: Option<Nearest> = None;
        let mut seen: BTreeSet<EdgeId> = BTreeSet::new();
        for (least, index) in order {
            // A face is no nearer than its box.
            if best.as_ref().is_some_and(|held| least > held.distance) {
                break;
            }
            let face = &prepared.faces[index];
            let closer = |best: &Option<Nearest>, distance: f64| {
                best.as_ref().map_or(true, |held| distance < held.distance)
            };
            let inside = apart_from.map_or(true, |(faces, _)| !faces.contains(&face.id));
            for foot in feet(face.surface, p, &prepared.window(index)) {
                let distance = foot.distance(p);
                // A foot on the boundary is left to the edge it is on.
                if inside
                    && closer(&best, distance)
                    && prepared.locate(index, foot) == Where::Inside
                {
                    // A vertex in a loop of its own, as the apex of a cone
                    // is, is inside its face.
                    let body = prepared.body;
                    let alone = (body.face(face.id).loops.iter())
                        .filter_map(|&held| body.loop_(held).isolated_vertex())
                        .find(|&v| body.position(v).distance(foot) <= prepared.tolerance);
                    best = Some(Nearest {
                        point: foot,
                        distance,
                        on: alone.map_or(face.id.into(), EntityRef::from),
                    });
                }
            }
            for &(edge, _) in &face.fins {
                if !seen.insert(edge) || apart_from.is_some_and(|(_, edges)| edges.contains(&edge))
                {
                    continue;
                }
                let held = &prepared.edges[&edge];
                let body = prepared.body;
                // At a tolerant vertex neither trim need pass through
                // the stored point. It is itself a boundary candidate.
                if let Some(ends) = held.ends {
                    for v in ends {
                        if vertices && body.vertex(v).tolerance.is_some() {
                            let point = body.position(v);
                            let distance = point.distance(p);
                            if closer(&best, distance) {
                                best = Some(Nearest {
                                    point,
                                    distance,
                                    on: v.into(),
                                });
                            }
                        }
                    }
                }
                if body.edge(edge).tolerance.is_some() {
                    for &fin in body.edge(edge).fins.iter().skip(1) {
                        let Some((_, range, t, point)) = self.nearest_on_fin(fin, p) else {
                            continue;
                        };
                        let vertex = if t == range.start {
                            body.fin_start_vertex(fin)
                        } else if t == range.end {
                            body.fin_vertex(fin)
                        } else {
                            None
                        };
                        let on = vertex.map_or(edge.into(), EntityRef::from);
                        let distance = point.distance(p);
                        if closer(&best, distance) {
                            best = Some(Nearest {
                                point,
                                distance,
                                on,
                            });
                        }
                    }
                }
                let (t, point) = nearest_on_edge(held, p);
                let distance = point.distance(p);
                if !closer(&best, distance) {
                    continue;
                }
                // At an end of the edge the point is the vertex there.
                let end = held.ends.and_then(|ends| {
                    let at = |t: f64| held.curve.point(t).distance(point) <= held.tolerance;
                    if (t - held.span.0).abs() <= (t - held.span.1).abs() {
                        at(held.span.0).then_some(ends[0])
                    } else {
                        at(held.span.1).then_some(ends[1])
                    }
                });
                best = Some(Nearest {
                    point,
                    distance,
                    on: end.map_or(edge.into(), EntityRef::from),
                });
            }
        }
        best
    }
}

impl<'a> Probe<'a> {
    // Use the secondary trim's own parameter range. Drawing it is
    // unnecessary for analytic arcs and for faces pruned by the index.
    fn nearest_on_fin(
        &self,
        fin: FinId,
        p: Point3,
    ) -> Option<(&'a Curve, EdgeInterval, f64, Point3)> {
        let body = self.prepared.body;
        let (curve, _) = body.fin_curve(fin)?;
        let range = body.fin_interval(fin)?;
        let (t, point) = if matches!(curve, Curve::Line(_) | Curve::Circle(_)) {
            let (lo, hi) = (range.start.min(range.end), range.start.max(range.end));
            let mut t = curve.parameter_of(p);
            if let Some(period) = curve.range().period() {
                t = lo + (t - lo).rem_euclid(period);
            }
            if !(lo..=hi).contains(&t) {
                t = if curve.point(lo).distance(p) < curve.point(hi).distance(p) {
                    lo
                } else {
                    hi
                };
            }
            (t, curve.point(t))
        } else {
            let mut traces = self.traces.borrow_mut();
            let line = match traces.entry(fin) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(body.fin_polyline(fin, f64::INFINITY, std::f64::consts::PI / 24.)?)
                }
            };
            nearest_on_trace(curve, line, p)
        };
        Some((curve, range, t, point))
    }

    /// The place a nearest point is at, for moving it about.
    fn place(&self, found: &Nearest) -> Place<'a> {
        let prepared = &self.prepared;
        match found.on {
            EntityRef::Face(id) => {
                let index = (prepared.faces.iter())
                    .position(|face| face.id == id)
                    .expect("the face is of this body");
                let surface = prepared.faces[index].surface;
                let (u, v) = surface.parameters_of(found.point);
                Place::Face(index, surface, [u, v])
            }
            EntityRef::Edge(id) => {
                let edge = &prepared.edges[&id];
                let (t, point) = nearest_on_edge(edge, found.point);
                // A nearest point on another trim can move along that
                // trim, but must not jump back to the primary curve.
                let mut best = point.distance(found.point);
                let mut place = Place::Edge(edge.curve, edge.interval(), t);
                let body = prepared.body;
                if body.edge(id).tolerance.is_some() {
                    for &fin in body.edge(id).fins.iter().skip(1) {
                        if let Some((curve, r, t, q)) = self.nearest_on_fin(fin, found.point) {
                            if q.distance(found.point) < best {
                                let interval =
                                    Interval::new(r.start.min(r.end), r.start.max(r.end));
                                best = q.distance(found.point);
                                place = Place::Edge(curve, interval, t);
                            }
                        }
                    }
                }
                if best > prepared.tolerance {
                    Place::Fixed(found.point)
                } else {
                    place
                }
            }
            _ => Place::Fixed(found.point),
        }
    }

    /// Whether a place moved by `by` is still on what it was on.
    fn holds(&self, place: &Place, by: &[f64], point: Point3) -> bool {
        match place {
            Place::Face(index, ..) => self.prepared.locate(*index, point) != Where::Outside,
            Place::Edge(_, interval, t) => {
                let slack = 1e-9 * interval.length();
                t + by[0] >= interval.low - slack && t + by[0] <= interval.high + slack
            }
            Place::Fixed(_) => true,
        }
    }

    /// The points of this body and of another that are nearest to each
    /// other, and how far apart they are: of their faces, edges and
    /// vertices, so that a body wholly inside another is as far from it
    /// as their boundaries are.
    ///
    /// The search starts between each pair of faces whose boxes are
    /// nearer than the best found, and goes down from there: to and fro
    /// between the nearest point of one body and of the other, and then
    /// by moving both points at once on what they are on. It finds the
    /// least distance unless the bodies come almost as close somewhere
    /// that no start leads to.
    pub fn distance_to(&self, other: &Probe) -> Separation {
        let (ours, theirs) = (&self.prepared, &other.prepared);
        let mut pairs: Vec<(f64, Point3)> = Vec::new();
        for a in &ours.faces {
            for b in &theirs.faces {
                // The nearest points of the two boxes, and half way between.
                let near = |axis: usize| {
                    let (low, high) = (
                        a.bounds.min[axis].max(b.bounds.min[axis]),
                        a.bounds.max[axis].min(b.bounds.max[axis]),
                    );
                    if low <= high {
                        (0.0, 0.5 * (low + high))
                    } else {
                        // One box is wholly beyond the other this way.
                        (low - high, 0.5 * (low + high))
                    }
                };
                let (x, y, z) = (near(0), near(1), near(2));
                let gap = Vec3::new(x.0, y.0, z.0).norm();
                pairs.push((gap, Point3::new(x.1, y.1, z.1)));
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<Separation> = None;
        let mut tried: Vec<Point3> = Vec::new();
        let resolution = ours.tolerance.max(theirs.tolerance);
        for (gap, start) in pairs {
            if best.as_ref().is_some_and(|held| gap > held.distance) {
                break;
            }
            let found = self.descend(other, start);
            // Two starts that come to rest in one place need no third.
            let again = tried
                .iter()
                .any(|p| p.distance(found.first.point) <= resolution);
            tried.push(found.first.point);
            if best
                .as_ref()
                .map_or(true, |held| found.distance < held.distance)
            {
                best = Some(found);
            }
            if again
                && best
                    .as_ref()
                    .is_some_and(|held| held.distance <= resolution)
            {
                break;
            }
        }
        best.expect("both bodies have faces")
    }

    /// Goes down from a starting point to a pair of points, one of each
    /// body, that are nearer to each other than any pair close by.
    fn descend(&self, other: &Probe, start: Point3) -> Separation {
        let mut first = self.nearest(start);
        let mut second = other.nearest(first.point);
        let between = |a: &Nearest, b: &Nearest| a.point.distance(b.point);
        for _ in 0..60 {
            let before = between(&first, &second);
            // To and fro: each point to the nearest of its body to the other.
            for _ in 0..3 {
                first = self.nearest(second.point);
                second = other.nearest(first.point);
            }
            // Both at once. To and fro alone creeps where the bodies are
            // nearly parallel, and never arrives where they touch.
            if let Some((a, b)) = self.settle(other, &first, &second) {
                if a.distance(b) < between(&first, &second) {
                    (first.point, second.point) = (a, b);
                }
            }
            let now = between(&first, &second);
            if before - now <= 1e-14 * (1.0 + now) {
                break;
            }
        }
        let distance = between(&first, &second);
        first.distance = distance;
        second.distance = distance;
        Separation {
            distance,
            first,
            second,
        }
    }

    /// Moves a point of this body and a point of another, each on the
    /// face or edge it is on, to where they are nearest: Gauss–Newton
    /// steps on up to four parameters, each cut short until it brings
    /// them nearer. `None` if either point leaves what it was on.
    fn settle(&self, other: &Probe, first: &Nearest, second: &Nearest) -> Option<(Point3, Point3)> {
        let places = [self.place(first), other.place(second)];
        let split = places[0].freedom();
        let count = split + places[1].freedom();
        if count == 0 {
            return None;
        }
        let mut by = vec![0.0; count];
        let apart = |by: &[f64]| {
            let (a, da) = places[0].at(&by[..split]);
            let (b, db) = places[1].at(&by[split..]);
            (a, b, da, db)
        };
        let (mut a, mut b, mut da, mut db) = apart(&by);
        for _ in 0..40 {
            let offset = a - b;
            // How the offset changes with each parameter.
            let columns: Vec<Vec3> = da.iter().copied().chain(db.iter().map(|d| -*d)).collect();
            // The normal equations, damped a little so that directions
            // that change nothing, as along two parallel faces, stay put.
            let mut matrix = vec![vec![0.0; count + 1]; count];
            for i in 0..count {
                for j in 0..count {
                    matrix[i][j] = columns[i].dot(columns[j]);
                }
                matrix[i][i] *= 1.0 + 1e-9;
                matrix[i][i] += f64::MIN_POSITIVE;
                matrix[i][count] = -columns[i].dot(offset);
            }
            let step = solve(matrix)?;
            let held = offset.norm();
            let mut part = 1.0;
            let moved = loop {
                let next: Vec<f64> = (by.iter().zip(&step)).map(|(q, s)| q + part * s).collect();
                let (na, nb, nda, ndb) = apart(&next);
                if na.distance(nb) < held {
                    break Some((next, na, nb, nda, ndb));
                }
                part *= 0.5;
                if part < 1e-8 {
                    break None;
                }
            };
            let Some((next, na, nb, nda, ndb)) = moved else {
                break;
            };
            let gained = held - na.distance(nb);
            (by, a, b, da, db) = (next, na, nb, nda, ndb);
            if gained <= 1e-15 * (1.0 + held) {
                break;
            }
        }
        (self.holds(&places[0], &by[..split], a) && other.holds(&places[1], &by[split..], b))
            .then_some((a, b))
    }
}

/// Solves a few linear equations, each row holding its right-hand side
/// last, by elimination with the largest pivot of each column.
fn solve(mut rows: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let count = rows.len();
    for column in 0..count {
        let pivot = (column..count)
            .max_by(|&i, &j| rows[i][column].abs().total_cmp(&rows[j][column].abs()))?;
        if rows[pivot][column] == 0.0 {
            return None;
        }
        rows.swap(column, pivot);
        let (above, below) = rows.split_at_mut(column + 1);
        let pivot = &above[column];
        for row in below {
            let factor = row[column] / pivot[column];
            for (held, lead) in row.iter_mut().zip(pivot).skip(column) {
                *held -= factor * lead;
            }
        }
    }
    let mut found = vec![0.0; count];
    for row in (0..count).rev() {
        let known: f64 = (row + 1..count).map(|k| rows[row][k] * found[k]).sum();
        found[row] = (rows[row][count] - known) / rows[row][row];
    }
    found.iter().all(|x| x.is_finite()).then_some(found)
}

/// The nearest points of two bodies and how far apart they are: see
/// [`Probe::distance_to`].
pub fn distance_between(a: &Body, b: &Body) -> Result<Separation, QueryError> {
    Ok(Probe::new(a)?.distance_to(&Probe::new(b)?))
}

/// How two solids lie to each other: apart, touching, overlapping, or one
/// inside the other.
///
/// Bodies whose boundaries are further apart than the looser of their
/// resolutions are apart, unless a point of one is inside the other.
/// Bodies whose boundaries meet overlap if they have volume in common,
/// which is found by intersecting them, and touch if they have none.
pub fn clash(a: &Body, b: &Body) -> Result<Clash, QueryError> {
    let (first, second) = (Probe::new(a)?, Probe::new(b)?);
    let apart = first.distance_to(&second);
    let near = 2.0 * a.res_linear().max(b.res_linear());
    if apart.distance > near {
        return Ok(
            if second.contains(apart.first.point)? == Enclosure::Inside {
                Clash::FirstInside
            } else if first.contains(apart.second.point)? == Enclosure::Inside {
                Clash::SecondInside
            } else {
                Clash::Apart
            },
        );
    }
    match crate::boolean::intersect(a, b) {
        Ok(_) => Ok(Clash::Overlapping),
        Err(BooleanError::Empty) => Ok(Clash::Touching),
        Err(_) => Err(QueryError::Undecided),
    }
}

/// Whether a point is inside a solid, outside it or on its boundary.
pub fn contains_point(body: &Body, p: Point3) -> Result<Enclosure, QueryError> {
    Probe::new(body)?.contains(p)
}

/// Every place a ray meets a body, nearest first: see [`Probe::ray`].
pub fn ray_hits(body: &Body, origin: Point3, direction: Vec3) -> Result<Vec<RayHit>, QueryError> {
    Probe::new(body)?.ray(origin, direction)
}

/// The point of a body nearest to `p`: see [`Probe::nearest`].
pub fn nearest_point(body: &Body, p: Point3) -> Result<Nearest, QueryError> {
    Ok(Probe::new(body)?.nearest(p))
}

/// The distance from a point to a box, nothing for a point inside it.
fn distance_to_box(bounds: &Aabb, p: Point3) -> f64 {
    let outside = |axis: usize| {
        (bounds.min[axis] - p[axis])
            .max(p[axis] - bounds.max[axis])
            .max(0.0)
    };
    Vec3::new(outside(0), outside(1), outside(2)).norm()
}

/// How far along a ray it enters a box grown by `margin`, if it does.
fn box_along_ray(origin: Point3, direction: Vec3, bounds: &Aabb, margin: f64) -> Option<f64> {
    let (mut enter, mut leave) = (-margin, f64::INFINITY);
    for axis in 0..3 {
        let (low, high) = (bounds.min[axis] - margin, bounds.max[axis] + margin);
        if direction[axis] == 0.0 {
            if origin[axis] < low || origin[axis] > high {
                return None;
            }
            continue;
        }
        let (a, b) = (
            (low - origin[axis]) / direction[axis],
            (high - origin[axis]) / direction[axis],
        );
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter <= leave).then_some(enter)
}

/// The points of a surface where the way to `p` is square to the surface
/// and the surface is nearer to `p` than anywhere round about. One of
/// them is the nearest point of any face on the surface that holds it.
///
/// A plane, a cylinder, a sphere, a cone and a torus have one such point
/// for a point in general position: the other places square to the way
/// to `p` are furthest points or saddles. A spline surface may have
/// several, and is searched over `window`, the part of its parameters
/// that the face is in.
fn feet(surface: &Surface, p: Point3, window: &[Interval; 2]) -> Vec<Point3> {
    match surface {
        Surface::Cone(cone) => {
            // In the half plane through the axis and `p` the cone is a
            // straight line from its apex, and the foot is on that line
            // or is the apex.
            let from = p - cone.point;
            let along = from.dot(cone.axis);
            let radial = (from - cone.axis * along)
                .normalized()
                .unwrap_or(cone.x_axis);
            let side = cone.axis * cone.cos_half_angle + radial * cone.sin_half_angle;
            let start = cone.point + radial * cone.radius;
            let apex = cone.apex_parameter() / cone.cos_half_angle;
            let s = (p - start).dot(side).max(apex);
            vec![start + side * s]
        }
        Surface::Nurbs(_) => spline_feet(surface, p, window),
        _ => {
            let (u, v) = surface.parameters_of(p);
            vec![surface.point(u, v)]
        }
    }
}

/// The points of a spline surface, within `window`, that are nearer to `p`
/// than the surface round about them.
///
/// The window is sampled on a grid, and from each sample that is nearer
/// than its neighbours the distance is walked downhill: Gauss–Newton
/// steps, each cut short until it lands nearer than where it started.
/// Steps that only seek a place square to the way to `p` can come to
/// rest on a saddle of the distance, where a nearer point lies close by;
/// steps that always go down cannot.
fn spline_feet(surface: &Surface, p: Point3, window: &[Interval; 2]) -> Vec<Point3> {
    const GRID: usize = 12;
    const MOST: usize = 6;
    let natural = [surface.u_range(), surface.v_range()];
    // Where the surface does not close, the search keeps to it.
    let spans = [0, 1].map(|axis| {
        let (held, own) = (window[axis], natural[axis].interval);
        if natural[axis].period().is_some() || !own.length().is_finite() {
            held
        } else {
            Interval::new(held.low.max(own.low), held.high.min(own.high))
        }
    });
    if !spans.iter().all(|span| span.length().is_finite()) {
        let (u, v) = surface.parameters_of(p);
        return vec![surface.point(u, v)];
    }
    let within = |u: f64, v: f64| {
        (
            u.clamp(spans[0].low, spans[0].high),
            v.clamp(spans[1].low, spans[1].high),
        )
    };
    let apart = |u: f64, v: f64| surface.point(u, v).distance(p);
    let at = |i: usize, j: usize| {
        (
            spans[0].at(i as f64 / GRID as f64),
            spans[1].at(j as f64 / GRID as f64),
        )
    };
    let sampled: Vec<f64> = (0..=GRID)
        .flat_map(|i| (0..=GRID).map(move |j| (i, j)))
        .map(|(i, j)| {
            let (u, v) = at(i, j);
            apart(u, v)
        })
        .collect();
    let value = |i: usize, j: usize| sampled[i * (GRID + 1) + j];
    let mut starts: Vec<(f64, usize, usize)> = Vec::new();
    for i in 0..=GRID {
        for j in 0..=GRID {
            let lowest = (i.saturating_sub(1)..=(i + 1).min(GRID)).all(|k| {
                (j.saturating_sub(1)..=(j + 1).min(GRID)).all(|m| value(i, j) <= value(k, m))
            });
            if lowest {
                starts.push((value(i, j), i, j));
            }
        }
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    starts.truncate(MOST);
    let mut found = Vec::with_capacity(starts.len());
    for (mut held, i, j) in starts {
        let (mut u, mut v) = at(i, j);
        for _ in 0..200 {
            let d = surface.derivs(u, v);
            let offset = d.point - p;
            let (a, b, c) = (d.du.norm_squared(), d.du.dot(d.dv), d.dv.norm_squared());
            let (f, g) = (d.du.dot(offset), d.dv.dot(offset));
            let det = a * c - b * b;
            let step = if det > 1e-12 * a * c {
                ((b * g - c * f) / det, (b * f - a * g) / det)
            } else {
                // Where the derivatives fail, as at a pole: straight down.
                (
                    if a > 0.0 { -f / a } else { 0.0 },
                    if c > 0.0 { -g / c } else { 0.0 },
                )
            };
            // The whole step, or the longest part of it that goes down.
            let mut part = 1.0;
            let landed = loop {
                let (next_u, next_v) = within(u + part * step.0, v + part * step.1);
                let there = apart(next_u, next_v);
                if there < held {
                    break Some((next_u, next_v, there));
                }
                part *= 0.5;
                if part < 1e-10 {
                    break None;
                }
            };
            let Some((next_u, next_v, there)) = landed else {
                break;
            };
            let gained = held - there;
            (u, v, held) = (next_u, next_v, there);
            if gained <= 1e-15 * (1.0 + held) {
                break;
            }
        }
        found.push(surface.point(u, v));
    }
    found
}

/// The parameter and the point of an edge nearest to `p`.
fn nearest_on_edge(edge: &EdgeData, p: Point3) -> (f64, Point3) {
    if matches!(edge.curve, Curve::Line(_) | Curve::Circle(_)) {
        // The nearest point of the whole curve, or the nearer end if the
        // edge stops short of it.
        let found = edge.nearest(p);
        return (found.parameter, found.point);
    }
    nearest_on_trace(edge.curve, edge.line(), p)
}

fn nearest_on_trace(curve: &Curve, line: &EdgePolyline, p: Point3) -> (f64, Point3) {
    // Any other curve: the edge's polyline says roughly where the edge
    // comes near, and each such place is closed in on along the curve.
    let apart: Vec<f64> = line.points.iter().map(|q| q.distance(p)).collect();
    let last = apart.len() - 1;
    let distance = |t: f64| curve.point(t).distance(p);
    let mut best = (line.parameters[0], apart[0]);
    for i in 0..=last {
        let (before, after) = (i.saturating_sub(1), (i + 1).min(last));
        if apart[i] > apart[before] || apart[i] > apart[after] {
            continue;
        }
        // Golden section between the neighbours of a sample that is
        // nearer than both.
        const SHRINK: f64 = 0.618_033_988_749_894_9;
        let (mut low, mut high) = (line.parameters[before], line.parameters[after]);
        let mut inner = (high - SHRINK * (high - low), low + SHRINK * (high - low));
        let mut held = (distance(inner.0), distance(inner.1));
        for _ in 0..48 {
            if held.0 <= held.1 {
                high = inner.1;
                inner = (high - SHRINK * (high - low), inner.0);
                held = (distance(inner.0), held.0);
            } else {
                low = inner.0;
                inner = (inner.1, low + SHRINK * (high - low));
                held = (held.1, distance(inner.1));
            }
        }
        let t = 0.5 * (low + high);
        for candidate in [(t, distance(t)), (line.parameters[i], apart[i])] {
            if candidate.1 < best.1 {
                best = candidate;
            }
        }
    }
    (best.0, curve.point(best.0))
}
