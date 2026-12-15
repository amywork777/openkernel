//! Direct contacts for a rectangular solid with very little flat land.
//! Where opposing tools nearly touch, intersecting their extensions
//! can be singular even though the contact circles are disjoint.
use super::{surface_of, Sewing};
use openkernel_geom::{Curve, Cylinder, Plane, Sphere, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{check, Body, EdgeId};
use std::collections::BTreeSet;

pub(super) fn rounded(body: &Body, selected: &BTreeSet<EdgeId>, r: f64) -> Option<Body> {
    let census = body.census();
    if (
        census.vertices,
        census.edges,
        census.faces,
        census.loops,
        census.shells,
        census.regions,
    ) != (8, 12, 6, 6, 2, 2)
        || !matches!(selected.len(), 4 | 12)
        || body.attribute_defs().next().is_some()
        || body.groups().next().is_some()
        || !check(body).is_empty()
    {
        return None;
    }
    let full = selected.len() == 12;
    let first = body.vertices().next()?;
    let origin = body.position(first);
    let mut incident = body.edges_at(first);
    incident.sort_by_key(|e| selected.contains(e));
    let mut axes = [Vec3::ZERO; 3];
    let mut lengths = [0.; 3];
    if incident.len() != 3 {
        return None;
    }
    for (i, e) in incident.into_iter().enumerate() {
        let end = body.edge_ends(e)?.into_iter().find(|&v| v != first)?;
        let step = body.position(end) - origin;
        lengths[i] = step.norm();
        axes[i] = step.normalized()?;
        if axes[..i].iter().any(|n| n.dot(axes[i]).abs() > 1e-12) {
            return None;
        }
    }
    let tol = body.res_linear();
    let middle =
        origin + (axes[0] * lengths[0] + axes[1] * lengths[1] + axes[2] * lengths[2]) * 0.5;
    let count = if full { 3 } else { 2 };
    if lengths[..count].iter().any(|&w| w - 2. * r <= tol) {
        return None;
    }
    // Prove the eight corners and twelve links form the expected box
    // in this frame before replacing any topology.
    let corner = |mask: usize| {
        (0..3)
            .filter(|i| mask & (1 << i) != 0)
            .fold(origin, |p, i| p + axes[i] * lengths[i])
    };
    let mut corners = Vec::new();
    for mask in 0..8 {
        let v = body
            .vertices()
            .find(|&v| body.position(v).distance(corner(mask)) < tol * 0.01)?;
        if corners.contains(&v) {
            return None;
        }
        corners.push(v);
    }
    for e in body.edges() {
        if !matches!(body.edge_curve(e), Some((Curve::Line(_), _))) || body.edge(e).curve.is_none()
        {
            return None;
        }
        let [a, b] = body.edge_ends(e)?;
        let bit = corners.iter().position(|&v| v == a)? ^ corners.iter().position(|&v| v == b)?;
        if !bit.is_power_of_two() || selected.contains(&e) != (full || bit == 4) {
            return None;
        }
    }
    for f in body.faces() {
        let Surface::Plane(p) = surface_of(body, f)? else {
            return None;
        };
        let n = body.face_normal(f, 0., 0.)?;
        if (p.point - middle).dot(n) <= 0. || !axes.iter().any(|a| a.cross(n).norm() < 1e-12) {
            return None;
        }
    }
    let normal = |mask: usize, i: usize| {
        if mask & (1 << i) == 0 {
            -axes[i]
        } else {
            axes[i]
        }
    };
    let centre = |mask| (0..count).fold(corner(mask), |c, i| c - normal(mask, i) * r);
    let id = |mask: usize, i: usize| mask * count + i;
    let mut points = Vec::new();
    for mask in 0..8 {
        for i in 0..count {
            points.push(centre(mask) + normal(mask, i) * r);
        }
    }
    let mut sewing = Sewing::new(points);
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        for base in [0, 1 << k] {
            let n = normal(base, k);
            let plane = Plane::new(corner(base), n, axes[i]).ok()?;
            let mut ring = vec![];
            for (m, side) in [(0, i), (1 << i, j), ((1 << i) | (1 << j), i), (1 << j, j)] {
                let mask = base | m;
                if k < count {
                    ring.push((id(mask, k), None));
                } else {
                    ring.push((id(mask, side), Some(centre(mask))));
                    ring.push((id(mask, 1 - side), None));
                }
            }
            sewing.face(plane.into(), n, &ring).ok()?;
        }
        if full || k == 2 {
            for lo in [0, 1 << i, 1 << j, (1 << i) | (1 << j)] {
                let hi = lo | (1 << k);
                let n = (normal(lo, i) + normal(lo, j)).normalized()?;
                let wall = Cylinder::new(centre(lo), axes[k], r, -n).ok()?;
                sewing
                    .face(
                        wall.into(),
                        n,
                        &[
                            (id(lo, i), Some(centre(lo))),
                            (id(lo, j), None),
                            (id(hi, j), Some(centre(hi))),
                            (id(hi, i), None),
                        ],
                    )
                    .ok()?;
            }
        }
    }
    if full {
        for mask in 0..8 {
            let [a, b, c] = [0, 1, 2].map(|i| normal(mask, i));
            let n = (a + b + c).normalized()?;
            let ball = Sphere::new(centre(mask), r, (a - b).normalized()?, -n).ok()?;
            sewing
                .face(
                    ball.into(),
                    n,
                    &[0, 1, 2].map(|i| (id(mask, i), Some(centre(mask)))),
                )
                .ok()?;
        }
    }
    let mut out = sewing.solid.finish(&sewing.points).ok()?;
    out.set_resolution(body.res_size(), tol).ok()?;
    check(&out).is_empty().then_some(out)
}
