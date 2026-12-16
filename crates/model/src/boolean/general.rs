//! Assemble volumetric general bodies from the sectors around each edge.
use super::{group_loops, Arrangement, BooleanError, Containment, NewFace, Plan, Prepared, Sets};
use openkernel_topo::{Body, EdgeId, FinId};
use std::collections::BTreeMap;

pub(super) struct Shells {
    pub regions: Vec<usize>,
    pub faces: Vec<(usize, usize)>,
}

/// Radial uses in increasing angle about the directed edge. Tangent sheets
/// are ordered by a short surface chord, rather than an arbitrary face ID.
fn radial(body: &Body, edge: EdgeId, fraction: f64) -> Result<Vec<FinId>, BooleanError> {
    let fins = &body.edge(edge).fins;
    if fins.len() == 2 {
        if body.fin(fins[0]).sense == body.fin(fins[1]).sense {
            return Err(BooleanError::Tangled);
        }
        return Ok(fins.clone());
    }
    let (curve, sense) = body.edge_curve(edge).ok_or(BooleanError::MissingGeometry)?;
    let span = body
        .edge_interval(edge)
        .ok_or(BooleanError::MissingGeometry)?;
    let t = span.at(fraction);
    let p = curve.point(t);
    let axis = (curve.derivs(t).d1 * sense.sign())
        .normalized()
        .ok_or(BooleanError::MissingGeometry)?;
    let x = axis
        .any_perpendicular()
        .ok_or(BooleanError::MissingGeometry)?;
    let y = axis.cross(x);
    let length = curve.derivs(t).d1.norm() * (span.end - span.start).abs();
    let step = (length * 1e-5).max(body.res_linear() * 8.);
    let mut around = Vec::new();
    for &fin in fins {
        let used = body.fin(fin);
        let face = body.loop_(used.loop_id).face;
        let surface = body
            .face(face)
            .surface
            .and_then(|s| body.surface(s).def.as_basic())
            .ok_or(BooleanError::MissingGeometry)?;
        let uv = surface.parameters_of(p);
        let normal = body
            .face_normal(face, uv.0, uv.1)
            .ok_or(BooleanError::MissingGeometry)?;
        let inward = normal.cross(axis) * used.sense.sign();
        let near = surface.parameters_near(p + inward * step, uv);
        let chord = surface.point(near.0, near.1) - p;
        let angle = chord.dot(y).atan2(chord.dot(x));
        if !angle.is_finite() || chord.norm() < step * 0.5 {
            return Err(BooleanError::Unclassified);
        }
        around.push((angle, fin));
    }
    around.sort_by(|a, b| a.0.total_cmp(&b.0));
    for i in 0..around.len() {
        let j = (i + 1) % around.len();
        let gap = (around[j].0 - around[i].0).rem_euclid(std::f64::consts::TAU);
        if gap < 1e-12 || body.fin(around[i].1).sense == body.fin(around[j].1).sense {
            return Err(BooleanError::Unsupported(
                "unresolved radial material sectors",
            ));
        }
    }
    Ok(around.into_iter().map(|(_, fin)| fin).collect())
}

pub(super) fn order_edges(body: &mut Body) -> Result<(), BooleanError> {
    let edges: Vec<_> = body
        .edges()
        .filter(|&e| body.edge(e).fins.len() > 2)
        .collect();
    for edge in edges {
        let order = radial(body, edge, 0.5)?;
        // A single edge must have one cyclic order along its whole interior.
        for at in [0.25, 0.75] {
            let other = radial(body, edge, at)?;
            let offset = other
                .iter()
                .position(|&f| f == order[0])
                .ok_or(BooleanError::Tangled)?;
            if (0..order.len()).any(|i| order[i] != other[(i + offset) % order.len()]) {
                return Err(BooleanError::Unsupported(
                    "radial order changes inside an edge",
                ));
            }
        }
        body.set_edge_fin_order(edge, &order)
            .map_err(|_| BooleanError::Tangled)?;
    }
    Ok(())
}

pub(super) fn plan(
    body: &mut Body,
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    faces: &[NewFace],
    tolerance: f64,
) -> Result<Plan, BooleanError> {
    order_edges(body)?;
    let ids: Vec<_> = body.faces().collect();
    let indices: BTreeMap<_, _> = ids.iter().enumerate().map(|(i, &f)| (f, i)).collect();
    // Each face contributes a front (void) and a back (material) side.
    // Pair adjacent fins bordering the same open sector, never across the
    // contact itself. This avoids identifying a cavity with the exterior.
    let mut groups = Sets::new(2 * faces.len());
    for edge in body.edges() {
        let fins = &body.edge(edge).fins;
        if fins.len() < 2 {
            return Err(BooleanError::Tangled);
        }
        for i in 0..fins.len() {
            let a = body.fin(fins[i]);
            let b = body.fin(fins[(i + 1) % fins.len()]);
            if a.sense == b.sense {
                return Err(BooleanError::Tangled);
            }
            let side = usize::from(!a.sense.is_positive());
            groups.join(
                2 * indices[&body.loop_(a.loop_id).face] + side,
                2 * indices[&body.loop_(b.loop_id).face] + side,
            );
        }
    }
    let (group, count) = groups.numbered();
    let contributions = crate::mass::face_volumes(body).map_err(|_| BooleanError::Unclassified)?;
    let mut volumes = vec![0.; count];
    let mut material = vec![false; count];
    let mut members = vec![Vec::new(); count];
    for (i, &v) in contributions.iter().enumerate() {
        for side in 0..2 {
            let g = group[2 * i + side];
            volumes[g] += if side == 1 { v } else { -v };
            material[g] = side == 1;
            members[g].push(i);
        }
    }
    if volumes
        .iter()
        .any(|v| !v.is_finite() || v.abs() <= tolerance.powi(3))
    {
        return Err(BooleanError::Unclassified);
    }
    let prepared = Prepared::new(body, tolerance)?;
    let mut regions = vec![false];
    let mut region_of = vec![0; count];
    for g in 0..count {
        if volumes[g] > 0. {
            region_of[g] = regions.len();
            regions.push(material[g]);
        }
    }
    for g in 0..count {
        if volumes[g] > 0. {
            continue;
        }
        // A negatively oriented component bounds a hole in its region.
        // Attach it to the smallest containing bounded component of the
        // same material type, or to the unbounded exterior for voids.
        let mut probe = None;
        for &i in &members[g] {
            let face = &faces[i];
            let data = &bodies[face.body].faces[face.face];
            let loops = group_loops(
                arrangement,
                data.surface,
                data.orientation,
                &face.loops,
                &face.isolated,
                tolerance,
            )?;
            probe = loops
                .into_iter()
                .filter_map(|g| g.sample)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|p| p.0);
            if probe.is_some() {
                break;
            }
        }
        let probe = probe.ok_or(BooleanError::Unclassified)?;
        let mut holder = None;
        for other in 0..count {
            if volumes[other] <= 0. || material[other] != material[g] {
                continue;
            }
            if prepared.contains_among(probe, &|i| members[other].contains(&i))?
                == Containment::Inside
                && holder.map_or(true, |h| volumes[other] < volumes[h])
            {
                holder = Some(other);
            }
        }
        match holder {
            Some(h) => region_of[g] = region_of[h],
            None if !material[g] => (),
            None => return Err(BooleanError::Tangled),
        }
    }
    // Boundary components of the same open region may themselves touch at
    // an edge or a vertex. Join their shells without joining the regions.
    let mut connected = Sets::new(count);
    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    for (i, &face) in ids.iter().enumerate() {
        for side in 0..2 {
            let g = group[2 * i + side];
            let r = region_of[g];
            for &l in &body.face(face).loops {
                let ring = body.loop_(l);
                let mut corners = Vec::new();
                if let Some(v) = ring.isolated_vertex() {
                    corners.push(v);
                }
                for &f in ring.fins() {
                    let e = body.fin(f).edge;
                    if let Some(other) = edges.insert((e, r), g) {
                        connected.join(g, other);
                    }
                    corners.extend(body.edge(e).ends.into_iter().flatten());
                }
                for v in corners {
                    if let Some(other) = vertices.insert((v, r), g) {
                        connected.join(g, other);
                    }
                }
            }
        }
    }
    let (shell_of, shell_count) = connected.numbered();
    let mut shell_regions = vec![0; shell_count];
    for g in 0..count {
        shell_regions[shell_of[g]] = region_of[g];
    }
    Ok(Plan {
        regions,
        sides: Vec::new(),
        general: Some(Shells {
            regions: shell_regions,
            faces: (0..faces.len())
                .map(|i| (shell_of[group[2 * i]], shell_of[group[2 * i + 1]]))
                .collect(),
        }),
    })
}
