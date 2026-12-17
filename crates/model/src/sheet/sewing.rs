use super::{bad, finish, Body, BodyKind, Curve, ModelError, NurbsCurve, Sense};
use openkernel_topo::{check, EdgeId};
use std::collections::{HashMap, HashSet};

fn basis(c: &Curve) -> &Curve {
    if let Curve::Trimmed(t) = c {
        basis(t.basis())
    } else {
        c
    }
}

// Equality of the entire support, not a finite set of point samples. The
// endpoint and midpoint tests below then distinguish complementary arcs.
pub(super) fn same_support(a: &Curve, b: &Curve, eps: f64) -> bool {
    if let Some((c, error)) = super::tolerance::support_curve(basis(a), eps) {
        return same_support(&c, b, eps - error);
    }
    if let Some((c, error)) = super::tolerance::support_curve(basis(b), eps) {
        return same_support(a, &c, eps - error);
    }
    if let Curve::Sp(sp) = basis(a) {
        if let super::Surface::Plane(p) = sp.surface() {
            let uv = sp.uv_curve();
            if let Ok(c) = NurbsCurve::new(
                uv.degree(),
                uv.knots().clone(),
                uv.points()
                    .iter()
                    .map(|q| p.point + p.x_axis * q.x + p.y_axis() * q.y)
                    .collect(),
                uv.weights().map(<[f64]>::to_vec),
            ) {
                return same_support(&c.into(), b, eps);
            }
        }
    }
    if matches!(basis(b),Curve::Sp(sp) if matches!(sp.surface(),super::Surface::Plane(_))) {
        return same_support(b, a, eps);
    }
    match (basis(a), basis(b)) {
        (Curve::Circle(c), Curve::Nurbs(n)) | (Curve::Nurbs(n), Curve::Circle(c)) => {
            NurbsCurve::circle(c).is_ok_and(|c| same_support(&c.into(), &n.clone().into(), eps))
        }
        (Curve::Line(line), Curve::Nurbs(n)) | (Curve::Nurbs(n), Curve::Line(line)) => n
            .points()
            .iter()
            .all(|p| (*p - line.point).cross(line.direction).norm() <= eps),
        (Curve::Line(a), Curve::Line(b)) => {
            a.direction.cross(b.direction).norm() < 1e-12
                && (a.point - b.point).cross(a.direction).norm() <= eps
        }
        (Curve::Circle(a), Curve::Circle(b)) => {
            a.centre.distance(b.centre)
                + (a.radius - b.radius).abs()
                + 2. * a.radius.max(b.radius) * a.normal.cross(b.normal).norm()
                <= eps
        }
        (Curve::Nurbs(a), Curve::Nurbs(b)) => [b.clone(), b.reversed()].iter().any(|b| {
            let Ok(pair) = super::compatible_curves(&[a.clone(), b.clone()]) else {
                return false;
            };
            let (x, y) = (&pair[0], &pair[1]);
            let weights = |n: &NurbsCurve| {
                n.weights().map_or_else(
                    || vec![1.; n.points().len()],
                    |w| w.iter().map(|v| v / w[0]).collect::<Vec<_>>(),
                )
            };
            let delta = x
                .points()
                .iter()
                .zip(y.points())
                .map(|(p, q)| p.distance(*q))
                .fold(0., f64::max);
            let ratios: Vec<_> = weights(x)
                .iter()
                .zip(weights(y))
                .map(|(p, q)| p / q)
                .collect();
            let low = ratios.iter().copied().fold(f64::INFINITY, f64::min);
            let high = ratios.iter().copied().fold(0., f64::max);
            let diameter = y
                .points()
                .iter()
                .map(|p| 2. * p.distance(y.points()[0]))
                .fold(0., f64::max);
            // Positive rational basis functions form convex combinations.
            // Bound the change in normalized weights in physical units too.
            low > 0. && high.is_finite() && delta + diameter * ((high - low) / low) <= eps
        }),
        (a, b) => a == b,
    }
}

fn finite_curve(curve: &Curve, a: f64, b: f64) -> Option<NurbsCurve> {
    match basis(curve) {
        Curve::Line(_) => NurbsCurve::segment(curve.point(a), curve.point(b)).ok(),
        Curve::Nurbs(n) => n.unwrapped(a.min(b), a.max(b)).ok(),
        Curve::Sp(sp) => {
            let uv = sp.uv_curve();
            if uv.degree() != 1 || uv.points().len() != 2 || uv.is_rational() {
                return None;
            }
            let (a, b) = (sp.uv(a), sp.uv(b));
            if matches!(sp.surface(), super::Surface::Plane(_)) {
                return NurbsCurve::segment(
                    sp.surface().point(a.0, a.1),
                    sp.surface().point(b.0, b.1),
                )
                .ok();
            }
            let super::Surface::Nurbs(s) = sp.surface() else {
                return None;
            };
            let (along, at, lo, hi) = if a.1 == b.1 {
                (true, a.1, a.0, b.0)
            } else if a.0 == b.0 {
                (false, a.0, a.1, b.1)
            } else {
                return None;
            };
            s.iso_curve(along, at)
                .ok()?
                .unwrapped(lo.min(hi), lo.max(hi))
                .ok()
        }
        _ => None,
    }
}

pub(super) fn matching(a: &Body, ea: EdgeId, b: &Body, eb: EdgeId, eps: f64) -> Option<Sense> {
    let eps = eps.max(a.edge_tolerance(ea)).max(b.edge_tolerance(eb));
    let (ca, sa) = a.edge_curve(ea)?;
    let (cb, sb) = b.edge_curve(eb)?;
    let ia = a.edge_interval(ea)?;
    let ib = b.edge_interval(eb)?;
    if !same_support(ca, cb, eps) {
        // Imported neighbors can retain a larger native isocurve than a new
        // fill. Compare their actual finite windows by complete control nets.
        let x = finite_curve(ca, ia.start, ia.end)?;
        let y = finite_curve(cb, ib.start, ib.end)?;
        if !same_support(&x.into(), &y.into(), eps) {
            return None;
        }
    }
    match (a.edge(ea).ends, b.edge(eb).ends) {
        (None, None) => {
            let p = ca.point(ia.start);
            let t = cb.parameter_of(p);
            let da = ca.derivative(ia.start) * sa.sign();
            let db = cb.derivative(t) * sb.sign();
            Some(if da.dot(db) > 0. {
                Sense::Positive
            } else {
                Sense::Negative
            })
        }
        (Some(x), Some(y)) => {
            let same = a.position(x[0]).distance(b.position(y[0])) <= eps
                && a.position(x[1]).distance(b.position(y[1])) <= eps;
            let opposite = a.position(x[0]).distance(b.position(y[1])) <= eps
                && a.position(x[1]).distance(b.position(y[0])) <= eps;
            if !same && !opposite {
                return None;
            }
            if ca.point(ia.at(0.5)).distance(cb.point(ib.at(0.5))) > eps {
                return None;
            }
            if same && opposite {
                let da = ca.derivative(ia.start) * (ia.end - ia.start);
                let t = cb.parameter_of(ca.point(ia.start));
                let db = cb.derivative(t) * (ib.end - ib.start);
                Some(if da.dot(db) > 0. {
                    Sense::Positive
                } else {
                    Sense::Negative
                })
            } else {
                Some(if same {
                    Sense::Positive
                } else {
                    Sense::Negative
                })
            }
        }
        _ => None,
    }
}

/// Sew connected, consistently oriented sheets along complete matching edges.
/// Lines, circles and compatible NURBS are compared by their support geometry;
/// other representations must be structurally identical. Partial overlaps
/// split at coincident foreign endpoints, retaining per-fin tolerant curves.
/// Curves and per-face trim curves are retained.
/// Closed outward-oriented manifolds become solids; open ones remain sheets.
pub fn sew_sheets(sheets: &[&Body]) -> Result<Body, ModelError> {
    if sheets.is_empty()
        || sheets
            .iter()
            .any(|s| s.kind() != BodyKind::Sheet || !check(s).is_empty())
    {
        return Err(bad("expected valid sheets"));
    }
    let split = super::splitting::split(sheets)?;
    sew(&split.iter().collect::<Vec<_>>(), false)
}

fn sew(sheets: &[&Body], solid: bool) -> Result<Body, ModelError> {
    let mut body = Body::new(if solid {
        BodyKind::Solid
    } else {
        BodyKind::Sheet
    });
    let size = sheets
        .iter()
        .map(|s| s.res_size())
        .fold(body.res_size(), f64::max);
    // Do not enlarge the acceptance tolerance to weld a poor fit.
    let eps = sheets
        .iter()
        .map(|s| s.res_linear())
        .fold(body.res_linear(), f64::min);
    body.set_resolution(size, eps)
        .map_err(|_| bad("invalid sewing resolution"))?;
    let front = body.add_shell(body.exterior());
    let back = if solid {
        let region = body.add_region(true);
        body.add_shell(region)
    } else {
        front
    };
    let mut vertices = Vec::new();
    let mut candidates: Vec<(usize, EdgeId, EdgeId)> = Vec::new();
    for (si, source) in sheets.iter().enumerate() {
        let mut edges = HashMap::new();
        for face in source.faces() {
            let face = source.face(face);
            let tolerant = face.loops.iter().any(|&lp| {
                source
                    .loop_(lp)
                    .fins()
                    .iter()
                    .any(|&f| source.edge(source.fin(f).edge).tolerance.is_some())
            });
            let surface = face.surface.map(|id| {
                let s = source.surface(id);
                // Identical carriers must share an entity: an SP-curve at the
                // seam otherwise has two indistinguishable XT support owners.
                // Tolerant fins instead retain distinct face-owned carriers
                // for the paired STEP traces, even on coincident supports.
                let existing = body.surfaces().find(|&id| {
                    !tolerant
                        && body.surface(id).sense == s.sense
                        && body.surface(id).def == s.def
                        && !body.faces().any(|f| {
                            let f = body.face(f);
                            f.surface == Some(id)
                                && f.loops.iter().any(|&lp| {
                                    body.loop_(lp).fins().iter().any(|&fin| {
                                        body.edge(body.fin(fin).edge).tolerance.is_some()
                                    })
                                })
                        })
                });
                existing.unwrap_or_else(|| body.add_surface(s.def.clone(), s.sense))
            });
            let newface = body.add_face(surface, face.sense, front, back);
            for &lp in &face.loops {
                let lp = source.loop_(lp);
                if lp.isolated_vertex().is_some() {
                    return Err(ModelError::Unsupported("sewing isolated vertex loops"));
                }
                let mut uses = Vec::new();

                for &fin in lp.fins() {
                    let fin = source.fin(fin);
                    let (edge, flip) = if let Some(&pair) = edges.get(&fin.edge) {
                        pair
                    } else {
                        let matched = candidates.iter().find_map(|&(sj, old, new)| {
                            matching(source, fin.edge, sheets[sj], old, eps).map(|flip| (new, flip))
                        });
                        let pair = if let Some(pair) = matched {
                            if source.edge(fin.edge).tolerance.is_some()
                                || body.edge(pair.0).tolerance.is_some()
                            {
                                let tolerance = source
                                    .edge_tolerance(fin.edge)
                                    .max(body.edge_tolerance(pair.0));
                                body.set_edge_tolerance(pair.0, Some(tolerance))
                                    .map_err(|_| bad("invalid weld tolerance"))?;
                            }
                            pair
                        } else {
                            let old = source.edge(fin.edge);
                            let ends = old.ends.map(|ends| {
                                ends.map(|v| {
                                    let p = source.position(v);
                                    if let Some(&id) = vertices.iter().find(|&&id| {
                                        body.position(id).distance(p)
                                            <= eps
                                                .max(source.vertex_tolerance(v))
                                                .max(body.vertex_tolerance(id))
                                    }) {
                                        if source.vertex(v).tolerance.is_some()
                                            || body.vertex(id).tolerance.is_some()
                                        {
                                            body.set_vertex_tolerance(
                                                id,
                                                Some(
                                                    source
                                                        .vertex_tolerance(v)
                                                        .max(body.vertex_tolerance(id)),
                                                ),
                                            )
                                            .expect("valid input tolerance");
                                        }
                                        id
                                    } else {
                                        let p = body.add_point(p);
                                        let new = body.add_vertex(p);
                                        body.set_vertex_tolerance(new, source.vertex(v).tolerance)
                                            .expect("valid input tolerance");
                                        vertices.push(new);
                                        new
                                    }
                                })
                            });
                            let curve = old.curve.map(|id| {
                                let c = source.curve(id);
                                body.add_curve(c.def.clone(), c.sense)
                            });
                            let edge = body.add_edge(ends, curve);
                            body.set_edge_tolerance(edge, old.tolerance)
                                .map_err(|_| bad("invalid edge tolerance"))?;
                            candidates.push((si, fin.edge, edge));
                            (edge, Sense::Positive)
                        };
                        edges.insert(fin.edge, pair);
                        pair
                    };
                    uses.push((edge, fin.sense * flip));
                }
                let newlp = body
                    .add_loop(newface, &uses)
                    .map_err(|_| bad("sewn loop does not close"))?;
                let newfins = body.loop_(newlp).fins().to_vec();
                for (&old, new) in lp.fins().iter().zip(newfins) {
                    if let Some(id) = source.fin(old).curve {
                        let c = source.curve(id);
                        let curve = body.add_curve(c.def.clone(), c.sense);
                        body.set_fin_curve(new, Some(curve));
                    } else if body.edge(body.fin(new).edge).tolerance.is_some() {
                        let held = source.fin(old);
                        let (c, s) = source
                            .edge_curve(held.edge)
                            .ok_or(bad("missing source edge"))?;
                        let id = body.add_curve(c.clone(), s * held.sense);
                        body.set_fin_curve(new, Some(id));
                    }
                }
            }
        }
    }
    let tolerant: Vec<_> = body
        .edges()
        .filter(|&e| body.edge(e).tolerance.is_some())
        .collect();
    for edge in tolerant {
        super::tolerance::convert_edge(&mut body, edge)?;
    }
    let mut reached = HashSet::new();
    let mut pending = vec![body.faces().next().ok_or(bad("empty sheet"))?];
    while let Some(face) = pending.pop() {
        if !reached.insert(face) {
            continue;
        }
        for &lp in &body.face(face).loops {
            for &fin in body.loop_(lp).fins() {
                for &next in &body.edge(body.fin(fin).edge).fins {
                    pending.push(body.fin_face(next));
                }
            }
        }
    }
    if reached.len() != body.faces().count() {
        return Err(bad("sewn sheets are disconnected"));
    }
    if !solid && body.edges().all(|e| body.edge(e).fins.len() == 2) {
        return sew(sheets, true);
    }
    let body = finish(body)?;
    if solid
        && crate::mass_properties(&body)
            .map_err(|_| bad("cannot measure sewn solid"))?
            .volume
            <= 0.
    {
        return Err(bad("closed sheets must be oriented outward"));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{Circle, KnotVector};
    use openkernel_math::Vec3;
    #[test]
    fn angular_and_weight_errors_are_bounded_in_model_units() {
        let a = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::Y, 1e6).unwrap();
        let b = Circle::new(
            Vec3::ZERO,
            (Vec3::Z + Vec3::X * 5e-13).normalized().unwrap(),
            Vec3::Y,
            1e6,
        )
        .unwrap();
        assert!(!same_support(&a.into(), &b.into(), 1e-8));
        let points = vec![Vec3::ZERO, Vec3::Y * 1e6, Vec3::X];
        let a = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            points.clone(),
            Some(vec![1., 1., 1.]),
        )
        .unwrap();
        let b = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            points,
            Some(vec![1., 1. + 5e-14, 1.]),
        )
        .unwrap();
        assert!(!same_support(&a.into(), &b.into(), 1e-8));
    }
}
