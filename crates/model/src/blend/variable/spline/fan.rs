//! A rolling strip stopped by an ordered fan of faces.
use super::super::Boundary;
use crate::blend::BlendError;
use openkernel_geom::{Curve, NurbsSurface, TrimmedCurve};
use openkernel_topo::{Body, EdgeId, EntityRef, LoopBoundary, Sense, VertexId};
use std::collections::BTreeMap;

/// Locate changes of stopping face by continuing the two surface roots across
/// the rolling section. Every retained stopping face must have a nonempty span.
pub(super) fn breaks(
    stops: &[Vec<Boundary<'_>>; 2],
    root: &mut impl FnMut(usize, usize, f64) -> Option<f64>,
) -> Option<[Vec<f64>; 2]> {
    let mut result = [vec![0.], vec![0.]];
    for i in 0..2 {
        for j in 0..stops[i].len() - 1 {
            let mut difference = |v| Some(root(i, j, v)? - root(i, j + 1, v)?);
            let mut found = Vec::new();
            let mut a = 0.;
            let mut da = difference(a)?;
            for k in 1..=64 {
                let b = k as f64 / 64.;
                let db = difference(b)?;
                if da.signum() != db.signum() || db == 0. {
                    let (mut lo, mut hi) = (a, b);
                    for _ in 0..48 {
                        let m = 0.5 * (lo + hi);
                        let d = difference(m)?;
                        if d.signum() == da.signum() {
                            lo = m;
                        } else {
                            hi = m;
                        }
                    }
                    let v = 0.5 * (lo + hi);
                    if found
                        .last()
                        .map_or(true, |old: &f64| (v - *old).abs() > 1e-9)
                    {
                        found.push(v);
                    }
                }
                a = b;
                da = db;
            }
            let [v] = found.as_slice() else {
                return None;
            };
            if *v <= *result[i].last()? + 1e-9 || *v >= 1. - 1e-9 {
                return None;
            }
            result[i].push(*v);
        }
        result[i].push(1.);
    }
    Some(result)
}

pub(super) fn insert(
    source: &Body,
    edge: EdgeId,
    ends: [VertexId; 2],
    stops: &[Vec<Boundary<'_>>; 2],
    cuts: &[Vec<f64>; 2],
    patch: NurbsSurface,
    carrier: Option<openkernel_geom::Surface>,
) -> Result<Body, BlendError> {
    let bad = || BlendError::Unsupported(edge, "invalid multi-face rolling stop");
    let tol = source.res_linear();
    // Keep the outer contacts on their old trims. Intermediate stopping edges
    // may extend through the old vertex, but cannot pass their other endpoint.
    for i in 0..2 {
        let mut affected = vec![stops[i][0].neighbours[0]];
        affected.extend(stops[i].iter().map(|s| s.neighbours[1]));
        for (j, &e) in affected.iter().enumerate() {
            if source.edge(e).tolerance.is_some() {
                return Err(bad());
            }
            let (c, _) = source.edge_curve(e).ok_or_else(bad)?;
            if !matches!(c, Curve::Line(_) | Curve::Circle(_) | Curve::Ellipse(_)) {
                return Err(bad());
            }
            let span = source.edge_interval(e).ok_or_else(bad)?;
            let [a, b] = source.edge_ends(e).ok_or_else(bad)?;
            let p = patch.point(i as f64, cuts[i][j]);
            let mut t = c.parameter_of(p);
            if let Some(period) = c.range().period() {
                let near = if ends[i] == a { span.start } else { span.end };
                t += ((near - t) / period).round() * period;
            }
            let fraction = (t - span.start) / (span.end - span.start);
            let outer = j == 0 || j + 1 == affected.len();
            if c.point(t).distance(p) > tol
                || (ends[i] == a && fraction >= 1.)
                || (ends[i] == b && fraction <= 0.)
                || (outer && !(0. < fraction && fraction < 1.))
            {
                return Err(BlendError::TooLarge(edge));
            }
        }
    }
    let mut out = Body::new(source.kind());
    out.set_resolution(source.res_size(), tol)
        .map_err(|_| bad())?;
    let mut images = BTreeMap::<EntityRef, Vec<EntityRef>>::new();
    let mut regions = BTreeMap::new();
    regions.insert(source.exterior(), out.exterior());
    for r in source.regions() {
        if r != source.exterior() {
            regions.insert(r, out.add_region(source.region(r).solid));
        }
    }
    let mut shells = BTreeMap::new();
    for s in source.shells() {
        shells.insert(s, out.add_shell(regions[&source.shell(s).region]));
    }
    let mut surfaces = BTreeMap::new();
    for s in source.surfaces() {
        let old = source.surface(s);
        surfaces.insert(s, out.add_surface(old.def.clone(), old.sense));
    }
    let mut curves = BTreeMap::new();
    for c in source.curves() {
        let old = source.curve(c);
        curves.insert(c, out.add_curve(old.def.clone(), old.sense));
    }
    let mut faces = BTreeMap::new();
    for f in source.faces() {
        let old = source.face(f);
        faces.insert(
            f,
            out.add_face(
                old.surface.map(|s| surfaces[&s]),
                old.sense,
                shells[&old.front_shell],
                shells[&old.back_shell],
            ),
        );
    }
    let mut vertices = BTreeMap::new();
    for v in source.vertices().filter(|v| !ends.contains(v)) {
        let p = out.add_point(source.position(v));
        let new = out.add_vertex(p);
        out.set_vertex_tolerance(new, source.vertex(v).tolerance)
            .map_err(|_| bad())?;
        vertices.insert(v, new);
        images.insert(v.into(), vec![new.into()]);
        images
            .entry(source.vertex(v).point.into())
            .or_default()
            .push(p.into());
    }
    let mut contacts = [Vec::new(), Vec::new()];
    let mut at = BTreeMap::new();
    for i in 0..2 {
        for (j, &v) in cuts[i].iter().enumerate() {
            let p = out.add_point(patch.point(i as f64, v));
            let new = out.add_vertex(p);
            contacts[i].push(new);
            images.entry(ends[i].into()).or_default().push(new.into());
            images
                .entry(source.vertex(ends[i]).point.into())
                .or_default()
                .push(p.into());
            let old = if j == 0 {
                stops[i][0].neighbours[0]
            } else {
                stops[i][j - 1].neighbours[1]
            };
            at.insert((ends[i], old), new);
        }
        at.insert((ends[i], edge), contacts[i][0]);
    }
    let mut edges = BTreeMap::new();
    for e in source.edges() {
        let old = source.edge(e);
        let pair = old
            .ends
            .map(|vs| {
                vs.map(|v| {
                    at.get(&(v, e))
                        .copied()
                        .or_else(|| vertices.get(&v).copied())
                        .ok_or_else(bad)
                })
            })
            .map(|vs| Ok::<_, BlendError>([vs[0].clone()?, vs[1].clone()?]))
            .transpose()?;
        if e != edge {
            if let (Some(original), Some(moved)) = (old.ends, pair) {
                if original.iter().any(|v| ends.contains(v)) {
                    let (curve, _) = source.edge_curve(e).ok_or_else(bad)?;
                    let span = source.edge_interval(e).ok_or_else(bad)?;
                    let mut ts = moved.map(|v| curve.parameter_of(out.position(v)));
                    if let Some(period) = curve.range().period() {
                        for (i, t) in ts.iter_mut().enumerate() {
                            *t += ((span.at(i as f64) - *t) / period).round() * period;
                        }
                    }
                    if (ts[1] - ts[0]) * (span.end - span.start) <= 0.
                        || out.position(moved[0]).distance(out.position(moved[1])) <= tol
                    {
                        return Err(BlendError::TooLarge(edge));
                    }
                }
            }
        }
        let new = out.add_edge(pair, old.curve.map(|c| curves[&c]));
        out.set_edge_tolerance(new, old.tolerance)
            .map_err(|_| bad())?;
        edges.insert(e, new);
        images.insert(e.into(), vec![new.into()]);
    }
    let rail_a = edges[&edge];
    let curve_a = out.add_curve(
        patch.iso_curve(true, 0.).map_err(|_| bad())?,
        Sense::Positive,
    );
    out.set_edge_curve(rail_a, Some(curve_a));
    let curve_b = out.add_curve(
        patch.iso_curve(true, 1.).map_err(|_| bad())?,
        Sense::Positive,
    );
    let rail_b = out.add_edge(
        Some([*contacts[0].last().unwrap(), *contacts[1].last().unwrap()]),
        Some(curve_b),
    );
    images.insert(edge.into(), vec![rail_a.into(), rail_b.into()]);
    if let Some(c) = source.edge(edge).curve {
        images.insert(c.into(), vec![curve_a.into(), curve_b.into()]);
    }
    let mut cross = [Vec::new(), Vec::new()];
    for i in 0..2 {
        let curve = Curve::Nurbs(patch.iso_curve(false, i as f64).map_err(|_| bad())?);
        for j in 0..stops[i].len() {
            let c =
                TrimmedCurve::new(curve.clone(), cuts[i][j], cuts[i][j + 1]).map_err(|_| bad())?;
            let id = out.add_curve(c, Sense::Positive);
            cross[i].push(out.add_edge(Some([contacts[i][j], contacts[i][j + 1]]), Some(id)));
        }
    }
    let primary = source.edge(edge).fins[0];
    let walls = source.faces_of_edge(edge);
    let wall_a = source.fin_face(primary);
    let wall_b = *walls.iter().find(|&&f| f != wall_a).ok_or_else(bad)?;
    for f in source.faces() {
        for &l in &source.face(f).loops {
            let new = match &source.loop_(l).boundary {
                LoopBoundary::Vertex(v) => {
                    out.add_vertex_loop(faces[&f], *vertices.get(v).ok_or_else(bad)?)
                }
                LoopBoundary::Fins(fins) => {
                    let mut ring = Vec::new();
                    let mut owners = Vec::new();
                    for &h in fins {
                        let fin = source.fin(h);
                        let e = if fin.edge == edge && f == wall_b {
                            rail_b
                        } else {
                            edges[&fin.edge]
                        };
                        ring.push((e, fin.sense));
                        owners.push(Some(h));
                        for i in 0..2 {
                            if source.fin_vertex(h) == Some(ends[i]) {
                                if let Some(j) = stops[i].iter().position(|s| s.face == f) {
                                    let sense = if fin.edge == stops[i][j].neighbours[0] {
                                        Sense::Positive
                                    } else {
                                        Sense::Negative
                                    };
                                    ring.push((cross[i][j], sense));
                                    owners.push(None);
                                }
                            }
                        }
                    }
                    let new = out.add_loop(faces[&f], &ring).map_err(|_| bad())?;
                    let fins = out.loop_(new).fins().to_vec();
                    for (old, new) in owners.into_iter().zip(fins) {
                        if let Some(old) = old {
                            images.insert(old.into(), vec![new.into()]);
                            if let Some(c) = source.fin(old).curve {
                                if source.fin(old).edge != edge {
                                    out.set_fin_curve(new, Some(curves[&c]));
                                }
                            }
                        }
                    }
                    new
                }
            };
            images.insert(l.into(), vec![new.into()]);
        }
    }
    let p = patch.point(0.5, 0.);
    let wall = super::super::surface_of(source, wall_a).ok_or_else(bad)?;
    let normal = wall.normal_near(p).ok_or_else(bad)?
        * source.face_orientation(wall_a).ok_or_else(bad)?.sign();
    let fitted_normal = match &carrier {
        Some(s) => s.normal_near(p),
        None => patch.normal(0.5, 0.),
    }
    .ok_or_else(bad)?;
    let carrier = carrier.unwrap_or(openkernel_geom::Surface::Nurbs(patch));
    let sense = if fitted_normal.dot(normal) > 0. {
        Sense::Positive
    } else {
        Sense::Negative
    };
    let support = source.face(wall_a);
    let s = out.add_surface(carrier, Sense::Positive);
    let face = out.add_face(
        Some(s),
        sense,
        shells[&support.front_shell],
        shells[&support.back_shell],
    );
    let mut ring = vec![(rail_a, Sense::Positive)];
    ring.extend(cross[1].iter().map(|&e| (e, Sense::Positive)));
    ring.push((rail_b, Sense::Negative));
    ring.extend(cross[0].iter().rev().map(|&e| (e, Sense::Negative)));
    if source.fin(primary).sense.is_positive() {
        ring.reverse();
        for (_, s) in &mut ring {
            *s = s.flipped();
        }
    }
    out.add_loop(face, &ring).map_err(|_| bad())?;
    for (&a, &b) in &regions {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &shells {
        images.insert(a.into(), vec![b.into()]);
        let old = source.shell(a);
        for e in &old.wire_edges {
            out.add_wire_edge(b, edges[e]);
        }
        let vertex = old
            .vertex
            .map(|v| vertices.get(&v).copied().ok_or_else(bad))
            .transpose()?;
        out.set_acorn_vertex(b, vertex);
    }
    for (&a, &b) in &faces {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &surfaces {
        images.insert(a.into(), vec![b.into()]);
    }
    for (&a, &b) in &curves {
        images.entry(a.into()).or_insert_with(|| vec![b.into()]);
    }
    crate::blend::network::annotate(source, &mut out, &images);
    if !openkernel_topo::check(&out).is_empty() {
        return Err(bad());
    }
    Ok(out)
}

/// The outward root of one stopping support on a rolling section.
pub(super) struct Root<'a> {
    pub cap: &'a openkernel_geom::Surface,
    pub sign: f64,
    pub end: usize,
    pub length: f64,
    pub tolerance: f64,
}
impl Root<'_> {
    pub fn evaluate(
        &self,
        point: &mut impl FnMut(f64, f64) -> Option<openkernel_math::Vec3>,
        v: f64,
    ) -> Option<f64> {
        let outward = if self.end == 0 { -1. } else { 1. };
        let mut h = |x| Some(self.sign * self.cap.signed_distance(point(x, v)?));
        let origin = self.end as f64;
        let mut t = origin;
        let step = -outward * 1e-6;
        for _ in 0..15 {
            let d = h(t)?;
            // A small distance residual can still put the trace
            // far from a grazing root. Bound the correction along
            // the rail as well. At an exact wall contact the two
            // branches coincide and the derivative can vanish.
            if d == 0.
                || (t == origin
                    && d.abs() <= (64. * f64::EPSILON * self.length).min(self.tolerance))
                || (t == origin && (v == 0. || v == 1.) && d.abs() <= self.tolerance)
            {
                return Some(t);
            }
            let slope = (h(t + step)? - d) / step;
            if d.abs() <= self.tolerance * (slope.abs() / self.length).min(1.) {
                return Some(t);
            }
            if slope * outward < self.length * 1e-7 {
                break;
            }
            t -= d / slope;
            if (t - origin).abs() > 0.25 {
                break;
            }
        }
        // Near a tangent stop there can be two roots equally
        // close to the vertex. Search towards the outside from a
        // point inside the end face (and vice versa), then bisect.
        let d = h(origin)?;
        let dir = -outward * d.signum();
        let mut a = origin;
        for k in 0..=18 {
            let mut b = origin + dir * 2f64.powi(k - 20);
            if h(b)?.signum() != d.signum() {
                for _ in 0..48 {
                    let m = (a + b) * 0.5;
                    if h(m)?.signum() == d.signum() {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                return Some((a + b) * 0.5);
            }
            a = b;
        }
        None
    }
}

pub(super) fn part(cuts: &[f64], v: f64) -> usize {
    cuts.partition_point(|&c| c <= v)
        .saturating_sub(1)
        .min(cuts.len() - 2)
}
