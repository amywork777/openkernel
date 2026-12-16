//! A variable round where an oblique plane cuts a cylinder.
//! At each azimuth intersect the two offset walls to find the centre.
//! Radius is linear in distance measured on the original ellipse.
use super::{arc, stop_on, surface_of, BlendError};
use openkernel_geom::Surface;
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId};

pub(in crate::blend) fn length(speed: impl Fn(f64) -> f64, angle: f64) -> f64 {
    // Composite eight-point Gauss quadrature also handles the short
    // signed extensions needed to trim against oblique end planes.
    let half = angle / 16.;
    let mut sum = 0.;
    for i in 0..8 {
        let mid = (2 * i + 1) as f64 * half;
        for (x, w) in [
            (0.1834346424956498, 0.362683783378362),
            (0.525532409916329, 0.3137066458778873),
            (0.7966664774136267, 0.2223810344533745),
            (0.9602898564975363, 0.1012285362903763),
        ] {
            sum += w * (speed(mid - half * x) + speed(mid + half * x));
        }
    }
    sum * half
}

pub(super) fn roll(body: &Body, edge: EdgeId, radii: [f64; 2]) -> Result<Body, BlendError> {
    let bad = || BlendError::TooLarge(edge);
    let unsupported = || {
        BlendError::Unsupported(
            edge,
            "expected an elliptical plane-cylinder arc with planar stops",
        )
    };
    let ends = body
        .edge_ends(edge)
        .filter(|e| e[0] != e[1])
        .ok_or_else(unsupported)?;
    let &[fin, other] = body.edge(edge).fins.as_slice() else {
        return Err(unsupported());
    };
    let faces = [fin, other].map(|h| body.fin_face(h));
    let [Some(a), Some(b)] = ends.map(|v| stop_on(body, edge, faces, v)) else {
        return Err(unsupported());
    };
    let (plane, cylinder, k) = match faces.map(|f| surface_of(body, f)) {
        [Some(Surface::Plane(p)), Some(Surface::Cylinder(c))] => (p, c, 0),
        [Some(Surface::Cylinder(c)), Some(Surface::Plane(p))] => (p, c, 1),
        _ => return Err(unsupported()),
    };
    let span = body.edge_interval(edge).ok_or_else(unsupported)?;
    let curve = body.edge_curve(edge).ok_or_else(unsupported)?.0;
    let way = curve.derivs(span.start).d1 * (span.end - span.start).signum();
    let unit = |p: Vec3| {
        let d = p - cylinder.point;
        (d - cylinder.axis * d.dot(cylinder.axis)).normalized()
    };
    let [Some(x), Some(end)] = ends.map(|v| unit(body.position(v))) else {
        return Err(bad());
    };
    let axis = cylinder.axis * cylinder.axis.cross(x).dot(way).signum();
    let y = axis.cross(x);
    let angle = end
        .dot(y)
        .atan2(end.dot(x))
        .rem_euclid(std::f64::consts::TAU);
    let mut n = plane.normal
        * body
            .face_orientation(faces[k])
            .ok_or_else(unsupported)?
            .sign();
    let mut radial_sign = body
        .face_orientation(faces[1 - k])
        .ok_or_else(unsupported)?
        .sign();
    let mut normals = [x * radial_sign; 2];
    normals[k] = n;
    let rise = normals[1].dot(normals[0].cross(way * body.fin(fin).sense.sign()));
    if rise > 0. {
        n = -n;
        radial_sign = -radial_sign;
    }
    let nz = n.dot(axis);
    if nz.abs() < 1e-6 || angle < 1e-8 {
        return Err(bad());
    }
    let radius = cylinder.radius;
    let speed = |t: f64| {
        let (sin, cos) = t.sin_cos();
        radius * (n.dot(y * cos - x * sin) / nz).hypot(1.)
    };
    let rate = (radii[1] - radii[0]) / length(speed, angle);
    let point = |t: f64, s: f64| {
        let (sin, cos) = t.sin_cos();
        let radial = x * cos + y * sin;
        let r = radii[0] + rate * length(speed, t);
        let dr = rate * speed(t);
        let rho = radius - r * radial_sign;
        if r <= body.res_linear() || rho <= body.res_linear() {
            return None;
        }
        let base = cylinder.point + radial * rho;
        let centre = base + axis * ((n.dot(plane.point - base) - r) / nz);
        let planar = (y * cos - x * sin) * rho - radial * (dr * radial_sign);
        let velocity = planar - axis * ((n.dot(planar) + dr) / nz);
        let mut contacts = [radial * radial_sign; 2];
        contacts[k] = n;
        let normal = arc::envelope(velocity, dr, contacts, s)?;
        Some(centre + normal * r)
    };
    arc::fit(
        body,
        edge,
        ends,
        [a, b],
        arc::Sweep {
            axis,
            centre: cylinder.point,
            radius,
            angle,
        },
        point,
    )
}
