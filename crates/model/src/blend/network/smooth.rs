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
    // Generated spline seams retain their support parameters. Re-inverting
    // every bisection station discards that branch information and repeatedly
    // scans the full control grid of a tightly fitted rolling strip.
    let traces = walls.map(|s| crate::mass::parameter_trace(curve, s, body.res_linear()));
    let start = if ends[0] == v { 0. } else { 1. };
    let direction = if start == 0. { 1. } else { -1. };
    let ball = |x: f64| -> Option<(Vec3, Vec3, f64)> {
        let t = span.at(x);
        let q = curve.point(t);
        let normals = [0, 1].map(|i| {
            let (normal, gap) = if let Some(trace) = &traces[i] {
                let (u, v) = trace.uv(t);
                (walls[i].normal(u, v)?, walls[i].point(u, v).distance(q))
            } else {
                (walls[i].normal_near(q)?, walls[i].distance_to(q).abs())
            };
            (gap <= body.res_linear()).then_some(normal * signs[i])
        });
        let [Some(na), Some(nb)] = normals else {
            return None;
        };
        if na.distance(nb) > 2e-5 {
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
    let [Ok(a), Ok(b)] = fs.map(|f| support(body, f)) else {
        return false;
    };
    let surfaces = [a, b];
    let traces = surfaces.map(|s| crate::mass::parameter_trace(curve, s, body.res_linear()));
    (0..=32).all(|i| {
        let t = span.at(i as f64 / 32.);
        let p = curve.point(t);
        let normals = [0, 1].map(|k| {
            let normal = if let Some(trace) = &traces[k] {
                let (u, v) = trace.uv(t);
                if surfaces[k].point(u, v).distance(p) > body.res_linear() {
                    return None;
                }
                surfaces[k].normal(u, v)
            } else {
                surfaces[k].normal_near(p)
            }?;
            Some(normal * body.face_orientation(fs[k]).unwrap().sign())
        });
        matches!(normals,[Some(a),Some(b)] if a.distance(b)<2e-5)
    })
}

// A G1 pair has dependent offset normals. Its three-surface Jacobian is
// singular even on the correct branch. Follow its bounded seam section
// instead, using the same scalar root construction as the final corner.
pub(super) fn continued_corner(body: &Body, v: VertexId, ball: &Corner, radius: f64) -> bool {
    let Some((seam, fs)) = ball.seam else {
        return false;
    };
    let incident: Vec<_> = body
        .edges_at(v)
        .into_iter()
        .filter(|&e| e != seam)
        .collect();
    if incident.len() != 2 || !is_smooth_seam(body, seam) {
        return false;
    }
    let Ok(edges) = incident
        .iter()
        .map(|&e| Ok((e, super::inspect(body, e)?)))
        .collect::<Result<BTreeMap<_, _>>>()
    else {
        return false;
    };
    let Some((curve, _)) = body.edge_curve(seam) else {
        return false;
    };
    let Some(span) = body.edge_interval(seam) else {
        return false;
    };
    let Some(ends) = body.edge_ends(seam) else {
        return false;
    };
    let start = if ends[0] == v { 0. } else { 1. };
    let direction = if start == 0. { 1. } else { -1. };
    let parameter = |q: Vec3| -> Option<f64> {
        let mut t = curve.parameter_of(q);
        if let Some(period) = curve.range().period() {
            t += ((span.at(start) - t) / period).round() * period;
        }
        let x = (t - span.start) / (span.end - span.start);
        (x.is_finite()
            && (0. ..=1.).contains(&x)
            && curve.point(t).distance(q) <= 0.01 * body.res_linear())
        .then_some(x)
    };
    let Some(&contact) = ball.contacts.get(&fs[0]) else {
        return false;
    };
    let Some(target) = parameter(contact) else {
        return false;
    };
    let mut previous = start;
    let mut point = body.position(v);
    let mut reached = 0.;
    let mut increment = radius / 64.;
    let mut attempts = 0;
    while reached < radius {
        attempts += 1;
        if attempts > 4096 || increment < radius / 1048576. {
            return false;
        }
        let r = (reached + increment).min(radius);
        let candidate = smooth_corner(body, v, &incident, &edges, r).ok();
        let accepted = candidate.as_ref().and_then(|c| {
            let x = parameter(*c.contacts.get(&fs[0])?)?;
            if c.seam != ball.seam
                || c.side != ball.side
                || (x - previous) * direction < -1e-12
                || (target - x) * direction < -1e-12
                || c.centre.distance(point) > radius / 4.
                || c.contacts.keys().ne(ball.contacts.keys())
                || c.contacts.keys().any(|&f| {
                    support(body, f).map_or(true, |s| {
                        let d = s.signed_distance(c.centre)
                            * body.face_orientation(f).unwrap().sign()
                            - ball.side * r;
                        !d.is_finite() || d.abs() > 0.01 * body.res_linear()
                    })
                })
            {
                return None;
            }
            Some((x, c.centre))
        });
        let Some((x, centre)) = accepted else {
            increment *= 0.5;
            continue;
        };
        previous = x;
        point = centre;
        reached = r;
        increment = (increment * 1.5).min(radius / 64.);
    }
    point.distance(ball.centre) <= 0.01 * body.res_linear()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{blend_edges, intersect, sphere, unite};
    use openkernel_math::Frame;

    #[test]
    fn distant_g1_corner_follows_the_seam_not_a_singular_three_wall_system() {
        for scale in [0.5, 1., 10.] {
            let origin =
                Vec3::new(0.21326369553489438, 0.9640347983381197, -0.5550486294402251) * scale;
            let frame = Frame::from_z(
                origin,
                Vec3::new(-0.689488034538217, 0.06772703203811488, 0.7211236366670659),
            )
            .unwrap();
            let walls: Vec<_> = [
                (
                    0.7638025635273185,
                    0.05763634297685777,
                    0.6428714458718403,
                    0.9817452401378337,
                ),
                (
                    0.3380290931692401,
                    0.8141737193524113,
                    0.47207783986016766,
                    0.9498688164735791,
                ),
                (
                    -0.5477140650355893,
                    0.5702226766122469,
                    0.6122543605719399,
                    0.8625495954990864,
                ),
                (
                    -0.7839120021765466,
                    -0.09410114512297078,
                    0.6136993949240163,
                    0.7830897892414492,
                ),
                (
                    -0.33071259075837095,
                    -0.6750900978536237,
                    0.6594562472930793,
                    0.9452482963769997,
                ),
                (
                    0.5168294018490742,
                    -0.6738010919422589,
                    0.5280903879846213,
                    0.5684733652510413,
                ),
            ]
            .into_iter()
            .map(|(x, y, z, r)| {
                sphere(
                    &Frame::at(origin - frame.vector(x, y, z) * (r * scale)),
                    r * scale,
                )
                .unwrap()
            })
            .collect();
            let body = walls[2..]
                .iter()
                .fold(unite(&walls[0], &walls[1]).unwrap(), |b, w| {
                    intersect(&b, w).unwrap()
                });
            let radius = 0.006498616084338227 * scale;
            let primary = body.edges().next().unwrap();
            let body = blend_edges(&body, &[primary], radius).unwrap();
            let mut verified = 0;
            for v in body.vertices() {
                let incident: Vec<_> = body
                    .edges_at(v)
                    .into_iter()
                    .filter(|&e| !is_smooth_seam(&body, e))
                    .collect();
                if incident.len() != 2 {
                    continue;
                }
                let edges = incident
                    .iter()
                    .map(|&e| (e, super::super::inspect(&body, e).unwrap()))
                    .collect();
                let Ok(mut ball) = smooth_corner(&body, v, &incident, &edges, radius) else {
                    continue;
                };
                if ball.centre.distance(body.position(v)) <= 4. * radius {
                    continue;
                }
                assert!(continued_corner(&body, v, &ball, radius));
                ball.centre += frame.z() * radius;
                assert!(!continued_corner(&body, v, &ball, radius));
                verified += 1;
            }
            assert!(
                verified > 0,
                "scale {scale}: no distant seam corner exercised"
            );
        }
    }
}
