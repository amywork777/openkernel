//! Convex planar miters rebuilt from halfspaces, allowing redundant faces to vanish.
use super::{bad, finish, Body, BodyKind, ModelError, Sense, Surface};
use openkernel_geom::{Line, Plane};
use openkernel_math::Vec3;
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Halfspace {
    point: Vec3,
    normal: Vec3,
    moving: bool,
}

pub(super) fn thicken(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if sheet.edges().any(|e| sheet.edge(e).tolerance.is_some()) {
        return Err(ModelError::Unsupported("topology-changing tolerant miters"));
    }
    let eps = sheet.res_linear();
    let mut planes = Vec::new();
    for f in sheet.faces() {
        let Some(Surface::Plane(p)) = sheet
            .face(f)
            .surface
            .and_then(|s| sheet.surface(s).def.as_basic())
        else {
            return Err(ModelError::Unsupported(
                "topology-changing miter needs planar faces",
            ));
        };
        if sheet.face(f).loops.len() != 1 {
            return Err(bad("convex miter faces need one loop"));
        }
        let n = p.normal * sheet.face_orientation(f).unwrap().sign();
        planes.push(Halfspace {
            point: p.point,
            normal: n,
            moving: true,
        });
        let lp = sheet.face(f).loops[0];
        let fins = sheet.loop_(lp).fins();
        let mut corners = Vec::new();
        for &fin in fins {
            let edge = sheet.fin(fin).edge;
            if !super::straight_edge(sheet, edge) {
                return Err(ModelError::Unsupported(
                    "planar miter needs straight boundaries",
                ));
            }
            corners.push(sheet.position(sheet.fin_start_vertex(fin).ok_or(bad("missing corner"))?));
        }
        for (i, &fin) in fins.iter().enumerate() {
            let a = corners[i];
            let b = corners[(i + 1) % corners.len()];
            let outward = (b - a)
                .cross(n)
                .normalized()
                .ok_or(bad("collapsed polygon edge"))?;
            if corners.iter().any(|q| (*q - a).dot(outward) > eps) {
                return Err(bad("miter patch is not convex"));
            }
            if sheet.edge(sheet.fin(fin).edge).fins.len() == 1 {
                planes.push(Halfspace {
                    point: a,
                    normal: outward,
                    moving: false,
                });
            }
        }
    }
    let mut unique: Vec<Halfspace> = Vec::new();
    for p in planes {
        if !unique.iter().any(|q| {
            p.moving == q.moving
                && p.normal.distance(q.normal) < 1e-12
                && (p.point - q.point).dot(p.normal).abs() <= eps
        }) {
            unique.push(p);
        }
    }
    if unique.len() > 128 {
        return Err(ModelError::Unsupported("convex miter halfspace budget"));
    }
    let vertices: Vec<_> = sheet.vertices().map(|v| sheet.position(v)).collect();
    if vertices.is_empty()
        || vertices
            .iter()
            .any(|v| unique.iter().any(|p| (*v - p.point).dot(p.normal) > eps))
    {
        return Err(bad("sheet is not a convex halfspace boundary"));
    }
    let origin = vertices.iter().copied().fold(Vec3::ZERO, |a, b| a + b) / vertices.len() as f64;
    let base = cell(&unique, origin, sheet)?.ok_or(bad("empty source cell"))?;
    // Every reconstructed moving face must be contained in the supplied face,
    // not an enlargement across an unrepresented boundary or opening.
    for f in base.faces() {
        let Surface::Plane(p) = base
            .surface(base.face(f).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            unreachable!()
        };
        if unique.iter().any(|q| {
            q.moving
                && p.normal.distance(q.normal) < 1e-12
                && (p.point - q.point).dot(p.normal).abs() <= eps
        }) {
            for lp in &base.face(f).loops {
                for &fin in base.loop_(*lp).fins() {
                    let q = base.position(base.fin_start_vertex(fin).unwrap());
                    if !vertices.iter().any(|v| v.distance(q) <= eps * 4.) {
                        return Err(bad("halfspace completion enlarges sheet trims"));
                    }
                }
            }
        }
    }
    for p in &mut unique {
        if p.moving {
            p.point += p.normal * distance;
        }
    }
    let shifted = cell(&unique, origin, sheet)?;
    match (distance > 0., shifted) {
        (true, Some(outer)) => {
            crate::subtract(&outer, &base).map_err(|_| bad("miter halfspace difference failed"))
        }
        (false, Some(inner)) => {
            crate::subtract(&base, &inner).map_err(|_| bad("miter halfspace difference failed"))
        }
        (false, None) => Ok(base),
        (true, None) => Err(bad("outward miter cell collapsed")),
    }
}

fn cell(planes: &[Halfspace], origin: Vec3, source: &Body) -> Result<Option<Body>, ModelError> {
    let eps = source.res_linear();
    let mut points: Vec<Vec3> = Vec::new();
    for i in 0..planes.len() {
        for j in i + 1..planes.len() {
            for k in j + 1..planes.len() {
                let [a, b, c] = [planes[i], planes[j], planes[k]];
                let det = a.normal.dot(b.normal.cross(c.normal));
                if det.abs() < 1e-12 {
                    continue;
                }
                let rhs = [
                    (a.point - origin).dot(a.normal),
                    (b.point - origin).dot(b.normal),
                    (c.point - origin).dot(c.normal),
                ];
                let p = origin
                    + (b.normal.cross(c.normal) * rhs[0]
                        + c.normal.cross(a.normal) * rhs[1]
                        + a.normal.cross(b.normal) * rhs[2])
                        / det;
                if planes.iter().all(|q| (p - q.point).dot(q.normal) <= eps)
                    && !points.iter().any(|q| q.distance(p) <= eps)
                {
                    points.push(p);
                }
            }
        }
    }
    if points.len() < 4 {
        return Ok(None);
    }
    let mut body = Body::new(BodyKind::Solid);
    body.set_resolution(source.res_size(), eps)
        .map_err(|_| bad("invalid cell resolution"))?;
    let front = body.add_shell(body.exterior());
    let region = body.add_region(true);
    let back = body.add_shell(region);
    let verts: Vec<_> = points
        .iter()
        .map(|&p| {
            let p = body.add_point(p);
            body.add_vertex(p)
        })
        .collect();
    let mut edges = HashMap::new();
    let mut used_planes: Vec<Halfspace> = Vec::new();
    for p in planes {
        if used_planes.iter().any(|q| {
            p.normal.distance(q.normal) < 1e-12 && (p.point - q.point).dot(p.normal).abs() <= eps
        }) {
            continue;
        }
        let mut indices: Vec<_> = (0..points.len())
            .filter(|&i| (points[i] - p.point).dot(p.normal).abs() <= eps * 2.)
            .collect();
        if indices.len() < 3 {
            continue;
        }
        let centre = indices
            .iter()
            .map(|&i| points[i])
            .fold(Vec3::ZERO, |a, b| a + b)
            / indices.len() as f64;
        let x = p.normal.any_perpendicular().unwrap();
        let y = p.normal.cross(x);
        indices.sort_by(|&a, &b| {
            let a = points[a] - centre;
            let b = points[b] - centre;
            a.dot(y)
                .atan2(a.dot(x))
                .total_cmp(&b.dot(y).atan2(b.dot(x)))
        });
        let area: Vec3 = (0..indices.len())
            .map(|i| {
                (points[indices[i]] - centre)
                    .cross(points[indices[(i + 1) % indices.len()]] - centre)
            })
            .fold(Vec3::ZERO, |a, b| a + b);
        if area.norm() <= eps * eps {
            continue;
        }
        used_planes.push(*p);
        let sid = body.add_surface(Plane::new(p.point, p.normal, x)?, Sense::Positive);
        let face = body.add_face(Some(sid), Sense::Positive, front, back);
        let mut uses = Vec::new();
        for i in 0..indices.len() {
            let (a, b) = (indices[i], indices[(i + 1) % indices.len()]);
            let key = (a.min(b), a.max(b));
            let edge = *edges.entry(key).or_insert_with(|| {
                let c = body.add_curve(
                    Line::through(points[key.0], points[key.1]).unwrap(),
                    Sense::Positive,
                );
                body.add_edge(Some([verts[key.0], verts[key.1]]), Some(c))
            });
            uses.push((
                edge,
                if a < b {
                    Sense::Positive
                } else {
                    Sense::Negative
                },
            ));
        }
        body.add_loop(face, &uses)
            .map_err(|_| bad("cell loop failed"))?;
    }
    if used_planes.len() < 4 {
        return Ok(None);
    }
    let body = finish(body)?;
    if crate::mass_properties(&body)
        .map_err(|_| bad("cell mass failed"))?
        .volume
        <= eps.powi(3)
    {
        return Ok(None);
    }
    Ok(Some(body))
}

/// A full cylindrical wall, optionally with one planar lid, has a cylindrical offset
/// cavity. When its radius or its remaining height reaches zero, the regular
/// difference is the complete original cell, not an inverted inner cap.
pub(super) fn cylindrical_closure(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if distance >= 0.
        || !(1..=2).contains(&sheet.faces().count())
        || sheet.edges().count() != 2
        || sheet
            .edges()
            .any(|e| sheet.edge(e).tolerance.is_some() || sheet.edge(e).ends.is_some())
    {
        return Err(bad("not a cylindrical cavity closure"));
    }
    let mut cylinder = None;
    let mut cap = None;
    for face in sheet.faces() {
        let surface = sheet
            .face(face)
            .surface
            .and_then(|s| sheet.surface(s).def.as_basic())
            .ok_or(bad("missing closure support"))?;
        match surface {
            Surface::Cylinder(c) if sheet.face_orientation(face) == Some(Sense::Positive) => {
                cylinder = Some(*c);
            }
            Surface::Plane(p) if sheet.face(face).loops.len() == 1 => {
                cap = Some((*p, p.normal * sheet.face_orientation(face).unwrap().sign()));
            }
            _ => return Err(bad("not an outward cylindrical wall and lid")),
        }
    }
    let c = cylinder.ok_or(bad("missing cylindrical wall"))?;
    if cap.is_none() && sheet.faces().count() != 1 {
        return Err(bad("multiple uncapped cylindrical walls"));
    }
    let eps = sheet.res_linear();
    if cap.is_some_and(|(_, n)| n.cross(c.axis).norm() > 1e-12) {
        return Err(bad("oblique cylinder closure"));
    }
    let mut levels = Vec::new();
    for edge in sheet.edges() {
        let (mut curve, _) = sheet.edge_curve(edge).ok_or(bad("missing ring"))?;
        while let super::Curve::Trimmed(t) = curve {
            curve = t.basis();
        }
        let super::Curve::Circle(ring) = curve else {
            return Err(bad("closure boundary is not a full circle"));
        };
        let level = (ring.centre - c.point).dot(c.axis);
        if ring.centre.distance(c.point + c.axis * level) > eps
            || (ring.radius - c.radius).abs() > eps
            || ring.normal.cross(c.axis).norm() > 1e-12
        {
            return Err(bad("incompatible closure ring"));
        }
        levels.push(level);
    }
    levels.sort_by(f64::total_cmp);
    let height = levels[1] - levels[0];
    let axial_collapse = if let Some((p, n)) = cap {
        let lid = if n.dot(c.axis) > 0. {
            levels[1]
        } else {
            levels[0]
        };
        if (p.point - c.point - c.axis * lid).dot(c.axis).abs() > eps {
            return Err(bad("cylindrical lid is off its rim"));
        }
        height + distance <= eps
    } else {
        false
    };
    if height <= eps || (c.radius + distance > eps && !axial_collapse) {
        return Err(bad("cylindrical cavity has not collapsed"));
    }
    let frame = openkernel_math::Frame::new(c.point + c.axis * levels[0], c.axis, c.x_axis)
        .map_err(|_| bad("invalid cylinder frame"))?;
    let mut body = crate::cylinder(&frame, c.radius, height)?;
    body.set_resolution(sheet.res_size(), eps)
        .map_err(|_| bad("invalid closure resolution"))?;
    finish(body)
}
