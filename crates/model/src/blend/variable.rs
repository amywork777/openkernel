//! The envelope of balls of linearly changing radius.
mod arc;
use super::{analyse, surface_of, BlendError, Rolled, Sewing, Shape};
use crate::{subtract, unite, ModelError};
use openkernel_geom::{Cone, Ellipse, Plane, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId, Sense};

/// Blend an edge with rolling-ball radii at its two stored ends.
/// Radius varies linearly with distance along the original edge.
/// Circular arcs between coaxial planes, cylinders and cones have a
/// fitted surface trimmed to the two end planes. Straight edges must
/// lie between planes with square ends.
/// Equal radii use the constant-radius operation.
pub fn blend_variable(body: &Body, edge: EdgeId, radii: [f64; 2]) -> Result<Body, BlendError> {
    if !radii.iter().all(|r| r.is_finite() && *r > 0.) {
        return Err(BlendError::BadRadius);
    }
    if radii[0] == radii[1] {
        return super::blend_edges(body, &[edge], radii[0]);
    }
    if !body.contains(edge) {
        return Err(BlendError::NotAnEdge(edge));
    }
    let held = analyse(body, edge)?;
    let unsupported = |what| BlendError::Unsupported(edge, what);
    if matches!(held.shape, Shape::Arc { .. }) {
        return arc::roll(body, &held, radii);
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
    if rate.abs() >= 1. {
        return Err(unsupported("unbounded end sections of a variable blend"));
    }
    for (vertex, radius) in ends.into_iter().zip(radii) {
        let adjacent = body.edges_at(vertex);
        if adjacent.len() != 3 {
            return Err(unsupported("variable blend at a non-trivalent vertex"));
        }
        for e in adjacent.into_iter().filter(|e| *e != edge) {
            for face in body.faces_of_edge(e) {
                if !held.faces.contains(&face)
                    && !matches!(surface_of(body,face),Some(Surface::Plane(p)) if p.normal.cross(along).norm()<=super::FLAT)
                {
                    return Err(unsupported("variable blend at a non-square end"));
                }
            }
            let [a, b] = body
                .edge_ends(e)
                .ok_or(unsupported("variable blend at a closed edge"))?;
            let far = if a == vertex { b } else { a };
            if body.position(vertex).distance(body.position(far))
                <= held.reach(radius) + body.res_linear()
            {
                return Err(BlendError::TooLarge(edge));
            }
        }
    }
    let tool = tool(&held, start, along, length, radii, rate)?;
    Ok(if held.convex {
        subtract(body, &tool)?
    } else {
        unite(body, &tool)?
    })
}

fn tool(
    held: &Rolled,
    start: Vec3,
    along: Vec3,
    length: f64,
    radii: [f64; 2],
    rate: f64,
) -> Result<Body, ModelError> {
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
    let cone = Cone::new(start + c * radii[0], axis, radii[0] / angle.cos(), angle, x)?;
    let mut points = Vec::new();
    for (p, r) in [start, start + along * length].into_iter().zip(radii) {
        points.push(p);
        points.extend(normals.map(|n| p + (c + n) * r));
    }
    let mut sew = Sewing::new(points);
    // In a section normal to the edge, eliminate the station from the
    // sphere equation and its derivative. In bisector coordinates (u,v)
    // the ellipse is (1-k²)u² - 2r|c|u + r²(|c|²-1) + h v² = 0.
    let k2 = rate * rate;
    let h = 1. + k2 * (c.norm_squared() - 1.);
    for (i, r) in radii.into_iter().enumerate() {
        let j = 3 * i;
        let p = sew.points[j];
        let centre = p + c * (r / (1. - k2));
        let [a, b] = [j + 1, j + 2];
        let normal = (sew.points[a] - centre)
            .cross(sew.points[b] - centre)
            .normalized()
            .ok_or(bad)?;
        let ellipse = Ellipse::new(
            centre,
            normal,
            bisector,
            r * h.sqrt() / (1. - k2),
            r / (1. - k2).sqrt(),
        )?;
        let curve = sew.solid.body.add_curve(ellipse, Sense::Positive);
        let id = sew
            .solid
            .body
            .add_edge(Some([sew.vertices[a], sew.vertices[b]]), Some(curve));
        sew.edges.insert((a, b), (id, a));
        let cap = Plane::new(p, along, bisector)?;
        sew.face(
            cap.into(),
            if i == 0 { -along } else { along },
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
