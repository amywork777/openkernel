//! Draw an outline with an S-curve in it, round its corners, push it into a
//! solid, and round the solid's edges.
use crate::plan::{Case, Result};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{blend_edges, extrude};
use openkernel_topo::{Body, EdgeId};

/// How far a point is from an edge.
fn distance(body: &Body, edge: EdgeId, p: Point3) -> f64 {
    let Some(line) = body.edge_polyline(edge, 1e-4, 0.05) else {
        return f64::INFINITY;
    };
    line.points
        .windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let t = ((p - w[0]).dot(d) / d.dot(d).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            p.distance(w[0] + d * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The edges that lie flat at height `z`.
pub fn flat_at(body: &Body, z: f64) -> Vec<EdgeId> {
    body.edges()
        .filter(|&e| {
            body.edge_polyline(e, 1e-4, 0.05)
                .is_some_and(|line| line.points.iter().all(|p| (p.z - z).abs() < 1e-7))
        })
        .collect()
}

pub fn nearest(body: &Body, among: &[EdgeId], p: Point3) -> Result<EdgeId> {
    let near: Vec<_> = among
        .iter()
        .filter(|&&e| distance(body, e, p) < 1e-3)
        .collect();
    match near[..] {
        [&edge] => Ok(edge),
        _ => Err(format!("{} edges at a picked point", near.len()).into()),
    }
}

pub fn build(case: &Case, by_hand: bool) -> Result<Body> {
    let drawn = &case.outline;
    let up = Vec3::Z * case.height;
    let sketch_round = case.route == "sketch" && case.radius > 0.0;
    let profile = match (&case.rounded, sketch_round, by_hand) {
        (Some(rounded), true, true) => rounded.profile()?,
        (_, true, _) => drawn.profile()?.round_corners(&case.corners, case.radius)?,
        _ => drawn.profile()?,
    };
    let mut body = extrude(&profile, up)?;
    if case.route == "solid" {
        let all: Vec<EdgeId> = body.edges().collect();
        let uprights: Vec<EdgeId> = (case.corners.iter())
            .map(|&i| nearest(&body, &all, drawn.corner(i) + up * 0.5))
            .collect::<Result<_>>()?;
        body = blend_edges(&body, &uprights, case.radius)?;
    }
    let edges = match case.rim.as_str() {
        "none" => return Ok(body),
        "top" => flat_at(&body, case.height),
        "both" => [flat_at(&body, 0.0), flat_at(&body, case.height)].concat(),
        _ => {
            let top = flat_at(&body, case.height);
            (case.chain.iter())
                .map(|&i| nearest(&body, &top, drawn.middle(i) + up))
                .collect::<Result<_>>()?
        }
    };
    Ok(blend_edges(&body, &edges, case.rim_radius)?)
}
