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

/// The active stopping envelope, including faces that retain no patch span.
/// Source face indices remain explicit so consumed supports are not renumbered.
pub(super) struct Plan {
    pub(super) active: [Vec<usize>; 2],
    pub(super) cuts: [Vec<f64>; 2],
}
impl Plan {
    pub(super) fn retained(stops: &[Vec<Boundary<'_>>; 2], cuts: [Vec<f64>; 2]) -> Self {
        Self {
            active: [0, 1].map(|i| (0..stops[i].len()).collect()),
            cuts,
        }
    }
    pub(super) fn consumed(
        stops: &[Vec<Boundary<'_>>; 2],
        root: &mut impl FnMut(usize, usize, f64) -> Option<f64>,
    ) -> Option<Self> {
        let mut active = [Vec::new(), Vec::new()];
        let mut cuts = [Vec::new(), Vec::new()];
        for i in 0..2 {
            (active[i], cuts[i]) = envelope(stops[i].len(), i, &mut |j, v| root(i, j, v), 1e-12)?;
        }
        (0..2)
            .any(|i| active[i].len() < stops[i].len())
            .then_some(Self { active, cuts })
    }
}

struct Geometry {
    active: [Vec<usize>; 2],
    bridges: [BTreeMap<usize, (Curve, Sense)>; 2],
    surface: openkernel_geom::Surface,
    sense: Sense,
    contacts: [Vec<openkernel_math::Vec3>; 2],
    rails: [(Curve, Sense); 2],
    sections: [Vec<(Curve, Sense)>; 2],
}

pub(super) fn insert(
    source: &Body,
    edge: EdgeId,
    ends: [VertexId; 2],
    stops: &[Vec<Boundary<'_>>; 2],
    plan: &Plan,
    patch: NurbsSurface,
    carrier: Option<openkernel_geom::Surface>,
) -> Result<super::super::RollOutcome, BlendError> {
    let bad = || BlendError::Unsupported(edge, "invalid multi-face rolling stop");
    let cuts = &plan.cuts;
    let wall_a = source.fin_face(source.edge(edge).fins[0]);
    let p = patch.point(0.5, 0.);
    let wall = super::super::surface_of(source, wall_a).ok_or_else(bad)?;
    let normal = wall.normal_near(p).ok_or_else(bad)?
        * source.face_orientation(wall_a).ok_or_else(bad)?.sign();
    let n = match &carrier {
        Some(s) => s.normal_near(p),
        None => patch.normal(0.5, 0.),
    }
    .ok_or_else(bad)?;
    let rails: [Result<(Curve, Sense), BlendError>; 2] = [0., 1.].map(|v| {
        Ok((
            Curve::Nurbs(patch.iso_curve(true, v).map_err(|_| bad())?),
            Sense::Positive,
        ))
    });
    let rails = [rails[0].clone()?, rails[1].clone()?];
    let mut sections = [Vec::new(), Vec::new()];
    for i in 0..2 {
        let c = Curve::Nurbs(patch.iso_curve(false, i as f64).map_err(|_| bad())?);
        for w in cuts[i].windows(2) {
            sections[i].push((
                TrimmedCurve::new(c.clone(), w[0], w[1])
                    .map_err(|_| bad())?
                    .into(),
                Sense::Positive,
            ));
        }
    }
    let contacts: [Vec<openkernel_math::Vec3>; 2] =
        [0, 1].map(|i| cuts[i].iter().map(|&v| patch.point(i as f64, v)).collect());
    let mut bridges = [BTreeMap::new(), BTreeMap::new()];
    for i in 0..2 {
        for (j, pair) in plan.active[i].windows(2).enumerate() {
            if pair[1] > pair[0] + 1 {
                let c = bridge(
                    stops[i][pair[0]].surface,
                    stops[i][pair[1]].surface,
                    [source.position(ends[i]), contacts[i][j + 1]],
                    source.res_linear(),
                )
                .ok_or_else(bad)?;
                bridges[i].insert(j + 1, c);
            }
        }
    }
    let geometry = Geometry {
        active: plan.active.clone(),
        bridges,
        surface: carrier.unwrap_or(openkernel_geom::Surface::Nurbs(patch)),
        sense: if n.dot(normal) > 0. {
            Sense::Positive
        } else {
            Sense::Negative
        },
        contacts,
        rails,
        sections,
    };
    insert_geometry(source, edge, ends, stops, geometry)
}

fn insert_geometry(
    source: &Body,
    edge: EdgeId,
    ends: [VertexId; 2],
    stops: &[Vec<Boundary<'_>>; 2],
    geometry: Geometry,
) -> Result<super::super::RollOutcome, BlendError> {
    let bad = || BlendError::Unsupported(edge, "invalid multi-face rolling stop");
    let tol = source.res_linear();
    // Keep the outer contacts on their old trims. Intermediate stopping edges
    // may extend through the old vertex, but cannot pass their other endpoint.
    for i in 0..2 {
        for j in 0..geometry.contacts[i].len() {
            if geometry.bridges[i].contains_key(&j) {
                continue;
            }
            let e = if j == 0 {
                stops[i][0].neighbours[0]
            } else {
                stops[i][geometry.active[i][j - 1]].neighbours[1]
            };
            if source.edge(e).tolerance.is_some() {
                return Err(bad());
            }
            let (c, _) = source.edge_curve(e).ok_or_else(bad)?;
            if !matches!(
                c,
                Curve::Line(_) | Curve::Circle(_) | Curve::Ellipse(_) | Curve::Intersection(_)
            ) {
                return Err(bad());
            }
            let span = source.edge_interval(e).ok_or_else(bad)?;
            let [a, b] = source.edge_ends(e).ok_or_else(bad)?;
            let p = geometry.contacts[i][j];
            let mut t = c.parameter_of(p);
            if let Some(period) = c.range().period() {
                let near = if ends[i] == a { span.start } else { span.end };
                t += ((near - t) / period).round() * period;
            }
            let fraction = (t - span.start) / (span.end - span.start);
            let outer = j == 0 || j + 1 == geometry.contacts[i].len();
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
    for v in source.vertices().filter(|v| {
        !ends.contains(v)
            || ends
                .iter()
                .enumerate()
                .any(|(i, old)| old == v && !geometry.bridges[i].is_empty())
    }) {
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
        for (j, &position) in geometry.contacts[i].iter().enumerate() {
            let p = out.add_point(position);
            let new = out.add_vertex(p);
            contacts[i].push(new);
            images.entry(ends[i].into()).or_default().push(new.into());
            images
                .entry(source.vertex(ends[i]).point.into())
                .or_default()
                .push(p.into());
            if !geometry.bridges[i].contains_key(&j) {
                let old = if j == 0 {
                    stops[i][0].neighbours[0]
                } else {
                    stops[i][geometry.active[i][j - 1]].neighbours[1]
                };
                at.insert((ends[i], old), new);
            }
        }
        at.insert((ends[i], edge), contacts[i][0]);
    }
    let mut bridge_edges = [BTreeMap::new(), BTreeMap::new()];
    for i in 0..2 {
        for (&j, (curve, sense)) in &geometry.bridges[i] {
            let c = out.add_curve(curve.clone(), *sense);
            let e = out.add_edge(Some([vertices[&ends[i]], contacts[i][j]]), Some(c));
            bridge_edges[i].insert(j, e);
        }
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
    let curve_a = out.add_curve(geometry.rails[0].0.clone(), geometry.rails[0].1);
    out.set_edge_curve(rail_a, Some(curve_a));
    let curve_b = out.add_curve(geometry.rails[1].0.clone(), geometry.rails[1].1);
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
        for (j, (c, sense)) in geometry.sections[i].iter().enumerate() {
            let id = out.add_curve(c.clone(), *sense);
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
                                if let Some(j) = geometry.active[i]
                                    .iter()
                                    .position(|&j| stops[i][j].face == f)
                                {
                                    let mut chain = Vec::new();
                                    if let Some(&b) = bridge_edges[i].get(&j) {
                                        chain.push((b, Sense::Positive));
                                    }
                                    chain.push((cross[i][j], Sense::Positive));
                                    if let Some(&b) = bridge_edges[i].get(&(j + 1)) {
                                        chain.push((b, Sense::Negative));
                                    }
                                    if fin.edge != stops[i][geometry.active[i][j]].neighbours[0] {
                                        chain.reverse();
                                        for (_, s) in &mut chain {
                                            *s = s.flipped();
                                        }
                                    }
                                    owners.extend(std::iter::repeat(None).take(chain.len()));
                                    ring.extend(chain);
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
    let sense = geometry.sense;
    let support = source.face(wall_a);
    let s = out.add_surface(geometry.surface, Sense::Positive);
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
    Ok(super::super::RollOutcome::validated(out, faces, face))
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

fn crossing(a: usize, b: usize, root: &mut impl FnMut(usize, f64) -> Option<f64>) -> Option<f64> {
    let mut result = Vec::new();
    let mut lo = 0.;
    let mut da = root(a, lo)? - root(b, lo)?;
    for k in 1..=64 {
        let hi = k as f64 / 64.;
        let db = root(a, hi)? - root(b, hi)?;
        if da.signum() != db.signum() || db == 0. {
            let (mut l, mut h) = (lo, hi);
            for _ in 0..48 {
                let m = (l + h) * 0.5;
                let d = root(a, m)? - root(b, m)?;
                if d.signum() == da.signum() {
                    l = m;
                } else {
                    h = m;
                }
            }
            let v = (l + h) * 0.5;
            if result
                .last()
                .map_or(true, |last: &f64| (v - *last).abs() > 1e-9)
            {
                result.push(v);
            }
        }
        lo = hi;
        da = db;
    }
    let [v] = result.as_slice() else {
        return None;
    };
    Some(*v)
}
fn envelope(
    n: usize,
    end: usize,
    root: &mut impl FnMut(usize, f64) -> Option<f64>,
    tol: f64,
) -> Option<(Vec<usize>, Vec<f64>)> {
    let mut active = vec![0];
    let mut cuts = vec![0.];
    for j in 1..n {
        loop {
            let a = *active.last()?;
            let v = crossing(a, j, root)?;
            if v <= *cuts.last()? + 1e-9 {
                active.pop();
                cuts.pop();
                continue;
            }
            if v >= 1. - 1e-9 {
                return None;
            }
            active.push(j);
            cuts.push(v);
            break;
        }
    }
    cuts.push(1.);
    if active.first() != Some(&0) || active.last() != Some(&(n - 1)) {
        return None;
    }
    // Retain only an actual boundary envelope, not an arbitrary reordering.
    for (k, &j) in active.iter().enumerate() {
        for h in 0..=32 {
            let v = cuts[k] + (cuts[k + 1] - cuts[k]) * h as f64 / 32.;
            let here = root(j, v)?;
            for other in 0..n {
                let delta = (root(other, v)? - here) * if end == 0 { 1. } else { -1. };
                if delta > tol {
                    return None;
                }
            }
        }
    }
    Some((active, cuts))
}

fn bridge(
    a: &openkernel_geom::Surface,
    b: &openkernel_geom::Surface,
    points: [openkernel_math::Vec3; 2],
    tol: f64,
) -> Option<(Curve, Sense)> {
    use openkernel_geom::{intersect_surfaces, SurfaceMeeting};
    use openkernel_math::Interval;
    let uv = points.map(|p| a.parameters_of(p));
    let derivatives = uv.map(|(u, v)| a.derivs(u, v));
    let ranges = [a.u_range().interval, a.v_range().interval];
    let window = [0, 1].map(|i| {
        let w = ranges[i];
        if w.low.is_finite() && w.high.is_finite() {
            return w;
        }
        // Unbounded support coordinates need a local window around the actual
        // endpoints, not around the arbitrary origin of the support chart.
        let values = uv.map(|(u, v)| if i == 0 { u } else { v });
        let speed = derivatives
            .iter()
            .map(|d| if i == 0 { d.du.norm() } else { d.dv.norm() })
            .fold(f64::INFINITY, f64::min);
        let reach = (4. * points[0].distance(points[1])).max(64. * tol) / speed;
        Interval::new(
            values[0].min(values[1]) - reach,
            values[0].max(values[1]) + reach,
        )
    });
    if window
        .iter()
        .any(|w| !w.low.is_finite() || !w.high.is_finite() || w.low >= w.high)
    {
        return None;
    }
    let SurfaceMeeting::Curves(curves) = intersect_surfaces(a, b, window, tol * 0.01).ok()? else {
        return None;
    };
    let mut choices = Vec::new();
    for c in curves {
        let ts = points.map(|p| c.parameter_of(p));
        if (0..2).any(|i| c.point(ts[i]).distance(points[i]) > tol * 0.1) {
            continue;
        }
        let mut delta = ts[1] - ts[0];
        if let Some(period) = c.range().period() {
            delta -= (delta / period).round() * period;
        }
        if delta.abs() == 0. {
            continue;
        }
        let score = c
            .point(ts[0] + 0.5 * delta)
            .distance((points[0] + points[1]) * 0.5);
        let curve =
            TrimmedCurve::new(c, ts[0].min(ts[0] + delta), ts[0].max(ts[0] + delta)).ok()?;
        choices.push((
            score,
            (
                Curve::Trimmed(curve),
                if delta > 0. {
                    Sense::Positive
                } else {
                    Sense::Negative
                },
            ),
        ));
    }
    choices
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}

/// Spherical walls admit an exact torus, even when an intermediate stopping
/// face has no active span. Keep each retained trim on its own carrier and
/// preserve the skipped faces at the original vertex via support intersections.
/// This is a single-strip construction, not a complete higher-valence fillet.
pub(super) fn overhang(
    body: &Body,
    edge: EdgeId,
    ends: [VertexId; 2],
    stops: &[Vec<Boundary<'_>>; 2],
    carrier: openkernel_geom::Surface,
    sample: &mut impl FnMut(usize, usize, f64) -> Option<(f64, openkernel_math::Vec3)>,
) -> Result<super::super::RollOutcome, BlendError> {
    use openkernel_geom::{Circle, IntersectionCurve, Surface};
    let bad = || BlendError::TooLarge(edge);
    if stops
        .iter()
        .flatten()
        .any(|s| !matches!(s.surface, Surface::Sphere(_) | Surface::Cylinder(_)))
    {
        return Err(bad());
    }
    let mut active = [Vec::new(), Vec::new()];
    let mut cuts = [Vec::new(), Vec::new()];
    for i in 0..2 {
        (active[i], cuts[i]) = envelope(
            stops[i].len(),
            i,
            &mut |j, v| sample(i, j, v).map(|p| p.0),
            1e-12,
        )
        .ok_or_else(bad)?;
    }
    if (0..2).all(|i| active[i].len() == stops[i].len()) {
        return Err(bad());
    }
    let Surface::Torus(torus) = &carrier else {
        return Err(bad());
    };
    let (Curve::Circle(rail), _) = body.edge_curve(edge).ok_or_else(bad)? else {
        return Err(bad());
    };
    let span = body.edge_interval(edge).ok_or_else(bad)?;
    let faces = body
        .edge(edge)
        .fins
        .iter()
        .map(|&h| body.fin_face(h))
        .collect::<Vec<_>>();
    let mut rails = Vec::new();
    for (j, &f) in faces.iter().enumerate() {
        let Surface::Sphere(s) = super::super::surface_of(body, f).ok_or_else(bad)? else {
            return Err(bad());
        };
        let ratio = s.radius / (torus.centre + torus.x_axis * torus.major_radius - s.centre).norm();
        let circle = Circle::new(
            s.centre + (torus.centre - s.centre) * ratio,
            rail.normal,
            rail.x_axis,
            torus.major_radius * ratio,
        )
        .map_err(|_| bad())?;
        let roots =
            [0, 1].map(|i| sample(i, if j == 0 { 0 } else { stops[i].len() - 1 }, j as f64));
        let [Some(a), Some(b)] = roots else {
            return Err(bad());
        };
        let [t0, t1] = [span.at(a.0), span.at(b.0)];
        if a.0 >= b.0
            || circle.point(t0).distance(a.1) > body.res_linear() * 0.1
            || circle.point(t1).distance(b.1) > body.res_linear() * 0.1
        {
            return Err(bad());
        }
        let c = TrimmedCurve::new(circle.into(), t0.min(t1), t0.max(t1)).map_err(|_| bad())?;
        rails.push((
            Curve::Trimmed(c),
            if t1 > t0 {
                Sense::Positive
            } else {
                Sense::Negative
            },
        ));
    }
    let mut sections = [Vec::new(), Vec::new()];
    let mut contacts = [Vec::new(), Vec::new()];
    for i in 0..2 {
        for (part, &j) in active[i].iter().enumerate() {
            let mut points = Vec::new();
            for k in 0..=64 {
                let v = cuts[i][part] + (cuts[i][part + 1] - cuts[i][part]) * k as f64 / 64.;
                let (_, p) = sample(i, j, v).ok_or_else(bad)?;
                if carrier.distance_to(p) > 0.1 * body.res_linear()
                    || stops[i][j].surface.distance_to(p) > 0.1 * body.res_linear()
                {
                    return Err(bad());
                }
                points.push(p);
            }
            let start = points[0];
            let last = *points.last().unwrap();
            if part == 0 {
                contacts[i].push(start);
            } else if contacts[i].last().unwrap().distance(start) > 0.1 * body.res_linear() {
                return Err(bad());
            }
            contacts[i].push(last);
            let c =
                IntersectionCurve::new(carrier.clone(), stops[i][j].surface.clone(), points, false)
                    .map_err(|_| bad())?;
            let sense = if c.point(c.domain().low).distance(start) <= 0.1 * body.res_linear() {
                Sense::Positive
            } else {
                Sense::Negative
            };
            sections[i].push((Curve::Intersection(c), sense));
        }
    }
    let mut bridges = [BTreeMap::new(), BTreeMap::new()];
    for i in 0..2 {
        for (j, pair) in active[i].windows(2).enumerate() {
            if pair[1] > pair[0] + 1 {
                let c = bridge(
                    stops[i][pair[0]].surface,
                    stops[i][pair[1]].surface,
                    [body.position(ends[i]), contacts[i][j + 1]],
                    body.res_linear(),
                )
                .ok_or_else(bad)?;
                bridges[i].insert(j + 1, c);
            }
        }
    }
    let (c, s) = &rails[0];
    let p = c.point((c.range().interval.low + c.range().interval.high) * 0.5);
    let f = faces[0];
    let n = carrier.normal_near(p).ok_or_else(bad)?;
    let wall = super::super::surface_of(body, f).ok_or_else(bad)?;
    let sense = if n.dot(wall.normal_near(p).ok_or_else(bad)?)
        * body.face_orientation(f).ok_or_else(bad)?.sign()
        > 0.
    {
        Sense::Positive
    } else {
        Sense::Negative
    };
    let _ = s;
    let rails: [(Curve, Sense); 2] = rails.try_into().map_err(|_| bad())?;
    insert_geometry(
        body,
        edge,
        ends,
        stops,
        Geometry {
            active,
            bridges,
            surface: carrier,
            sense,
            contacts,
            rails,
            sections,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{bridge, envelope};

    #[test]
    fn bridge_window_tracks_unbounded_support_chart_origins() {
        use openkernel_geom::{Cylinder, Surface};
        use openkernel_math::Vec3;
        let endpoints =
            [3.8_f64, 3.9].map(|z| Vec3::new(2. + (16. - z * z).sqrt(), (25. - z * z).sqrt(), z));
        for shift in [0., 1000., -1000.] {
            let a =
                Surface::Cylinder(Cylinder::new(Vec3::X * shift, Vec3::X, 5., Vec3::Y).unwrap());
            let b = Surface::Cylinder(
                Cylinder::new(Vec3::X * 2. + Vec3::Y * shift, Vec3::Y, 4., Vec3::Z).unwrap(),
            );
            let (curve, sense) =
                bridge(&a, &b, endpoints, 1e-7).unwrap_or_else(|| panic!("support origin {shift}"));
            let domain = curve.range().interval;
            let ends = if sense.is_positive() {
                [domain.low, domain.high]
            } else {
                [domain.high, domain.low]
            };
            for (t, p) in ends.into_iter().zip(endpoints) {
                assert!(curve.point(t).distance(p) < 1e-8);
            }
            for i in 0..=24 {
                let t = domain.low + domain.length() * i as f64 / 24.;
                let p = curve.point(t);
                assert!(a.distance_to(p) < 1e-8);
                assert!(b.distance_to(p) < 1e-8);
            }
        }
    }

    #[test]
    fn consumed_middle_stop_is_removed_from_the_boundary_not_the_body() {
        for end in 0..2 {
            let sign = if end == 0 { 1. } else { -1. };
            let roots = &mut |j, v: f64| {
                Some(
                    sign * match j {
                        0 => 0.6 - v,
                        1 => -0.1,
                        2 => v - 0.4,
                        _ => unreachable!(),
                    },
                )
            };
            let (active, cuts) = envelope(3, end, roots, 1e-12).unwrap();
            assert_eq!(active, [0, 2]);
            assert_eq!(cuts.len(), 3);
            assert!((cuts[1] - 0.5).abs() < 1e-12);
        }
    }

    #[test]
    fn nonempty_middle_span_is_retained_and_multiple_crossings_reject() {
        let (active, cuts) = envelope(
            3,
            0,
            &mut |j, v: f64| {
                Some(match j {
                    0 => 0.6 - v,
                    1 => 0.2,
                    2 => v - 0.4,
                    _ => unreachable!(),
                })
            },
            1e-12,
        )
        .unwrap();
        assert_eq!(active, [0, 1, 2]);
        assert!((cuts[1] - 0.4).abs() < 1e-12);
        assert!((cuts[2] - 0.6).abs() < 1e-12);
        assert!(envelope(
            2,
            0,
            &mut |j, v: f64| { Some(if j == 0 { 0. } else { (v - 0.25) * (v - 0.75) }) },
            1e-12
        )
        .is_none());
    }
}
