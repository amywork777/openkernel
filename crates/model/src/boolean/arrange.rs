//! The arrangement of two bodies: every vertex and every piece of edge
//! that either body's faces are bounded by or cut along.
//!
//! Each pair of faces that could meet has its surfaces intersected, and
//! the curves clipped to both faces. The ends of what is left, with the
//! bodies' own vertices, are merged into the arrangement's vertices. Every
//! edge is split at the vertices on it, and every clipped curve that is
//! not already a piece of an edge becomes a piece of its own.

use super::prepare::{EdgeData, Prepared, Where};
use super::table::Table;
use super::{BooleanError, BooleanOp};
use openkernel_geom::{
    intersect_curve_surface, intersect_surfaces, Curve, IntersectError, Plane, Surface,
    SurfaceMeeting, TrimmedCurve,
};
use openkernel_math::{Aabb, Interval, Point3, Vec3};
use openkernel_topo::{EdgeId, VertexId};
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
    pub sources: Sources,
}

/// The edges a piece is part of, each with the index of its body: one of
/// each body at most as a rule, which are held in place.
#[derive(Clone, Default)]
pub(crate) struct Sources {
    held: [Option<(usize, EdgeId)>; 2],
    more: Vec<(usize, EdgeId)>,
}

impl Sources {
    pub fn push(&mut self, source: (usize, EdgeId)) {
        match self.held.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => *slot = Some(source),
            None => self.more.push(source),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &(usize, EdgeId)> {
        self.held.iter().flatten().chain(&self.more)
    }

    pub fn first(&self) -> Option<&(usize, EdgeId)> {
        self.iter().next()
    }
}

/// The pieces that end at each pair of vertices, the closed pieces with
/// no vertex together: each piece remembers the one before it with the
/// same ends.
#[derive(Default)]
struct ByEnds {
    latest: HashMap<(usize, usize), usize, Mixed>,
    before: Vec<usize>,
}

impl ByEnds {
    fn key(ends: Option<[usize; 2]>) -> (usize, usize) {
        match ends {
            Some([a, b]) => (a.min(b), a.max(b)),
            None => (usize::MAX, usize::MAX),
        }
    }

    /// The pieces with these ends, the latest first.
    fn held(&self, ends: Option<[usize; 2]>) -> impl Iterator<Item = usize> + '_ {
        let first = self.latest.get(&ByEnds::key(ends)).copied();
        std::iter::successors(first, |&id| {
            Some(self.before[id]).filter(|&b| b != usize::MAX)
        })
    }

    /// Takes in the next piece, which every piece must be in its turn.
    fn add(&mut self, ends: Option<[usize; 2]>, id: usize, index: bool) {
        debug_assert_eq!(id, self.before.len());
        let before = if index {
            self.latest.insert(ByEnds::key(ends), id)
        } else {
            None
        };
        self.before.push(before.unwrap_or(usize::MAX));
    }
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
    /// Face pairs that meet only along a pinching curve in a union.
    /// In the ordinary pass their retained boundaries must belong to distinct
    /// material regions; the general pass retains shared contact pieces instead.
    pub contacts: BTreeSet<[usize; 2]>,
    pub contact_pieces: BTreeSet<usize>,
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
    pub vertex_of: [Table<openkernel_topo::Vertex, usize>; 2],
}

/// The curve for an edge that covers `curve` between two parameters. A
/// trimmed curve says what it covers itself, so it is trimmed again to
/// fit; any other curve serves as it is.
pub(crate) fn bounded(curve: &Curve, low: f64, high: f64) -> Curve {
    match curve {
        Curve::Trimmed(trimmed) if high > low => {
            TrimmedCurve::new(trimmed.basis().clone(), low, high)
                .map_or_else(|_| curve.clone(), Curve::Trimmed)
        }
        _ => curve.clone(),
    }
}

impl Piece {
    /// The piece's curve, bounded to the piece.
    pub fn bounded_curve(&self) -> Curve {
        let interval = self.interval();
        bounded(&self.curve, interval.low, interval.high)
    }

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
#[derive(Clone)]
struct Segment {
    curve: Arc<Curve>,
    span: (f64, f64),
    /// A whole closed curve that meets no edge.
    ring: bool,
    /// Where the two ends are: on the curve, or at the point of a tolerant
    /// edge that the curve passes within the edge's tolerance of.
    ends: [Point3; 2],
    faces: [usize; 2],
    /// Whether it lies along the boundary of each face.
    on: [bool; 2],
    tangent: bool,
}

/// A place where a curve may be cut.
#[derive(Clone, Copy)]
struct Cut {
    t: f64,
    /// How close together two cuts are one cut.
    radius: f64,
    /// The point the cut was made for, when that is off the curve.
    snap: Option<Point3>,
    /// Whether nothing made the cut but the curve's own end: it stops
    /// there because it was followed no further, and neither face does.
    stop: bool,
}

/// The centre and the normal of the plane of a circle or an ellipse.
fn plane_of(curve: &Curve) -> Option<(Point3, Vec3)> {
    match curve {
        Curve::Circle(circle) => Some((circle.centre, circle.normal)),
        Curve::Ellipse(ellipse) => Some((ellipse.centre, ellipse.normal)),
        _ => None,
    }
}

/// Sweep where the typical face covers the smallest fraction of the
/// full extent. Along an extrusion axis every side can span the entire
/// body, making a fixed-axis sweep visit every pair.
fn sweep_axis(bodies: [&Prepared; 2], margin: f64) -> usize {
    let count = bodies[0].faces.len() + bodies[1].faces.len();
    if count < 64 {
        return 0;
    }
    let mut bounds = bodies[0].bounds;
    let mut widths = Vec3::ZERO;
    for face in bodies.iter().flat_map(|b| &b.faces) {
        let b = face.bounds;
        bounds = bounds.including(b.min).including(b.max);
        widths += b.max - b.min;
    }
    let span = bounds.max - bounds.min;
    let score = |i: usize| span[i] / (widths[i] + count as f64 * margin);
    (0..3)
        .max_by(|&i, &j| score(i).total_cmp(&score(j)))
        .unwrap()
}

/// The pairs of faces, one from each body, whose boxes overlap.
fn overlapping(bodies: [&Prepared; 2], margin: f64) -> Vec<(usize, usize)> {
    let axis = sweep_axis(bodies, margin);
    let other = [(axis + 1) % 3, (axis + 2) % 3];
    let orders = bodies.map(|body| {
        let mut order: Vec<usize> = (0..body.faces.len()).collect();
        order.sort_unstable_by(|&i, &j| {
            body.faces[i].bounds.min[axis].total_cmp(&body.faces[j].bounds.min[axis])
        });
        order
    });
    let mut pairs = Vec::new();
    // Visit the pair from the earlier start only. Ties belong to body
    // zero. Since starts are sorted, the lower bound only moves forward.
    for k in 0..2 {
        let (these, those) = (bodies[k], bodies[1 - k]);
        let mut rest = orders[1 - k].as_slice();
        for &i in &orders[k] {
            let a = &these.faces[i].bounds;
            while let Some((&j, tail)) = rest.split_first() {
                let x = those.faces[j].bounds.min[axis];
                if x > a.min[axis] || (k == 0 && x == a.min[axis]) {
                    break;
                }
                rest = tail;
            }
            for &j in rest {
                let b = &those.faces[j].bounds;
                if b.min[axis] > a.max[axis] + margin {
                    break;
                }
                if other
                    .iter()
                    .all(|&d| a.min[d] <= b.max[d] + margin && b.min[d] <= a.max[d] + margin)
                {
                    pairs.push(if k == 0 { (i, j) } else { (j, i) });
                }
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

/// Whether two faces whose boxes overlap can be seen not to meet without
/// intersecting their surfaces. Whatever the faces share, an edge of one
/// crossing the other included, is in both boxes, so if either surface
/// keeps clear of the part the boxes share, there is nothing to find.
fn keep_apart(bodies: [&Prepared; 2], faces: [usize; 2], merge: f64) -> bool {
    let data = [&bodies[0].faces[faces[0]], &bodies[1].faces[faces[1]]];
    // An edge may be as far off its faces' surfaces as its tolerance.
    let mut margin = merge;
    for k in 0..2 {
        for (edge, _) in &data[k].fins {
            margin = margin.max(bodies[k].edges[edge].tolerance);
        }
    }
    let (a, b) = (&data[0].bounds, &data[1].bounds);
    let grow = Vec3::new(margin, margin, margin);
    let shared = Aabb {
        min: Vec3::new(
            a.min.x.max(b.min.x),
            a.min.y.max(b.min.y),
            a.min.z.max(b.min.z),
        ) - grow,
        max: Vec3::new(
            a.max.x.min(b.max.x),
            a.max.y.min(b.max.y),
            a.max.z.min(b.max.z),
        ) + grow,
    };
    data.iter().any(|face| {
        (face.surface.distance_range(&shared))
            .is_some_and(|range| range.low > margin || range.high < -margin)
    })
}

/// Whether two faces can be seen to overlap in no more than a sheet twice
/// the tolerance thick: along an axis of the model, or along a direction
/// either face has of its own, the stretches known to hold them share no
/// more than that. Only faces whose hold can be found are judged so. The
/// faces' own directions make the answer the same however the bodies are
/// turned in space.
///
/// A face that turns a long way round its axis is taken a quarter turn at
/// a time: the faces share no more than such a sheet if no part of the one
/// shares more with any part of the other, each pair along a way of its own.
fn only_touch(bodies: [&Prepared; 2], faces: [usize; 2], merge: f64) -> bool {
    let (Some(a), Some(b)) = (bodies[0].hold(faces[0]), bodies[1].hold(faces[1])) else {
        return false;
    };
    let mut shared = vec![Vec3::X, Vec3::Y, Vec3::Z];
    shared.extend(a.ways());
    shared.extend(b.ways());
    // The stretches hold the faces' edges, or they are not to be trusted.
    let trusted = |way: Vec3| {
        let spans = [a.extent(way), b.extent(way)];
        let slack = |span: (f64, f64), k: usize| {
            1e-9 * (1.0 + (span.1 - span.0).abs()) + bodies[k].tolerance
        };
        (0..2).all(|k| bodies[k].within(faces[k], way, spans[k], slack(spans[k], k)))
    };
    let (parts_a, parts_b) = (a.pieces(), b.pieces());
    let whole = parts_a.len() == 1 && parts_b.len() == 1;
    parts_a.iter().all(|part_a| {
        parts_b.iter().all(|part_b| {
            let mut ways = shared.clone();
            if !whole {
                ways.extend(part_a.ways());
                ways.extend(part_b.ways());
            }
            ways.into_iter().any(|way| {
                let spans = [part_a.extent(way), part_b.extent(way)];
                // How far one would have to move for them to come apart. How
                // thick the part they share is says less: a flat face is no
                // thicker than nothing wherever it cuts the other.
                let depth = (spans[0].1 - spans[1].0).min(spans[1].1 - spans[0].0);
                depth <= 2.0 * merge && trusted(way)
            })
        })
    })
}

/// Whether a point is past the edge of a spline surface by more than
/// `within`. A spline's distance is measured, past its own edge, from the
/// plane it has there, and is nothing all over that plane: a point of the
/// plane is no point of the surface for that.
fn past_the_edge(surface: &Surface, p: Point3, within: f64) -> bool {
    let Surface::Nurbs(spline) = surface else {
        return false;
    };
    let (u, v) = spline.parameters_of(p);
    spline.point(u, v).distance(p) > within
}

/// Where an edge meets the surface of a face of the other body at a
/// parameter. Where it only touches the surface the parameter is a double
/// root, and rounding leaves the place open by the square root of itself. A
/// vertex of the face or of the edge that the edge cannot be told from the
/// surface on the way to is that place: a round whose end lies on a wall
/// touches the wall's edge just where its own edge ends. The vertex is on
/// the surface itself: one in the plane a spline carries on in past its
/// edge is where the edge left the surface, and it touches nothing there.
fn touch_at_vertex(
    body: &Prepared,
    edge: &EdgeData,
    t: f64,
    (other, face): (&Prepared, usize),
    merge: f64,
) -> Point3 {
    let surface = other.faces[face].surface;
    let (p, along) = (edge.curve.point(t), edge.curve.derivative(t));
    let leaving = (along.normalized().zip(surface.normal_near(p))).map(|(a, n)| a.dot(n).abs());
    if !leaving.is_some_and(|sine| sine < 1e-5) {
        return p;
    }
    let rounding = 16.0 * f64::EPSILON * (1.0 + p.norm());
    let corners = (other.faces[face].fins.iter())
        .filter_map(|(e, _)| other.edges[e].ends)
        .flat_map(|ends| ends.map(|v| other.body.position(v)));
    let own = (edge.ends.into_iter()).flat_map(|ends| ends.map(|v| body.body.position(v)));
    let vertex = corners
        .chain(own)
        .filter(|&v| {
            let near = edge.nearest(v);
            near.distance <= merge
                && !past_the_edge(surface, v, merge)
                && (0..=4).all(|i| {
                    let at = t + (near.parameter - t) * f64::from(i) / 4.0;
                    surface.signed_distance(edge.curve.point(at)).abs() <= rounding
                })
        })
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
    match vertex {
        // One within the merging distance is brought to the vertex anyway.
        Some(v) if v.distance(p) > merge => v,
        Some(_) => p,
        None => touch(edge.curve, surface, t, rounding).unwrap_or(p),
    }
}

/// Where a curve that touches a surface near `t` without crossing it comes
/// nearest to it. How far the curve is from the surface stops changing
/// there, and that is a single root where the touch itself is a double
/// one, so rounding leaves it where it is. `None` unless the curve stands
/// clear of the surface a little way off to either side, on the same side
/// of it both ways, and is on it where it comes nearest: a curve that lies
/// in the surface, or crosses it twice, or keeps off it, is none of these.
fn touch(curve: &Curve, surface: &Surface, t: f64, rounding: f64) -> Option<Point3> {
    let p = curve.point(t);
    let speed = curve.derivative(t).norm();
    if speed.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    // Far enough for the curve to have left the surface, and no further
    // than a touch can be told from its neighbours.
    let reach = 1e-4 * (1.0 + p.norm()) / speed;
    let off = |t: f64| surface.signed_distance(curve.point(t));
    let (mut low, mut high) = (t - reach, t + reach);
    let (a, b) = (off(low), off(high));
    if a * b <= 0.0 || a.abs().min(b.abs()) <= 64.0 * rounding {
        return None;
    }
    // How fast the curve leaves the surface.
    let rate = |t: f64| {
        let at = curve.point(t);
        surface
            .normal_near(at)
            .map(|normal| curve.derivative(t).dot(normal))
    };
    let (from, to) = (rate(low)?, rate(high)?);
    if from * to >= 0.0 {
        return None;
    }
    for _ in 0..64 {
        let middle = 0.5 * (low + high);
        if middle <= low || middle >= high {
            break;
        }
        if rate(middle)? * from > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let nearest = 0.5 * (low + high);
    (off(nearest).abs() <= rounding).then(|| curve.point(nearest))
}

/// The cuts of `curve` at those of `points` that are on it, each point
/// with how far off the curve it may be. A point further off than `merge`
/// is on a tolerant edge, and the cut is made to end there.
fn cuts_on(curve: &Curve, points: &[(Point3, f64)], merge: f64) -> Vec<Cut> {
    points
        .iter()
        .filter_map(|&(p, radius)| {
            let t = curve.parameter_of(p);
            let off = curve.point(t).distance(p);
            (off <= radius).then_some(Cut {
                t,
                radius,
                snap: (off > merge).then_some(p),
                stop: false,
            })
        })
        .collect()
}

/// A circular meridian touching another profile of revolution.
/// Return the circle and whether the natural normals agree.
fn contact_circle(curved: &Surface, other: &Surface, tol: f64) -> Option<(Curve, bool)> {
    let (centre, axis, major, minor) = match (curved, other) {
        (Surface::Sphere(s), Surface::Cylinder(c)) => (s.centre, c.axis, 0., s.radius),
        (Surface::Sphere(s), Surface::Torus(t)) => (s.centre, t.axis, 0., s.radius),
        (Surface::Torus(t), _) => (t.centre, t.axis, t.major_radius, t.minor_radius),
        _ => return None,
    };
    let (origin, radius, aligned) = match other {
        Surface::Cylinder(c) if c.axis.cross(axis).norm() <= 1e-10 => {
            let delta = c.point - centre;
            let dr = c.radius - major;
            if delta.cross(axis).norm() > tol || (dr.abs() - minor).abs() > tol {
                return None;
            }
            (centre, c.radius, dr > 0.)
        }
        Surface::Torus(_) | Surface::Sphere(_) => {
            let (point, ring, tube) = match other {
                Surface::Torus(t) if t.axis.cross(axis).norm() <= 1e-10 => {
                    (t.centre, t.major_radius, t.minor_radius)
                }
                Surface::Sphere(s) => (s.centre, 0., s.radius),
                _ => return None,
            };
            // Solve the two meridian circles, starting on the tighter
            // one so the gap lies on its outward side.
            let delta = point - centre;
            let (dr, dz) = (ring - major, delta.dot(axis));
            let dist = dr.hypot(dz);
            if tube < minor || delta.cross(axis).norm() > tol || dist <= tol {
                return None;
            }
            let aligned = (dist - (tube - minor)).abs() <= tol;
            if !aligned && (dist - (tube + minor)).abs() > tol {
                return None;
            }
            let factor = if aligned { -minor / dist } else { minor / dist };
            (centre + axis * (dz * factor), major + dr * factor, aligned)
        }
        Surface::Plane(p) if p.normal.cross(axis).norm() <= 1e-10 => {
            let h = (p.point - centre).dot(p.normal);
            if (h.abs() - minor).abs() > tol {
                return None;
            }
            (centre + p.normal * h, major, h > 0.)
        }
        _ => return None,
    };
    let ring =
        openkernel_geom::Circle::new(origin, axis, axis.any_perpendicular()?, radius).ok()?;
    Some((ring.into(), aligned))
}

/// Return the index of the tighter wall, its contact curve and
/// whether the two natural surface normals agree there.
fn contact(surfaces: [&Surface; 2], tol: f64) -> Option<(usize, Curve, bool)> {
    for i in 0..2 {
        if let Some((curve, aligned)) = contact_circle(surfaces[i], surfaces[1 - i], tol) {
            return Some((i, curve, aligned));
        }
    }
    let c = match surfaces {
        [Surface::Cylinder(a), Surface::Cylinder(b)] if a.radius > b.radius => 1,
        [Surface::Cylinder(_), _] => 0,
        [_, Surface::Cylinder(_)] => 1,
        _ => return None,
    };
    let p = 1 - c;
    let Surface::Cylinder(cyl) = surfaces[c] else {
        return None;
    };
    let (radial, aligned) = match surfaces[p] {
        Surface::Plane(plane) if plane.normal.dot(cyl.axis).abs() <= 1e-10 => {
            let h = (plane.point - cyl.point).dot(plane.normal);
            if (h.abs() - cyl.radius).abs() > tol {
                return None;
            }
            (plane.normal * h, h > 0.)
        }
        Surface::Cylinder(other) if other.axis.cross(cyl.axis).norm() <= 1e-10 => {
            let d = other.point - cyl.point;
            let offset = d - cyl.axis * d.dot(cyl.axis);
            let dist = offset.norm();
            if dist <= tol {
                return None;
            }
            // For internal tangency the common point is on the side
            // away from the larger cylinder's centre.
            if (dist - (other.radius - cyl.radius)).abs() <= tol {
                (offset * (-cyl.radius / dist), true)
            } else if (dist - (other.radius + cyl.radius)).abs() <= tol {
                (offset * (cyl.radius / dist), false)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let line = openkernel_geom::Line::new(cyl.point + radial, cyl.axis).ok()?;
    Some((c, line.into(), aligned))
}

/// In a normal section take the tighter wall's outward normal as up.
/// When only the gap changes membership, four sheets meet. Clip the
/// contact curve to the two face interiors. A union may retain separate
/// touching solids; a pinched cut still requires non-manifold topology.
fn pinch_curve(
    bodies: [&Prepared; 2],
    faces: [usize; 2],
    op: BooleanOp,
    tol: f64,
) -> Option<Curve> {
    let data = [&bodies[0].faces[faces[0]], &bodies[1].faces[faces[1]]];
    let (c, curve, aligned) = contact(data.map(|f| f.surface), tol)?;
    let p = 1 - c;
    let mut below = [false; 2];
    below[p] = aligned == data[p].orientation.is_positive();
    below[c] = data[c].orientation.sign() > 0.;
    let mut gap = below;
    gap[c] = !gap[c];
    let keep = |[a, b]: [bool; 2]| match op {
        BooleanOp::Unite => a || b,
        BooleanOp::Intersect => a && b,
        BooleanOp::Subtract => a && !b,
    };
    if keep(below) == keep(gap) || keep(below.map(|v| !v)) == keep(gap) {
        return None;
    }
    Some(curve)
}

pub(crate) fn arrange(
    bodies: [&Prepared; 2],
    tolerance: f64,
    op: Option<BooleanOp>,
    general: bool,
) -> Result<Arrangement, BooleanError> {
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
        if keep_apart(bodies, faces, merge) {
            continue;
        }
        // Trace in the bounded spline chart when the other support is
        // analytic. A spline's signed normal distance outside its parameter
        // domain can vanish on an extension of a boundary tangent plane;
        // tracing an analytic chart against that field can find false roots.
        // The resulting curves are still clipped to both trimmed faces below.
        let chart = usize::from(
            matches!(surfaces[1], Surface::Nurbs(_)) && !matches!(surfaces[0], Surface::Nurbs(_)),
        );
        let intersect_in = |i: usize| {
            intersect_surfaces(
                surfaces[i],
                surfaces[1 - i],
                bodies[i].window(faces[i]),
                tolerance,
            )
        };
        let intersected = intersect_in(chart).or_else(|error| {
            // A chart can meet a singularity beyond the other trimmed face.
            // Search the other face's window before rejecting the pair.
            if error == IntersectError::Singular
                && surfaces.iter().any(|s| matches!(s, Surface::Nurbs(_)))
            {
                intersect_in(1 - chart)
            } else {
                Err(error)
            }
        });
        let meeting = match intersected {
            Ok(meeting) => meeting,
            // Faces whose boxes share no more than a sheet as thin as
            // the tolerance can at most touch there, where the edges
            // that cross the other face put the points they share.
            // The surfaces may still touch at such a point, as a
            // blend's cylinder does the round corner of a plate where
            // the blend of the corner's arc begins, and be too
            // singular there to follow.
            Err(IntersectError::Singular) if only_touch(bodies, faces, merge) => continue,
            Err(e) => return Err(BooleanError::Intersection(e)),
        };
        let curves = match meeting {
            SurfaceMeeting::Coincident { same_normal } => {
                arrangement.coincident[0][fa].push((fb, same_normal));
                arrangement.coincident[1][fb].push((fa, same_normal));
                continue;
            }
            SurfaceMeeting::Curves(curves) => curves,
        };
        let tangent = curves.is_empty();
        let curves = if tangent {
            let Some(curve) = op.and_then(|op| pinch_curve(bodies, faces, op, merge)) else {
                continue;
            };
            vec![curve]
        } else {
            curves
        };
        // Everywhere a boundary of either face could cross a curve.
        let mut candidates: Vec<(Point3, f64)> = Vec::new();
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
                    let there = (other, faces[1 - k]);
                    meeting
                        .parameters
                        .into_iter()
                        .map(|t| touch_at_vertex(body, data, t, there, merge))
                        .collect()
                });
                // A tolerant edge is anywhere within its tolerance of its
                // curve, so a curve that close to it is cut by it.
                let radius = merge.max(data.tolerance);
                if !tangent {
                    candidates.extend(found.iter().map(|&p| (p, radius)));
                } else {
                    // A boundary curve tangent to the other support has a
                    // double root, which is ill-conditioned after rotation.
                    // Clip the known contact curve against the neighbouring
                    // supports instead, then require the hit to lie on this
                    // trimmed edge. These crossings are normally transverse.
                    for curve in &curves {
                        let span = match curve {
                            Curve::Line(line) => {
                                let centre = body.bounds.min.lerp(body.bounds.max, 0.5);
                                let at = line.parameter_of(centre);
                                let reach = body.bounds.min.distance(body.bounds.max) + merge;
                                Interval::new(at - reach, at + reach)
                            }
                            _ => curve.range().interval,
                        };
                        for neighbour in body.body.faces_of_edge(edge) {
                            if neighbour == body.faces[faces[k]].id {
                                continue;
                            }
                            let Some(surface) = body
                                .body
                                .face(neighbour)
                                .surface
                                .and_then(|s| body.body.surface(s).def.as_basic())
                            else {
                                continue;
                            };
                            for t in
                                intersect_curve_surface(curve, span, surface, tolerance).parameters
                            {
                                let point = curve.point(t);
                                if data.nearest(point).distance <= radius {
                                    candidates.push((point, radius));
                                }
                            }
                        }
                    }
                }
                if let Some(ends) = data.ends {
                    candidates.extend(ends.map(|v| (body.body.position(v), radius)));
                }
            }
            // A vertex that is a loop by itself, as the apex of a cone is:
            // a curve through it ends there or carries on to the far side.
            let held = body.body.face(body.faces[faces[k]].id);
            for &loop_id in &held.loops {
                if let Some(vertex) = body.body.loop_(loop_id).isolated_vertex() {
                    let radius = merge.max(body.body.vertex(vertex).tolerance.unwrap_or(0.0));
                    candidates.push((body.body.position(vertex), radius));
                }
            }
        }
        // Where two of the curves cross each other, which they do only
        // where the surfaces touch: two cylinders of one radius whose
        // axes cross meet in two ellipses that pass through each other
        // at the two points where the cylinders are tangent. Each is in
        // a plane, and crosses the other where it crosses that plane.
        for (i, first) in curves.iter().enumerate() {
            for second in &curves[i + 1..] {
                let (Some((centre, normal)), true) = (plane_of(second), plane_of(first).is_some())
                else {
                    continue;
                };
                let Some(x_axis) = normal.any_perpendicular() else {
                    continue;
                };
                let Ok(plane) = Plane::new(centre, normal, x_axis) else {
                    continue;
                };
                let crossing = intersect_curve_surface(
                    first,
                    first.range().interval,
                    &Surface::Plane(plane),
                    tolerance,
                );
                for t in crossing.parameters {
                    let p = first.point(t);
                    if second.distance_to(p) <= merge {
                        candidates.push((p, merge));
                    }
                }
            }
        }
        for curve in curves {
            let curve = Arc::new(curve);
            let range = curve.range();
            let mut found = cuts_on(&curve, &candidates, merge);
            let period = range.period();
            // An open curve stops where it was followed to, which is no
            // boundary of either face.
            let stops = period.is_none() && range.interval.length().is_finite();
            if stops {
                // One that ends where the surfaces touch is all there is of
                // it: the curves that cross there each end at the point, and
                // it is a vertex of the result. The point is on both
                // surfaces: a curve followed past the edge of a spline, in
                // the plane the spline has there, ends where nothing is, and
                // stops there as any other does.
                let touching = match curve.as_ref() {
                    Curve::Intersection(held) => held.ends_where_surfaces_touch(),
                    _ => [false; 2],
                };
                let ends = [range.interval.low, range.interval.high];
                found.extend(ends.into_iter().zip(touching).map(|(t, touching)| {
                    let end = curve.point(t);
                    let touching =
                        touching && !surfaces.iter().any(|s| past_the_edge(s, end, merge));
                    Cut {
                        t,
                        radius: merge,
                        snap: None,
                        stop: !touching,
                    }
                }));
            }
            found.sort_by(|a, b| a.t.total_cmp(&b.t));
            let apart = |a: &Cut, b: &Cut, shift: f64| {
                let (from, to) = (a.t, b.t + shift);
                (to - from).abs() * curve.derivs(0.5 * (from + to)).d1.norm()
                    > a.radius.max(b.radius)
            };
            // Cuts too close to tell apart are one, at a tolerant edge's
            // point if any of them is.
            let mut cuts: Vec<Cut> = Vec::with_capacity(found.len());
            for cut in found {
                match cuts.last_mut() {
                    Some(last) if !apart(last, &cut, 0.0) => {
                        let stop = last.stop && cut.stop;
                        if last.snap.is_none() && cut.snap.is_some() {
                            *last = cut;
                        } else {
                            last.radius = last.radius.max(cut.radius);
                        }
                        last.stop = stop;
                    }
                    _ => cuts.push(cut),
                }
            }
            if let (Some(period), [first, .., last]) = (period, &cuts[..]) {
                if !apart(last, first, period) {
                    if first.snap.is_none() && last.snap.is_some() {
                        cuts[0] = Cut {
                            t: last.t - period,
                            ..*last
                        };
                    }
                    cuts.pop();
                }
            }
            let mut spans: Vec<(Cut, Cut, bool)> =
                cuts.windows(2).map(|w| (w[0], w[1], false)).collect();
            let whole = |t: f64| Cut {
                t,
                radius: merge,
                snap: None,
                stop: false,
            };
            match (period, cuts.first(), cuts.last()) {
                (Some(period), Some(&first), Some(&last)) => {
                    let wrapped = Cut {
                        t: first.t + period,
                        ..first
                    };
                    spans.push((last, wrapped, false))
                }
                (Some(period), _, _) => {
                    let low = range.interval.low;
                    spans.push((whole(low), whole(low + period), true));
                }
                _ => {}
            }
            for (start, end, ring) in spans {
                let (from, to) = (start.t, end.t);
                let middle = curve.point(0.5 * (from + to));
                let places = [bodies[0].locate(fa, middle), bodies[1].locate(fb, middle)];
                if places.contains(&Where::Outside) {
                    continue;
                }
                if tangent && !general {
                    if places == [Where::Inside; 2] {
                        if op == Some(BooleanOp::Unite) {
                            // Zero-volume contact does not cut either boundary
                            // or create a shared edge. Preserve both closed
                            // shells; assembly verifies distinct material regions.
                            arrangement.contacts.insert(faces);
                        } else {
                            return Err(BooleanError::Unsupported(
                                "four sheets meeting along a contact curve",
                            ));
                        }
                    }
                    continue;
                }
                // A stretch inside both faces that stops where the curve
                // was followed no further: the rest of the cut is missing,
                // and a body made without it would be wrong.
                if start.stop || end.stop {
                    return Err(BooleanError::Intersection(IntersectError::Singular));
                }
                segments.push(Segment {
                    curve: curve.clone(),
                    span: (from, to),
                    ring,
                    ends: [
                        start.snap.unwrap_or_else(|| curve.point(from)),
                        end.snap.unwrap_or_else(|| curve.point(to)),
                    ],
                    faces,
                    on: places.map(|w| w == Where::Boundary),
                    tangent,
                });
            }
        }
    }

    // A contact can terminate on a newly created intersection curve rather
    // than an input edge (for example a bore rim cut by a cap). Carry its
    // endpoints onto every incident segment before assigning vertices, so
    // a closed rim is opened at the shared contact vertex as well.
    let endpoints: Vec<_> = segments
        .iter()
        .filter(|s| s.tangent && !s.ring)
        .flat_map(|s| s.ends.map(|p| (s.faces, p)))
        .collect();
    if !endpoints.is_empty() {
        let mut divided = Vec::new();
        for segment in segments {
            let curve = &segment.curve;
            let (lo, hi) = segment.span;
            let period = curve.range().period();
            let mut stops = Vec::new();
            for &(faces, point) in &endpoints {
                if faces[0] != segment.faces[0] && faces[1] != segment.faces[1] {
                    continue;
                }
                let mut t = curve.parameter_of(point);
                if let Some(p) = period {
                    t = lo + (t - lo).rem_euclid(p);
                }
                if t >= lo && t <= hi && curve.point(t).distance(point) <= merge {
                    stops.push((t, point));
                }
            }
            if stops.is_empty() {
                divided.push(segment);
                continue;
            }
            if !segment.ring {
                stops.extend([(lo, segment.ends[0]), (hi, segment.ends[1])]);
            }
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            stops.dedup_by(|a, b| {
                (a.0 - b.0).abs() * curve.derivs((a.0 + b.0) * 0.5).d1.norm() <= merge
            });
            if segment.ring {
                let first = stops[0];
                stops.push((first.0 + hi - lo, first.1));
            }
            for pair in stops.windows(2) {
                let mut part = segment.clone();
                part.span = (pair[0].0, pair[1].0);
                part.ends = [pair[0].1, pair[1].1];
                part.ring = false;
                divided.push(part);
            }
        }
        segments = divided;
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
        points.extend(segment.ends);
    }
    let cluster = merge_points(&points, merge, &mut arrangement);
    arrangement.original = vec![false; arrangement.vertices.len()];
    for &c in &cluster[..originals] {
        arrangement.original[c] = true;
    }
    // A piece can have a twin only when both its ends are shared by the
    // two bodies or lie on intersection segments. Rings have no ends.
    let mut owners = vec![0u8; arrangement.vertices.len()];
    let mut vertex_of = [0, 1].map(|k| Table::with_capacity(own[k].len()));
    let mut next = 0;
    for k in 0..2 {
        for &v in &own[k] {
            owners[cluster[next]] |= 1 << k;
            vertex_of[k].push(v, cluster[next]);
            next += 1;
        }
    }
    let mut segment_ends: Vec<Option<[usize; 2]>> = Vec::with_capacity(segments.len());
    for segment in &segments {
        if segment.ring {
            segment_ends.push(None);
        } else {
            let ends = [cluster[next], cluster[next + 1]];
            for v in ends {
                owners[v] = 3;
            }
            // A vertex is as wide as the curves that end at it are far.
            for (vertex, t) in ends.into_iter().zip([segment.span.0, segment.span.1]) {
                let off = segment
                    .curve
                    .point(t)
                    .distance(arrangement.vertices[vertex]);
                arrangement.spread[vertex] = arrangement.spread[vertex].max(off);
            }
            segment_ends.push(Some(ends));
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
    let mut by_ends = ByEnds::default();
    // The pieces of each edge in order along it, one body's after
    // another's, and where each edge's are among them.
    let mut edge_uses: [Vec<Use>; 2] = [Vec::new(), Vec::new()];
    let mut edge_ranges: [Vec<(usize, usize)>; 2] = [Vec::new(), Vec::new()];
    for k in 0..2 {
        let most = bodies[k]
            .edges
            .iter()
            .next_back()
            .map_or(0, |(edge, _)| edge.index() + 1);
        edge_ranges[k] = vec![(0, 0); most];
        for (edge, data) in bodies[k].edges.iter() {
            let from = edge_uses[k].len();
            let uses = &mut edge_uses[k];
            let pieces = &mut arrangement.pieces;
            let ends = data.ends.map(|ends| ends.map(|v| vertex_of[k][&v]));
            let each = |mut piece: Piece| {
                piece.sources.push((k, edge));
                // An edge of one body lying along an edge of the other is
                // one piece. The edges of one body are never along each
                // other, so only the second body's are compared, and only
                // with the first body's.
                let shared = piece
                    .ends
                    .map_or(true, |ends| ends.iter().all(|&v| owners[v] == 3));
                let twin = if shared && k == 1 {
                    by_ends.held(piece.ends).find(|&id| {
                        let other = &pieces[id];
                        other.sources.first().is_some_and(|s| s.0 == 0)
                            && same_piece(other, &piece, merge)
                    })
                } else {
                    None
                };
                let used = match twin {
                    Some(id) => {
                        let held = &mut pieces[id];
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
                        by_ends.add(piece.ends, pieces.len(), shared);
                        pieces.push(piece);
                        Use {
                            piece: pieces.len() - 1,
                            forward: true,
                        }
                    }
                };
                uses.push(used);
            };
            split_edge(
                data,
                ends,
                splits[k].get(&edge),
                &arrangement.vertices,
                each,
            );
            edge_ranges[k][edge.index()] = (from, edge_uses[k].len());
        }
    }
    let pieces_of = |k: usize, edge: EdgeId| {
        let (from, to) = edge_ranges[k][edge.index()];
        &edge_uses[k][from..to]
    };

    // ---- Faces on one surface cut each other along their edges ---------
    // Where two faces share a surface, the edge of one that runs across
    // the other divides it, though no two surfaces cross there: the
    // face beyond the edge may only touch the surface, as a blend does.
    for fa in 0..bodies[0].faces.len() {
        for &(fb, _) in &arrangement.coincident[0][fa].clone() {
            for (k, face, other) in [(0, fa, fb), (1, fb, fa)] {
                for &(edge, _) in &bodies[k].faces[face].fins {
                    for used in pieces_of(k, edge) {
                        let middle = arrangement.pieces[used.piece].midpoint();
                        if bodies[1 - k].locate(other, middle) == Where::Inside {
                            arrangement.pieces[used.piece].cut = true;
                            arrangement.interior[1 - k][other].insert(used.piece);
                        }
                    }
                }
            }
        }
    }

    // ---- Segments become pieces, unless an edge is already there --------
    for (segment, &ends) in segments.iter().zip(&segment_ends) {
        let piece = Piece {
            curve: segment.curve.clone(),
            span: segment.span,
            ends,
            cut: true,
            sources: Sources::default(),
        };
        if let Some([a, b]) = ends {
            // Too short to be anything but one vertex.
            if a == b && piece.midpoint().distance(arrangement.vertices[a]) <= merge {
                continue;
            }
        }
        let twin = (by_ends.held(ends)).find(|&id| {
            let held = &arrangement.pieces[id];
            let tolerance = held
                .sources
                .iter()
                .map(|&(k, e)| bodies[k].edges[&e].tolerance)
                .fold(merge, f64::max);
            if tolerance > merge {
                same_tolerant_piece(held, &piece, tolerance)
            } else {
                same_piece(held, &piece, merge)
            }
        });
        let id = match twin {
            Some(id) => {
                arrangement.pieces[id].cut = true;
                id
            }
            None => {
                by_ends.add(ends, arrangement.pieces.len(), true);
                arrangement.pieces.push(piece);
                arrangement.pieces.len() - 1
            }
        };
        if segment.tangent {
            arrangement.contact_pieces.insert(id);
        }
        for k in 0..2 {
            // Proximity to a rim's uncertainty band does not establish
            // coincidence. An unmatched trace still cuts the face.
            if !segment.on[k] || twin.is_none() {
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
                    let pieces = pieces_of(k, fin.edge);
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

/// A quick hash for the cells of a grid, whose three numbers are mixed by
/// multiplying and folding. The cells are not chosen by anyone, so the
/// hash need not be hard to guess.
#[derive(Clone, Copy, Default)]
struct Mixed;

struct Mixer(u64);

impl std::hash::BuildHasher for Mixed {
    type Hasher = Mixer;
    fn build_hasher(&self) -> Mixer {
        Mixer(0)
    }
}

impl std::hash::Hasher for Mixer {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(23) ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn write_i64(&mut self, word: i64) {
        self.write_u64(word as u64);
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}

/// Merges points closer together than `radius` into vertices, the earliest
/// point of each group giving the position. Returns the vertex of each
/// point.
fn merge_points(points: &[Point3], radius: f64, arrangement: &mut Arrangement) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..points.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    // Points are sorted into cells twice as wide as the radius, so that a
    // point is only measured against those in its own cell and the cells
    // that touch the half of it the point is in, however many points
    // share a coordinate.
    let width = 2.0 * radius;
    // Most cells contain just one vertex. Keep a chain of earlier
    // indices for collisions, with one allocation for the whole grid.
    let mut before = Vec::with_capacity(points.len());
    let mut cells: HashMap<[i64; 3], usize, Mixed> =
        HashMap::with_capacity_and_hasher(points.len(), Mixed);
    for (i, &p) in points.iter().enumerate() {
        let scaled = [p.x, p.y, p.z].map(|x| x / width);
        let home = scaled.map(|x| x.floor() as i64);
        // The neighbour on the nearer side, each way.
        let side = [0, 1, 2].map(|d| {
            if scaled[d] - scaled[d].floor() < 0.5 {
                -1
            } else {
                1
            }
        });
        for corner in 0..8 {
            let at = [0, 1, 2].map(|d| home[d] + if corner >> d & 1 == 1 { side[d] } else { 0 });
            let mut next = cells.get(&at).copied();
            while let Some(j) = next {
                next = before[j];
                if points[i].distance(points[j]) <= radius {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    // The earliest point leads its group.
                    parent[a.max(b)] = a.min(b);
                }
            }
        }
        before.push(cells.insert(home, i));
    }
    // Union always chooses the earliest member. Its output index is
    // already available when any other member is visited.
    let mut cluster = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let lead = root(&mut parent, i);
        let id = if lead == i {
            arrangement.vertices.push(points[i]);
            arrangement.spread.push(0.0);
            arrangement.vertices.len() - 1
        } else {
            cluster[lead]
        };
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
    mut each: impl FnMut(Piece),
) {
    let curve = Arc::new(data.curve.clone());
    let (start, end) = data.span;
    let piece = |span: (f64, f64), ends: Option<[usize; 2]>| Piece {
        curve: curve.clone(),
        span,
        ends,
        cut: false,
        sources: Sources::default(),
    };
    let Some(splits) = splits.filter(|splits| !splits.is_empty()) else {
        // The whole edge, which most edges of a body stay.
        return each(piece((start, end), ends));
    };
    let along = if end >= start { 1.0 } else { -1.0 };
    let mut stops: Vec<(f64, usize)> = splits
        .iter()
        .map(|&vertex| (data.nearest(vertices[vertex]).parameter, vertex))
        .collect();
    stops.sort_by(|a, b| ((a.0 - start) * along).total_cmp(&((b.0 - start) * along)));
    match ends {
        Some([first, last]) => {
            stops.insert(0, (start, first));
            stops.push((end, last));
        }
        // A ring edge with vertices on it now starts at the first.
        None => stops.push((stops[0].0 + (end - start), stops[0].1)),
    }
    for pair in stops.windows(2) {
        each(piece((pair[0].0, pair[1].0), Some([pair[0].1, pair[1].1])));
    }
}

/// Tolerant carrier agreement must hold along the interior, not only at
/// a midpoint where different curves can cross. Endpoints already share
/// arrangement vertices and carry their own uncertainty budgets.
fn same_tolerant_piece(a: &Piece, b: &Piece, tolerance: f64) -> bool {
    let near = |piece: &Piece, point: Point3| {
        let (t, distance) = piece.nearest(point);
        distance <= tolerance && piece.interval().contains(t, 0.)
    };
    same_piece(a, b, tolerance)
        && (1..8).all(|i| {
            let at = |p: &Piece| {
                p.curve
                    .point(p.span.0 + (p.span.1 - p.span.0) * i as f64 / 8.)
            };
            near(a, at(b)) && near(b, at(a))
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{extrude, Profile};

    #[test]
    fn a_touch_is_where_the_curve_comes_nearest_and_nowhere_else() {
        use openkernel_geom::{Circle, Cylinder, Line};
        use std::f64::consts::PI;
        // A cylinder along x that lies on the plane z = 0 along the line
        // y = 1, and a circle in that plane that crosses the line at
        // (3, 1, 0): the circle touches the cylinder there.
        let cylinder: Surface = Cylinder::new(Vec3::new(0., 1., 1.), Vec3::X, 1., Vec3::Z)
            .unwrap()
            .into();
        let circle: Curve = Circle::new(Vec3::new(5., 1., 0.), Vec3::Z, Vec3::X, 2.)
            .unwrap()
            .into();
        let rounding = 16.0 * f64::EPSILON * 6.0;
        // A double root is found no nearer than the square root of the
        // rounding, to either side.
        for slip in [-3e-8, 0.0, 1e-9, 2e-8] {
            let found = touch(&circle, &cylinder, PI + slip, rounding).unwrap();
            assert!(found.distance(Vec3::new(3., 1., 0.)) < 1e-14, "{slip}");
        }
        // The line of the touch lies in the cylinder all along.
        let lying: Curve = Line::new(Vec3::new(0., 1., 0.), Vec3::X).unwrap().into();
        assert_eq!(touch(&lying, &cylinder, 3., rounding), None);
        // A line that goes through the cylinder crosses it, however
        // little it leans from its skin.
        let through: Curve = Line::new(
            Vec3::new(3., 1., 0.),
            Vec3::new(1., 0., 1e-3).normalized().unwrap(),
        )
        .unwrap()
        .into();
        assert_eq!(touch(&through, &cylinder, 0., rounding), None);
        // A circle a little higher goes through it twice, and one a
        // little lower keeps off it.
        for lift in [1e-9, -1e-9] {
            let other: Curve = Circle::new(Vec3::new(5., 1., lift), Vec3::Z, Vec3::X, 2.)
                .unwrap()
                .into();
            assert_eq!(touch(&other, &cylinder, PI, rounding), None, "{lift}");
        }
    }

    #[test]
    fn chains_in_one_cell_and_across_grid_lines_keep_the_first_point() {
        // The fourth point links the first and third transitively across
        // zero. The second and third share a cell but remain distinct.
        let points = [-0.8, 1.9, 0.8, 0., -0.8, 2.5].map(|x| Vec3::X * x);
        let mut a = Arrangement::default();
        assert_eq!(merge_points(&points, 1., &mut a), [0, 1, 0, 0, 0, 1]);
        assert_eq!(a.vertices, [points[0], points[1]]);
        assert!((a.spread[0] - 1.6).abs() < 1e-12);
        assert!((a.spread[1] - 0.6).abs() < 1e-12);
    }

    #[test]
    fn sweep_matches_all_pairs_across_ties_and_small_gaps() {
        let prism = |x: f64| {
            let corners: Vec<_> = (0..80)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * i as f64 / 80.).sin_cos();
                    Vec3::new(x, 10. * c, s)
                })
                .collect();
            extrude(
                &Profile::polygon(Vec3::X, &corners).unwrap(),
                Vec3::X * 100.,
            )
            .unwrap()
        };
        let a = prism(0.);
        for x in [0., 100. + 1e-7, 100. + 1e-4] {
            let b = prism(x);
            let tol = 1e-6;
            let pair = Prepared::pair(&a, &b, tol).unwrap();
            let bodies = [&pair[0], &pair[1]];
            let axis = sweep_axis(bodies, tol);
            let mut expected = Vec::new();
            let mut candidates = [0; 3];
            for (i, f) in pair[0].faces.iter().enumerate() {
                for (j, g) in pair[1].faces.iter().enumerate() {
                    let (a, b) = (f.bounds, g.bounds);
                    let overlaps =
                        [0, 1, 2].map(|d| a.min[d] <= b.max[d] + tol && b.min[d] <= a.max[d] + tol);
                    for d in 0..3 {
                        candidates[d] += usize::from(overlaps[d]);
                    }
                    if overlaps == [true; 3] {
                        expected.push((i, j));
                    }
                }
            }
            if x == 0. {
                assert!(candidates[axis] < candidates[0] / 4);
            }
            assert_eq!(overlapping(bodies, tol), expected);
        }
    }
}

#[cfg(test)]
mod tolerant_match_tests {
    use super::*;
    use openkernel_geom::{KnotVector, Line, NurbsCurve};
    use openkernel_math::Frame;

    #[test]
    fn crossing_carriers_do_not_match_a_tolerant_rim_only_at_their_midpoint() {
        for scale in [0.001, 1., 100.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -2., 4.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                let a = Piece {
                    curve: Arc::new(Line::new(frame.origin(), frame.x()).unwrap().into()),
                    span: (0., scale),
                    ends: Some([0, 1]),
                    cut: false,
                    sources: Sources::default(),
                };
                for (bow, expected) in [(0.001, true), (0.1, false)] {
                    let control = vec![
                        frame.point(0., 0., 0.),
                        frame.point(scale / 3., bow * scale, 0.),
                        frame.point(2. * scale / 3., -bow * scale, 0.),
                        frame.point(scale, 0., 0.),
                    ];
                    let curve =
                        NurbsCurve::new(3, KnotVector::bezier(3, 0., 1.).unwrap(), control, None)
                            .unwrap();
                    let b = Piece {
                        curve: Arc::new(curve.into()),
                        span: (0., 1.),
                        ends: Some([0, 1]),
                        cut: true,
                        sources: Sources::default(),
                    };
                    let tolerance = 0.001 * scale;
                    assert!(
                        same_piece(&a, &b, tolerance),
                        "the old midpoint-only comparison accepts both carriers"
                    );
                    assert_eq!(
                        same_tolerant_piece(&a, &b, tolerance),
                        expected,
                        "scale={scale} tilted={tilted} bow={bow}"
                    );
                }
            }
        }
    }
}
