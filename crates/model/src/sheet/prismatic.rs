//! Regularized inward miter layers for straight-sided prismatic wall sheets.
use super::{bad, finish, Body, Curve, ModelError, Surface};
use openkernel_math::Vec3;
use std::collections::BTreeSet;

pub(super) fn thicken(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if distance >= 0. || sheet.edges().any(|e| sheet.edge(e).tolerance.is_some()) {
        return Err(ModelError::Unsupported(
            "prismatic fallback needs accurate inward walls",
        ));
    }
    let boundary: Vec<_> = sheet
        .edges()
        .filter(|&e| sheet.edge(e).fins.len() == 1)
        .collect();
    if boundary.len() < 6
        || !sheet
            .edges()
            .all(|e| matches!(sheet.edge_curve(e), Some((Curve::Line(_), _))))
    {
        return Err(ModelError::Unsupported(
            "prismatic fallback needs straight rims",
        ));
    }
    let mut remaining: BTreeSet<_> = boundary.into_iter().collect();
    let mut rims = Vec::new();
    while let Some(&first) = remaining.iter().next() {
        let ends = sheet
            .edge(first)
            .ends
            .ok_or(ModelError::Unsupported("missing rim vertices"))?;
        let start = ends[0];
        let mut current = ends[1];
        let mut rim = vec![sheet.position(start)];
        remaining.remove(&first);
        while current != start {
            rim.push(sheet.position(current));
            let next: Vec<_> = remaining
                .iter()
                .copied()
                .filter(|&e| sheet.edge(e).ends.is_some_and(|v| v.contains(&current)))
                .collect();
            if next.len() != 1 {
                return Err(ModelError::Unsupported("branched prism rim"));
            }
            let e = next[0];
            remaining.remove(&e);
            let v = sheet.edge(e).ends.unwrap();
            current = if v[0] == current { v[1] } else { v[0] };
        }
        rims.push(rim);
    }
    if rims.len() != 2 || rims[0].len() != rims[1].len() {
        return Err(ModelError::Unsupported("expected two prism rims"));
    }
    let mut points = rims.remove(0);
    let other = &rims[0];
    let n = points.len();
    let origin = points[0];
    let area = (0..n)
        .map(|i| (points[i] - origin).cross(points[(i + 1) % n] - origin))
        .fold(Vec3::ZERO, |a, b| a + b);
    let mut axis = area
        .normalized()
        .ok_or(ModelError::Unsupported("degenerate prism rim"))?;
    let mut height = (other[0] - origin).dot(axis);
    if height < 0. {
        axis = -axis;
        height = -height;
        points.reverse();
    }
    let eps = sheet.res_linear();
    if height <= eps
        || points.iter().any(|p| (*p - origin).dot(axis).abs() > eps)
        || other.iter().any(|q| {
            !points
                .iter()
                .any(|p| (*p + axis * height).distance(*q) <= eps)
        })
    {
        return Err(ModelError::Unsupported("rims are not translations"));
    }
    let mut inward = Vec::new();
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        let normal = axis.cross(
            (b - a)
                .normalized()
                .ok_or(ModelError::Unsupported("collapsed prism edge"))?,
        );
        // Require the original wall, with its outward orientation, at every
        // profile segment. This excludes lids, reversed skins and extra faces.
        if !sheet.faces().any(|f|matches!(sheet.face(f).surface.and_then(|id|sheet.surface(id).def.as_basic()),Some(Surface::Plane(p)) if
            (p.point-a).dot(p.normal).abs()<=eps && (p.point-b).dot(p.normal).abs()<=eps &&
            (p.normal*sheet.face_orientation(f).unwrap().sign()).distance(-normal)<1e-10)) {
            return Err(ModelError::Unsupported("prism support mismatch"));
        }
        inward.push(normal);
    }
    if sheet.faces().count() != n {
        return Err(ModelError::Unsupported("extra prism faces"));
    }
    let prism = |p: &[Vec3]| crate::extrude(&crate::Profile::polygon(axis, p)?, axis * height);
    let base = prism(&points)?;
    let d = -distance;
    let mut layer: Option<Body> = None;
    let mut add = |polygon: &[Vec3]| -> Result<(), ModelError> {
        let piece = prism(polygon)?;
        let piece =
            crate::intersect(&base, &piece).map_err(|_| bad("prism strip clipping failed"))?;
        layer = Some(match layer.take() {
            None => piece,
            Some(old) => crate::unite(&old, &piece).map_err(|_| bad("prism strip union failed"))?,
        });
        Ok(())
    };
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        let shift = inward[i] * d;
        add(&[a, b, b + shift, a + shift])?;
    }
    for i in 0..n {
        let prev = (i + n - 1) % n;
        if (points[i] - points[prev])
            .cross(points[(i + 1) % n] - points[i])
            .dot(axis)
            < 0.
        {
            let a = inward[prev];
            let b = inward[i];
            let denom = 1. + a.dot(b);
            if denom <= 1e-12 {
                return Err(bad("singular reentrant miter"));
            }
            let p = points[i];
            add(&[p, p + b * d, p + (a + b) * (d / denom), p + a * d])?;
        }
    }
    finish(layer.ok_or(bad("empty prism layer"))?)
}
