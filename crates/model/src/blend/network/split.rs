//! Reconstruct constant-radius centre incidence at a splitting convex fan.
//! This is an internal station carrier, never a physical B-rep result.
use super::{
    annotate, assemble, corner, inspect, need, smooth_corner, support, Corner, Edge, Failure,
    Radii, Result,
};
use openkernel_geom::{Curve, Line, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId, EntityRef, FaceId, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};

mod atlas;
mod transition;

struct Branch {
    ends: [usize; 2],
    faces: [FaceId; 2],
    old: Option<EdgeId>,
}
pub(super) fn round(
    source: &Body,
    chosen: &BTreeSet<EdgeId>,
    r: f64,
    generated: &BTreeSet<FaceId>,
    generated_edges: &BTreeSet<EdgeId>,
) -> Result<Body> {
    if !r.is_finite() || r <= 0. {
        return Err(Failure::Overflow);
    }
    let mut carriers = 0;
    for f in source.faces() {
        let sign = need(source.face_orientation(f), "support orientation")?.sign();
        match support(source, f)? {
            Surface::Plane(_) if sign == 1. => {}
            Surface::Sphere(s) if sign == 1. && s.radius > r + source.res_linear() => {}
            Surface::Cylinder(c) if sign == 1. && c.radius > r + source.res_linear() => {}
            Surface::Cone(c)
                if sign == 1.
                    && source.vertices().all(|v| {
                        let d = source.position(v) - c.point;
                        let radial = (d - c.axis * d.dot(c.axis)).norm();
                        radial > r / c.cos_half_angle + source.res_linear()
                    }) => {}
            Surface::Torus(t) if sign == -1. && t.major_radius > 2. * (t.minor_radius + r) => {
                carriers += 1;
            }
            // Only a freshly rolled strip may continue this local fan. An
            // arbitrary imported free-form support has no such provenance.
            Surface::Nurbs(_) if generated.contains(&f) => {
                carriers += 1;
            }
            _ => return Err("unsupported local offset configuration".into()),
        }
    }
    if carriers > 1 {
        return Err("at most one regular rolling continuation required".into());
    }
    let edges: BTreeMap<_, _> = chosen
        .iter()
        .map(|&e| Ok((e, inspect(source, e)?)))
        .collect::<Result<_>>()?;
    if edges.values().any(|e| e.side != -1.) {
        return Err("convex centre fans required".into());
    }
    let mut around = BTreeMap::<VertexId, Vec<EdgeId>>::new();
    for (&e, info) in &edges {
        for v in info.ends {
            around.entry(v).or_default().push(e);
        }
    }
    if source.vertices().any(|v| !around.contains_key(&v))
        || source
            .edges()
            .any(|e| !chosen.contains(&e) && !super::is_smooth_seam(source, e))
    {
        return Err("complete centre fan selection required".into());
    }
    let original: BTreeMap<_, BTreeSet<_>> = around
        .iter()
        .map(|(&v, es)| (v, es.iter().flat_map(|e| edges[e].faces).collect()))
        .collect();
    let mut balls = Vec::<Corner>::new();
    let mut parents = Vec::new();
    let mut clusters = BTreeMap::<VertexId, Vec<usize>>::new();
    for (&v, incident) in &around {
        let mut local = Vec::<Corner>::new();
        if incident.len() == 2 {
            local.push(smooth_corner(source, v, incident, &edges, r)?);
        } else {
            if incident.len() < 3 || source.edges_at(v).len() != incident.len() {
                return Err("complete convex centre fan required".into());
            }
            let fs: BTreeSet<_> = incident.iter().flat_map(|e| edges[e].faces).collect();
            if let Ok(c) = corner(source, v, &fs, -1., r) {
                local.push(c);
            } else {
                let fs: Vec<_> = fs.into_iter().collect();
                if fs.len() > 16 {
                    return Err("offset fan search limit".into());
                }
                for a in 0..fs.len() {
                    for b in a + 1..fs.len() {
                        for c in b + 1..fs.len() {
                            let Ok(ball) =
                                corner(source, v, &BTreeSet::from([fs[a], fs[b], fs[c]]), -1., r)
                            else {
                                continue;
                            };
                            if !fs.iter().all(|&f| {
                                support(source, f).is_ok_and(|s| {
                                    s.signed_distance(ball.centre)
                                        * source.face_orientation(f).unwrap().sign()
                                        + r
                                        <= 0.01 * source.res_linear()
                                })
                            }) {
                                continue;
                            }
                            if local
                                .iter()
                                .any(|old| old.centre.distance(ball.centre) <= source.res_linear())
                            {
                                return Err("ambiguous coincident offset fan roots".into());
                            }
                            local.push(ball);
                        }
                    }
                }
                if local.len() != incident.len() - 2 {
                    return Err("unresolved convex centre fan".into());
                }
            }
        }
        let ids = clusters.entry(v).or_default();
        for ball in local {
            if original[&v].iter().any(|&f| {
                support(source, f).map_or(true, |s| {
                    let d = s.signed_distance(ball.centre)
                        * source.face_orientation(f).unwrap().sign()
                        + r;
                    !d.is_finite() || d > 0.01 * source.res_linear()
                })
            }) {
                return Err("infeasible corner fan".into());
            }
            if !ball.centre.is_finite()
                || ball.centre.distance(source.position(v)) > 4. * r
                    && !continued_corner(source, v, &ball, r)
                || ball.contacts.values().any(|p| !p.is_finite())
            {
                return Err("nonlocal corner ball".into());
            }

            ids.push(balls.len());
            parents.push(v);
            balls.push(ball);
        }
    }
    let mut branches = Vec::<Branch>::new();
    let mut old_images = BTreeMap::new();
    for id in source.edges() {
        let old = source.edge(id);
        let ends = need(old.ends, "bounded centre carrier")?;
        let fs: [FaceId; 2] = source
            .faces_of_edge(id)
            .try_into()
            .map_err(|_| Failure::Overflow)?;
        let mut pair = [0; 2];
        for i in 0..2 {
            let candidates: Vec<_> = clusters[&ends[i]]
                .iter()
                .copied()
                .filter(|&j| fs.iter().all(|f| balls[j].contacts.contains_key(f)))
                .collect();
            let [j] = candidates.as_slice() else {
                return Err("ambiguous surviving centre branch".into());
            };
            pair[i] = *j;
        }
        old_images.insert(id, branches.len());
        branches.push(Branch {
            ends: pair,
            faces: fs,
            old: Some(id),
        });
    }
    for ids in clusters.values() {
        for (k, &a) in ids.iter().enumerate() {
            for &b in &ids[k + 1..] {
                let fs: Vec<_> = balls[a]
                    .contacts
                    .keys()
                    .filter(|f| balls[b].contacts.contains_key(f))
                    .copied()
                    .collect();
                if let [u, v] = fs.as_slice() {
                    if branches
                        .iter()
                        .any(|e| e.ends == [a, b] || e.ends == [b, a])
                    {
                        return Err("duplicate centre branch".into());
                    }
                    branches.push(Branch {
                        ends: [a, b],
                        faces: [*u, *v],
                        old: None,
                    });
                }
            }
        }
    }
    let certificates = transition::apply(source, chosen, &parents, &mut balls, &mut branches, r)?;
    old_images = branches
        .iter()
        .enumerate()
        .filter_map(|(j, e)| e.old.map(|old| (old, j)))
        .collect();
    let synthetic = branches.iter().filter(|e| e.old.is_none()).count();
    let constraints: Vec<_> = parents
        .iter()
        .enumerate()
        .map(|(j, v)| {
            certificates
                .get(&j)
                .map_or_else(|| original[v].clone(), |c| c.constraints.clone())
        })
        .collect();
    for (j, ball) in balls.iter().enumerate() {
        let incident: Vec<_> = branches.iter().filter(|e| e.ends.contains(&j)).collect();
        let fs: Vec<_> = ball.contacts.keys().copied().collect();
        if fs.len() != 3 || incident.len() != 3 {
            return Err("nontrivalent centre incidence".into());
        }
        for a in 0..3 {
            for b in a + 1..3 {
                if incident
                    .iter()
                    .filter(|e| e.faces.contains(&fs[a]) && e.faces.contains(&fs[b]))
                    .count()
                    != 1
                {
                    return Err("invalid centre face-pair incidence".into());
                }
            }
        }
    }
    // Assemble every face cycle by its incidence. Local connector paths are
    // unique graph paths, not nearest-point or angular order heuristics.
    let mut rings = Vec::new();
    for f in source.faces() {
        for &l in &source.face(f).loops {
            let fins: Vec<_> = source
                .loop_(l)
                .fins()
                .iter()
                .copied()
                .filter(|&h| old_images.contains_key(&source.fin(h).edge))
                .collect();
            if fins.is_empty() {
                return Err("isolated centre carrier loop".into());
            }
            let mut ring = Vec::new();
            for (i, &h) in fins.iter().enumerate() {
                let fin = source.fin(h);
                let id = old_images[&fin.edge];
                let e = &branches[id];
                let ends = directed(e.ends, fin.sense);
                ring.push((id, fin.sense));
                let next = source.fin(fins[(i + 1) % fins.len()]);
                let target = directed(branches[old_images[&next.edge]].ends, next.sense)[0];
                let mut at = ends[1];
                let mut used = BTreeSet::new();
                while at != target {
                    let candidates: Vec<_> = branches
                        .iter()
                        .enumerate()
                        .filter(|(j, e)| {
                            e.old.is_none()
                                && e.faces.contains(&f)
                                && e.ends.contains(&at)
                                && !used.contains(j)
                        })
                        .collect();
                    let [(j, e)] = candidates.as_slice() else {
                        return Err("ambiguous cap incidence path".into());
                    };
                    let sense = if e.ends[0] == at {
                        Sense::Positive
                    } else {
                        Sense::Negative
                    };
                    ring.push((*j, sense));
                    used.insert(*j);
                    at = directed(e.ends, sense)[1];
                    if used.len() > synthetic {
                        return Err(Failure::Overflow);
                    }
                }
            }
            rings.push((f, l, ring));
        }
    }
    let mut uses = vec![Vec::new(); branches.len()];
    for (_, _, ring) in &rings {
        let mut seen = BTreeSet::new();
        for &(j, sense) in ring {
            if !seen.insert(j) {
                return Err("non-simple centre face path".into());
            }
            uses[j].push(sense);
        }
    }
    if uses.iter().any(|s| s.len() != 2 || s[0] == s[1]) {
        return Err("invalid oriented centre incidence".into());
    }
    let mut body = Body::new(source.kind());
    body.set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| Failure::Overflow)?;
    let mut images = BTreeMap::<EntityRef, Vec<EntityRef>>::new();
    for old in source.edges().filter(|e| !old_images.contains_key(e)) {
        images.insert(old.into(), Vec::new());
    }
    let mut regions = BTreeMap::from([(source.exterior(), body.exterior())]);
    for x in source.regions() {
        if x != source.exterior() {
            regions.insert(x, body.add_region(source.region(x).solid));
        }
    }
    let shells: BTreeMap<_, _> = source
        .shells()
        .map(|x| (x, body.add_shell(regions[&source.shell(x).region])))
        .collect();
    let surfaces: BTreeMap<_, _> = source
        .surfaces()
        .map(|x| {
            let s = source.surface(x);
            (x, body.add_surface(s.def.clone(), s.sense))
        })
        .collect();
    let faces: BTreeMap<_, _> = source
        .faces()
        .map(|x| {
            let f = source.face(x);
            (
                x,
                body.add_face(
                    f.surface.map(|s| surfaces[&s]),
                    f.sense,
                    shells[&f.front_shell],
                    shells[&f.back_shell],
                ),
            )
        })
        .collect();
    let vertices: Vec<_> = balls
        .iter()
        .map(|c| {
            let p = body.add_point(c.centre);
            body.add_vertex(p)
        })
        .collect();
    let mut mapped = Vec::new();
    let mut selected = BTreeSet::new();
    let mut guides = BTreeMap::new();
    let mut guide_indices = BTreeSet::new();
    let mut checked_extensions = BTreeMap::<usize, Trace>::new();
    for e in &branches {
        let is_selected = e.old.map_or(true, |e| chosen.contains(&e));
        let curve = if let Some(old) = e.old {
            let (curve, sense) = need(source.edge_curve(old), "source centre guide")?;
            // A generated finite rail can clamp both displaced endpoint
            // inverses to one boundary even though their centres differ.
            // That is not a zero-length physical edge. Reconstruct its
            // section guide through checked offset continuation, including
            // when one endpoint lies on a separately certified G1 seam.
            let inverse = e.ends.map(|j| curve.parameter_of(balls[j].centre));
            let collapsed = !matches!(curve, Curve::Trimmed(_))
                && inverse[0] == inverse[1]
                && balls[e.ends[0]].centre.distance(balls[e.ends[1]].centre) > source.res_linear();
            let span = need(source.edge_interval(old), "source guide span")?;
            let certified_seam_extension = generated_edges.contains(&old)
                && matches!(curve, Curve::Trimmed(_))
                && e.ends.iter().any(|&j| balls[j].seam.is_some())
                && e.ends.iter().all(|&j| {
                    certificates.contains_key(&j)
                        || continued_fan_corner(source, parents[j], &balls[j], r, &constraints[j])
                })
                && inverse[0] == inverse[1]
                && balls[e.ends[0]].centre.distance(balls[e.ends[1]].centre) > source.res_linear()
                && !(balls[e.ends[1]].centre - balls[e.ends[0]].centre)
                    .normalized()
                    .is_some_and(|axis| {
                        (0..=64).all(|i| {
                            curve.derivative(span.at(i as f64 / 64.)).dot(axis)
                                * (span.end - span.start)
                                > 0.
                        })
                    });
            // A signed endpoint certificate does not prove that a straight
            // section chart remains a normal rolling contact along this rail.
            // Prefer the existing carrier unless the complete replacement
            // trace passes the same path checks used by assembly. Cache that
            // checked trace rather than spend a second continuation budget.
            let extension = if is_selected && certified_seam_extension {
                let arc: f64 = (0..64)
                    .map(|i| {
                        curve
                            .point(span.at(i as f64 / 64.))
                            .distance(curve.point(span.at((i + 1) as f64 / 64.)))
                    })
                    .sum();
                let extent = arc
                    + e.ends
                        .iter()
                        .map(|&j| balls[j].centre.distance(source.position(parents[j])))
                        .sum::<f64>()
                    + source.res_linear();
                Trace::with_route(
                    source,
                    e.faces,
                    constraints[e.ends[0]]
                        .intersection(&constraints[e.ends[1]])
                        .copied()
                        .collect(),
                    e.ends.map(|j| balls[j].centre),
                    r,
                    extent,
                    atlas::source_direction(source, e.faces, old).map(Some),
                )
                .ok()
            } else {
                None
            };
            if let Some(trace) = extension {
                checked_extensions.insert(mapped.len(), trace);
                // Each displaced end follows either a checked topology
                // event or its original signed offset branch. Rebuild the
                // generated section guide and let checked offset
                // continuation certify its whole path, not the old rail's
                // now-inapplicable parameter interval.
                guide_indices.insert(mapped.len());
                body.add_curve(
                    Line::through(balls[e.ends[0]].centre, balls[e.ends[1]].centre)
                        .ok_or(Failure::Overflow)?,
                    Sense::Positive,
                )
            } else if is_selected && (collapsed || !e.ends.iter().any(|&j| balls[j].seam.is_some()))
            {
                let base = match curve {
                    Curve::Trimmed(t) => t.basis(),
                    _ => curve,
                };
                let span = need(source.edge_interval(old), "source guide span")?;
                let mut ts = [0.; 2];
                for i in 0..2 {
                    ts[i] = projection(source, base, span.at(i as f64), balls[e.ends[i]].centre)
                        .ok_or(Failure::Overflow)?;
                }
                if (ts[1] - ts[0]) * (span.end - span.start) <= 0. {
                    return Err("consumed centre branch requires transition".into());
                }
                let low = span.start.min(span.end);
                let high = span.start.max(span.end);
                let extended = ts.iter().any(|&t| {
                    t < low && base.point(t).distance(base.point(low)) > source.res_linear()
                        || t > high
                            && base.point(t).distance(base.point(high)) > source.res_linear()
                });
                if extended || collapsed {
                    guide_indices.insert(mapped.len());
                    body.add_curve(
                        Line::through(balls[e.ends[0]].centre, balls[e.ends[1]].centre)
                            .ok_or(Failure::Overflow)?,
                        Sense::Positive,
                    )
                } else {
                    body.add_curve(curve.clone(), sense)
                }
            } else {
                // An end on a seam is no surer of its place than any other:
                // the ball at the far end can roll past it, and the edge is
                // then used up. A trimmed curve keeps its own interval, but
                // any other is cut where its ends lie along it, and a closed
                // one would carry what is left the long way round between
                // ends that have crossed.
                if is_selected && !matches!(curve, Curve::Trimmed(_)) {
                    // Where the foot of a centre cannot be refined, it is
                    // taken as the edge's interval will be: by inversion.
                    let ts = [0, 1].map(|i| {
                        let near = span.at(i as f64);
                        let centre = balls[e.ends[i]].centre;
                        projection(source, curve, near, centre).unwrap_or_else(|| {
                            let period = curve.range().period();
                            inverse[i]
                                + period.map_or(0., |p| ((near - inverse[i]) / p).round() * p)
                        })
                    });
                    if (ts[1] - ts[0]) * (span.end - span.start) <= 0. {
                        return Err("consumed centre branch requires transition".into());
                    }
                }
                body.add_curve(curve.clone(), sense)
            }
        } else {
            body.add_curve(
                Line::through(balls[e.ends[0]].centre, balls[e.ends[1]].centre)
                    .ok_or(Failure::Overflow)?,
                Sense::Positive,
            )
        };
        let new = body.add_edge(Some(e.ends.map(|j| vertices[j])), Some(curve));
        if is_selected {
            selected.insert(new);
        }
        if e.old.is_none() {
            guide_indices.insert(mapped.len());
        }
        if let Some(old) = e.old {
            images.insert(old.into(), vec![new.into()]);
            if let Some(old) = source.edge(old).curve {
                images.entry(old.into()).or_default().push(curve.into());
            }
        }
        mapped.push(new);
    }
    for (f, l, ring) in rings {
        let old_fins: BTreeMap<_, _> = source
            .loop_(l)
            .fins()
            .iter()
            .map(|&h| (source.fin(h).edge, h))
            .collect();
        let ancestors: Vec<_> = ring
            .iter()
            .map(|&(j, _)| branches[j].old.and_then(|e| old_fins.get(&e).copied()))
            .collect();
        let ring: Vec<_> = ring.into_iter().map(|(j, s)| (mapped[j], s)).collect();
        let new = body
            .add_loop(faces[&f], &ring)
            .map_err(|_| Failure::Overflow)?;
        for (ancestor, &h) in ancestors.into_iter().zip(body.loop_(new).fins()) {
            if let Some(old) = ancestor {
                images.insert(old.into(), vec![h.into()]);
            }
        }
        images.insert(l.into(), vec![new.into()]);
    }
    for (&a, &b) in &regions {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &shells {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &surfaces {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &faces {
        images.insert(a.into(), vec![b.into()]);
    }
    for (j, &v) in parents.iter().enumerate() {
        images.entry(v.into()).or_default().push(vertices[j].into());
        images
            .entry(source.vertex(v).point.into())
            .or_default()
            .push(body.vertex(vertices[j]).point.into());
    }
    annotate(source, &mut body, &images);
    let mut new_edges = BTreeMap::new();
    for (j, e) in branches.iter().enumerate() {
        if selected.contains(&mapped[j]) {
            let fs: [FaceId; 2] = body
                .faces_of_edge(mapped[j])
                .try_into()
                .map_err(|_| Failure::Overflow)?;
            new_edges.insert(
                mapped[j],
                Edge {
                    faces: fs,
                    ends: e.ends.map(|i| vertices[i]),
                    side: -1.,
                },
            );
        }
    }
    for j in guide_indices {
        let e = &branches[j];
        let constraints: BTreeSet<_> = e
            .ends
            .first()
            .into_iter()
            .flat_map(|&i| {
                constraints[i]
                    .intersection(&constraints[e.ends[1]])
                    .copied()
            })
            .map(|f| faces[&f])
            .collect();
        if let Some(mut trace) = checked_extensions.remove(&j) {
            trace.fs = trace.fs.map(|f| faces[&f]);
            trace.constraints = trace.constraints.into_iter().map(|f| faces[&f]).collect();
            guides.insert(mapped[j], trace);
            continue;
        }
        guides.insert(
            mapped[j],
            Trace::with_route(
                &body,
                e.faces.map(|f| faces[&f]),
                constraints,
                e.ends.map(|i| balls[i].centre),
                r,
                if let Some(old) = e.old {
                    // An existing long edge is not a new local cap connector.
                    // Bound its continuation by its source arc and endpoint
                    // displacement, retaining the short bound for new links.
                    let (curve, _) = need(source.edge_curve(old), "source guide extent")?;
                    let span = need(source.edge_interval(old), "source extent span")?;
                    let arc: f64 = (0..64)
                        .map(|i| {
                            curve
                                .point(span.at(i as f64 / 64.))
                                .distance(curve.point(span.at((i + 1) as f64 / 64.)))
                        })
                        .sum();
                    arc + e
                        .ends
                        .iter()
                        .map(|&j| balls[j].centre.distance(source.position(parents[j])))
                        .sum::<f64>()
                        + source.res_linear()
                } else if let Some(extent) = transition::connector_extent(&certificates, e) {
                    extent + source.res_linear()
                } else if e.ends.iter().all(|&j| {
                    certificates.contains_key(&j)
                        || continued_corner(source, parents[j], &balls[j], r)
                }) {
                    // A new connector can span an acute fan. Bound it by
                    // its two independently followed radius-zero branches,
                    // not an increased multiple of the blend radius.
                    e.ends
                        .iter()
                        .map(|&j| {
                            certificates.get(&j).map_or_else(
                                || balls[j].centre.distance(source.position(parents[j])),
                                |c| c.extent,
                            )
                        })
                        .sum::<f64>()
                        + source.res_linear()
                } else {
                    4. * r
                },
                e.old
                    .map(|old| atlas::source_direction(source, e.faces, old))
                    .transpose(),
            )?,
        );
    }
    // Only supports shared by both endpoint cells constrain a whole branch.
    // A remote endpoint's local stopping sheet need not be active across a
    // source G1 seam. Each endpoint was separately checked against its fan.
    let all_constraints: BTreeMap<_, BTreeSet<_>> = branches
        .iter()
        .enumerate()
        .filter(|(j, _)| selected.contains(&mapped[*j]))
        .map(|(j, e)| {
            (
                mapped[j],
                e.ends
                    .first()
                    .into_iter()
                    .flat_map(|&i| {
                        constraints[i]
                            .intersection(&constraints[e.ends[1]])
                            .copied()
                    })
                    .map(|f| faces[&f])
                    .collect(),
            )
        })
        .collect();
    let new_corners = balls
        .into_iter()
        .enumerate()
        .map(|(j, c)| {
            (
                vertices[j],
                Corner {
                    centre: c.centre,
                    contacts: c
                        .contacts
                        .into_iter()
                        .map(|(f, p)| (faces[&f], p))
                        .collect(),
                    seam: c
                        .seam
                        .map(|(e, fs)| (mapped[old_images[&e]], fs.map(|f| faces[&f]))),
                    ..c
                },
            )
        })
        .collect();
    let radii = Radii::constant(&body, &selected, r);
    assemble(
        &body,
        &radii,
        new_edges,
        new_corners,
        &guides,
        &all_constraints,
    )
}
fn directed(ends: [usize; 2], s: Sense) -> [usize; 2] {
    if s.is_positive() {
        ends
    } else {
        [ends[1], ends[0]]
    }
}
// Only decide whether a source station interval needs reconstruction here.
// Extended intervals become tagged section guides, never physical edge curves.
fn projection(body: &Body, curve: &Curve, near: f64, c: Vec3) -> Option<f64> {
    let mut t = curve.parameter_of(c);
    if let Some(period) = curve.range().period() {
        t += ((near - t) / period).round() * period;
    }
    for _ in 0..16 {
        let d = curve.derivs(t);
        let f = (c - d.point).dot(d.d1);
        let df = (c - d.point).dot(d.d2) - d.d1.norm_squared();
        if !t.is_finite()
            || !f.is_finite()
            || !df.is_finite()
            || df.abs() <= 1e-12 * d.d1.norm_squared()
        {
            return None;
        }
        let step = f / df;
        t -= step;
        // Stop at coordinate-scale floating point resolution, as the corner
        // and station solvers do. Geometric acceptance tolerances are unchanged.
        if step.abs() * d.d1.norm()
            < (body.res_linear() * 1e-6).max(32. * f64::EPSILON * c.norm().max(1.))
        {
            return t.is_finite().then_some(t);
        }
    }
    None
}

// A large displacement at an acute corner is not itself evidence of a
// remote root. Certify it by following the same signed offset branch from
// radius zero, in small trust regions. Never accept a distant Newton root
// merely by increasing the old radius-multiple cutoff.
fn continued_corner(body: &Body, v: VertexId, ball: &Corner, radius: f64) -> bool {
    if ball.seam.is_some() {
        return super::smooth::continued_corner(body, v, ball, radius);
    }
    let fs: Vec<_> = ball.contacts.keys().copied().collect();
    let Ok(fs) = <[FaceId; 3]>::try_from(fs) else {
        return false;
    };
    follow_corner(
        body,
        fs,
        body.position(v),
        0.,
        radius,
        &ball.contacts.keys().copied().collect(),
    )
    .is_some_and(|p| p.distance(ball.centre) <= 0.01 * body.res_linear())
}

// A section guide without a topology event must keep every original fan wall
// feasible throughout endpoint continuation, not just at the target radius.
fn continued_fan_corner(
    body: &Body,
    vertex: VertexId,
    ball: &Corner,
    radius: f64,
    constraints: &BTreeSet<FaceId>,
) -> bool {
    if ball.seam.is_some() {
        return constraints.iter().all(|f| ball.contacts.contains_key(f))
            && continued_corner(body, vertex, ball, radius);
    }
    let Ok(faces) = <[FaceId; 3]>::try_from(ball.contacts.keys().copied().collect::<Vec<_>>())
    else {
        return false;
    };
    follow_corner(body, faces, body.position(vertex), 0., radius, constraints)
        .is_some_and(|point| point.distance(ball.centre) <= 0.01 * body.res_linear())
}

fn follow_corner(
    body: &Body,
    fs: [FaceId; 3],
    start: Vec3,
    start_radius: f64,
    radius: f64,
    constraints: &BTreeSet<FaceId>,
) -> Option<Vec3> {
    let mut point = start;
    let mut orientation = None::<f64>;
    let mut reached = start_radius;
    let mut increment = radius / 64.;
    let mut attempts = 0;
    while reached < radius {
        attempts += 1;
        if attempts > 4096 || increment < radius / 1048576. {
            return None;
        }
        let r = (reached + increment).min(radius);
        let anchor = point;
        let mut trial = point;
        let mut trial_orientation = orientation;
        let mut converged = false;
        for _ in 0..32 {
            let mut rows = [Vec3::ZERO; 3];
            let mut rhs = [0.; 3];
            for i in 0..3 {
                let Ok(s) = support(body, fs[i]) else {
                    return None;
                };
                let (d, n) = s.distance_and_normal(trial);
                let n = n?;
                let sense = body.face_orientation(fs[i])?;
                rows[i] = n * sense.sign();
                rhs[i] = -r - d * sense.sign();
            }
            let det = rows[0].cross(rows[1]).dot(rows[2]);
            if !det.is_finite()
                || det.abs() < 1e-9
                || trial_orientation.is_some_and(|old| old * det <= 0.)
            {
                break;
            }
            trial_orientation = Some(det);
            // Conditioned corners amplify coordinate-level distance noise.
            // Check the offset equations, rather than Newton step jitter.
            let station_tolerance =
                (body.res_linear() * 1e-6).max(32. * f64::EPSILON * trial.norm().max(radius));
            if rhs.iter().all(|d| d.abs() <= station_tolerance) {
                converged = true;
                break;
            }
            let Some(step) = super::solve(rows, rhs) else {
                break;
            };
            if !step.is_finite() || step.norm() > radius / 8. {
                break;
            }
            trial += step;
            if trial.distance(anchor) > radius / 4. {
                break;
            }
        }
        if !converged
            || !trial.is_finite()
            || fs.iter().any(|&f| {
                support(body, f).map_or(true, |s| {
                    (s.signed_distance(trial) * body.face_orientation(f).unwrap().sign() + r).abs()
                        > 0.01 * body.res_linear()
                })
            })
        {
            // Retry from the last accepted root with a smaller radius step.
            // A rejected trial must not change the branch orientation.
            increment *= 0.5;
            continue;
        }
        if constraints.iter().any(|&f| {
            support(body, f).map_or(true, |s| {
                let d = s.signed_distance(trial) * body.face_orientation(f).unwrap().sign() + r;
                !d.is_finite() || d > 0.01 * body.res_linear()
            })
        }) {
            return None;
        }
        point = trial;
        orientation = trial_orientation;
        reached = r;
        increment = (increment * 1.5).min(radius / 64.);
    }
    Some(point)
}

/// A bounded local continuation, not a general certified offset solver.
/// Both directions must find the same root. Every station used by fitting
/// corrects inside one stored bracket, preserving the accepted Jacobian sign.
pub(super) struct Trace {
    fs: [FaceId; 2],
    constraints: BTreeSet<FaceId>,
    ends: [Vec3; 2],
    radius: f64,
    points: Vec<Vec3>,
    determinant_sign: f64,
    sections: Vec<openkernel_geom::ChartPoint>,
}
impl Trace {
    #[cfg(test)]
    fn new(
        body: &Body,
        fs: [FaceId; 2],
        constraints: BTreeSet<FaceId>,
        ends: [Vec3; 2],
        radius: f64,
    ) -> Result<Self> {
        Self::with_extent(body, fs, constraints, ends, radius, 4. * radius)
    }
    #[cfg(test)]
    fn with_extent(
        body: &Body,
        fs: [FaceId; 2],
        constraints: BTreeSet<FaceId>,
        ends: [Vec3; 2],
        radius: f64,
        extent: f64,
    ) -> Result<Self> {
        Self::with_route(body, fs, constraints, ends, radius, extent, Ok(None))
    }
    fn with_route(
        body: &Body,
        fs: [FaceId; 2],
        constraints: BTreeSet<FaceId>,
        ends: [Vec3; 2],
        radius: f64,
        extent: f64,
        route: Result<Option<f64>>,
    ) -> Result<Self> {
        let mut trace = Self {
            fs,
            constraints,
            ends,
            radius,
            points: Vec::new(),
            sections: Vec::new(),
            determinant_sign: {
                let axis = need((ends[1] - ends[0]).normalized(), "centre axis")?;
                let ns = fs.map(|f| {
                    support(body, f).and_then(|s| need(s.normal_near(ends[0]), "centre normal"))
                });
                let [a, b] = ns;
                let det = a?.cross(b?).dot(axis);
                if !det.is_finite() || det.abs() < 1e-5 {
                    return Err("singular centre endpoint".into());
                }
                det.signum()
            },
        };
        let length = ends[0].distance(ends[1]);
        if !length.is_finite()
            || length <= body.res_linear()
            || !extent.is_finite()
            || length > extent
        {
            return Err("nonlocal centre guide".into());
        }
        let axis = need((ends[1] - ends[0]).normalized(), "centre section direction")?;
        let [a, b] = fs.map(|f| {
            support(body, f).and_then(|s| need(s.normal_near(ends[1]), "last section normal"))
        });
        if a?.cross(b?).dot(axis) * trace.determinant_sign < 0. {
            trace.split_sections(body, extent, route?)?;
            return Ok(trace);
        }
        // Predict in the section plane before correcting. The axial travel
        // is not a Newton correction and must not spend the radius-sized
        // correction trust region on a long, nearly straight centre rail.
        // Refine failed traces instead of preallocating by length / radius.
        // The total work remains bounded, including rejected attempts.
        let mut remaining = 4096;
        let mut count = 128;
        while count <= remaining {
            remaining -= count;
            if let Ok(points) = trace.continue_points(body, count) {
                trace.points = points;
                return Ok(trace);
            }
            count *= 2;
        }
        Err("centre continuation work limit".into())
    }
    fn continue_points(&self, body: &Body, count: usize) -> Result<Vec<Vec3>> {
        let ends = self.ends;
        let length = ends[0].distance(ends[1]);
        let mut forward = vec![ends[0]];
        let mut reverse = vec![ends[1]];
        for i in 1..=count {
            let u = i as f64 / count as f64;
            let p = self.correct(body, u, *forward.last().unwrap())?;
            if p.distance(*forward.last().unwrap()) > 4. * length / count as f64 {
                return Err("discontinuous centre continuation".into());
            }
            forward.push(p);
            let p = self.correct(body, 1. - u, *reverse.last().unwrap())?;
            if p.distance(*reverse.last().unwrap()) > 4. * length / count as f64 {
                return Err("discontinuous reverse continuation".into());
            }
            reverse.push(p);
        }
        reverse.reverse();
        for i in 0..=count {
            if forward[i].distance(reverse[i]) > 0.01 * body.res_linear() {
                return Err("ambiguous centre continuation".into());
            }
        }
        if forward[count].distance(ends[1]) > 0.01 * body.res_linear()
            || reverse[0].distance(ends[0]) > 0.01 * body.res_linear()
        {
            return Err("centre endpoint mismatch".into());
        }
        Ok(forward)
    }
    pub(super) fn at(&self, body: &Body, u: f64) -> Option<Vec3> {
        if !u.is_finite() || !(0. ..=1.).contains(&u) {
            return None;
        }
        if !self.sections.is_empty() {
            return self.chart_at(body, u);
        }
        let x = u * (self.points.len() - 1) as f64;
        let k = (x.floor() as usize).min(self.points.len() - 2);
        let seed = self.points[k].lerp(self.points[k + 1], x - k as f64);
        let c = self.correct(body, u, seed).ok()?;
        let width = self.points[k].distance(self.points[k + 1]);
        (c.distance(seed) <= width.max(body.res_linear())
            && c.distance(self.points[k]) <= 2. * width.max(body.res_linear())
            && c.distance(self.points[k + 1]) <= 2. * width.max(body.res_linear()))
        .then_some(c)
    }
    fn correct(&self, body: &Body, u: f64, seed: Vec3) -> Result<Vec3> {
        let axis = need((self.ends[1] - self.ends[0]).normalized(), "centre section")?;
        let plane = self.ends[0].lerp(self.ends[1], u);
        self.correct_section(body, plane, axis, self.determinant_sign, seed)
    }
    fn correct_section(
        &self,
        body: &Body,
        plane: Vec3,
        axis: Vec3,
        orientation: f64,
        seed: Vec3,
    ) -> Result<Vec3> {
        let mut c = seed + axis * (plane - seed).dot(axis);
        let tolerance = 0.01 * body.res_linear();
        let mut converged = false;
        let mut determinant = None::<f64>;
        for _ in 0..40 {
            let mut rows = [axis; 3];
            let mut rhs = [(plane - c).dot(axis); 3];
            for i in 0..2 {
                let (d, n) = support(body, self.fs[i])?.distance_and_normal(c);
                rows[i] = need(n, "centre normal")?;
                rhs[i] = -self.radius
                    * need(body.face_orientation(self.fs[i]), "support orientation")?.sign()
                    - d;
            }
            let det = rows[0].cross(rows[1]).dot(axis);
            if !c.is_finite()
                || !rows.iter().all(|n| n.is_finite())
                || !rhs.iter().all(|x| x.is_finite())
                || !det.is_finite()
                || det * orientation < 1e-5
                || determinant.is_some_and(|d| d * det <= 0.)
            {
                return Err("singular centre section".into());
            }
            determinant = Some(det);
            let step = super::solve(rows, rhs).ok_or(Failure::Overflow)?;
            if !step.is_finite() || step.norm() > self.radius {
                return Err("nonlocal centre correction".into());
            }
            c += step;
            if step.norm()
                < (body.res_linear() * 1e-6).max(32. * f64::EPSILON * c.norm().max(self.radius))
            {
                converged = true;
                break;
            }
        }
        if !converged || !c.is_finite() || (c - plane).dot(axis).abs() > tolerance {
            return Err("unconverged centre section".into());
        }
        let ns = self
            .fs
            .map(|f| support(body, f).and_then(|s| need(s.normal_near(c), "final centre normal")));
        let [a, b] = ns;
        let det = a?.cross(b?).dot(axis);
        if !det.is_finite() || det * orientation < 1e-5 {
            return Err("centre branch orientation changed".into());
        }
        for f in &self.constraints {
            let s = support(body, *f)?;
            let sign = need(body.face_orientation(*f), "support orientation")?.sign();
            let residual = s.signed_distance(c) * sign + self.radius;
            if !residual.is_finite()
                || residual > tolerance
                || self.fs.contains(f) && residual.abs() > tolerance
            {
                return Err("infeasible centre section".into());
            }
            if let Surface::Nurbs(patch) = s {
                let (u, v) = patch.parameters_of(c);
                let d = patch.derivs2(u, v);
                let n = need(patch.normal(u, v), "regular rolling normal")?;
                let offset = c - d.first.point;
                if (offset - n * offset.dot(n)).norm() > tolerance {
                    return Err("non-normal rolling contact".into());
                }
                let a = d.first.du;
                let b = d.first.dv;
                let aa = a.norm_squared();
                let bb = b.norm_squared();
                let ab = a.dot(b);
                let metric = aa * bb - ab * ab;
                let h = self.radius * sign;
                let e = aa + h * n.dot(d.duu);
                let g = bb + h * n.dot(d.dvv);
                let f = ab + h * n.dot(d.duv);
                let offset_metric = e * g - f * f;
                if !metric.is_finite()
                    || metric <= 1e-18 * aa * bb
                    || !offset_metric.is_finite()
                    || offset_metric <= 1e-5 * metric
                    || self
                        .ends
                        .iter()
                        .any(|&p| s.normal_near(p).map_or(true, |m| m.dot(n) <= 0.5))
                {
                    return Err("singular or disconnected rolling offset".into());
                }
            }
            if let openkernel_geom::Surface::Torus(t) = s {
                let q = c - t.centre;
                let radial = q - t.axis * q.dot(t.axis);
                // Stay on the regular outer sheet of the same ring torus.
                if radial.norm() <= t.major_radius * 0.5 {
                    return Err("unsupported inner torus sheet".into());
                }
                let n = need(s.normal_near(c), "regular torus normal")?;
                if self
                    .ends
                    .iter()
                    .any(|&p| s.normal_near(p).map_or(true, |m| m.dot(n) <= 0.5))
                {
                    return Err("disconnected torus sheet".into());
                }
            }
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::Sphere;
    use openkernel_topo::BodyKind;
    fn supports() -> (Body, [FaceId; 2], [Vec3; 2]) {
        let mut body = Body::new(BodyKind::Solid);
        let void = body.add_shell(body.exterior());
        let region = body.add_region(true);
        let solid = body.add_shell(region);
        let fs = [-1., 1.].map(|x| {
            let s = body.add_surface(
                Sphere::new(Vec3::X * x, 3., Vec3::Z, Vec3::X).unwrap(),
                Sense::Positive,
            );
            body.add_face(Some(s), Sense::Positive, void, solid)
        });
        let rho = (2.8_f64.powi(2) - 1.).sqrt();
        let ends = [-0.02_f64, 0.02].map(|a| Vec3::new(0., rho * a.cos(), rho * a.sin()));
        (body, fs, ends)
    }
    #[test]
    fn acute_corner_continuation_requires_the_same_signed_root() {
        use openkernel_geom::Plane;
        for scale in [0.1, 1., 10.] {
            let (mut body, fs, _) = supports();
            let template = body.face(fs[0]).clone();
            let normals = [
                Vec3::X,
                Vec3::Y,
                (-Vec3::X + Vec3::Z * 0.1).normalized().unwrap(),
            ];
            let contacts = normals
                .map(|n| {
                    let tangent = n.cross(Vec3::Y).normalized().unwrap_or(Vec3::X);
                    let surface = body
                        .add_surface(Plane::new(Vec3::ZERO, n, tangent).unwrap(), Sense::Positive);
                    let f = body.add_face(
                        Some(surface),
                        Sense::Positive,
                        template.front_shell,
                        template.back_shell,
                    );
                    (f, Vec3::ZERO)
                })
                .into_iter()
                .collect();
            let p = body.add_point(Vec3::ZERO);
            let vertex = body.add_vertex(p);
            let radius = 0.2 * scale;
            let centre = super::super::solve(normals, [-radius; 3]).unwrap();
            assert!(centre.norm() > 4. * radius);
            let mut ball = Corner {
                centre,
                contacts,
                side: -1.,
                radius,
                seam: None,
            };
            assert!(continued_corner(&body, vertex, &ball, radius));
            ball.centre += Vec3::Z * radius;
            assert!(!continued_corner(&body, vertex, &ball, radius));
        }
    }

    #[test]
    fn arbitrary_nurbs_support_is_not_a_generated_rolling_carrier() {
        use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
        let (mut body, fs, _) = supports();
        let direction = NurbsDirection {
            degree: 1,
            knots: KnotVector::new(vec![0., 0., 1., 1.]).unwrap(),
            count: 2,
        };
        let patch = NurbsSurface::new(
            direction.clone(),
            direction,
            vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::X + Vec3::Y],
            None,
        )
        .unwrap();
        let template = body.face(fs[0]).clone();
        let surface = body.add_surface(patch, Sense::Positive);
        body.add_face(
            Some(surface),
            Sense::Positive,
            template.front_shell,
            template.back_shell,
        );
        assert!(matches!(
            round(
                &body,
                &BTreeSet::new(),
                0.2,
                &BTreeSet::new(),
                &BTreeSet::new()
            ),
            Err(Failure::Unsupported(
                "unsupported local offset configuration"
            ))
        ));
    }

    #[test]
    fn folded_elliptic_offset_path_uses_separate_section_charts() {
        use openkernel_geom::{Cylinder, Plane};
        use std::f64::consts::PI;
        for scale in [0.1, 1., 10.] {
            let mut body = Body::new(BodyKind::Solid);
            body.set_resolution(1000. * scale, 1e-8 * scale).unwrap();
            let void = body.add_shell(body.exterior());
            let region = body.add_region(true);
            let solid = body.add_shell(region);
            let origin = Vec3::new(7., -3., 2.) * scale;
            let slope = 8_f64.sqrt();
            let normal = Vec3::new(-slope, 0., 1.).normalized().unwrap();
            let plane = body.add_surface(
                Plane::new(origin, normal, Vec3::Y).unwrap(),
                Sense::Positive,
            );
            let cylinder = body.add_surface(
                Cylinder::new(origin, Vec3::Z, 3. * scale, Vec3::X).unwrap(),
                Sense::Positive,
            );
            let fs =
                [plane, cylinder].map(|s| body.add_face(Some(s), Sense::Positive, void, solid));
            let radius = 0.2 * scale;
            let rho = 3. * scale - radius;
            let expected = |theta: f64| {
                origin
                    + Vec3::new(
                        rho * theta.cos(),
                        rho * theta.sin(),
                        slope * rho * theta.cos() - 3. * radius,
                    )
            };
            let ends = [-PI / 3., PI / 6.].map(expected);
            let axis = (ends[1] - ends[0]).normalized().unwrap();
            let determinants = ends.map(|p| {
                support(&body, fs[0])
                    .unwrap()
                    .normal_near(p)
                    .unwrap()
                    .cross(support(&body, fs[1]).unwrap().normal_near(p).unwrap())
                    .dot(axis)
            });
            assert!(determinants[0] * determinants[1] < 0.);
            // The maximum speed 3*rho bounds this quarter-turn arc and
            // excludes the other, three-quarter-turn route around the loop.
            let extent = 1.5 * PI * rho;
            let trace =
                Trace::with_extent(&body, fs, fs.into_iter().collect(), ends, radius, extent)
                    .unwrap();
            let tolerance = 0.01 * body.res_linear();
            for u in [0., 1., 0.5, 0.17, 0.91, 0.001] {
                let p = trace.at(&body, u).unwrap();
                let delta = p - origin;
                let theta = delta.y.atan2(delta.x);
                assert!((-PI / 3. - 1e-12..=PI / 6. + 1e-12).contains(&theta));
                assert!(p.distance(expected(theta)) <= tolerance);
                let tangent = Vec3::new(-theta.sin(), theta.cos(), -slope * theta.sin())
                    .normalized()
                    .unwrap();
                assert!(trace.direction_at(&body, u).unwrap().dot(tangent) > 1. - 1e-12);
                for f in fs {
                    assert!(
                        (support(&body, f).unwrap().signed_distance(p) + radius).abs() <= tolerance
                    );
                }
            }
            assert!(trace.at(&body, 0.).unwrap().distance(ends[0]) <= tolerance);
            assert!(trace.at(&body, 1.).unwrap().distance(ends[1]) <= tolerance);
            let domain = trace.sections.last().unwrap().t;
            for triple in trace.sections.windows(3) {
                let u = triple[1].t / domain;
                let h =
                    ((triple[1].t - triple[0].t).min(triple[2].t - triple[1].t) / domain) * 1e-5;
                let at = trace.at(&body, u).unwrap();
                let before = (at - trace.at(&body, u - h).unwrap()) / h;
                let after = (trace.at(&body, u + h).unwrap() - at) / h;
                assert!(before.distance(after) <= 2e-5 * before.norm().max(after.norm()));
            }
            let whole_loop_bound = 6. * PI * rho;
            assert!(matches!(
                Trace::with_extent(
                    &body,
                    fs,
                    fs.into_iter().collect(),
                    ends,
                    radius,
                    whole_loop_bound
                ),
                Err(Failure::Unsupported("ambiguous split section routes"))
            ));
            // An inherited orientation may select the longer route; never
            // substitute a shortest-path preference for source provenance.
            let longer = Trace::with_route(
                &body,
                fs,
                fs.into_iter().collect(),
                ends,
                radius,
                whole_loop_bound,
                Ok(Some(-1.)),
            )
            .unwrap();
            let middle = longer.at(&body, 0.5).unwrap() - origin;
            let angle = middle.y.atan2(middle.x);
            assert!(!(-PI / 3. ..=PI / 6.).contains(&angle));
        }
    }

    #[test]
    fn checked_trace_reuses_one_root_for_out_of_order_station_queries() {
        let (body, fs, ends) = supports();
        let trace = Trace::new(&body, fs, fs.into_iter().collect(), ends, 0.2).unwrap();
        for u in [1., 0., 0.75, 0.125, 0.99, 0.5] {
            let c = trace.at(&body, u).unwrap();
            for f in fs {
                assert!(
                    (support(&body, f).unwrap().signed_distance(c) + 0.2).abs()
                        < 0.01 * body.res_linear()
                );
            }
        }
        assert!(trace.at(&body, f64::NAN).is_none());
        assert!(trace.at(&body, -0.1).is_none());
        assert!(trace.at(&body, 0.).unwrap().distance(ends[0]) < 0.01 * body.res_linear());
        assert!(trace.at(&body, 1.).unwrap().distance(ends[1]) < 0.01 * body.res_linear());
    }
    #[test]
    fn long_straight_offset_rails_do_not_spend_newton_budget_on_axial_travel() {
        use openkernel_geom::Cylinder;
        for scale in [0.1, 1., 10.] {
            for tilted in [false, true] {
                let mut body = Body::new(BodyKind::Solid);
                body.set_resolution(1000. * scale, 1e-8 * scale).unwrap();
                let void = body.add_shell(body.exterior());
                let region = body.add_region(true);
                let solid = body.add_shell(region);
                let axis = if tilted {
                    Vec3::new(0.2, 0.3, 0.9).normalized().unwrap()
                } else {
                    Vec3::Z
                };
                let x = axis.cross(Vec3::Y).normalized().unwrap();
                let y = axis.cross(x);
                let shift = Vec3::new(7., -3., 2.) * scale;
                let fs = [-1., 1.].map(|side| {
                    let surface = body.add_surface(
                        Cylinder::new(shift + x * (side * scale), axis, 3. * scale, x).unwrap(),
                        Sense::Positive,
                    );
                    body.add_face(Some(surface), Sense::Positive, void, solid)
                });
                let radius = 0.001 * scale;
                let rho = ((3. * scale - radius).powi(2) - scale * scale).sqrt();
                let ends = [-20., 20.].map(|z| shift + y * rho + axis * (z * scale));
                assert!(ends[0].distance(ends[1]) > 128. * radius);
                let trace = Trace::with_extent(
                    &body,
                    fs,
                    fs.into_iter().collect(),
                    ends,
                    radius,
                    41. * scale,
                )
                .unwrap();
                assert_eq!(trace.points.len(), 129);
                for u in [0., 1., 0.5, 0.17, 0.91, 0.001] {
                    let point = trace.at(&body, u).unwrap();
                    assert!(point.distance(ends[0].lerp(ends[1], u)) < 0.01 * body.res_linear());
                    for f in fs {
                        assert!(
                            (support(&body, f).unwrap().signed_distance(point) + radius).abs()
                                < 0.01 * body.res_linear()
                        );
                    }
                }
                let mut wrong = ends;
                wrong[1] += y * radius;
                assert!(Trace::with_extent(
                    &body,
                    fs,
                    fs.into_iter().collect(),
                    wrong,
                    radius,
                    41. * scale,
                )
                .is_err());
            }
        }
    }

    #[test]
    fn trace_rejects_nonlocal_and_infeasible_sections() {
        let (mut body, fs, mut ends) = supports();
        ends[1] = -ends[1];
        assert!(Trace::new(&body, fs, fs.into_iter().collect(), ends, 0.2).is_err());
        let (_, _, ends) = supports();
        let template = body.face(fs[0]).clone();
        let s = body.add_surface(
            Sphere::new(Vec3::ZERO, 0.1, Vec3::Z, Vec3::X).unwrap(),
            Sense::Positive,
        );
        let extra = body.add_face(
            Some(s),
            Sense::Positive,
            template.front_shell,
            template.back_shell,
        );
        assert!(Trace::new(&body, fs, BTreeSet::from([fs[0], fs[1], extra]), ends, 0.2).is_err());
    }
}
