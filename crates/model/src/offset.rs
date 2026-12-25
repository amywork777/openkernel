//! Offsetting and hollowing: moving the faces of a body along their
//! normals.
//!
//! Each face's surface is replaced by the surface a fixed distance from
//! it: a plane moves, a cylinder, cone, sphere or torus grows or shrinks
//! about its axis or centre, and a spline surface is replaced by a spline
//! surface fitted to its offset to the precision of the body, carried on
//! a little beyond its edges first so that its neighbours still reach it.
//! The body keeps its faces, edges and
//! vertices. Each vertex goes to where the new surfaces of the faces round
//! it meet, and each edge gets the curve in which its two faces' new
//! surfaces meet. Nothing is added or taken away, so an offset that would
//! make a face or an edge vanish is refused. The exception is a round, which
//! a move by its own radius or more leaves nothing of: it is taken out, and
//! the faces it joined meet where they would without it.
//!
//! A hollow body is the body less a copy of itself offset inwards, with
//! the faces that are to be left open pushed outwards instead so that the
//! cavity breaks through them.

mod rounds;

use crate::boolean::{subtract, BooleanError};
use crate::query::{clash, Clash, Probe};
use openkernel_geom::{
    intersect_surfaces, Circle, Cone, Curve, Cylinder, IntersectionCurve, Line, NurbsSurface,
    Plane, Sphere, Surface, SurfaceMeeting, Torus,
};
use openkernel_math::{Interval, Point3, Vec3};
use openkernel_topo::{check, Body, BodyKind, EdgeId, FaceId, Fault, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

/// Normals whose cross product is shorter than this are taken to be one
/// direction: the surfaces touch there.
const TANGENT: f64 = 1e-7;

/// Why a body could not be offset or hollowed.
#[derive(Clone, Debug, PartialEq)]
pub enum OffsetError {
    /// The distance or thickness is not finite, or a thickness is not
    /// positive.
    BadDistance,
    /// The body is not a solid.
    NotSolid,
    /// A face to leave open is not a face of the body.
    NotAFace(FaceId),
    /// The face's surface, or something on its boundary, is of a kind
    /// that is not offset yet.
    Unsupported(FaceId, &'static str),
    /// The face would shrink to nothing: its cylinder, sphere or torus
    /// has no radius left, or its spline surface would fold over where it
    /// curves more tightly than the distance, or could not be offset to
    /// the precision of the body.
    FaceCollapsed(FaceId),
    /// The edge would shrink to nothing or turn round.
    EdgeCollapsed(EdgeId),
    /// The new surfaces of the faces at the vertex do not meet in one
    /// point near it: the body would need more or fewer faces there.
    VertexSplits(VertexId),
    /// The offset body does not pass the checker.
    Invalid(Vec<Fault>),
    /// The inside could not be cut out of the body.
    Boolean(BooleanError),
}

impl fmt::Display for OffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OffsetError::BadDistance => {
                write!(f, "the distance must be finite, and a thickness positive")
            }
            OffsetError::NotSolid => write!(f, "the body is not a solid"),
            OffsetError::NotAFace(_) => write!(f, "a face to leave open is not in the body"),
            OffsetError::Unsupported(_, what) => write!(f, "not offset yet: {what}"),
            OffsetError::FaceCollapsed(_) => write!(f, "a face would shrink to nothing"),
            OffsetError::EdgeCollapsed(_) => write!(f, "an edge would shrink to nothing"),
            OffsetError::VertexSplits(_) => {
                write!(f, "the faces at a vertex would no longer meet in one point")
            }
            OffsetError::Invalid(faults) => {
                write!(f, "the offset body is not valid: {} faults", faults.len())
            }
            OffsetError::Boolean(e) => write!(f, "the inside could not be cut out: {e}"),
        }
    }
}

impl std::error::Error for OffsetError {}

impl From<BooleanError> for OffsetError {
    fn from(e: BooleanError) -> OffsetError {
        OffsetError::Boolean(e)
    }
}

/// A copy of a solid with every face moved outwards by `distance`, or
/// inwards by a negative one.
pub fn offset_body(body: &Body, distance: f64) -> Result<Body, OffsetError> {
    offset_faces(body, distance, &BTreeMap::new())
}

/// A copy of a solid with every face moved outwards along its normal:
/// the faces in `distances` by the distance given for each, and the rest
/// by `distance`. A negative distance moves a face inwards.
///
/// The result has the faces, edges and vertices of the body, in the same
/// order, but for rounds that have no radius left: those are taken out, and
/// the faces beside them meet. Faces that meet smoothly must move by the
/// same distance.
pub fn offset_faces(
    body: &Body,
    distance: f64,
    distances: &BTreeMap<FaceId, f64>,
) -> Result<Body, OffsetError> {
    match offset_named(body, distance, distances) {
        Ok((result, _)) => Ok(result),
        // The body needs other faces and edges than it has.
        Err(
            error @ (OffsetError::VertexSplits(_)
            | OffsetError::EdgeCollapsed(_)
            | OffsetError::FaceCollapsed(_)),
        ) => lowered(body, distance, distances).ok_or(error),
        Err(error) => Err(error),
    }
}

/// The body with one flat face moved in, if that is all that is asked and
/// the face is outermost. Then what is left is what lies behind its new
/// plane, whatever faces that cuts through or takes away.
fn lowered(body: &Body, distance: f64, distances: &BTreeMap<FaceId, f64>) -> Option<Body> {
    let mut moves = distances.iter().filter(|(_, &by)| by != 0.0);
    let (&face, &by) = moves.next()?;
    if distance != 0.0 || by > 0.0 || moves.next().is_some() {
        return None;
    }
    let Surface::Plane(plane) = body.surface(body.face(face).surface?).def.as_basic()? else {
        return None;
    };
    let out = plane.normal * body.face_orientation(face)?.sign();
    let bounds = Probe::new(body).ok()?.bounds();
    let wide = bounds.min.distance(bounds.max);
    let centre = bounds.min.lerp(bounds.max, 0.5);
    // Everything in front of the plane as far as the body could reach.
    let front = |by: f64| {
        let foot = centre + out * ((plane.point - centre).dot(out) + by);
        let [x, y] = [plane.x_axis * wide, out.cross(plane.x_axis) * wide];
        let corners = [foot - x - y, foot + x - y, foot + x + y, foot - x + y];
        let outline = crate::Profile::polygon(out, &corners).ok()?;
        crate::extrude(&outline, out * wide).ok()
    };
    if clash(body, &front(0.0)?).ok()? != Clash::Touching {
        return None;
    }
    subtract(body, &front(by)?).ok()
}

/// What faces are called in a body made from another, where that has changed.
type Names = Option<BTreeMap<FaceId, FaceId>>;

/// As [`offset_faces`], with the new names of the faces if any were taken out.
fn offset_named(
    body: &Body,
    distance: f64,
    distances: &BTreeMap<FaceId, f64>,
) -> Result<(Body, Names), OffsetError> {
    if !(distance.is_finite() && distances.values().all(|d| d.is_finite())) {
        return Err(OffsetError::BadDistance);
    }
    if body.kind() != BodyKind::Solid {
        return Err(OffsetError::NotSolid);
    }
    if let Some(&face) = distances.keys().find(|&&face| !body.contains(face)) {
        return Err(OffsetError::NotAFace(face));
    }
    // What can come loose is measured against the size of the body.
    let size = (body.vertices())
        .map(|v| body.position(v).norm())
        .fold(1.0, f64::max);
    let tolerance = body.res_linear().max(1e-11 * size);
    // How far past its edges a spline surface may be needed once its
    // neighbours have moved.
    let furthest = (distances.values()).fold(distance.abs(), |most, d| most.max(d.abs()));
    let reach = 3.0 * furthest;

    // The new surface of every face.
    let mut moved: BTreeMap<FaceId, Surface> = BTreeMap::new();
    let mut gone: BTreeSet<FaceId> = BTreeSet::new();
    for face in body.faces() {
        let unsupported = |what| OffsetError::Unsupported(face, what);
        let surface = (body.face(face).surface)
            .and_then(|s| body.surface(s).def.as_basic())
            .ok_or(unsupported("a face with no surface"))?;
        let outward = body
            .face_orientation(face)
            .ok_or(unsupported("a face with no surface"))?;
        let by = distances.get(&face).copied().unwrap_or(distance) * outward.sign();
        let left = match surface {
            Surface::Cylinder(s) => s.radius + by,
            Surface::Sphere(s) => s.radius + by,
            Surface::Torus(s) => s.minor_radius + by,
            _ => f64::INFINITY,
        };
        if left <= tolerance {
            gone.insert(face);
            continue;
        }
        if let Surface::Torus(torus) = surface {
            // A complete torus must not close its hole. A band on the
            // outer half of its tube remains regular for any positive
            // tube radius, including when the unused circle crosses the axis.
            if torus.minor_radius.max(torus.minor_radius + by) >= torus.major_radius
                && !outer_torus_band(body, face, torus, tolerance)
            {
                return Err(OffsetError::FaceCollapsed(face));
            }
        }
        moved.insert(face, offset_surface(surface, by, face, reach, tolerance)?);
    }

    if gone.is_empty() {
        let by = |face: FaceId| distances.get(&face).copied().unwrap_or(distance);
        gone = passed(body, &moved, &by, tolerance);
    }

    if let Some(&first) = gone.iter().next() {
        let (sharp, names) =
            rounds::without(body, &gone).ok_or(OffsetError::FaceCollapsed(first))?;
        let own = (distances.iter())
            .filter_map(|(face, &d)| Some((*names.get(face)?, d)))
            .collect();
        let (result, again) = offset_named(&sharp, distance, &own)?;
        let names = match again {
            Some(again) => (names.into_iter())
                .filter_map(|(old, new)| Some((old, *again.get(&new)?)))
                .collect(),
            None => names,
        };
        return Ok((result, Some(names)));
    }
    Ok((rebuild_surfaces(body, moved, tolerance)?, None))
}

/// The rounds that stay where they are while a face they run into moves
/// right past them, as when the top of a block is brought down by more than
/// the radius along its edge. Nothing of such a round is left.
fn passed(
    body: &Body,
    moved: &BTreeMap<FaceId, Surface>,
    by: &dyn Fn(FaceId) -> f64,
    tolerance: f64,
) -> BTreeSet<FaceId> {
    let round = |face: &FaceId| {
        by(*face) == 0.0
            && matches!(
                moved[face],
                Surface::Cylinder(_) | Surface::Sphere(_) | Surface::Torus(_)
            )
    };
    // Whether the face `mover` ends up with all of `face` behind it, on the
    // side it has come from.
    let passes = |face: FaceId, mover: FaceId| {
        let Some(outward) = body.face_orientation(mover) else {
            return false;
        };
        let side = by(mover).signum() * outward.sign();
        edges_round(body, face).into_iter().all(|edge| {
            body.edge_polyline(edge, 1e-3 * by(mover).abs(), 0.1)
                .is_some_and(|line| {
                    (line.points.iter())
                        .all(|&p| moved[&mover].signed_distance(p) * side <= tolerance)
                })
        })
    };
    (body.faces().filter(round))
        .filter(|&face| {
            (edges_round(body, face).into_iter())
                .filter(|&edge| rounds::smooth(body, edge) == Some(true))
                .flat_map(|edge| body.faces_of_edge(edge))
                .any(|other| other != face && by(other) != 0.0 && passes(face, other))
        })
        .collect()
}

/// Whether an arc that keeps to its circle still runs the way it did from
/// one end to the other, though both ends may have moved past its old
/// middle: each end is followed round from where it was.
fn turned_on(body: &Body, edge: EdgeId, new: &Curve, ends: [Point3; 2]) -> bool {
    let (Some((Curve::Circle(_), sense)), Curve::Circle(circle)) = (body.edge_curve(edge), new)
    else {
        return false;
    };
    let (Some(span), Some(old)) = (body.edge_interval(edge), body.edge_ends(edge)) else {
        return false;
    };
    let turn = |k: usize| {
        let by = circle.parameter_of(ends[k]) - circle.parameter_of(body.position(old[k]));
        (by + PI).rem_euclid(2.0 * PI) - PI
    };
    // The old arc runs forwards about its own circle or about the new one
    // turned over.
    let way = body.edge_curve(edge).and_then(|(c, _)| {
        let p = c.point(span.at(0.5));
        let along = c.tangent(span.at(0.5))? * sense.sign();
        Some(along.dot(new.tangent(circle.parameter_of(p))?).signum())
    });
    way.is_some_and(|way| (span.end - span.start).abs() + (turn(1) - turn(0)) * way > 0.0)
}

/// The edges on the boundary of a face.
fn edges_round(body: &Body, face: FaceId) -> Vec<EdgeId> {
    (body.face(face).loops.iter())
        .flat_map(|&l| body.loop_(l).fins())
        .map(|&fin| body.fin(fin).edge)
        .collect()
}

/// Where to look for the new place of a point of an edge along which two
/// faces met smoothly, when one of them has moved and the other has not.
/// Straight above the old place the two are parallel, which says nothing of
/// the way to go: they cross within the face that stayed, about as far in
/// as its curve takes to make up the distance.
fn sideways(
    body: &Body,
    moved: &BTreeMap<FaceId, Surface>,
    edge: EdgeId,
    p: Point3,
    tolerance: f64,
) -> Option<Point3> {
    if rounds::smooth(body, edge) != Some(true) {
        return None;
    }
    let &[a, b] = &body.edge(edge).fins[..] else {
        return None;
    };
    let gap = |fin| moved[&body.fin_face(fin)].signed_distance(p).abs();
    let (stays, moves) = match (gap(a) <= tolerance, gap(b) <= tolerance) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return None,
    };
    // Into the face that stays: to the left of the way round it.
    let face = body.fin_face(stays);
    let surface = &moved[&face];
    let outward = surface.normal_near(p)? * body.face_orientation(face)?.sign();
    let (curve, sense) = body.edge_curve(edge)?;
    let along = curve.tangent(curve.parameter_of(p))? * sense.sign() * body.fin(stays).sense.sign();
    let into = outward.cross(along).normalized()?;
    // How fast the two draw together that way.
    let mover = &moved[&body.fin_face(moves)];
    let step = gap(moves);
    let fall = |s: &Surface| {
        let [near, far] = [p, p + into * step].map(|q| s.signed_distance(q));
        (far - near).abs()
    };
    let closing = (fall(surface) - fall(mover)).abs();
    (closing > 0.0).then(|| p + into * (step * (step / closing).sqrt()))
}

/// Reconstruct edges and vertices after replacing supporting surfaces.
pub(crate) fn rebuild_surfaces(
    body: &Body,
    moved: BTreeMap<FaceId, Surface>,
    tolerance: f64,
) -> Result<Body, OffsetError> {
    let mut result = body.clone();
    // Vertices go to where the new surfaces round them meet.
    let mut at: BTreeMap<VertexId, Point3> = BTreeMap::new();
    let incident = incident_faces(body);
    for vertex in body.vertices() {
        let faces = &incident[vertex.index()];
        let old = body.position(vertex);
        let position = match faces[..] {
            [] => old,
            // Alone on a cone, a vertex is its apex.
            [face] if body.edges_at(vertex).is_empty() => match &moved[&face] {
                Surface::Cone(cone) => cone.point + cone.axis * cone.apex_parameter(),
                _ => {
                    return Err(OffsetError::Unsupported(
                        face,
                        "a vertex alone on a face that is not a cone",
                    ))
                }
            },
            _ => {
                let surfaces: Vec<&Surface> = faces.iter().map(|f| &moved[f]).collect();
                (settle(&surfaces, old, tolerance))
                    .or_else(|| {
                        (body.edges_at(vertex).into_iter())
                            .filter_map(|edge| sideways(body, &moved, edge, old, tolerance))
                            .find_map(|start| settle(&surfaces, start, tolerance))
                    })
                    .ok_or(OffsetError::VertexSplits(vertex))?
            }
        };
        at.insert(vertex, position);
    }

    // Edges get the curves the new surfaces meet in.
    let mut curves: BTreeMap<EdgeId, (Curve, Sense, Point3)> = BTreeMap::new();
    for edge in body.edges() {
        let faces = body.faces_of_edge(edge);
        let Some(&first) = faces.first() else {
            continue;
        };
        let unsupported = |what| OffsetError::Unsupported(first, what);
        let (curve, sense) = body
            .edge_curve(edge)
            .ok_or(unsupported("a tolerant edge"))?;
        let interval = body
            .edge_interval(edge)
            .ok_or(unsupported("an edge with no interval"))?;
        let mut surfaces: Vec<&Surface> = Vec::new();
        for face in &faces {
            if !surfaces.contains(&&moved[face]) {
                surfaces.push(&moved[face]);
            }
        }
        if surfaces.len() > 2 {
            return Err(unsupported("an edge where more than two faces meet"));
        }
        let ends = body.edge(edge).ends;
        let open = ends.is_some_and(|[start, end]| start != end);
        // Points of the new edge, from points spread along the old one.
        let fractions: &[f64] = if open {
            &[0.0, 0.25, 0.5, 0.75, 1.0]
        } else {
            &[0.0, 0.2, 0.4, 0.6, 0.8]
        };
        let mut samples = Vec::with_capacity(fractions.len());
        for &fraction in fractions {
            let old = curve.point(interval.at(fraction));
            let new = (settle(&surfaces, old, tolerance))
                .or_else(|| {
                    let start = sideways(body, &moved, edge, old, tolerance)?;
                    settle(&surfaces, start, tolerance)
                })
                .ok_or(OffsetError::EdgeCollapsed(edge))?;
            samples.push(new);
        }
        if let (true, Some([start, end])) = (open, ends) {
            // The ends are where the vertices went, which more faces
            // than these two may have had a say in.
            samples[0] = at[&start];
            samples[4] = at[&end];
        }
        if open && samples[0].distance(samples[4]) <= tolerance {
            return Err(OffsetError::EdgeCollapsed(edge));
        }
        let new = follow(curve, &surfaces, &samples, open, tolerance)
            .ok_or(unsupported("an edge whose new curve could not be found"))?;
        // The new edge runs the way the old one did.
        let along = curve.derivs(interval.at(0.5)).d1 * sense.sign();
        let new_along = new.derivs(new.parameter_of(samples[2])).d1;
        let new_sense = if new_along.dot(along) >= 0.0 {
            Sense::Positive
        } else {
            Sense::Negative
        };
        curves.insert(edge, (new, new_sense, samples[2]));
    }

    // Put the new geometry in place of the old.
    for (&vertex, &position) in &at {
        result.set_point_position(result.vertex(vertex).point, position);
    }
    let mut old_surfaces = Vec::with_capacity(moved.len());
    let mut old_curves = Vec::with_capacity(curves.len());
    for (face, surface) in moved {
        let old = result.face(face).surface;
        let outward = body.face_orientation(face).expect("checked above");
        let id = result.add_surface(surface, Sense::Positive);
        result.set_face_surface(face, Some(id), outward);
        old_surfaces.extend(old);
    }
    for (&edge, (curve, sense, _)) in &curves {
        let old = result.edge(edge).curve;
        let id = result.add_curve(curve.clone(), *sense);
        result.set_edge_curve(edge, Some(id));
        old_curves.extend(old);
    }

    result.discard_unused_geometry(&old_curves, &old_surfaces);

    // An edge that has turned round no longer passes through the middle
    // it was given, going from its start to its end.
    for (&edge, (curve, _, middle)) in &curves {
        let Some([start, end]) = result.edge(edge).ends else {
            continue;
        };
        if start == end {
            continue;
        }
        // Unequal offsets may translate a straight edge past its
        // original midpoint. Compare directed chords to detect a
        // reversal without requiring the old and new spans to overlap.
        if matches!(curve, Curve::Line(_))
            && matches!(body.edge_curve(edge), Some((Curve::Line(_), _)))
        {
            let old = body.position(end) - body.position(start);
            let new = at[&end] - at[&start];
            if new.dot(old) <= 0. || new.norm() <= tolerance {
                return Err(OffsetError::EdgeCollapsed(edge));
            }
            continue;
        }
        let interval = result
            .edge_interval(edge)
            .ok_or(OffsetError::EdgeCollapsed(edge))?;
        let (low, high) = (
            interval.start.min(interval.end),
            interval.start.max(interval.end),
        );
        let mut t = curve.parameter_of(*middle);
        if let Some(period) = curve.range().period() {
            t += period * ((low - t) / period).ceil();
        }
        let length = at[&start].distance(at[&end]);
        let between = t > low && t < high;
        if !(between || turned_on(body, edge, curve, [at[&start], at[&end]])) || length <= tolerance
        {
            return Err(OffsetError::EdgeCollapsed(edge));
        }
    }
    let faults = check(&result);
    if !faults.is_empty() {
        return Err(OffsetError::Invalid(faults));
    }
    Ok(result)
}

/// A solid with its inside taken out, leaving walls of the given
/// thickness behind every face but those in `open`, where the cavity
/// comes through.
///
/// With no open faces the cavity is a void inside the body.
pub fn hollow(body: &Body, thickness: f64, open: &[FaceId]) -> Result<Body, OffsetError> {
    hollow_by(body, thickness, open, &BTreeMap::new())
}

/// Hollow a solid with individual wall thicknesses. Faces absent from
/// `walls` use `thickness`. Open faces have no wall and cannot also have
/// a thickness override. As for [`offset_faces`], tangent neighbours must
/// move together. A planar opening bounded by a single loop of lines
/// and circular arcs tangent to the surrounding faces leaves the rounded
/// lip intact, with a straight wall across the rim.
pub fn hollow_by(
    body: &Body,
    thickness: f64,
    open: &[FaceId],
    walls: &BTreeMap<FaceId, f64>,
) -> Result<Body, OffsetError> {
    let valid = |t: f64| t.is_finite() && t > 0.0;
    if !valid(thickness) || !walls.values().copied().all(valid) {
        return Err(OffsetError::BadDistance);
    }
    let mut shifts: BTreeMap<_, _> = walls.iter().map(|(&f, &t)| (f, -t)).collect();
    let mut ports = BTreeMap::new();
    for &face in open {
        if !body.contains(face) {
            return Err(OffsetError::NotAFace(face));
        }
        if walls.contains_key(&face) {
            return Err(OffsetError::Unsupported(face, "a wall on an open face"));
        }
        if let Some(n) = tangent_lid(body, face) {
            ports.insert(face, n);
            continue;
        }
        // Carry the cutter past the opening so it breaks through cleanly.
        shifts.insert(face, thickness);
    }
    let (cavity, names) = offset_named(body, -thickness, &shifts)?;
    let mut result = subtract(body, &cavity)?;
    // The planar lid and its tangent neighbours must move together.
    // Join the two flat outlines with a straight cut through the wall.
    for (face, n) in ports {
        let lid = names.as_ref().map_or(Some(face), |n| n.get(&face).copied());
        let plug = (lid.and_then(|lid| port(&cavity, lid, n, thickness))).ok_or(
            OffsetError::Unsupported(face, "a tangent opening with a non-circular curved edge"),
        )?;
        result = subtract(&result, &plug)?;
    }
    Ok(result)
}

fn tangent_lid(body: &Body, face: FaceId) -> Option<Vec3> {
    let surface = |f| body.surface(body.face(f).surface?).def.as_basic();
    let Surface::Plane(_) = surface(face)? else {
        return None;
    };
    let n = body.face_normal(face, 0., 0.)?;
    let [ring] = body.face(face).loops.as_slice() else {
        return None;
    };
    let fins = body.loop_(*ring).fins();
    for &fin in fins {
        let edge = body.fin(fin).edge;
        let other = body.faces_of_edge(edge).into_iter().find(|&f| f != face)?;
        let wall = surface(other)?;
        let sign = body.face_orientation(other)?.sign();
        let (curve, _) = body.edge_curve(edge)?;
        let span = body.edge_interval(edge)?;
        for t in [0., 0.25, 0.5, 0.75] {
            let outward = wall.normal_near(curve.point(span.at(t)))? * sign;
            if outward.distance(n) > TANGENT {
                return None;
            }
        }
    }
    (!fins.is_empty()).then_some(n)
}

fn port(body: &Body, face: FaceId, n: Vec3, thickness: f64) -> Option<Body> {
    let fins = body.loop_(body.face(face).loops[0]).fins();
    if let [fin] = fins {
        let (Curve::Circle(c), _) = body.edge_curve(body.fin(*fin).edge)? else {
            return None;
        };
        let frame = openkernel_math::Frame::from_z(c.centre, n)?;
        return crate::cylinder(&frame, c.radius, 2. * thickness).ok();
    }
    // Follow the fin direction, including on the opposite lid where
    // the same geometric arc runs the other way round.
    let start = body.position(body.fin_start_vertex(*fins.first()?)?);
    let mut sides = Vec::with_capacity(fins.len());
    for &fin in fins {
        let used = body.fin(fin);
        let to = body.position(body.fin_vertex(fin)?);
        let (curve, sense) = body.edge_curve(used.edge)?;
        sides.push(match curve {
            Curve::Line(_) => crate::ProfileSide::Line { to },
            Curve::Circle(c) => crate::ProfileSide::Arc {
                to,
                centre: c.centre,
                anticlockwise: c.normal.dot(n) * sense.sign() * used.sense.sign() > 0.,
            },
            _ => return None,
        });
    }
    let outline = crate::Profile::new(start, n, &sides).ok()?;
    crate::extrude(&outline, n * thickness).ok()
}

/// Certify an outer tube band from its two coaxial circular boundaries.
/// No sampled bound is used: each circle has constant tube latitude.
fn outer_torus_band(body: &Body, face: FaceId, torus: &Torus, tolerance: f64) -> bool {
    let loops = &body.face(face).loops;
    if torus.major_radius <= 0.0 || loops.len() != 2 {
        return false;
    }
    let mut latitude = [0.0; 2];
    for (k, &ring) in loops.iter().enumerate() {
        let &[fin] = body.loop_(ring).fins() else {
            return false;
        };
        let edge = body.fin(fin).edge;
        let Some((Curve::Circle(circle), _)) = body.edge_curve(edge) else {
            return false;
        };
        let delta = circle.centre - torus.centre;
        if body.edge(edge).ends.is_some()
            || circle.normal.cross(torus.axis).norm() > 1e-12
            || delta.cross(torus.axis).norm() > tolerance
            || circle.radius < torus.major_radius - tolerance
        {
            return false;
        }
        latitude[k] = delta
            .dot(torus.axis)
            .atan2(circle.radius - torus.major_radius);
    }
    // On a periodic torus the other side of the same rings is possible.
    // Require that the face contains the band through the outer tube.
    body.face_outline(face, tolerance.max(0.01 * torus.minor_radius), 0.2)
        .is_some_and(|outline| {
            outline.contains_surface_point(0.0, 0.5 * (latitude[0] + latitude[1]))
        })
}

/// The surface a signed distance `by` from `surface` along its own
/// normal. A spline surface is carried on by about `reach` past its edges
/// first, and its offset is within `tolerance` of the true one.
pub(crate) fn offset_surface(
    surface: &Surface,
    by: f64,
    face: FaceId,
    reach: f64,
    tolerance: f64,
) -> Result<Surface, OffsetError> {
    let collapsed = |_| OffsetError::FaceCollapsed(face);
    Ok(match surface {
        Surface::Plane(s) => Plane::new(s.point + s.normal * by, s.normal, s.x_axis)
            .map_err(collapsed)?
            .into(),
        Surface::Cylinder(s) => {
            let radius = s.radius + by;
            if radius <= 0.0 {
                return Err(OffsetError::FaceCollapsed(face));
            }
            Cylinder::new(s.point, s.axis, radius, s.x_axis)
                .map_err(collapsed)?
                .into()
        }
        Surface::Sphere(s) => {
            let radius = s.radius + by;
            if radius <= 0.0 {
                return Err(OffsetError::FaceCollapsed(face));
            }
            Sphere::new(s.centre, radius, s.axis, s.x_axis)
                .map_err(collapsed)?
                .into()
        }
        Surface::Torus(s) => {
            let minor = s.minor_radius + by;
            if minor <= 0.0 {
                return Err(OffsetError::FaceCollapsed(face));
            }
            Torus::new(s.centre, s.axis, s.major_radius, minor, s.x_axis)
                .map_err(collapsed)?
                .into()
        }
        Surface::Cone(s) => {
            // The normal of a cone points away from its axis and towards
            // its apex. Moving along it by a distance widens the cone by
            // that distance over the cosine of the half angle at every
            // height, which is the same cone slid along its axis.
            let half_angle = s.sin_half_angle.atan2(s.cos_half_angle);
            let radius = s.radius + by / s.cos_half_angle;
            let (point, radius) = if radius >= 0.0 {
                (s.point, radius)
            } else {
                (s.point - s.axis * (by / s.sin_half_angle), s.radius)
            };
            Cone::new(point, s.axis, radius, half_angle, s.x_axis)
                .map_err(collapsed)?
                .into()
        }
        Surface::Nurbs(s) => {
            // Carried on where that can be done and the offset of it can
            // be made, and otherwise as it is.
            let wider = carried_on(s, reach).and_then(|wider| wider.offset(by, tolerance).ok());
            match wider {
                Some(moved) => moved.into(),
                None => s.offset(by, tolerance).map_err(collapsed)?.into(),
            }
        }
        _ => {
            return Err(OffsetError::Unsupported(
                face,
                "a face on a surface of a kind that is not offset yet",
            ))
        }
    })
}

/// A spline surface carried on past each of its edges far enough to cover
/// the distance `reach` there, but no further than as far again as it
/// runs. An edge it closes on itself across, or that is a single point,
/// stays where it is.
fn carried_on(surface: &NurbsSurface, reach: f64) -> Option<NurbsSurface> {
    const PLACES: usize = 32;
    let ranges = [surface.u_domain(), surface.v_domain()];
    let (closed, periodic) = (surface.is_closed(), surface.is_periodic());
    let closed = [closed.0 || periodic.0, closed.1 || periodic.1];
    // How far in its parameter the surface must go on across an edge.
    let further = |k: usize, at: f64| {
        if closed[k] || reach <= 0.0 {
            return 0.0;
        }
        let slowest = (0..=PLACES)
            .map(|i| {
                let other = ranges[1 - k].at(i as f64 / PLACES as f64);
                if k == 0 {
                    surface.derivs(at, other).du.norm()
                } else {
                    surface.derivs(other, at).dv.norm()
                }
            })
            .fold(f64::INFINITY, f64::min);
        let length = ranges[k].length();
        if slowest * length <= 1e-6 * reach {
            0.0
        } else {
            (reach / slowest).min(length)
        }
    };
    let wider = |k: usize| {
        Interval::new(
            ranges[k].low - further(k, ranges[k].low),
            ranges[k].high + further(k, ranges[k].high),
        )
    };
    surface.extended(wider(0), wider(1)).ok()
}

/// Collect the faces at all vertices in a single edge pass. Preserve
/// edge and fin order because the vertex solver chooses its first
/// independent normals in that order. Vertex slots may have gaps.
fn incident_faces(body: &Body) -> Vec<Vec<FaceId>> {
    let slots = body.vertices().map(|v| v.index() + 1).max().unwrap_or(0);
    let mut incident = vec![Vec::new(); slots];
    for edge in body.edges() {
        let data = body.edge(edge);
        let Some(ends) = data.ends else { continue };
        for &fin in &data.fins {
            let face = body.fin_face(fin);
            for vertex in ends {
                let faces = &mut incident[vertex.index()];
                if !faces.contains(&face) {
                    faces.push(face);
                }
            }
        }
    }
    // Isolated loops have no edge uses, for example a cone apex.
    for ring in body.loops() {
        let held = body.loop_(ring);
        if let Some(vertex) = held.isolated_vertex() {
            let faces = &mut incident[vertex.index()];
            if !faces.contains(&held.face) {
                faces.push(held.face);
            }
        }
    }
    incident
}

/// The point on every one of `surfaces` that is reached from `start` by
/// the shortest steps: each step is the least move that puts the point on
/// the tangent planes of all of them. Surfaces that touch each other
/// there count once. `None` if no point near the start is on them all.
fn settle(surfaces: &[&Surface], start: Point3, tolerance: f64) -> Option<Point3> {
    let mut p = start;
    for _ in 0..60 {
        // Tangent planes in different directions, three at most.
        // What a normal has beyond the ones held is measured against
        // square directions spanning them, as they need not be square to
        // one another themselves.
        let mut rows: Vec<(Vec3, f64)> = Vec::with_capacity(3);
        let mut span: Vec<Vec3> = Vec::with_capacity(3);
        for surface in surfaces {
            let normal = surface.normal_near(p)?;
            let mut rest = normal;
            for held in &span {
                rest = rest - *held * rest.dot(*held);
            }
            if rows.len() < 3 && rest.norm() > TANGENT {
                span.push(rest / rest.norm());
                rows.push((normal, surface.signed_distance(p)));
            }
        }
        // The least step is a sum of the normals: N Nᵀ c = -f.
        let n = rows.len();
        let mut gram = [[0.0; 3]; 3];
        let mut rhs = [0.0; 3];
        for i in 0..3 {
            for j in 0..3 {
                gram[i][j] = if i < n && j < n {
                    rows[i].0.dot(rows[j].0)
                } else if i == j {
                    1.0
                } else {
                    0.0
                };
            }
            if i < n {
                rhs[i] = -rows[i].1;
            }
        }
        let c = solve3(gram, rhs)?;
        let step = (0..n).fold(Vec3::ZERO, |sum, i| sum + rows[i].0 * c[i]);
        p += step;
        if !step.norm().is_finite() {
            return None;
        }
        if step.norm() <= 1e-14 * (1.0 + p.norm()) {
            // The surfaces left out as touching must pass through too.
            let on_all = (surfaces.iter()).all(|s| s.signed_distance(p).abs() <= tolerance);
            return on_all.then_some(p);
        }
    }
    None
}

/// Solves a 3 by 3 system by Cramer's rule.
fn solve3(m: [[f64; 3]; 3], rhs: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&m);
    if !(d.abs() > 1e-30 && d.is_finite()) {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, slot) in out.iter_mut().enumerate() {
        let mut replaced = m;
        for row in 0..3 {
            replaced[row][k] = rhs[row];
        }
        *slot = det(&replaced) / d;
    }
    Some(out)
}

/// The curve of the new edge: of the kind the old one was where that
/// passes through the points found for it, and otherwise the curve in
/// which the two new surfaces meet.
fn follow(
    old: &Curve,
    surfaces: &[&Surface],
    samples: &[Point3],
    open: bool,
    tolerance: f64,
) -> Option<Curve> {
    let fits = |curve: &Curve| {
        samples
            .iter()
            .all(|&q| curve.distance_to(q) <= 10.0 * tolerance)
    };
    let basis = match old {
        Curve::Trimmed(trimmed) => trimmed.basis(),
        other => other,
    };
    let (first, middle, last) = (samples[0], samples[2], samples[4]);
    match basis {
        Curve::Line(_) => {
            let line: Curve = Line::through(first, last)?.into();
            if fits(&line) {
                return Some(line);
            }
        }
        Curve::Circle(held) => {
            // The circle through three of the points, turning the way
            // the old one did and measured from as near its start.
            let (a, b) = (middle - first, last - first);
            let normal = a.cross(b).normalized()?;
            let normal = if normal.dot(held.normal) < 0.0 {
                -normal
            } else {
                normal
            };
            // The centre is as far from all three: in their plane, on
            // the planes halfway between them.
            let rows = [a, b, normal];
            let rhs = [0.5 * a.dot(a), 0.5 * b.dot(b), 0.0];
            let matrix = rows.map(|r| [r.x, r.y, r.z]);
            let offset = solve3(matrix, rhs)?;
            let centre = first + Vec3::new(offset[0], offset[1], offset[2]);
            let x_axis = (held.x_axis - normal * held.x_axis.dot(normal))
                .normalized()
                .or_else(|| normal.any_perpendicular())?;
            let circle: Curve = Circle::new(centre, normal, x_axis, centre.distance(first))
                .ok()?
                .into();
            if fits(&circle) {
                return Some(circle);
            }
        }
        _ => {}
    }
    // Whatever the two surfaces meet in near the points.
    let [a, b] = surfaces else {
        return None;
    };
    let mut window = [Interval::new(f64::MAX, f64::MIN); 2];
    let ranges = [a.u_range(), a.v_range()];
    for &q in samples {
        let (u, v) = a.parameters_of(q);
        for (k, x) in [u, v].into_iter().enumerate() {
            window[k] = Interval::new(window[k].low.min(x), window[k].high.max(x));
        }
    }
    for k in 0..2 {
        let natural = ranges[k].interval;
        window[k] = if ranges[k].periodic {
            natural
        } else {
            let pad = 0.25 * window[k].length() + 1e-3;
            Interval::new(
                (window[k].low - pad).max(natural.low),
                (window[k].high + pad).min(natural.high),
            )
        };
    }
    match intersect_surfaces(a, b, window, tolerance) {
        Ok(SurfaceMeeting::Curves(found)) => {
            if let Some(curve) = found.into_iter().find(|curve| fits(curve)) {
                return Some(curve);
            }
        }
        Ok(SurfaceMeeting::Coincident { .. }) => return None,
        Err(_) => {}
    }
    // The points themselves, as the chart of an intersection curve from
    // one end of the edge to the other.
    if !open {
        return None;
    }
    let chart = IntersectionCurve::new((*a).clone(), (*b).clone(), samples.to_vec(), false).ok()?;
    let curve = Curve::Intersection(chart);
    fits(&curve).then_some(curve)
}
