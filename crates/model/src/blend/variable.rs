//! The envelope of balls of varying radius.
mod arc;
pub(super) mod chain;
pub use chain::blend_variable_chain;
mod ellipse;
pub(super) use ellipse::length as arc_length;
mod spline;
use super::{analyse, surface_of, BlendError, Rolled, Sewing, Shape};
use crate::{subtract, unite, ModelError};
use openkernel_geom::{intersect_surfaces, Cone, Curve, Plane, Surface, SurfaceMeeting};
use openkernel_math::{Interval, Vec3};
use openkernel_topo::{Body, EdgeId, Sense, VertexId};

pub(super) struct End {
    pub(super) plane: Plane,
    pub(super) neighbours: [EdgeId; 2],
}

pub(super) fn stop(body: &Body, held: &Rolled, vertex: VertexId) -> Option<End> {
    stop_on(body, held.edge, held.faces, vertex)
}

fn stop_on(
    body: &Body,
    edge: EdgeId,
    faces: [openkernel_topo::FaceId; 2],
    vertex: VertexId,
) -> Option<End> {
    let support = boundary(body, edge, faces, vertex)?;
    let Surface::Plane(plane) = support.surface else {
        return None;
    };
    Some(End {
        plane: *plane,
        neighbours: support.neighbours,
    })
}

#[derive(Clone, Copy)]
struct Boundary<'a> {
    face: openkernel_topo::FaceId,
    surface: &'a Surface,
    orientation: Sense,
    neighbours: [EdgeId; 2],
}

fn boundary(
    body: &Body,
    edge: EdgeId,
    faces: [openkernel_topo::FaceId; 2],
    vertex: VertexId,
) -> Option<Boundary<'_>> {
    let adjacent = body.edges_at(vertex);
    if adjacent.len() != 3 {
        return None;
    }
    let side = |face| {
        adjacent
            .iter()
            .copied()
            .find(|&e| e != edge && body.faces_of_edge(e).contains(&face))
    };
    let neighbours = [side(faces[0])?, side(faces[1])?];
    let cap = body
        .faces_of_edge(neighbours[0])
        .into_iter()
        .find(|f| !faces.contains(f))?;
    let surface = surface_of(body, cap)?;
    if !body.faces_of_edge(neighbours[1]).contains(&cap) {
        return None;
    }
    Some(Boundary {
        face: cap,
        surface,
        orientation: body.face_orientation(cap)?,
        neighbours,
    })
}

// The ordered stopping faces between the two walls at a manifold end.
// Each intermediate edge will meet the fitted strip in its own new vertex.
fn boundary_fan<'a>(
    body: &'a Body,
    edge: EdgeId,
    faces: [openkernel_topo::FaceId; 2],
    vertex: VertexId,
) -> Option<Vec<Boundary<'a>>> {
    if let Some(single) = boundary(body, edge, faces, vertex) {
        return Some(vec![single]);
    }
    let adjacent = body.edges_at(vertex);
    let mut previous = *adjacent
        .iter()
        .find(|&&e| e != edge && body.faces_of_edge(e).contains(&faces[0]))?;
    let mut from = faces[0];
    let mut result = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    loop {
        let pair = body.faces_of_edge(previous);
        if pair.len() != 2 {
            return None;
        }
        let cap = *pair.iter().find(|&&f| f != from)?;
        if cap == faces[1] {
            break;
        }
        if cap == faces[0] || !seen.insert(cap) {
            return None;
        }
        let next: Vec<_> = adjacent
            .iter()
            .copied()
            .filter(|&e| e != previous && body.faces_of_edge(e).contains(&cap))
            .collect();
        let [next] = next.as_slice() else {
            return None;
        };
        result.push(Boundary {
            face: cap,
            surface: surface_of(body, cap)?,
            orientation: body.face_orientation(cap)?,
            neighbours: [previous, *next],
        });
        from = cap;
        previous = *next;
    }
    (!result.is_empty() && result.len() + 2 == adjacent.len()).then_some(result)
}

pub(super) fn fitted_edge(
    body: &Body,
    edge: EdgeId,
    radii: [f64; 2],
) -> Option<Result<Body, BlendError>> {
    if radii[0] != radii[1] && free_form_ring(body, edge) {
        return Some(spline::roll(body, edge, body.edge_curve(edge)?.0, radii));
    }
    let [a, b] = body.edge_ends(edge)?;
    body.edge(edge).curve?;
    let (curve, _) = body.edge_curve(edge)?;
    let &[left, right] = body.edge(edge).fins.as_slice() else {
        return None;
    };
    // A single vertex may mark a closed curve without stopping the
    // roll. Euler removal fails if any other edge needs that vertex.
    if a == b && spline::is_spline(curve) {
        let mut ring = body.clone();
        ring.join_edges(a).ok()?;
        return Some(blend_variable(&ring, edge, radii));
    }
    let faces = [left, right].map(|h| body.fin_face(h));
    let curved = |v| {
        boundary_fan(body, edge, faces, v)
            .is_some_and(|stops| stops.len() > 1 || !matches!(stops[0].surface, Surface::Plane(_)))
    };
    let free_wall = faces.iter().any(|&f| {
        matches!(
            surface_of(body, f),
            Some(Surface::Sphere(_) | Surface::Cone(_) | Surface::Torus(_) | Surface::Nurbs(_))
        )
    });
    let fits = a != b
        && (spline::is_spline(curve)
            || curved(a)
            || curved(b)
            || free_wall && analyse(body, edge).is_err());
    if !fits {
        return None;
    }
    let error = match spline::roll(body, edge, curve, radii) {
        Ok(result) => return Some(Ok(result)),
        Err(error) => error,
    };
    // A wall that carries one of the edge's own on smoothly need not stop
    // the ball, which can roll on along it: such a blend ends square at the
    // vertex, as it does where that wall is flat.
    let smooth = |v| {
        let p = body.position(v);
        boundary_fan(body, edge, faces, v).is_some_and(|stops| {
            stops.iter().any(|stop| {
                let there = stop.surface.normal_near(p);
                (faces.iter()).any(|&f| {
                    let own = surface_of(body, f).and_then(|s| s.normal_near(p));
                    own.zip(there)
                        .is_some_and(|(m, n)| m.cross(n).norm() <= 1e-9)
                })
            })
        })
    };
    if !matches!(error, BlendError::TooLarge(_)) {
        return Some(Err(error));
    }
    // It may stop on the surface of a round wall instead.
    let held = analyse(body, edge).ok();
    let straight = (held.iter()).find(|h| matches!(h.shape, Shape::Straight { .. }));
    let stops = |v| straight.is_some_and(|h| super::ends_on_wall(body, h, v, radii[0]));
    let ends = [a, b].map(|v| smooth(v) || stops(v));
    let square = ends[0] && (ends[1] || !curved(b)) || ends[1] && !curved(a);
    if radii[0] == radii[1] && held.is_some() && square {
        return None;
    }
    // It is not known to be the radius that is at fault.
    Some(Err(BlendError::Unsupported(
        edge,
        "an edge that runs on smoothly at one end and stops at a curved wall",
    )))
}

pub(super) fn free_form_ring(body: &Body, edge: EdgeId) -> bool {
    crate::rolled::is_ring(body, edge)
        && body.faces_of_edge(edge).iter().any(|&f| {
            matches!(
                surface_of(body, f),
                Some(Surface::Nurbs(_) | Surface::Sphere(_) | Surface::Torus(_))
            )
        })
}

/// Rounds part of a circular edge between its two stops with a radius
/// that changes evenly with the angle round the edge's axis, from
/// `radii[0]` at the edge's first end to `radii[1]` at its second. The
/// sections in the planes through the axis are arcs of circles that
/// touch both faces, where [`blend_variable`] has the faces touched by
/// balls. The surface is fitted, as there.
pub(crate) fn round_through_axis(
    body: &Body,
    held: &Rolled,
    radii: [f64; 2],
) -> Result<Body, BlendError> {
    arc::roll(body, held, radii, true)
}

/// Blend an edge with rolling-ball radii at its two stored ends.
/// On open edges radius varies linearly with distance. On a closed
/// spline ring the two values apply at the curve seam and half a lap away.
/// A cosine of arc length joins them with zero slope at both stations.
/// Circular arcs between coaxial planes, cylinders and cones have a
/// fitted surface trimmed to the two end planes. Elliptical arcs on a
/// cylinder cut by an oblique plane use the ellipse arc length. Straight edges must
/// lie between planes. Oblique stops must cut bounded cone sections.
/// Regular open spline rails use the intersection of the two offset
/// supports in the plane normal to the rail. Curved stops on an
/// otherwise regular edge use the same fit. The two stops must cut
/// the strip at trivalent ends. The cut may approach tangency at
/// a wall contact or at an isolated interior point where the trace
/// still passes from the inside to the outside of the stop. Other
/// equal-radius requests use the constant-radius operation.
pub fn blend_variable(body: &Body, edge: EdgeId, radii: [f64; 2]) -> Result<Body, BlendError> {
    if !radii.iter().all(|r| r.is_finite() && *r > 0.) {
        return Err(BlendError::BadRadius);
    }
    if !body.contains(edge) {
        return Err(BlendError::NotAnEdge(edge));
    }
    if let Some(result) = fitted_edge(body, edge, radii) {
        return result;
    }
    if matches!(body.edge_curve(edge), Some((Curve::Ellipse(_), _)))
        && body.edge(edge).curve.is_some()
    {
        return ellipse::roll(body, edge, radii);
    }
    if radii[0] == radii[1] {
        return super::blend_edges(body, &[edge], radii[0]);
    }
    if crate::rolled::is_ring(body, edge) {
        if let Some((curve, _)) = body.edge_curve(edge) {
            if spline::is_spline(curve) {
                return spline::roll(body, edge, curve, radii);
            }
        }
    }
    let held = analyse(body, edge)?;
    let unsupported = |what| BlendError::Unsupported(edge, what);
    if matches!(held.shape, Shape::Arc { .. }) {
        return arc::roll(body, &held, radii, false);
    }
    let Shape::Straight { ends } = held.shape else {
        return Err(unsupported("different end radii on a closed ring"));
    };
    if held.has_round_wall() {
        return Err(unsupported("variable radius beside a curved wall"));
    }
    let [start, end] = ends.map(|v| body.position(v));
    let length = start.distance(end);
    let along = (end - start)
        .normalized()
        .ok_or(BlendError::TooLarge(edge))?;
    let rate = (radii[1] - radii[0]) / length;
    let [Some(a), Some(b)] = ends.map(|v| stop(body, &held, v)) else {
        return Err(unsupported("a straight edge without two planar stops"));
    };
    let stops = [a, b];
    let sign = if held.convex { 1. } else { -1. };
    let c = held.to_centre(1.);
    let mut points = Vec::with_capacity(6);
    for (i, stop) in stops.iter().enumerate() {
        let p = body.position(ends[i]);
        points.push(p);
        for (j, &neighbour) in stop.neighbours.iter().enumerate() {
            let n = stop.plane.normal;
            // On this wall the line of contact is
            // p + s*along + (radius + s*rate)*(c + normal).
            let offset = c + held.normals[j] * sign;
            let slope = n.dot(along + offset * rate);
            if slope * n.dot(along) <= super::FLAT {
                return Err(BlendError::TooLarge(edge));
            }
            let shift = -radii[i] * n.dot(offset) / slope;
            let r = radii[i] + rate * shift;
            let delta = along * shift + offset * r;
            let [a, b] = body
                .edge_ends(neighbour)
                .ok_or(unsupported("a closed edge at a stop"))?;
            let span = body.position(if a == ends[i] { b } else { a }) - p;
            if r <= body.res_linear()
                || delta.dot(span) <= 0.
                || span.norm() <= delta.norm() + body.res_linear()
            {
                return Err(BlendError::TooLarge(edge));
            }
            points.push(p + delta);
        }
    }
    for i in 1..=2 {
        if (points[i + 3] - points[i]).dot(along) <= body.res_linear() {
            return Err(BlendError::TooLarge(edge));
        }
    }
    let tool = tool(&held, along, radii[0], rate, points, stops)?;
    Ok(if held.convex {
        subtract(body, &tool)?
    } else {
        unite(body, &tool)?
    })
}

fn tool(
    held: &Rolled,
    along: Vec3,
    radius: f64,
    rate: f64,
    points: Vec<Vec3>,
    stops: [End; 2],
) -> Result<Body, ModelError> {
    let start = points[0];
    let bad = ModelError::BadProfile("degenerate variable blend");
    let sign = if held.convex { 1. } else { -1. };
    let c = held.to_centre(1.);
    let bisector = c.normalized().ok_or(bad)?;
    let normals = held.normals.map(|n| n * sign);
    // The centres travel on a line at speed |along + rate*c|. The
    // ratio of radius change to that speed is the sine of the cone angle.
    let velocity = along + c * rate;
    let axis = velocity.normalized().ok_or(bad)? * rate.signum();
    let angle = (rate.abs() / velocity.norm()).asin();
    let x = (bisector - axis * axis.dot(bisector))
        .normalized()
        .ok_or(bad)?;
    let cone = Cone::new(start + c * radius, axis, radius / angle.cos(), angle, x)?;
    let mut sew = Sewing::new(points);
    for (i, stop) in stops.iter().enumerate() {
        let j = 3 * i;
        let [a, b] = [j + 1, j + 2];
        let cap = stop.plane;
        let n = cap.normal;
        if n.dot(axis).abs() <= cone.sin_half_angle + super::FLAT {
            return Err(ModelError::BadProfile("unbounded section at a blend stop"));
        }
        // Bounded plane/cone sections have an exact closed form. The
        // short arc between the tangencies is the part facing the edge.
        let SurfaceMeeting::Curves(mut curves) = intersect_surfaces(
            &Surface::Plane(cap),
            &Surface::Cone(cone),
            [Interval::new(-1., 1.); 2],
            1e-12,
        )
        .map_err(|_| bad)?
        else {
            return Err(bad);
        };
        let section = curves.pop().ok_or(bad)?;
        if !matches!(section, Curve::Circle(_) | Curve::Ellipse(_)) {
            return Err(bad);
        }
        let delta = section.parameter_of(sew.points[b]) - section.parameter_of(sew.points[a]);
        let sense = if delta.sin() > 0. {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let curve = sew.solid.body.add_curve(section, sense);
        let id = sew
            .solid
            .body
            .add_edge(Some([sew.vertices[a], sew.vertices[b]]), Some(curve));
        sew.edges.insert((a, b, 0), (id, a));
        let outward = n * n.dot(along).signum();
        sew.face(
            cap.into(),
            if i == 0 { -outward } else { outward },
            &[(j, None), (a, None), (b, None)],
        )?;
    }
    for (i, n) in normals.into_iter().enumerate() {
        let j = i + 1;
        sew.face(
            Plane::new(start, n, along)?.into(),
            n,
            &[(0, None), (3, None), (j + 3, None), (j, None)],
        )?;
    }
    sew.face(
        cone.into(),
        bisector,
        &[(1, None), (2, None), (5, None), (4, None)],
    )?;
    sew.solid.finish(&sew.points)
}
