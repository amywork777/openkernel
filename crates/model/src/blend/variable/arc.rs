//! Canal surface along a circular edge. Use the actual envelope circle
//! of the moving sphere, then trim it to the two stop planes.
use super::{surface_of, BlendError, Rolled, Shape};
use openkernel_geom::{Curve, KnotVector, NurbsSurface, Plane, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{check, Body, EdgeId, Sense, VertexId};

struct End {
    plane: Plane,
    neighbours: [EdgeId; 2],
}

fn stop(body: &Body, held: &Rolled, vertex: VertexId) -> Option<End> {
    let adjacent = body.edges_at(vertex);
    if adjacent.len() != 3 {
        return None;
    }
    let side = |face| {
        adjacent
            .iter()
            .copied()
            .find(|&e| e != held.edge && body.faces_of_edge(e).contains(&face))
    };
    let neighbours = [side(held.faces[0])?, side(held.faces[1])?];
    let cap = body
        .faces_of_edge(neighbours[0])
        .into_iter()
        .find(|f| !held.faces.contains(f))?;
    let Surface::Plane(plane) = surface_of(body, cap)? else {
        return None;
    };
    if !body.faces_of_edge(neighbours[1]).contains(&cap) {
        return None;
    }
    Some(End {
        plane: *plane,
        neighbours,
    })
}

pub(super) fn roll(body: &Body, held: &Rolled, radii: [f64; 2]) -> Result<Body, BlendError> {
    let edge = held.edge;
    let bad = BlendError::TooLarge(edge);
    let unsupported = |why| BlendError::Unsupported(edge, why);
    let Shape::Arc {
        centre,
        axis,
        angle,
        ..
    } = held.shape
    else {
        unreachable!()
    };
    let ends = body.edge_ends(edge).unwrap();
    if ends[0] == ends[1] {
        return Err(unsupported("different radii at the same vertex"));
    }
    let [Some(a), Some(b)] = ends.map(|v| stop(body, held, v)) else {
        return Err(unsupported("a circular edge without two planar stops"));
    };
    let stops = [a, b];
    let axis = axis * body.edge_curve(edge).unwrap().1.sign();
    let x = body.position(ends[0]) - centre;
    let radius = x.norm();
    let x = x.normalized().ok_or(bad.clone())?;
    let y = axis.cross(x);
    let start = held.at(body, body.position(ends[0])).ok_or(bad.clone())?;
    let c = start.to_centre(1.);
    let sign = if held.convex { 1. } else { -1. };
    let rate = (radii[1] - radii[0]) / angle;
    let tol = body.res_linear();
    // Project the wall contacts onto the plane normal to the centre
    // velocity V. The unit vectors N to every envelope point satisfy
    // N.V = -dr/dθ. Interpolate around that small circle.
    let point = |theta: f64, s: f64| -> Option<Vec3> {
        let (sin, cos) = theta.sin_cos();
        let radial = x * cos + y * sin;
        let tangent = y * cos - x * sin;
        let rotate = |p: Vec3| radial * p.dot(x) + axis * p.dot(axis);
        let r = radii[0] + rate * theta;
        let rho = radius + r * c.dot(x);
        if r <= tol || rho <= tol {
            return None;
        }
        let velocity = tangent * rho + rotate(c) * rate;
        let pole = velocity * (-rate / velocity.norm_squared());
        let [na, nb] = start.normals.map(|n| rotate(n) * sign);
        let dir = (na.lerp(nb, s) - pole).normalized()?;
        let normal = pole + dir * (1. - pole.norm_squared()).sqrt();
        Some(centre + radial * radius + (rotate(c) + normal) * r)
    };
    // Each longitudinal trace meets each stop at its own angle. Start
    // at the original vertex and follow the local root, including a
    // short continuation past the vertex when the stop is oblique.
    let trim = |s: f64, i: usize| -> Option<f64> {
        let plane = stops[i].plane;
        let distance = |t| Some((point(t, s)? - plane.point).dot(plane.normal));
        let initial = angle * i as f64;
        let mut t = initial;
        for _ in 0..15 {
            let h = distance(t)?;
            let slope = (distance(t + 1e-6)? - distance(t - 1e-6)?) / 2e-6;
            if slope.abs() < 1e-7 * radius {
                return None;
            }
            if h.abs() <= tol * 0.001 {
                return Some(t);
            }
            t -= h / slope;
            if (t - initial).abs() > std::f64::consts::FRAC_PI_2 {
                return None;
            }
        }
        None
    };
    let mut cache = std::collections::BTreeMap::new();
    let mut value = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        let (lo, hi) = *cache
            .entry(v.to_bits())
            .or_insert_with(|| (trim(v, 0), trim(v, 1)));
        let (lo, hi) = (lo?, hi?);
        if hi <= lo || hi - lo >= std::f64::consts::TAU {
            return None;
        }
        Some((point(lo + (hi - lo) * u, v)?, 1.))
    };
    let knots = KnotVector::bezier(6, 0., 1.).map_err(|_| bad.clone())?;
    let patch = NurbsSurface::approximating(
        (6, knots.clone()),
        (6, knots),
        (false, false),
        (true, true),
        0.1 * tol,
        &mut value,
    )
    .map_err(|_| bad.clone())?;
    for i in 0..=32 {
        let u = i as f64 / 32.;
        for j in 0..=12 {
            let v = j as f64 / 12.;
            let at = patch.derivs(u, v);
            let along = axis.cross(at.point - centre);
            if at.du.dot(along) <= 0. || at.point.distance(value(u, v).ok_or(bad.clone())?.0) > tol
            {
                return Err(bad);
            }
        }
    }
    insert(body, held, ends, stops, patch)
}

// Keep the old edge as one rail. Split the other wall's two edges at
// the opposite rail, then cut the strip out of that wall with one MEF.
fn insert(
    body: &Body,
    held: &Rolled,
    ends: [VertexId; 2],
    stops: [End; 2],
    patch: NurbsSurface,
) -> Result<Body, BlendError> {
    let edge = held.edge;
    let bad = BlendError::TooLarge(edge);
    let mut out = body.clone();
    let iso = |u, t| {
        patch
            .iso_curve(u, t)
            .map(Curve::Nurbs)
            .map_err(|_| bad.clone())
    };
    for (i, stop) in stops.iter().enumerate() {
        let at = ends[i];
        let u = i as f64;
        for (j, &e) in stop.neighbours.iter().enumerate() {
            let p = patch.point(u, j as f64);
            let (curve, _) = body.edge_curve(e).ok_or(bad.clone())?;
            let span = body.edge_interval(e).ok_or(bad.clone())?;
            let [a, b] = body.edge_ends(e).ok_or(bad.clone())?;
            let far = body.position(if at == a { b } else { a });
            let delta = p - body.position(at);
            let d = curve.derivs(if at == a { span.start } else { span.end }).d1;
            let way = d * (span.end - span.start).signum() * if at == a { 1. } else { -1. };
            if delta.dot(way) <= 0.
                || (far - p).dot(way) <= 0.
                || curve.distance_to(p) > body.res_linear()
            {
                return Err(bad);
            }
        }
        let e = stop.neighbours[1];
        let (_, tail) = out.split_edge(e, patch.point(u, 1.));
        let (section, sense) = if body.edge_ends(e).unwrap()[0] == at {
            (e, Sense::Positive)
        } else {
            (tail.ok_or(bad.clone())?, Sense::Negative)
        };
        out.set_point_position(body.vertex(at).point, patch.point(u, 0.));
        let id = out.add_curve(iso(false, u)?, sense);
        out.set_edge_curve(section, Some(id));
    }
    let fin = body.edge(edge).fins[1];
    let ring = out.loop_(out.fin(fin).loop_id).fins();
    let i = ring.iter().position(|&f| f == fin).ok_or(bad.clone())?;
    let n = ring.len();
    let (rail, face) = out
        .make_edge_face(ring[(i + n - 2) % n], ring[(i + 1) % n])
        .map_err(|_| bad.clone())?;
    let sense = body.fin(fin).sense;
    for (e, v, way) in [(edge, 0., Sense::Positive), (rail, 1., sense)] {
        let curve = out.add_curve(iso(true, v)?, way);
        out.set_edge_curve(e, Some(curve));
    }
    out.discard_if_unused(body.edge(edge).curve.unwrap());
    let surface = out.add_surface(Surface::Nurbs(patch), Sense::Positive);
    out.set_face_surface(face, Some(surface), sense);
    if !check(&out).is_empty() {
        return Err(BlendError::Unsupported(
            edge,
            "invalid rolling arc transition",
        ));
    }
    Ok(out)
}
