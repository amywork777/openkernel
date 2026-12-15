//! A mixed corner cut by an oblique end plane. Roll along the ellipse
//! left by the first round, then continue on the two straight sides.
use super::super::{descendants, variable, Rolled};
use super::{analyse, arriving, fins, replace, surface_of, BlendError, FLAT};
use openkernel_geom::{
    intersect_surfaces, Curve, Cylinder, KnotVector, Line, NurbsSurface, Plane, Surface,
    SurfaceMeeting,
};
use openkernel_math::{Interval, Vec3};
use openkernel_topo::{check, Body, EdgeId, FaceId, Sense, VertexId};

pub(super) fn roll(
    body: &Body,
    vertex: VertexId,
    rounds: [(EdgeId, f64); 3],
    primary: usize,
    axes: [Vec3; 3],
    ends: [Vec3; 3],
) -> Result<Body, BlendError> {
    let (edge, first) = rounds[primary];
    let held = analyse(body, edge)?;
    let base = round_primary(body, &held, first).ok_or(BlendError::TooLarge(edge))?;
    let axis = axes[primary];
    let origin = body.position(vertex);
    let centre = origin + held.to_centre(first);
    let tol = body.res_linear();
    let [a, b] = [(primary + 1) % 3, (primary + 2) % 3];
    let bad = || BlendError::Unsupported(edge, "interrupted oblique transition");
    let mut n = axes[a].cross(axes[b]).normalized().ok_or_else(bad)?;
    n = n * n.dot(axis).signum();
    if n.dot(axis) < FLAT {
        return Err(bad());
    }
    let mut sides = vec![];
    let mut radial = [Vec3::ZERO; 2];
    let mut radii = [0.; 2];
    for (k, i) in [a, b].into_iter().enumerate() {
        let (e, r) = rounds[i];
        let &[rail] = descendants(body, e, &base).as_slice() else {
            return Err(bad());
        };
        let [mut near, mut far] = base.edge_ends(rail).ok_or_else(bad)?;
        if base.position(near).distance(ends[i]) < tol {
            std::mem::swap(&mut near, &mut far);
        }
        if base.position(far).distance(ends[i]) > tol {
            return Err(bad());
        }
        let side = analyse(&base, rail)?;
        let j = side.faces.iter().position(|&f| {
            matches!(surface_of(&base, f), Some(Surface::Plane(p)) if n.cross(p.normal).norm() < FLAT)
        }).ok_or_else(bad)?;
        let wall = side.faces[1 - j];
        let stop = variable::stop(&base, &side, far).ok_or_else(bad)?;
        let generator = base
            .edges_at(near)
            .into_iter()
            .find(|&e| e != rail && base.faces_of_edge(e).contains(&wall))
            .ok_or_else(bad)?;
        let d = base.position(near) - centre;
        radial[k] = (d - axis * d.dot(axis)).normalized().ok_or_else(bad)?;
        radii[k] = r;
        sides.push((
            rail,
            near,
            far,
            wall,
            generator,
            stop.neighbours[1 - j],
            stop.plane,
            axes[i],
        ));
    }
    // The ball centre is on the coaxial cylinder of radius first+r
    // and on the plane translated inward by r. The two contact
    // directions are -n and -radial. A stationary radius at either end
    // makes the derivative there tangent to the adjoining cylinder.
    let ball = |u: f64| {
        let r = radii[0] + (radii[1] - radii[0]) * u * u * (3. - 2. * u);
        let d = radial[0].lerp(radial[1], u).normalized()?;
        let p = centre + d * (first + r);
        Some((p + axis * ((r - n.dot(p - origin)) / n.dot(axis)), d, r))
    };
    let sample = |u, v| {
        let (c, d, r) = ball(u)?;
        Some(c - n.lerp(d, v).normalized()? * r)
    };
    let knots = KnotVector::bezier(6, 0., 1.).map_err(|_| bad())?;
    let patch = NurbsSurface::approximating(
        (6, knots.clone()),
        (6, knots),
        (false, false),
        (true, true),
        0.05 * tol,
        &mut |u, v| Some((sample(u, v)?, 1.)),
    )
    .map_err(|_| bad())?;
    let sign = if held.convex { 1. } else { -1. };
    let sense = |s: f64| {
        if s > 0. {
            Sense::Positive
        } else {
            Sense::Negative
        }
    };
    let orientation = sense(patch.normal(0., 0.).ok_or_else(bad)?.dot(n) * sign);
    for i in 0..=24 {
        let u = i as f64 / 24.;
        let (c, _, _) = ball(u).ok_or_else(bad)?;
        for j in 0..=12 {
            let v = j as f64 / 12.;
            let p = sample(u, v).ok_or_else(bad)?;
            if patch.point(u, v).distance(p) > tol
                || patch.normal(u, v).ok_or_else(bad)?.dot(c - p) * orientation.sign() * sign <= 0.
            {
                return Err(bad());
            }
        }
    }
    let mut out = base.clone();
    let mut q = [vertex; 2];
    let mut cap = None;
    for (k, (rail, near, far, wall, generator, end, plane, along)) in
        sides.iter().copied().enumerate()
    {
        let u = k as f64;
        let (c, _, r) = ball(u).ok_or_else(bad)?;
        let cyl = Cylinder::new(c, along, r, n).map_err(|_| bad())?;
        let [p, t] = [patch.point(u, 0.), patch.point(u, 1.)];
        let opposite = |v: VertexId, e: EdgeId| base.edge_ends(e)?.into_iter().find(|&w| w != v);
        let on_edge = |v, e, x: Vec3| {
            let y = base.position(v);
            let z = base.position(opposite(v, e)?);
            let dir = (z - y).normalized()?;
            ((x - y).dot(dir) > tol && (z - x).dot(dir) > tol && (x - y).cross(dir).norm() < tol)
                .then_some(())
        };
        let m = plane.normal;
        if m.dot(along).abs() < FLAT {
            return Err(bad());
        }
        let project = |x: Vec3| x + along * (m.dot(plane.point - x) / m.dot(along));
        let (h, w) = (project(p), project(t));
        on_edge(near, generator, t).ok_or_else(bad)?;
        on_edge(far, end, w).ok_or_else(bad)?;
        let other = base
            .edges_at(far)
            .into_iter()
            .find(|&e| e != rail && e != end)
            .ok_or_else(bad)?;
        on_edge(far, other, h).ok_or_else(bad)?;
        for j in 0..=16 {
            let x = patch.point(u, j as f64 / 16.);
            if (project(x) - x).dot(along) <= tol || ((x - c).norm() - r).abs() > tol {
                return Err(bad());
            }
        }
        let f = base
            .faces_of_edge(generator)
            .into_iter()
            .find(|&f| f != wall)
            .ok_or_else(bad)?;
        if cap.replace(f).is_some_and(|old| old != f) {
            return Err(bad());
        }
        q[k] = out.split_edge(generator, t).0;
        let z = out.split_edge(end, w).0;
        out.set_point_position(base.vertex(near).point, p);
        out.set_point_position(base.vertex(far).point, h);
        let (line, face) = strip(&mut out, wall, q[k], z, near).ok_or_else(bad)?;
        for e in [line, rail] {
            let [x, y] = out.edge_ends(e).ok_or_else(bad)?.map(|v| out.position(v));
            replace(
                &mut out,
                e,
                Curve::Line(Line::new(x, along).map_err(|_| bad())?),
                sense((y - x).dot(along)),
            );
        }
        section(&mut out, face, far, z, plane, cyl).ok_or_else(bad)?;
        let id = out.add_surface(Surface::Cylinder(cyl), Sense::Positive);
        out.set_face_surface(face, Some(id), sense(-sign));
    }
    let (p, r) = (sides[0].1, sides[1].1);
    let (_, face) = strip(&mut out, cap.ok_or_else(bad)?, q[0], q[1], p).ok_or_else(bad)?;
    for (x, y, along, t) in [
        (p, r, true, 0.),
        (q[0], q[1], true, 1.),
        (p, q[0], false, 0.),
        (r, q[1], false, 1.),
    ] {
        let e = between(&out, face, x, y).ok_or_else(bad)?;
        let way = if out.edge_ends(e) == Some([x, y]) {
            Sense::Positive
        } else {
            Sense::Negative
        };
        replace(
            &mut out,
            e,
            Curve::Nurbs(patch.iso_curve(along, t).map_err(|_| bad())?),
            way,
        );
    }
    let id = out.add_surface(Surface::Nurbs(patch), Sense::Positive);
    out.set_face_surface(face, Some(id), orientation);
    if !check(&out).is_empty() {
        return Err(bad());
    }
    Ok(out)
}

fn between(body: &Body, f: FaceId, x: VertexId, y: VertexId) -> Option<EdgeId> {
    fins(body, f)?.iter().map(|&h| body.fin(h).edge).find(|&e| {
        body.edge_ends(e)
            .is_some_and(|v| v.contains(&x) && v.contains(&y))
    })
}

// Separate the four-sided strip containing the indicated old vertex.
fn strip(
    body: &mut Body,
    f: FaceId,
    a: VertexId,
    b: VertexId,
    near: VertexId,
) -> Option<(EdgeId, FaceId)> {
    let x = arriving(body, f, a)?;
    let y = arriving(body, f, b)?;
    let pair = if between(body, f, a, near).is_some_and(|e| body.fin(x).edge == e) {
        (y, x)
    } else {
        (x, y)
    };
    let (e, new) = body.make_edge_face(pair.0, pair.1).ok()?;
    (fins(body, new)?.len() == 4 && arriving(body, new, near).is_some()).then_some((e, new))
}

fn section(
    out: &mut Body,
    face: FaceId,
    a: VertexId,
    b: VertexId,
    plane: Plane,
    cyl: Cylinder,
) -> Option<()> {
    let SurfaceMeeting::Curves(mut arcs) = intersect_surfaces(
        &Surface::Plane(plane),
        &Surface::Cylinder(cyl),
        [Interval::new(-1., 1.); 2],
        1e-12,
    )
    .ok()?
    else {
        return None;
    };
    let arc = arcs.pop()?;
    let e = between(out, face, a, b)?;
    let [x, y] = out.edge_ends(e)?.map(|v| arc.parameter_of(out.position(v)));
    replace(
        out,
        e,
        arc,
        if (y - x).sin() > 0. {
            Sense::Positive
        } else {
            Sense::Negative
        },
    );
    Some(())
}

// Trim the generators to the two actual stop planes. An extended
// Boolean tool can run out through an oblique end of a concave edge.
fn round_primary(body: &Body, held: &Rolled, r: f64) -> Option<Body> {
    let mut out = body.clone();
    let ends = body.edge_ends(held.edge)?;
    let axis = (body.position(ends[1]) - body.position(ends[0])).normalized()?;
    let sign = if held.convex { 1. } else { -1. };
    let c = body.position(ends[0]) + held.to_centre(r);
    let cyl = Cylinder::new(c, axis, r, held.normals[0]).ok()?;
    let mut q = ends;
    let [Some(a), Some(b)] = ends.map(|v| variable::stop(body, held, v)) else {
        return None;
    };
    let stops = [a, b];
    for (i, v) in ends.into_iter().enumerate() {
        let plane = stops[i].plane;
        let n = plane.normal;
        if n.dot(axis).abs() < FLAT {
            return None;
        }
        for k in 0..2 {
            let e = stops[i].neighbours[k];
            let far = body.edge_ends(e)?.into_iter().find(|&x| x != v)?;
            let p = c + held.normals[k] * (r * sign);
            let x = p + axis * (n.dot(plane.point - p) / n.dot(axis));
            let d = (body.position(far) - body.position(v)).normalized()?;
            if (x - body.position(v)).dot(d) <= body.res_linear()
                || (body.position(far) - x).dot(d) <= body.res_linear()
                || !matches!(body.edge_curve(e)?, (Curve::Line(_), _))
            {
                return None;
            }
            if k == 0 {
                out.set_point_position(body.vertex(v).point, x);
            } else {
                q[i] = out.split_edge(e, x).0;
            }
        }
    }
    let (rail, face) = strip(&mut out, held.faces[1], q[0], q[1], ends[0])?;
    for (e, pair) in [(held.edge, ends), (rail, q)] {
        if (out.position(pair[1]) - out.position(pair[0])).dot(axis) <= body.res_linear() {
            return None;
        }
        let way = if out.edge_ends(e)? == pair {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let start = out.position(pair[0]);
        replace(&mut out, e, Curve::Line(Line::new(start, axis).ok()?), way);
    }
    for i in 0..2 {
        section(&mut out, face, ends[i], q[i], stops[i].plane, cyl)?;
    }
    let id = out.add_surface(Surface::Cylinder(cyl), Sense::Positive);
    out.set_face_surface(
        face,
        Some(id),
        if held.convex {
            Sense::Positive
        } else {
            Sense::Negative
        },
    );
    Some(out)
}
