//! Shared rolling sections across G1 support seams.
use super::{need, support, Corner, Edge, Failure, Result};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId, FaceId, VertexId};
use std::collections::BTreeMap;

/// Two selected rails continue over an unselected G1 support seam. Locate
/// the common ball by its contact on that seam and its offset to the third
/// support. Both strips then share a cross-section, without a spherical cap.
pub(super) fn smooth_corner(
    body: &Body,
    v: VertexId,
    incident: &[EdgeId],
    edges: &BTreeMap<EdgeId, Edge>,
    r: f64,
) -> Result<Corner> {
    let around = body.edges_at(v);
    if around.len() != 3 {
        return Err("smooth continuation needs one support seam".into());
    }
    let seam = *around
        .iter()
        .find(|e| !incident.contains(e))
        .ok_or("missing support seam")?;
    if !is_smooth_seam(body, seam) {
        return Err("support seam is not G1".into());
    }
    let fs: [FaceId; 2] = body
        .faces_of_edge(seam)
        .try_into()
        .map_err(|_| "seam supports")?;
    let common = edges[&incident[0]]
        .faces
        .into_iter()
        .find(|f| edges[&incident[1]].faces.contains(f))
        .ok_or("continuation wall")?;
    if fs.contains(&common) {
        return Err("continuation support fan".into());
    }
    let side = edges[&incident[0]].side;
    if edges[&incident[1]].side != side {
        return Err("mixed continuation".into());
    }
    let walls = [support(body, fs[0])?, support(body, fs[1])?];
    let signs = fs.map(|f| body.face_orientation(f).unwrap().sign());
    let other = support(body, common)?;
    let sign = body.face_orientation(common).unwrap().sign();
    let curve = need(body.edge_curve(seam), "seam curve")?.0;
    let span = need(body.edge_interval(seam), "seam span")?;
    let ends = need(body.edge_ends(seam), "seam ends")?;
    let start = if ends[0] == v { 0. } else { 1. };
    let direction = if start == 0. { 1. } else { -1. };
    let ball = |x: f64| -> Option<(Vec3, Vec3, f64)> {
        let q = curve.point(span.at(x));
        let na = walls[0].normal_near(q)? * signs[0];
        let nb = walls[1].normal_near(q)? * signs[1];
        if na.distance(nb) > 2e-5
            || walls
                .iter()
                .any(|s| s.distance_to(q).abs() > body.res_linear())
        {
            return None;
        }
        let c = q + na * (side * r);
        Some((c, q, other.distance_and_normal(c).0 * sign - side * r))
    };
    let (_, _, initial) = ball(start).ok_or(Failure::Overflow)?;
    let mut bracket = None;
    let mut a = start;
    for k in 0..=19 {
        let b = start + direction * 2f64.powi(k - 20);
        let (_, _, value) = ball(b).ok_or(Failure::Overflow)?;
        if initial * value <= 0. {
            bracket = Some((a, b));
            break;
        }
        a = b;
    }
    let (mut a, mut b) = bracket.ok_or(Failure::Overflow)?;
    for _ in 0..48 {
        let m = (a + b) * 0.5;
        let (_, _, value) = ball(m).ok_or(Failure::Overflow)?;
        if initial * value > 0. {
            a = m;
        } else {
            b = m;
        }
    }
    let (centre, q, residual) = ball((a + b) * 0.5).ok_or(Failure::Overflow)?;
    if residual.abs() > 0.01 * body.res_linear() {
        return Err(Failure::Overflow);
    }
    let (u, w) = super::contact_parameters(other, centre);
    let contact = other.point(u, w);
    let contacts = [(fs[0], q), (fs[1], q), (common, contact)]
        .into_iter()
        .collect();
    Ok(Corner {
        centre,
        contacts,
        side,
        radius: r,
        seam: Some((seam, fs)),
    })
}

pub(super) fn is_smooth_seam(body: &Body, edge: EdgeId) -> bool {
    let Ok(fs) = <&[_; 2]>::try_from(body.faces_of_edge(edge).as_slice()).copied() else {
        return false;
    };
    let Some((curve, _)) = body.edge_curve(edge) else {
        return false;
    };
    let Some(span) = body.edge_interval(edge) else {
        return false;
    };
    (0..=32).all(|i| {
        let p = curve.point(span.at(i as f64 / 32.));
        let normals = fs.map(|f| {
            support(body, f)
                .ok()
                .and_then(|s| s.normal_near(p))
                .map(|n| n * body.face_orientation(f).unwrap().sign())
        });
        matches!(normals,[Some(a),Some(b)] if a.distance(b)<2e-5)
    })
}
