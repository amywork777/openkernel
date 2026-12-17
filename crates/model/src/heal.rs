//! Conservative, transactional native repairs of imported boundary models.
mod curves;
mod surfaces;
mod vertices;
use crate::{mass_properties, ModelError};
use openkernel_geom::{Curve, SpCurve, Surface};
use openkernel_topo::{check, Body, EdgeId, EntityRef, Fault, FaultCode, FinId, Sense};

/// Explicit geometric budgets in model units. No file-specific rules are used.
#[derive(Clone, Copy, Debug)]
pub struct HealOptions {
    pub tolerance: f64,
    pub tiny_edge: f64,
    pub sliver_width: f64,
    pub rebuild_pcurves: bool,
}
impl Default for HealOptions {
    fn default() -> Self {
        Self {
            tolerance: 1e-7,
            tiny_edge: 1e-7,
            sliver_width: 1e-7,
            rebuild_pcurves: true,
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct HealReport {
    pub before_faults: Vec<Fault>,
    pub after_faults: Vec<Fault>,
    pub sewn_edges: usize,
    pub welded_vertices: usize,
    pub merged_tiny_edges: usize,
    pub merged_sliver_faces: usize,
    pub repaired_orientations: usize,
    pub split_vertices: usize,
    pub split_edge_fans: usize,
    pub split_shells: usize,
    pub reparameterized_splines: usize,
    pub reconstructed_splines: usize,
    pub rebuilt_pcurves: usize,
    pub rejected_repairs: usize,
}
/// Returned bodies can still have unresolved faults; consult `report.after_faults`.
/// The input is never modified. Each accepted edit must not introduce faults.
pub struct HealedBody {
    pub body: Body,
    pub report: HealReport,
}

fn acceptable(before: &[Fault], body: &Body) -> bool {
    check(body).iter().all(|f| {
        before
            .iter()
            .any(|old| old.code == f.code && old.entity == f.entity)
    })
}
fn compatible_lines(body: &Body, a: EdgeId, b: EdgeId, tolerance: f64) -> bool {
    let (Some((Curve::Line(x), _)), Some((Curve::Line(y), _))) =
        (body.edge_curve(a), body.edge_curve(b))
    else {
        return false;
    };
    x.direction.cross(y.direction).norm() < 1e-12
        && (y.point - x.point).cross(x.direction).norm() <= tolerance
        && [a, b].iter().all(|&edge| {
            body.edge(edge).ends.is_some_and(|ends| {
                ends.iter().all(|&v| {
                    let p = body.position(v);
                    (p - x.point).cross(x.direction).norm() <= tolerance
                        && (p - y.point).cross(y.direction).norm() <= tolerance
                })
            })
        })
}

type PcurveRepair = (EdgeId, Vec<(FinId, SpCurve)>);

// Validate independent pcurve edits together. Bisect rejected batches so one
// unsupported edge cannot discard valid repairs on other edges. The common
// successful case needs one body clone/check instead of one per edge.
fn accept_pcurves(
    body: &mut Body,
    repairs: &[PcurveRepair],
    options: &HealOptions,
    report: &mut HealReport,
) {
    if repairs.is_empty() {
        return;
    }
    let before = check(body);
    let mut candidate = body.clone();
    let mut count = 0;
    for (edge, curves) in repairs {
        for (fin, curve) in curves {
            let c = candidate.add_curve(curve.clone(), Sense::Positive);
            candidate.set_fin_curve(*fin, Some(c));
            count += 1;
        }
        let old = candidate.edge(*edge).curve;
        candidate.set_edge_curve(*edge, None);
        if let Some(c) = old {
            candidate.discard_if_unused(c);
        }
        candidate
            .set_edge_tolerance(
                *edge,
                Some(options.tolerance.max(candidate.edge_tolerance(*edge))),
            )
            .expect("validated positive tolerance");
    }
    let intervals = repairs.iter().all(|(e, _)| {
        candidate.edge_interval(*e).is_some()
            && candidate
                .edge(*e)
                .fins
                .iter()
                .all(|&f| candidate.fin_interval(f).is_some())
    });
    if intervals && acceptable(&before, &candidate) {
        *body = candidate;
        report.rebuilt_pcurves += count;
    } else if repairs.len() == 1 {
        report.rejected_repairs += 1;
    } else {
        let middle = repairs.len() / 2;
        accept_pcurves(body, &repairs[..middle], options, report);
        accept_pcurves(body, &repairs[middle..], options, report);
    }
}

/// Repair disconnected loop corners, bounded line/circle/spline edge gaps,
/// redundant collinear tiny edges,
/// coplanar slivers, disconnected vertex fans, reversed orientation, ill-scaled
/// spline parameters, reconstructible analytic trims and absent fin pcurves.
/// Non-coplanar sliver removal is unsupported. Validity is reported, never assumed.
pub fn heal_body(input: &Body, options: &HealOptions) -> Result<HealedBody, ModelError> {
    if [options.tolerance, options.tiny_edge, options.sliver_width]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.)
    {
        return Err(ModelError::BadProfile(
            "healing budgets must be finite and positive",
        ));
    }
    let mut body = input.clone();
    let mut report = HealReport {
        before_faults: check(input),
        ..Default::default()
    };
    vertices::stitch(&mut body, options, &mut report);
    // An overused edge can identify otherwise independent closed face fans.
    // Both endpoints must agree on the pairing before any topology changes.
    for fault in check(&body) {
        let (FaultCode::EdgeNotManifold, Some(EntityRef::Edge(edge))) = (fault.code, fault.entity)
        else {
            continue;
        };
        let before = check(&body);
        let mut candidate = body.clone();
        let Ok(count) = candidate.split_edge_fans(edge) else {
            continue;
        };
        let split = candidate
            .edge(edge)
            .ends
            .into_iter()
            .flatten()
            .map(|v| candidate.split_vertex_fans(v).unwrap_or(0))
            .sum::<usize>();
        if count > 0 && check(&candidate).len() < before.len() && acceptable(&before, &candidate) {
            body = candidate;
            report.split_edge_fans += count;
            report.split_vertices += split;
        } else if count > 0 {
            report.rejected_repairs += 1;
        }
    }

    // Multiple pinches can be coupled by the shell's Euler characteristic.
    // Validate the complete fan split transaction, not its odd intermediate
    // vertex counts. If the batch is unsupported, retain independent repairs.
    let vertices = report
        .before_faults
        .iter()
        .filter_map(|f| match (f.code, f.entity) {
            (FaultCode::VertexNotManifold, Some(EntityRef::Vertex(v))) => Some(v),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut candidate = body.clone();
    let count = vertices
        .iter()
        .map(|&v| candidate.split_vertex_fans(v).unwrap_or(0))
        .sum::<usize>();
    if count > 0 && acceptable(&report.before_faults, &candidate) {
        body = candidate;
        report.split_vertices += count;
    } else {
        for vertex in vertices {
            let before = check(&body);
            let mut candidate = body.clone();
            if let Ok(count) = candidate.split_vertex_fans(vertex) {
                if count > 0 && acceptable(&before, &candidate) {
                    body = candidate;
                    report.split_vertices += count;
                }
            }
        }
    }
    // A geometrically closed spline can arrive with a nonperiodic chart.
    // Certify the full seam before recovering the missing parameter wrap.
    let before = check(&body);
    let chart_faces = before
        .iter()
        .filter_map(|fault| match (fault.code, fault.entity) {
            (FaultCode::LoopOrientation, Some(EntityRef::Face(face))) => Some(face),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>();
    let mut chart_curves = std::collections::BTreeMap::new();
    for edge in body.edges() {
        let e = body.edge(edge);
        if !e
            .fins
            .iter()
            .any(|&f| chart_faces.contains(&body.fin_face(f)))
        {
            continue;
        }
        let (Some(id), Some([a, b]), Some(interval)) = (e.curve, e.ends, body.edge_interval(edge))
        else {
            continue;
        };
        let c = body.curve(id);
        if a == b || (interval.end - interval.start) * c.sense.sign() >= 0. {
            continue;
        }
        let Some(Curve::Nurbs(n)) = c.def.as_basic() else {
            continue;
        };
        if let Some(n) = curves::periodic_chart(n, options.tolerance.min(body.res_linear())) {
            chart_curves.insert(id, n);
        }
    }
    if !chart_curves.is_empty() {
        // Shared carriers can couple several faulty loops. Validate their
        // chart recovery together before trying independent changes.
        let mut candidate = body.clone();
        for (&id, n) in &chart_curves {
            candidate.set_curve_geometry(id, n.clone());
        }
        if acceptable(&before, &candidate) && check(&candidate).len() < before.len() {
            body = candidate;
            report.reparameterized_splines += chart_curves.len();
        } else {
            for (id, n) in chart_curves {
                let before = check(&body);
                let mut candidate = body.clone();
                candidate.set_curve_geometry(id, n);
                if acceptable(&before, &candidate) && check(&candidate).len() < before.len() {
                    body = candidate;
                    report.reparameterized_splines += 1;
                } else {
                    report.rejected_repairs += 1;
                }
            }
        }
    }
    let chart_surfaces = check(&body)
        .into_iter()
        .filter_map(|fault| {
            let (FaultCode::LoopOrientation, Some(EntityRef::Face(face))) =
                (fault.code, fault.entity)
            else {
                return None;
            };
            body.face(face).surface
        })
        .collect::<std::collections::BTreeSet<_>>();
    for surface in chart_surfaces {
        let Some(Surface::Nurbs(net)) = body.surface(surface).def.as_basic() else {
            continue;
        };
        let Some(net) = surfaces::periodic_chart(net, options.tolerance.min(body.res_linear()))
        else {
            continue;
        };
        let before = check(&body);
        let mut candidate = body.clone();
        candidate.set_surface_geometry(surface, net);
        if acceptable(&before, &candidate) && check(&candidate).len() < before.len() {
            body = candidate;
            report.reparameterized_splines += 1;
        } else {
            report.rejected_repairs += 1;
        }
    }
    // Fix a surface sense only when it resolves an existing orientation fault.
    let orientation = check(&body);
    for fault in orientation {
        let (FaultCode::LoopOrientation, Some(EntityRef::Face(face))) = (fault.code, fault.entity)
        else {
            continue;
        };
        let before = check(&body);
        let mut candidate = body.clone();
        let held = candidate.face(face).clone();
        candidate.set_face_surface(face, held.surface, held.sense.flipped());
        if check(&candidate).len() < before.len() && acceptable(&before, &candidate) {
            body = candidate;
            report.repaired_orientations += 1;
        } else {
            report.rejected_repairs += 1;
        }
    }
    // Pair complete boundary spans only after a whole-curve deviation bound.
    let mut origins = body
        .vertices()
        .map(|v| (v, vec![body.position(v)]))
        .collect::<std::collections::BTreeMap<_, _>>();
    let edges = body.edges().collect::<Vec<_>>();
    for (i, &a) in edges.iter().enumerate() {
        if !body.contains(a) || body.edge(a).fins.len() != 1 {
            continue;
        }
        for &b in &edges[i + 1..] {
            if !body.contains(b) || body.edge(b).fins.len() != 1 {
                continue;
            }
            let (Some(aa), Some(bb)) = (body.edge(a).ends, body.edge(b).ends) else {
                continue;
            };
            let near = |reversed: bool| {
                (0..2).all(|j| {
                    body.position(aa[j])
                        .distance(body.position(bb[if reversed { 1 - j } else { j }]))
                        <= options.tolerance
                })
            };
            let reversed = if near(false) {
                false
            } else if near(true) {
                true
            } else {
                continue;
            };
            let (Some((ca, _)), Some((cb, _)), Some(ia), Some(ib)) = (
                body.edge_curve(a),
                body.edge_curve(b),
                body.edge_interval(a),
                body.edge_interval(b),
            ) else {
                continue;
            };
            let ib = if reversed {
                [ib.end, ib.start]
            } else {
                [ib.start, ib.end]
            };
            if !curves::bound(ca, [ia.start, ia.end], cb, ib)
                .is_some_and(|d| d <= options.tolerance)
            {
                continue;
            }
            if (0..2).any(|j| {
                origins[&bb[if reversed { 1 - j } else { j }]]
                    .iter()
                    .any(|&p| p.distance(body.position(aa[j])) > options.tolerance)
            }) {
                continue;
            }
            let before = check(&body);
            let mut candidate = body.clone();
            // Preserve each side's original trace. A tolerant welded edge has
            // per-fin curves, so sewing never drags one boundary onto the other.
            for edge in [a, b] {
                if let Some(id) = candidate.edge(edge).curve {
                    let c = candidate.curve(id).clone();
                    for fin in candidate.edge(edge).fins.clone() {
                        let curve =
                            candidate.add_curve(c.def.clone(), c.sense * candidate.fin(fin).sense);
                        candidate.set_fin_curve(fin, Some(curve));
                    }
                    candidate.set_edge_curve(edge, None);
                    candidate.discard_if_unused(id);
                }
                candidate
                    .set_edge_tolerance(
                        edge,
                        Some(options.tolerance.max(candidate.edge_tolerance(edge))),
                    )
                    .expect("validated positive tolerance");
            }
            if candidate.weld_boundary_edges(a, b, reversed).is_err() {
                continue;
            }
            for v in aa {
                candidate
                    .set_vertex_tolerance(
                        v,
                        Some(options.tolerance.max(candidate.vertex_tolerance(v))),
                    )
                    .expect("validated positive tolerance");
            }
            if acceptable(&before, &candidate) {
                for j in 0..2 {
                    let source = bb[if reversed { 1 - j } else { j }];
                    if source != aa[j] {
                        if let Some(points) = origins.remove(&source) {
                            origins
                                .get_mut(&aa[j])
                                .expect("retained vertex")
                                .extend(points);
                        }
                    }
                }
                body = candidate;
                report.sewn_edges += 1;
                break;
            }
            report.rejected_repairs += 1;
        }
    }
    // Normalize knot coordinates exactly, with no fit or control-point movement.
    for edge in body.edges().collect::<Vec<_>>() {
        let Some((Curve::Nurbs(n), sense)) = body.edge_curve(edge) else {
            continue;
        };
        let d = n.domain();
        if d.length() >= 1e-4 && d.length() <= 1e4 && d.low.abs() <= 1e4 {
            continue;
        }
        if n.is_periodic() {
            continue;
        }
        let before = check(&body);
        let normalized = n.clamped()?.over(0., 1.)?;
        let mut candidate = body.clone();
        let old = candidate.edge(edge).curve;
        let c = candidate.add_curve(normalized, sense);
        candidate.set_edge_curve(edge, Some(c));
        if let Some(c) = old {
            candidate.discard_if_unused(c);
        }
        if acceptable(&before, &candidate) {
            body = candidate;
            report.reparameterized_splines += 1;
        } else {
            report.rejected_repairs += 1;
        }
    }
    // Reconstruct an invalid spline trim from independent analytic supports.
    // The old spline must remain inside the explicit repair tube; this is not
    // permission to enlarge a file's uncertainty or guess missing geometry.
    let broken = check(&body)
        .into_iter()
        .filter_map(|f| match (f.code, f.entity) {
            (FaultCode::EdgeOffSurface, Some(EntityRef::Edge(e))) => Some(e),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>();
    for edge in broken {
        let (Some((Curve::Nurbs(n), _)), Some(interval)) =
            (body.edge_curve(edge), body.edge_interval(edge))
        else {
            continue;
        };
        let old = n.clone();
        let faces = body.faces_of_edge(edge);
        let [a, b] = faces.as_slice() else {
            continue;
        };
        let support = |f| {
            body.face(f)
                .surface
                .and_then(|s| body.surface(s).def.as_basic())
                .cloned()
        };
        let (Some(a), Some(b)) = (support(*a), support(*b)) else {
            continue;
        };
        if !matches!(
            (&a, &b),
            (
                Surface::Plane(_),
                Surface::Plane(_) | Surface::Cylinder(_) | Surface::Sphere(_) | Surface::Cone(_)
            ) | (
                Surface::Cylinder(_) | Surface::Sphere(_) | Surface::Cone(_),
                Surface::Plane(_)
            )
        ) {
            continue;
        }
        let window = [openkernel_math::Interval::new(-1., 1.); 2];
        let Ok(openkernel_geom::SurfaceMeeting::Curves(found)) =
            openkernel_geom::intersect_surfaces(&a, &b, window, body.res_linear())
        else {
            continue;
        };
        let before = check(&body);
        for curve in found {
            if !curves::within_support(
                &old,
                [interval.start, interval.end],
                &curve,
                options.tolerance,
            ) {
                report.rejected_repairs += 1;
                continue;
            }
            let start = old.point(interval.start);
            let direction = old.derivative(interval.start) * (interval.end - interval.start);
            let sense = if curve.derivative(curve.parameter_of(start)).dot(direction) >= 0. {
                Sense::Positive
            } else {
                Sense::Negative
            };
            let mut candidate = body.clone();
            let id = candidate.add_curve(curve.clone(), sense);
            let held = candidate.edge(edge).curve;
            candidate.set_edge_curve(edge, Some(id));
            let Some(span) = candidate.edge_interval(edge) else {
                continue;
            };
            // The reverse check excludes complementary arcs and extra turns.
            let old_curve = Curve::Nurbs(old.clone());
            if (0..=128).any(|i| {
                old_curve.distance_to(curve.point(span.at(i as f64 / 128.))) > options.tolerance
            }) {
                continue;
            }
            if let Some(id) = held {
                candidate.discard_if_unused(id);
            }
            if acceptable(&before, &candidate) && check(&candidate).len() < before.len() {
                body = candidate;
                report.reconstructed_splines += 1;
                break;
            }
            report.rejected_repairs += 1;
        }
    }
    // A degree-two collinear corner has an exact straight replacement.
    for vertex in body.vertices().collect::<Vec<_>>() {
        if !body.contains(vertex) {
            continue;
        }
        let incident = body
            .edges()
            .filter(|&e| body.edge(e).ends.is_some_and(|v| v.contains(&vertex)))
            .collect::<Vec<_>>();
        let [a, b] = incident.as_slice() else {
            continue;
        };
        let tiny = |e| {
            body.edge(e).ends.is_some_and(|v| {
                body.position(v[0]).distance(body.position(v[1])) <= options.tiny_edge
            })
        };
        if !(tiny(*a) || tiny(*b)) || !compatible_lines(&body, *a, *b, options.tolerance) {
            continue;
        }
        let before = check(&body);
        let mut candidate = body.clone();
        if candidate.join_edges(vertex).is_err() {
            continue;
        }
        if acceptable(&before, &candidate) {
            body = candidate;
            report.merged_tiny_edges += 1;
        } else {
            report.rejected_repairs += 1;
        }
    }
    // Remove only coplanar split faces, never an actual thin wall or bevel.
    let mut sliver_measures = std::collections::BTreeMap::new();
    for edge in body.edges().collect::<Vec<_>>() {
        if !body.contains(edge) {
            continue;
        }
        let fins = body.edge(edge).fins.clone();
        let [a, b] = fins.as_slice() else { continue };
        let (f, g) = (body.fin_face(*a), body.fin_face(*b));
        if f == g {
            continue;
        }
        let plane = |f| {
            body.face(f)
                .surface
                .and_then(|s| body.surface(s).def.as_basic())
        };
        let (Some(Surface::Plane(p)), Some(Surface::Plane(q))) = (plane(f), plane(g)) else {
            continue;
        };
        if p.normal.cross(q.normal).norm() > 1e-12
            || (p.point - q.point).dot(p.normal).abs() > 1e-14
        {
            continue;
        }
        let mut thin = |f| {
            *sliver_measures.entry(f).or_insert_with(|| {
                let Ok(sheet) = crate::extract_sheet(&body, &[f]) else {
                    return false;
                };
                let Ok(m) = mass_properties(&sheet) else {
                    return false;
                };
                let perimeter: f64 = sheet
                    .edges()
                    .filter_map(|e| {
                        sheet
                            .edge(e)
                            .ends
                            .map(|v| sheet.position(v[0]).distance(sheet.position(v[1])))
                    })
                    .sum();
                perimeter > 0. && 2. * m.area / perimeter <= options.sliver_width
            })
        };
        if !thin(f) && !thin(g) {
            continue;
        }
        let before = check(&body);
        let mut candidate = body.clone();
        if candidate.kill_edge_face(edge).is_err() {
            continue;
        }
        if acceptable(&before, &candidate) {
            body = candidate;
            report.merged_sliver_faces += 1;
            // A merged face has a new area and perimeter. Its old thinness
            // must never trigger another merge. Other faces are unchanged.
            sliver_measures.remove(&f);
            sliver_measures.remove(&g);
        } else {
            report.rejected_repairs += 1;
        }
    }
    // Sewing can leave several disjoint sheet components in one imported shell.
    // Separate those components without moving geometry or inferring solids.
    for fault in check(&body) {
        let (FaultCode::ShellNotConnected, Some(EntityRef::Shell(shell))) =
            (fault.code, fault.entity)
        else {
            continue;
        };
        let before = check(&body);
        let mut candidate = body.clone();
        if let Ok(count) = candidate.split_sheet_shell(shell) {
            if count > 0
                && check(&candidate).len() < before.len()
                && acceptable(&before, &candidate)
            {
                body = candidate;
                report.split_shells += count;
            } else if count > 0 {
                report.rejected_repairs += 1;
            }
        }
    }
    // Region membership identifies outward exterior shells and inward cavity
    // shells independently. A positive total volume can hide a reversed void.
    if check(&body).is_empty() {
        if let Ok(volumes) = crate::mass::face_volumes(&body) {
            let contributions = body
                .faces()
                .zip(volumes)
                .collect::<std::collections::BTreeMap<_, _>>();
            for shell in body.shells().collect::<Vec<_>>() {
                let region = body.shell(shell).region;
                if body.region(region).solid {
                    continue;
                }
                let faces = body
                    .faces()
                    .filter(|&f| {
                        let face = body.face(f);
                        face.front_shell == shell
                            && body.region(body.shell(face.back_shell).region).solid
                    })
                    .collect::<Vec<_>>();
                if faces.is_empty() || faces.len() != body.shell(shell).faces.len() {
                    continue;
                }
                let sum: f64 = faces.iter().map(|f| contributions[f]).sum();
                let magnitude: f64 = faces.iter().map(|f| contributions[f].abs()).sum();
                let outward = region == body.exterior();
                if (if outward { -sum } else { sum }) <= magnitude * 1e-10 {
                    continue;
                }
                let mut candidate = body.clone();
                for face in faces {
                    candidate.reverse_face_orientation(face);
                }
                if check(&candidate).is_empty() {
                    body = candidate;
                    report.repaired_orientations += 1;
                }
            }
        }
    }
    if options.rebuild_pcurves {
        let mut repairs = Vec::new();
        for edge in body.edges().collect::<Vec<_>>() {
            let fins = body.edge(edge).fins.clone();
            if fins.iter().all(|&f| body.fin(f).curve.is_some()) {
                continue;
            }
            let (Some((curve, _)), Some(interval)) =
                (body.edge_curve(edge), body.edge_interval(edge))
            else {
                continue;
            };
            let mut projections = Vec::new();
            for &fin in &fins {
                if body.fin(fin).curve.is_some() {
                    continue;
                }
                let face = body.face(body.fin_face(fin));
                let Some(surface) = face.surface.and_then(|s| body.surface(s).def.as_basic())
                else {
                    break;
                };
                if (0..=32).any(|i| {
                    surface.distance_to(curve.point(interval.at(i as f64 / 32.)))
                        > options.tolerance
                }) {
                    break;
                }
                let (start, end) = if body.fin(fin).sense.is_positive() {
                    (interval.start, interval.end)
                } else {
                    (interval.end, interval.start)
                };
                let Ok(pc) = SpCurve::project(surface, curve, start, end, options.tolerance / 4.)
                else {
                    break;
                };
                projections.push((fin, pc));
            }
            let needed = fins
                .iter()
                .filter(|&&f| body.fin(f).curve.is_none())
                .count();
            if projections.len() != needed {
                report.rejected_repairs += 1;
                continue;
            }
            // Both vertex-free rings and single-vertex closed edges need a
            // periodic fit. Otherwise endpoint inversion collapses the trim
            // to a zero interval and can silently erase a face's hole.
            if body.edge(edge).ends.map_or(true, |ends| ends[0] == ends[1])
                && projections
                    .iter()
                    .any(|(_, c)| c.range().period().is_none())
            {
                report.rejected_repairs += 1;
                continue;
            }
            repairs.push((edge, projections));
        }
        accept_pcurves(&mut body, &repairs, options, &mut report);
    }
    report.after_faults = check(&body);
    Ok(HealedBody { body, report })
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::Plane;
    use openkernel_math::{Frame, Vec3};

    #[test]
    fn pcurve_batch_isolates_an_invalid_projection() {
        let mut body = crate::block(&Frame::world(), 2., 3., 4.).unwrap();
        let edges = body.edges().take(2).collect::<Vec<_>>();
        let mut repairs = Vec::new();
        for &edge in &edges {
            let (curve, _) = body.edge_curve(edge).unwrap();
            let interval = body.edge_interval(edge).unwrap();
            let curves = body
                .edge(edge)
                .fins
                .iter()
                .map(|&fin| {
                    let surface = body
                        .surface(body.face(body.fin_face(fin)).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (a, b) = if body.fin(fin).sense.is_positive() {
                        (interval.start, interval.end)
                    } else {
                        (interval.end, interval.start)
                    };
                    (fin, SpCurve::project(surface, curve, a, b, 1e-8).unwrap())
                })
                .collect();
            repairs.push((edge, curves));
        }
        let mut repairs: Vec<PcurveRepair> = repairs;
        let wrong = Plane::new(Vec3::Z * 100., Vec3::Z, Vec3::X).unwrap();
        repairs[0].1[0].1 =
            SpCurve::new(Surface::Plane(wrong), repairs[0].1[0].1.uv_curve().clone()).unwrap();
        let mut report = HealReport::default();
        accept_pcurves(&mut body, &repairs, &Default::default(), &mut report);
        assert_eq!(report.rejected_repairs, 1);
        assert_eq!(report.rebuilt_pcurves, 2);
        assert!(body.edge(edges[0]).curve.is_some());
        assert!(body.edge(edges[1]).curve.is_none());
        assert!(check(&body).is_empty());
        assert!((mass_properties(&body).unwrap().volume - 24.).abs() < 1e-10);
    }
}
