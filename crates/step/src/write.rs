//! Deterministic Part 21 output in metres and radians.
mod approximate;
mod general;
mod pinched;
mod poles;
mod section;
mod traces;
mod trim;
use crate::{Component, DatumTolerance, Error, FormTolerance, Instance, Result};
use openkernel_geom::{Circle, Curve, Ellipse, IntersectionCurve, Line, Plane, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, BodyKind, EdgeId, FaceId, RegionId, ShellId, Side};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

#[derive(Copy, Clone)]
pub enum Schema {
    Ap203,
    Ap214,
    /// AP242 managed model-based 3D engineering, B-rep subset.
    Ap242,
}

// A Boolean may rotate a sphere's chart away from trim poles. Its exact
// intersection retains the original frame, but exported pcurves must use the
// incident face's chart. SP-curve parameter coordinates are never remapped.
fn intersection_support<'a>(body: &'a Body, edge: EdgeId, support: &'a Surface) -> &'a Surface {
    body.edge(edge)
        .fins
        .iter()
        .filter_map(|&fin| body.face(body.fin_face(fin)).surface)
        .filter_map(|sid| body.surface(sid).def.as_basic())
        .find(|&candidate| {
            if candidate == support {
                return true;
            }
            match (candidate, support) {
                (Surface::Sphere(a), Surface::Sphere(b)) => {
                    a.centre == b.centre && a.radius == b.radius
                }
                _ => false,
            }
        })
        .unwrap_or(support)
}

/// Controls export-only approximation of implicit intersection curves.
#[derive(Clone, Copy, Debug, Default)]
pub struct WriteOptions {
    /// Maximum positional fitting tolerance in metres. None uses one hundredth
    /// of each body's linear resolution, capped at 1e-10 of the intersection
    /// chart's extent to retain relative accuracy on small features.
    /// Exact analytic reductions stay exact.
    /// The file uncertainty is increased when necessary to cover this value.
    pub intersection_tolerance: Option<f64>,
}

// Append directly to the file, keeping a decimal point on every real.
// Rust's shortest debug form sometimes omits it before an exponent.
fn push_number(out: &mut String, x: f64) {
    if x == 0. {
        out.push_str(if x.is_sign_negative() { "-0.0" } else { "0.0" });
    } else if x == 1. {
        out.push_str("1.0");
    } else if x == -1. {
        out.push_str("-1.0");
    } else {
        let start = out.len();
        write!(out, "{x:?}").unwrap();
        if let Some(offset) = out[start..].find('e') {
            let pos = start + offset;
            out.replace_range(pos..=pos, "E");
            if !out[start..pos].contains('.') {
                out.insert_str(pos, ".0");
            }
        }
    }
}

fn number(x: f64) -> String {
    let mut out = String::with_capacity(24);
    push_number(&mut out, x);
    out
}
fn flag(v: bool) -> &'static str {
    if v {
        ".T."
    } else {
        ".F."
    }
}
fn refs(ids: &[usize]) -> String {
    let mut result = String::with_capacity(2 + ids.len() * 8);
    result.push('(');
    for (index, id) in ids.iter().enumerate() {
        if index != 0 {
            result.push(',');
        }
        write!(result, "#{id}").unwrap();
    }
    result.push(')');
    result
}

// A circular cap has no preferred sphere frame. Align its latitude
// with the rim so a reader can recover a constant-v trim without
// projecting an oblique curve across a seam or one of the poles.
// Surfaces referenced by parameter curves are emitted before this pass.
fn cap_frame(b: &Body, id: FaceId, surface: &Surface) -> Option<Surface> {
    let Surface::Sphere(sphere) = surface else {
        return None;
    };
    if let Some(s) = b.ring_sphere(id) {
        return Some(Surface::Sphere(s));
    }
    let [boundary] = b.face(id).loops.as_slice() else {
        return None;
    };
    // A spherical octant has three great-circle quadrants. Put one
    // vertex at the pole and the seam opposite the other two. The three
    // trims are then meridians and an equator, so readers need not
    // approximate the projections of oblique arcs onto the sphere.
    let fins = b.loop_(*boundary).fins();
    if let &[a, b1, c] = fins {
        let radial = |fin| {
            let edge = b.fin(fin).edge;
            let (Curve::Circle(arc), _) = b.edge_curve(edge)? else {
                return None;
            };
            let span = b.edge_interval(edge)?;
            if arc.centre.distance(sphere.centre) > b.res_linear()
                || ((span.end - span.start).abs() - std::f64::consts::FRAC_PI_2).abs() > 1e-10
            {
                return None;
            }
            (b.position(b.fin_vertex(fin)?) - sphere.centre).normalized()
        };
        let (axis, u, v) = (radial(a)?, radial(b1)?, radial(c)?);
        let away = -(u + v);
        let x = (away - axis * axis.dot(away)).normalized()?;
        return Some(Surface::Sphere(
            openkernel_geom::Sphere::new(sphere.centre, sphere.radius, axis, x).ok()?,
        ));
    }
    None
}

// The faces that are written on a sphere turned by `cap_frame`. Their trims
// are then meridians and latitudes, which are exact without parameter curves,
// and one on the sphere as it is held would settle the frame before the turn.
// Faces that share a sphere share its frame, so none of them is turned.
fn turned_caps(b: &Body) -> HashSet<FaceId> {
    let mut users: HashMap<[u64; 4], Vec<(FaceId, &Surface)>> = HashMap::new();
    for f in b.faces() {
        let held = b.face(f).surface.and_then(|s| b.surface(s).def.as_basic());
        if let Some(surface @ Surface::Sphere(s)) = held {
            // Adding zero makes both zeros one, as they are when compared.
            let key = [s.centre.x, s.centre.y, s.centre.z, s.radius].map(|v| (v + 0.0).to_bits());
            users.entry(key).or_default().push((f, surface));
        }
    }
    let alone = users.values().flat_map(|same| {
        same.iter().filter(|&&(f, surface)| {
            (same.iter()).all(|&(other, held)| other == f || held != surface)
        })
    });
    alone
        .filter(|&&(f, surface)| cap_frame(b, f, surface).is_some())
        .map(|&(f, _)| f)
        .collect()
}

// STEP requires an explicit space curve. Only reduce branches whose
// supports establish the analytic type, never fit a polyline to the chart.
fn analytic_master(branch: &IntersectionCurve, res: f64) -> Option<Curve> {
    use Surface::*;
    let start = branch.chart()[0];
    let circular = |centre: Vec3| {
        let radial = start.point - centre;
        let normal = radial.cross(start.tangent).normalized()?;
        Circle::new(centre, normal, radial.normalized()?, radial.norm())
            .ok()
            .map(Curve::Circle)
    };
    let result = match branch.surfaces() {
        [Plane(p), Nurbs(s)] | [Nurbs(s), Plane(p)] => section::planar(s, p, branch, res)?,
        [Plane(_), Plane(_)] => Curve::Line(Line::new(start.point, start.tangent).ok()?),
        [Sphere(a), Sphere(b)] => {
            let axis = (b.centre - a.centre).normalized()?;
            circular(a.centre + axis * (start.point - a.centre).dot(axis))?
        }
        [Plane(p), Sphere(s)] | [Sphere(s), Plane(p)] => {
            circular(s.centre + p.normal * (p.point - s.centre).dot(p.normal))?
        }
        [Plane(p), Torus(s)] | [Torus(s), Plane(p)]
            if s.major_radius > s.minor_radius && s.axis.cross(p.normal).norm() <= f64::EPSILON =>
        {
            let h = (p.point - s.centre).dot(s.axis);
            if h.abs() >= s.minor_radius {
                return None;
            }
            let centre = s.centre + s.axis * h;
            let r = start.point - centre;
            let radial = r - s.axis * r.dot(s.axis);
            // A constant-height plane intersects the tube's meridian
            // twice. Choose by chart radius and verify the entire chart.
            let offset = ((s.minor_radius - h) * (s.minor_radius + h)).sqrt();
            if offset <= res {
                return None;
            }
            let radius = s.major_radius + (radial.norm() - s.major_radius).signum() * offset;
            let normal = s.axis * radial.cross(start.tangent).dot(s.axis).signum();
            Curve::Circle(Circle::new(centre, normal, radial.normalized()?, radius).ok()?)
        }
        [Plane(p), Torus(s)] | [Torus(s), Plane(p)]
            if s.major_radius > s.minor_radius
                && s.axis.dot(p.normal).abs() <= 8. * f64::EPSILON =>
        {
            // A plane containing the torus axis cuts two meridian
            // circles. An offset parallel plane generally does not.
            let delta = p.point - s.centre;
            let eps = 8. * f64::EPSILON * delta.norm().max(s.major_radius);
            if delta.dot(p.normal).abs() > eps.min(res) {
                return None;
            }
            let line = s.axis.cross(p.normal).normalized()?;
            let side = (start.point - s.centre).dot(line).signum();
            let centre = s.centre + line * (side * s.major_radius);
            let r = start.point - centre;
            let radial = (r - p.normal * r.dot(p.normal)).normalized()?;
            let normal = p.normal * radial.cross(start.tangent).dot(p.normal).signum();
            Curve::Circle(Circle::new(centre, normal, radial, s.minor_radius).ok()?)
        }
        [Plane(p), Cone(s)] | [Cone(s), Plane(p)] => section::cone(s, p, branch, res)?,
        [Plane(p), Cylinder(s)] | [Cylinder(s), Plane(p)] => {
            let cosine = p.normal.dot(s.axis);
            if cosine.abs() <= f64::EPSILON {
                Curve::Line(Line::new(start.point, start.tangent).ok()?)
            } else if s.axis.cross(p.normal).norm() <= f64::EPSILON {
                circular(s.point + s.axis * (start.point - s.point).dot(s.axis))?
            } else {
                // An oblique cylinder section stretches a diameter along
                // the projection of the cylinder axis in the cap plane.
                let centre = s.point + s.axis * ((p.point - s.point).dot(p.normal) / cosine);
                let major = p.normal.cross(s.axis.cross(p.normal)).normalized()?;
                let orientation = (start.point - centre)
                    .cross(start.tangent)
                    .dot(p.normal)
                    .signum();
                Curve::Ellipse(
                    Ellipse::new(
                        centre,
                        p.normal * orientation,
                        major,
                        s.radius / cosine.abs(),
                        s.radius,
                    )
                    .ok()?,
                )
            }
        }
        _ => return None,
    };
    branch
        .chart()
        .iter()
        .all(|p| {
            result.distance_to(p.point) <= res
                && result
                    .tangent(result.parameter_of(p.point))
                    .is_some_and(|t| t.dot(p.tangent) > 0.)
        })
        .then_some(result)
}

#[derive(Default)]
struct File {
    text: String,
    last: usize,
    pmi_faces: Option<HashMap<openkernel_topo::FaceId, usize>>,
    // Read-only basis directions can be shared by lines and placements.
    axes: [Option<usize>; 6],
    intersection_tolerance: Option<f64>,
    general_boundary: bool,
}
impl File {
    fn add(&mut self, item: String) -> usize {
        self.emit(format_args!("{item}"))
    }
    fn emit(&mut self, item: std::fmt::Arguments<'_>) -> usize {
        self.last += 1;
        writeln!(self.text, "#{}={item};", self.last).unwrap();
        self.last
    }
    fn triple(&mut self, name: &str, p: Vec3) -> usize {
        self.last += 1;
        write!(self.text, "#{}={name}('',(", self.last).unwrap();
        push_number(&mut self.text, p.x);
        self.text.push(',');
        push_number(&mut self.text, p.y);
        self.text.push(',');
        push_number(&mut self.text, p.z);
        self.text.push_str("));\n");
        self.last
    }
    fn point(&mut self, p: Vec3) -> usize {
        self.triple("CARTESIAN_POINT", p)
    }
    fn dir(&mut self, p: Vec3) -> usize {
        let slot = if p == Vec3::X {
            0
        } else if p == -Vec3::X {
            1
        } else if p == Vec3::Y {
            2
        } else if p == -Vec3::Y {
            3
        } else if p == Vec3::Z {
            4
        } else if p == -Vec3::Z {
            5
        } else {
            return self.triple("DIRECTION", p);
        };
        if let Some(id) = self.axes[slot] {
            return id;
        }
        let id = self.triple("DIRECTION", p);
        self.axes[slot] = Some(id);
        id
    }
    fn axes(&mut self, p: Vec3, z: Vec3, x: Vec3) -> usize {
        let o = self.point(p);
        let a = self.dir(z);
        let b = self.dir(x);
        self.emit(format_args!("AXIS2_PLACEMENT_3D('',#{o},#{a},#{b})"))
    }
    fn curve(&mut self, c: &Curve) -> Result<usize> {
        let def = match c {
            Curve::Line(l) => {
                let p = self.point(l.point);
                let d = self.dir(l.direction);
                let v = self.emit(format_args!("VECTOR('',#{d},1.)"));
                return Ok(self.emit(format_args!("LINE('',#{p},#{v})")));
            }
            Curve::Circle(c) => format!(
                "CIRCLE('',#{},{})",
                self.axes(c.centre, c.normal, c.x_axis),
                number(c.radius)
            ),
            Curve::Ellipse(c) => format!(
                "ELLIPSE('',#{},{},{})",
                self.axes(c.centre, c.normal, c.x_axis),
                number(c.major_radius),
                number(c.minor_radius)
            ),
            Curve::Nurbs(n) => self.spline_curve(n, None),
            _ => return Err(Error::Unsupported("curve type".into())),
        };
        Ok(self.add(def))
    }
    fn surface(&mut self, s: &Surface) -> Result<usize> {
        let def = match s {
            Surface::Plane(p) => {
                let frame = self.axes(p.point, p.normal, p.x_axis);
                return Ok(self.emit(format_args!("PLANE('',#{frame})")));
            }
            Surface::Cylinder(c) => format!(
                "CYLINDRICAL_SURFACE('',#{},{})",
                self.axes(c.point, c.axis, c.x_axis),
                number(c.radius)
            ),
            Surface::Sphere(c) => format!(
                "SPHERICAL_SURFACE('',#{},{})",
                self.axes(c.centre, c.axis, c.x_axis),
                number(c.radius)
            ),
            Surface::Torus(c) => format!(
                "TOROIDAL_SURFACE('',#{},{},{})",
                self.axes(c.centre, c.axis, c.x_axis),
                number(c.major_radius),
                number(c.minor_radius)
            ),
            Surface::Cone(c) => format!(
                "CONICAL_SURFACE('',#{},{},{})",
                self.axes(c.point, c.axis, c.x_axis),
                number(c.radius),
                number(c.sin_half_angle.atan2(c.cos_half_angle))
            ),
            Surface::Nurbs(n) => self.spline_surface(n),
            _ => return Err(Error::Unsupported("surface type".into())),
        };
        Ok(self.add(def))
    }
    fn vertex(&mut self, p: Vec3) -> usize {
        let i = self.point(p);
        self.emit(format_args!("VERTEX_POINT('',#{i})"))
    }
    fn body(&mut self, b: &Body, traces: bool) -> Result<Vec<usize>> {
        crate::check(b)?;
        let sheet = b.kind() == BodyKind::Sheet;
        let general = self.general_boundary
            && b.kind() == BodyKind::General
            && b.faces().next().is_some()
            && b.shells()
                .all(|s| b.shell(s).wire_edges.is_empty() && b.shell(s).vertex.is_none());
        let pinched = !general && pinched::only_at_vertices(b);
        let parted = pinched.then(|| pinched::without_returns(b));
        let b = parted.as_ref().unwrap_or(b);
        if !(matches!(b.kind(), BodyKind::Sheet | BodyKind::Solid) || general || pinched)
            || (sheet && (b.regions().count() != 1 || b.shells().count() != 1))
        {
            return Err(Error::Unsupported("expected solid or one sheet".into()));
        }
        let outer = if sheet || general {
            HashMap::new()
        } else {
            outer_shells(b)?
        };
        let mut vertices = HashMap::new();
        for v in b.vertices() {
            if !traces && b.vertex(v).tolerance.is_some() {
                return Err(Error::Unsupported("vertex tolerance".into()));
            }
            vertices.insert(v, self.vertex(b.position(v)));
        }
        // A manifold solid has one fan of faces at a vertex. Where a body is
        // pinched to a point every fan has a vertex of its own there.
        let mut apart = HashMap::new();
        if pinched {
            for (v, corners) in pinched::other_fans(b) {
                let own = self.vertex(b.position(v));
                apart.extend(corners.into_iter().map(|corner| (corner, own)));
            }
        }
        let ends_of = |e: EdgeId| {
            b.edge_ends(e).map(|ends| {
                [0, 1].map(|end| {
                    let own = apart.get(&(e, end)).copied();
                    own.unwrap_or_else(|| vertices[&ends[end]])
                })
            })
        };
        let mut edges = HashMap::new();
        let mut curves = HashMap::new();
        let mut surfaces = HashMap::new();
        let turned = turned_caps(b);
        for e in b.edges() {
            if traces && b.edge(e).tolerance.is_some() {
                let (g, ring) = self.pair(b, e, &mut surfaces)?;
                let [a, z] = ends_of(e).unwrap_or_else(|| [self.vertex(ring); 2]);
                edges.insert(
                    e,
                    self.emit(format_args!("EDGE_CURVE('',#{a},#{z},#{g},.T.)")),
                );
                continue;
            }
            if b.edge(e).tolerance.is_some() {
                return Err(Error::Unsupported(
                    "tolerant edge requires parameter curves".into(),
                ));
            }
            let (c, sense) = b
                .edge_curve(e)
                .ok_or(Error::Unsupported("missing or tolerant edge".into()))?;
            let [a, z] = match ends_of(e) {
                Some(ends) => ends,
                None => {
                    let interval = b
                        .edge_interval(e)
                        .ok_or(Error::Unsupported("unbounded ring".into()))?;
                    [self.vertex(c.point(interval.start)); 2]
                }
            };
            let id = b
                .edge(e)
                .curve
                .ok_or(Error::Unsupported("edge basis".into()))?;
            // STEP's two vertices and same_sense delimit a unique arc
            // on these analytic bases (one full turn for a ring). This
            // inference is ambiguous on self-intersecting splines.
            let explicit_sp_trim =
                matches!(c, Curve::Trimmed(t) if matches!(t.basis(), Curve::Sp(_)));
            let clipped;
            let c = match c {
                Curve::Trimmed(t) if matches!(t.basis(), Curve::Intersection(_)) => {
                    let Curve::Intersection(branch) = t.basis() else {
                        unreachable!()
                    };
                    clipped = Curve::Nurbs(approximate::intersection(
                        branch,
                        t.interval(),
                        self.intersection_tolerance.unwrap_or_else(|| {
                            approximate::default_tolerance(branch, b.res_linear())
                        }),
                    )?);
                    &clipped
                }
                Curve::Trimmed(t) if matches!(t.basis(), Curve::Nurbs(_) | Curve::Sp(_)) => {
                    clipped = trim::extract(t)?;
                    &clipped
                }
                Curve::Trimmed(trim)
                    if matches!(
                        trim.basis(),
                        Curve::Line(_) | Curve::Circle(_) | Curve::Ellipse(_)
                    ) =>
                {
                    trim.basis()
                }
                _ => c,
            };
            // A bounded ellipse has an exact rational quadratic form. Give
            // each arc its own bounded master and matching parameter domain,
            // so readers need not reconstruct an ambiguous periodic interval.
            let bounded;
            let exact_arc = matches!(c, Curve::Ellipse(_)) && b.edge_ends(e).is_some();
            let c = if let Curve::Ellipse(ellipse) = c {
                if exact_arc {
                    let interval = b
                        .edge_interval(e)
                        .ok_or(Error::Invalid(0, "ellipse interval"))?;
                    bounded = Curve::Nurbs(trim::ellipse_arc(
                        ellipse,
                        interval.start.min(interval.end),
                        interval.start.max(interval.end),
                    )?);
                    &bounded
                } else {
                    c
                }
            } else {
                c
            };
            // A bounded pcurve must not be reused for another arc of the same circle.
            let bounded_circle = matches!(c, Curve::Circle(_))
                && b.edge_ends(e).is_some()
                && b.edge(e).fins.iter().any(|&fin| {
                    let face = b.fin_face(fin);
                    b.face(face).surface.is_some_and(|sid| {
                        matches!(b.surface(sid).def.as_basic(), Some(Surface::Sphere(_)))
                    }) && !turned.contains(&face)
                });
            let cached = if exact_arc || bounded_circle {
                None
            } else {
                curves.get(&id)
            };
            let g = if let Some(&value) = cached {
                value
            } else {
                let mut adjacent = |support: &Surface| -> Result<usize> {
                    let sid = b
                        .edge(e)
                        .fins
                        .iter()
                        .filter_map(|&f| b.face(b.fin_face(f)).surface)
                        .find(|&sid| b.surface(sid).def.as_basic() == Some(support));
                    let sid = if let Some(sid) = sid {
                        sid
                    } else {
                        // Imprinted sheets retain the tool carrier as explicit
                        // construction geometry without retaining its faces.
                        let mut candidates = b
                            .surfaces()
                            .filter(|&sid| b.surface(sid).def.as_basic() == Some(support));
                        let sid = candidates
                            .next()
                            .ok_or_else(|| Error::Unsupported("missing curve support".into()))?;
                        if candidates.next().is_some() {
                            return Err(Error::Unsupported("ambiguous curve support".into()));
                        }
                        sid
                    };
                    let value = match surfaces.entry(sid) {
                        std::collections::hash_map::Entry::Vacant(entry) => {
                            *entry.insert(self.surface(support)?)
                        }
                        std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
                    };
                    // Split faces can carry distinct handles for the same
                    // analytic support. Share the STEP surface entity so a
                    // pcurve applies to every incident face, rather than
                    // forcing a reader to reproject onto a duplicate surface.
                    for other in b.surfaces() {
                        if b.surface(other).def.as_basic() == Some(support) {
                            surfaces.insert(other, value);
                        }
                    }
                    Ok(value)
                };
                let value = if let Curve::Sp(sp) = c {
                    crate::check_uv(sp.surface(), sp.uv_curve())?;
                    let basis = adjacent(sp.surface())?;
                    if explicit_sp_trim {
                        self.bounded_parameter_curve(basis, sp.uv_curve(), sp.surface())
                    } else {
                        self.parameter_curve(basis, sp.uv_curve(), sp.surface())
                    }
                } else if matches!(c, Curve::Ellipse(_) | Curve::Circle(_)) {
                    let mut supports = Vec::new();
                    for &fin in &b.edge(e).fins {
                        let Some(sid) = b.face(b.fin_face(fin)).surface else {
                            continue;
                        };
                        let Some(surface) = b.surface(sid).def.as_basic() else {
                            continue;
                        };
                        if supports.iter().any(|(s, _, _)| *s == surface) {
                            continue;
                        }
                        let uv = match (c, surface) {
                            (Curve::Circle(_), Surface::Sphere(_))
                                if bounded_circle && !turned.contains(&b.fin_face(fin)) =>
                            {
                                b.edge_interval(e).and_then(|span| {
                                    let domain = openkernel_math::Interval::new(
                                        span.start.min(span.end),
                                        span.start.max(span.end),
                                    );
                                    let cuts: Vec<_> =
                                        (0..=8).map(|i| domain.at(i as f64 / 8.)).collect();
                                    approximate::trace_interval(
                                        c,
                                        domain,
                                        &cuts,
                                        surface,
                                        b.res_linear(),
                                    )
                                    .ok()
                                })
                            }
                            (Curve::Circle(rim), Surface::Sphere(s))
                                if b.edge_ends(e).is_none()
                                    && b.ring_sphere(b.fin_face(fin)).is_none() =>
                            {
                                traces::sphere_trace(rim, s, b.res_linear())
                            }
                            (Curve::Ellipse(ellipse), Surface::Cylinder(cyl)) => {
                                traces::ellipse_trace(ellipse, cyl, b.res_linear())
                            }
                            (Curve::Ellipse(ellipse), Surface::Cone(cone)) => {
                                traces::cone_trace(ellipse, cone, b.res_linear())
                            }
                            _ => None,
                        };
                        if let Some(uv) = uv {
                            supports.push((surface, uv, adjacent(surface)?));
                        }
                    }
                    let master = self.curve(c)?;
                    let mut pcs = Vec::new();
                    for (surface, uv, basis) in supports {
                        pcs.push(self.parameter_curve(basis, &uv, surface));
                    }
                    if pcs.is_empty() {
                        master
                    } else {
                        self.emit(format_args!(
                            "SURFACE_CURVE('',#{master},{},.CURVE_3D.)",
                            refs(&pcs)
                        ))
                    }
                } else if let Curve::Nurbs(spline) = c {
                    let mut supports = Vec::new();
                    for &fin in &b.edge(e).fins {
                        let Some(sid) = b.face(b.fin_face(fin)).surface else {
                            continue;
                        };
                        let Some(surface) = b.surface(sid).def.as_basic() else {
                            continue;
                        };
                        if supports.iter().any(|(s, _)| *s == surface) {
                            continue;
                        }
                        let basis = adjacent(surface)?;
                        supports.push((surface, basis));
                    }
                    let master = self.curve(c)?;
                    let mut ids = Vec::new();
                    for (surface, basis) in supports {
                        let uv = traces::iso_trace(spline, surface).or_else(|| {
                            approximate::trace(c, spline, surface, b.res_linear()).ok()
                        });
                        if let Some(uv) = uv {
                            ids.push(self.parameter_curve(basis, &uv, surface));
                        }
                    }
                    if ids.is_empty() {
                        master
                    } else {
                        self.emit(format_args!(
                            "SURFACE_CURVE('',#{master},{},.CURVE_3D.)",
                            refs(&ids)
                        ))
                    }
                } else if let Curve::Intersection(branch) = c {
                    let supports = branch
                        .surfaces()
                        .map(|support| intersection_support(b, e, support));
                    let mut ids = Vec::new();
                    for support in &supports {
                        ids.push(adjacent(support)?);
                    }
                    let master = match analytic_master(branch, b.res_linear()) {
                        Some(exact) => exact,
                        None => Curve::Nurbs(approximate::intersection(
                            branch,
                            branch.domain(),
                            self.intersection_tolerance.unwrap_or_else(|| {
                                approximate::default_tolerance(branch, b.res_linear())
                            }),
                        )?),
                    };
                    if let Curve::Nurbs(spline) = &master {
                        let tol = self.intersection_tolerance.unwrap_or_else(|| {
                            approximate::default_tolerance(branch, b.res_linear())
                        });
                        for (id, support) in ids.iter_mut().zip(supports) {
                            // An exact rational reduction can have a different
                            // parameterisation from the implicit chart. Trace
                            // the emitted master in its own knot domain.
                            if let Ok(uv) = approximate::trace(&master, spline, support, tol) {
                                *id = self.parameter_curve(*id, &uv, support);
                            }
                        }
                    }
                    let master = self.curve(&master)?;
                    self.emit(format_args!(
                        "INTERSECTION_CURVE('',#{master},{},.CURVE_3D.)",
                        refs(&ids)
                    ))
                } else {
                    self.curve(c)?
                };
                if !exact_arc && !bounded_circle {
                    curves.insert(id, value);
                }
                value
            };
            edges.insert(
                e,
                self.emit(format_args!(
                    "EDGE_CURVE('',#{a},#{z},#{g},{})",
                    flag(sense.is_positive())
                )),
            );
        }
        let mut groups = std::collections::BTreeMap::new();
        for f in b.faces() {
            let face = b.face(f);
            let back = face.shell(Side::Back);
            let region = b.shell(back).region;
            let inner = !sheet && !general && outer.get(&region) != Some(&back);
            let faces = groups.entry(back).or_insert_with(Vec::new);
            let sid = face
                .surface
                .ok_or(Error::Unsupported("missing surface".into()))?;
            let s = b
                .surface(sid)
                .def
                .as_basic()
                .ok_or(Error::Unsupported("surface".into()))?;
            if b.region(b.shell(face.shell(Side::Front)).region).solid {
                return Err(Error::Invalid(0, "inverted shell"));
            }
            let surface = if let Some(&value) = surfaces.get(&sid) {
                value
            } else {
                let cap = cap_frame(b, f, s);
                let value = self.surface(cap.as_ref().unwrap_or(s))?;
                surfaces.insert(sid, value);
                value
            };
            let mut bounds = vec![];
            for &l in &face.loops {
                let boundary = b.loop_(l);
                let loop_id = if let Some(v) = boundary.isolated_vertex() {
                    self.emit(format_args!("VERTEX_LOOP('',#{})", vertices[&v]))
                } else {
                    let mut fins = vec![];
                    for &fin in boundary.fins() {
                        let u = b.fin(fin);
                        fins.push(self.emit(format_args!(
                            "ORIENTED_EDGE('',*,*,#{},{})",
                            edges[&u.edge],
                            flag(u.sense.is_positive())
                        )));
                    }
                    self.emit(format_args!("EDGE_LOOP('',{})", refs(&fins)))
                };
                bounds.push(self.emit(format_args!("FACE_BOUND('',#{loop_id},{})", flag(!inner))));
            }
            if bounds.is_empty() {
                if let Surface::Torus(t) = s {
                    if t.major_radius > 0. && t.major_radius < t.minor_radius {
                        bounds.push(self.torus_poles(t, surface, inner)?);
                    }
                }
            }
            if bounds.is_empty() {
                let p = self.emit(format_args!("POINT_ON_SURFACE('',#{surface},0.,0.)"));
                let v = self.emit(format_args!("VERTEX_POINT('',#{p})"));
                let l = self.emit(format_args!("VERTEX_LOOP('',#{v})"));
                bounds.push(self.emit(format_args!("FACE_BOUND('',#{l},.T.)")));
            }
            let forward = b.face_orientation(f).unwrap().is_positive();
            faces.push(self.emit(format_args!(
                "ADVANCED_FACE('',{},#{surface},{})",
                refs(&bounds),
                flag(forward ^ inner)
            )));
            if let Some(map) = &mut self.pmi_faces {
                map.insert(f, self.last);
            }
        }
        if general {
            let shells = groups
                .into_values()
                .map(|faces| self.add(format!("OPEN_SHELL('',{})", refs(&faces))))
                .collect::<Vec<_>>();
            return Ok(vec![
                self.add(format!("SHELL_BASED_SURFACE_MODEL('',{})", refs(&shells)))
            ]);
        }
        if sheet {
            let faces = groups
                .into_values()
                .next()
                .ok_or(Error::Invalid(0, "empty sheet"))?;
            let kind = if b.edges().all(|e| b.edge(e).fins.len() == 2) {
                "CLOSED_SHELL"
            } else {
                "OPEN_SHELL"
            };
            let shell = self.add(format!("{kind}('',{})", refs(&faces)));
            return Ok(vec![
                self.add(format!("SHELL_BASED_SURFACE_MODEL('',(#{shell}))"))
            ]);
        }
        let mut items = Vec::new();
        for region in b.regions().filter(|&r| b.region(r).solid) {
            let outside = outer
                .get(&region)
                .ok_or(Error::Invalid(0, "missing exterior boundary"))?;
            let mut closed = |shell| -> Result<_> {
                let faces = groups
                    .remove(&shell)
                    .ok_or(Error::Invalid(0, "missing shell boundary"))?;
                Ok(self.add(format!("CLOSED_SHELL('',{})", refs(&faces))))
            };
            let shell = closed(*outside)?;
            let holes = b
                .region(region)
                .shells
                .iter()
                .copied()
                .filter(|s| s != outside)
                .map(closed)
                .collect::<Result<Vec<_>>>()?;
            let item = if holes.is_empty() {
                self.add(format!("MANIFOLD_SOLID_BREP('',#{shell})"))
            } else {
                let voids = holes
                    .into_iter()
                    .map(|h| self.add(format!("ORIENTED_CLOSED_SHELL('',*,#{h},.F.)")))
                    .collect::<Vec<_>>();
                self.add(format!("BREP_WITH_VOIDS('',#{shell},{})", refs(&voids)))
            };
            items.push(item);
        }
        if items.is_empty() || !groups.is_empty() {
            return Err(Error::Invalid(0, "inconsistent region boundaries"));
        }
        Ok(items)
    }
}

// Walking from the exterior first enters each material region across
// its outer shell. Other shells of that same region bound its cavities.
fn outer_shells(b: &Body) -> Result<HashMap<RegionId, ShellId>> {
    use std::collections::HashSet;
    let mut outer = HashMap::new();
    let mut reached = HashSet::from([b.exterior()]);
    let mut stack = vec![b.exterior()];
    while let Some(region) = stack.pop() {
        for &shell in &b.region(region).shells {
            let mut across = b
                .shell(shell)
                .faces
                .iter()
                .map(|u| b.face(u.face).shell(u.side.opposite()));
            let other = across.next().ok_or(Error::Invalid(0, "empty shell"))?;
            if across.any(|s| s != other) {
                return Err(Error::Unsupported("non-manifold shell".into()));
            }
            let next = b.shell(other).region;
            if reached.insert(next) {
                stack.push(next);
                if b.region(next).solid {
                    outer.insert(next, other);
                }
            }
        }
    }
    if reached.len() != b.regions().count() || b.shells().count() != 2 * (reached.len() - 1) {
        return Err(Error::Invalid(0, "invalid shell nesting"));
    }
    Ok(outer)
}

pub fn write_text(body: &Body, schema: Schema) -> Result<String> {
    write_parts(&[body], schema)
}

/// Export the oriented faces and shared edge/vertex topology of a General
/// body as an AP214/AP242 non-manifold surface representation. This explicit
/// boundary export does not carry material/void regions or radial fin order.
/// Use XT when those volumetric semantics must round-trip.
/// Full periodic contact seams may add face partitions without changing geometry.
/// Local vertex tolerances become half the common STEP uncertainty, which
/// can coarsen the imported body's resolution. Individual tolerances are lost.
/// Edge tolerances, wire/acorn components, inverted material faces and AP203
/// are unsupported.
pub fn write_general_boundary(body: &Body, schema: Schema) -> Result<String> {
    if matches!(schema, Schema::Ap203) || body.kind() != BodyKind::General {
        return Err(Error::Unsupported(
            "General boundary export requires AP214 or AP242 and a General body".into(),
        ));
    }
    if body.edges().any(|e| body.edge(e).tolerance.is_some()) {
        return Err(Error::Unsupported(
            "General boundary edge tolerances".into(),
        ));
    }
    let linear = body
        .vertices()
        .map(|v| body.vertex_tolerance(v))
        .fold(body.res_linear() / 2., f64::max)
        * 2.;
    if !linear.is_finite() {
        return Err(Error::Invalid(0, "excessive uncertainty"));
    }
    let boundary = general::split_periodic(body)?;
    write_product(&[&boundary], None, schema, Some(linear), Extra::Boundary)
}

/// Write independent components of one product in a common metre context.
/// Identical body-local node IDs across components are allowed.
pub fn write_parts(bodies: &[&Body], schema: Schema) -> Result<String> {
    write_product(bodies, None, schema, None, Extra::None)
}

/// Export a single body with explicit intersection fitting tolerance.
pub fn write_text_with_options(
    body: &Body,
    schema: Schema,
    options: &WriteOptions,
) -> Result<String> {
    write_parts_with_options(&[body], schema, options)
}

pub fn write_parts_with_options(
    bodies: &[&Body],
    schema: Schema,
    options: &WriteOptions,
) -> Result<String> {
    write_product_options(bodies, None, schema, None, Extra::None, options)
}

pub fn write_graph_with_options(
    a: &crate::AssemblyGraph,
    schema: Schema,
    options: &WriteOptions,
) -> Result<String> {
    write_product_options(
        &a.parts.iter().collect::<Vec<_>>(),
        Some(&a.assemblies),
        schema,
        None,
        Extra::None,
        options,
    )
}

/// A root product with one body per child and one rigid placement per occurrence.
pub fn write_assembly(a: &crate::Assembly, schema: Schema) -> Result<String> {
    let list = a
        .instances
        .iter()
        .map(|i| Instance {
            part: Component::Body(i.part),
            transform: i.transform,
        })
        .collect();
    write_product(
        &a.parts.iter().collect::<Vec<_>>(),
        Some(&[list]),
        schema,
        None,
        Extra::None,
    )
}

/// Write one product and one local coordinate system per definition.
pub fn write_graph(a: &crate::AssemblyGraph, schema: Schema) -> Result<String> {
    write_product(
        &a.parts.iter().collect::<Vec<_>>(),
        Some(&a.assemblies),
        schema,
        None,
        Extra::None,
    )
}

/// Export paired fin curves. Local tolerances become half the common
/// STEP uncertainty, which can coarsen resolution across the body.
pub fn write_with_traces(body: &Body, schema: Schema) -> Result<String> {
    let linear = body
        .edges()
        .map(|e| body.edge_tolerance(e))
        .chain(body.vertices().map(|v| body.vertex_tolerance(v)))
        .fold(body.res_linear() / 2., f64::max)
        * 2.;
    if !linear.is_finite() {
        return Err(Error::Invalid(0, "excessive uncertainty"));
    }
    write_product(&[body], None, schema, Some(linear), Extra::None)
}

/// Write an exact AP242 body with an associated triangulated surface set.
/// Supply the body's mesh in metres, in its local frame, with zero-based
/// indices and oriented triangles. The caller controls the approximation.
/// No normals or face associations are exported.
pub fn write_with_tessellation(
    body: &Body,
    points: &[Vec3],
    triangles: &[[u32; 3]],
) -> Result<String> {
    if points.is_empty() || triangles.is_empty() || points.iter().any(|p| !p.is_finite()) {
        return Err(Error::Invalid(0, "empty or nonfinite tessellation"));
    }
    for &[a, b, c] in triangles {
        let [a, b, c] = [a, b, c].map(|i| i as usize);
        if a.max(b).max(c) >= points.len()
            || (points[b] - points[a])
                .cross(points[c] - points[a])
                .normalized()
                .is_none()
        {
            return Err(Error::Invalid(0, "invalid tessellation triangle"));
        }
    }
    write_product(
        &[body],
        None,
        Schema::Ap242,
        None,
        Extra::Mesh(Tessellation { points, triangles }),
    )
}

struct Tessellation<'a> {
    points: &'a [Vec3],
    triangles: &'a [[u32; 3]],
}

impl File {
    // Stream both large aggregates into the Part 21 buffer. With no
    // normals, pnindex is empty and triangles index coordinates directly.
    fn tessellation(&mut self, mesh: Tessellation<'_>, ctx: usize, exact: usize) {
        let n = mesh.points.len();
        self.last += 1;
        let coords = self.last;
        write!(self.text, "#{coords}=COORDINATES_LIST('',{n},(").unwrap();
        for (i, p) in mesh.points.iter().enumerate() {
            if i != 0 {
                self.text.push(',');
            }
            self.text.push('(');
            push_number(&mut self.text, p.x);
            self.text.push(',');
            push_number(&mut self.text, p.y);
            self.text.push(',');
            push_number(&mut self.text, p.z);
            self.text.push(')');
        }
        self.text.push_str("));\n");
        self.last += 1;
        let set = self.last;
        write!(
            self.text,
            "#{set}=TRIANGULATED_SURFACE_SET('',#{coords},{n},(),(),("
        )
        .unwrap();
        for (i, tri) in mesh.triangles.iter().enumerate() {
            if i != 0 {
                self.text.push(',');
            }
            let [a, b, c] = tri.map(|index| u64::from(index) + 1);
            write!(self.text, "({a},{b},{c})").unwrap();
        }
        self.text.push_str("));\n");
        let repr = self.add(format!(
            "TESSELLATED_SHAPE_REPRESENTATION('',(#{set}),#{ctx})"
        ));
        // The mesh is an alternative view. A shape relationship can
        // make readers add its triangles to the product a second time.
        self.add(format!(
            "REPRESENTATION_RELATIONSHIP('tessellation','',#{exact},#{repr})"
        ));
    }
}

/// Attach semantic form tolerances to a single AP242 product. No
/// graphical presentation is generated.
pub fn write_with_pmi(body: &Body, pmi: &[FormTolerance]) -> Result<String> {
    write_with_datums(body, pmi, &[])
}

/// Write form and planar orientation tolerances on one AP242 solid.
/// A repeated datum letter refers to the same datum system.
pub fn write_with_datums(
    body: &Body,
    pmi: &[FormTolerance],
    datums: &[DatumTolerance],
) -> Result<String> {
    crate::validate_datums(body, datums)?;
    if (!pmi.is_empty() || !datums.is_empty())
        && (body.kind() != BodyKind::Solid
            || body.regions().filter(|&r| body.region(r).solid).count() != 1)
    {
        return Err(Error::Unsupported("tolerances require one solid".into()));
    }
    for spec in pmi {
        spec.validate(body, 0)?;
    }
    write_product(&[body], None, Schema::Ap242, None, Extra::Pmi(pmi, datums))
}

/// Export the intersection of a B-rep solid and a planar half-space as
/// STEP CSG. Pass the uncut solid. The plane normal points out of the
/// retained material. This preserves non-rational plane–torus sections.
pub fn write_plane_cut(body: &Body, plane: Plane, schema: Schema) -> Result<String> {
    if matches!(schema, Schema::Ap203) || body.kind() != BodyKind::Solid {
        return Err(Error::Unsupported(
            "plane cuts require an AP214 or AP242 solid".into(),
        ));
    }
    plane
        .validate()
        .map_err(|_| Error::Invalid(0, "invalid cutting plane"))?;
    write_product(&[body], None, schema, None, Extra::Cut(plane))
}

enum Extra<'a> {
    None,
    Boundary,
    Cut(Plane),
    Mesh(Tessellation<'a>),
    Pmi(&'a [FormTolerance], &'a [DatumTolerance]),
}

fn write_product(
    bodies: &[&Body],
    instances: Option<&[Vec<Instance<Component>>]>,
    schema: Schema,
    accuracy: Option<f64>,
    extra: Extra<'_>,
) -> Result<String> {
    write_product_options(
        bodies,
        instances,
        schema,
        accuracy,
        extra,
        &WriteOptions::default(),
    )
}

fn write_product_options(
    bodies: &[&Body],
    instances: Option<&[Vec<Instance<Component>>]>,
    schema: Schema,
    accuracy: Option<f64>,
    extra: Extra<'_>,
    options: &WriteOptions,
) -> Result<String> {
    if options
        .intersection_tolerance
        .is_some_and(|t| !t.is_finite() || t <= 0.0)
    {
        return Err(Error::Unsupported(
            "invalid intersection export tolerance".into(),
        ));
    }
    if let Some(graph) = instances {
        crate::validate_graph(graph, bodies.len())?;
    }
    let body = bodies
        .first()
        .ok_or(Error::Unsupported("empty product".into()))?;
    if bodies.iter().any(|b| b.res_linear() != body.res_linear()) {
        return Err(Error::Unsupported("multiple linear resolutions".into()));
    }
    let (name, protocol, year) = match schema {
        Schema::Ap203 => ("CONFIG_CONTROL_DESIGN", "config_control_design", 1994),
        Schema::Ap214 => ("AUTOMOTIVE_DESIGN", "automotive_design", 2000),
        Schema::Ap242 => (
            "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {1 0 10303 442 1 1 4 }",
            "ap242_managed_model_based_3d_engineering",
            2013,
        ),
    };
    let mut file = File {
        general_boundary: matches!(extra, Extra::Boundary),
        intersection_tolerance: options.intersection_tolerance,
        ..File::default()
    };
    if matches!(extra, Extra::Pmi(..)) {
        file.pmi_faces = Some(HashMap::new());
    }
    writeln!(file.text,"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('OpenKernel B-rep'),'2;1');\nFILE_NAME('part.step','1970-01-01T00:00:00',(''),(''),'OpenKernel','OpenKernel','');\nFILE_SCHEMA(('{name}'));\nENDSEC;\nDATA;").unwrap();
    let mut items = Vec::with_capacity(bodies.len() + 1);
    let mut part_items = Vec::with_capacity(bodies.len());
    for part in bodies {
        let roots = file.body(part, accuracy.is_some())?;
        items.extend_from_slice(&roots);
        part_items.push(roots);
    }
    if let Extra::Cut(plane) = extra {
        let [solid] = items[..] else {
            return Err(Error::Unsupported("plane cut requires one solid".into()));
        };
        let base = file.surface(&Surface::Plane(plane))?;
        let half = file.add(format!("HALF_SPACE_SOLID('',#{base},.T.)"));
        let result = file.add(format!(
            "BOOLEAN_RESULT('',.INTERSECTION.,#{solid},#{half})"
        ));
        items[0] = file.add(format!("CSG_SOLID('',#{result})"));
    }
    let application = match schema {
        Schema::Ap242 => "Managed model based 3d engineering",
        Schema::Ap203 | Schema::Ap214 => "mechanical design",
    };
    let app = file.add(format!("APPLICATION_CONTEXT('{application}')"));
    file.add(format!(
        "APPLICATION_PROTOCOL_DEFINITION('international standard','{protocol}',{year},#{app})"
    ));
    let pc = file.add(format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    let context = file.add(format!(
        "PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"
    ));
    let length = file.add("(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.))".into());
    let angle = file.add("(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.))".into());
    let solid_angle = file.add("(NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT())".into());
    let accuracy = file.add(format!(
        "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{length},'distance_accuracy_value','')",
        number(
            accuracy
                .unwrap_or(body.res_linear())
                .max(2.0 * options.intersection_tolerance.unwrap_or(0.0))
        )
    ));
    let ctx=file.add(format!("(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{accuracy})) GLOBAL_UNIT_ASSIGNED_CONTEXT((#{length},#{angle},#{solid_angle})) REPRESENTATION_CONTEXT('','3D'))"));
    let placement = file.axes(Vec3::ZERO, Vec3::Z, Vec3::X);
    let product = |file: &mut File, no: usize, items: &[usize], brep: bool| {
        let product = file.add(format!("PRODUCT('{no}','part {no}','',(#{pc}))"));
        let form = file.add(format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
        let def = file.add(format!(
            "PRODUCT_DEFINITION('design','',#{form},#{context})"
        ));
        let shape = file.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{def})"));
        let kind = if matches!(extra, Extra::Cut(_)) {
            "CSG_SHAPE_REPRESENTATION"
        } else if matches!(extra, Extra::Boundary) {
            "NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION"
        } else if brep {
            "ADVANCED_BREP_SHAPE_REPRESENTATION"
        } else {
            "SHAPE_REPRESENTATION"
        };
        let repr = file.add(format!("{kind}('',{},#{ctx})", refs(items)));
        file.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{shape},#{repr})"));
        (def, repr, shape)
    };
    if let Some(graph) = instances {
        let mut parents = Vec::new();
        for (i, occurrences) in graph.iter().enumerate() {
            let mut locations = vec![placement];
            for inst in occurrences {
                let t = inst.transform;
                locations.push(file.axes(t.offset(), t.direction(Vec3::Z), t.direction(Vec3::X)));
            }
            let product = product(&mut file, i + 1, &locations, false);
            parents.push((product, locations));
        }
        let children = part_items
            .iter()
            .enumerate()
            .map(|(i, roots)| {
                let mut definitions = vec![placement];
                definitions.extend_from_slice(roots);
                product(
                    &mut file,
                    i + graph.len() + 1,
                    &definitions,
                    bodies[i].kind() == BodyKind::Solid,
                )
            })
            .collect::<Vec<_>>();
        let mut number = 0;
        for (occurrences, &((parent, root, _), ref locations)) in graph.iter().zip(&parents) {
            for (i, inst) in occurrences.iter().enumerate() {
                number += 1;
                let (child, repr, _) = match inst.part {
                    Component::Body(j) => children[j],
                    Component::Assembly(j) => parents[j].0,
                };
                let usage = file.add(format!(
                    "NEXT_ASSEMBLY_USAGE_OCCURRENCE('{}','','',#{parent},#{child},$)",
                    number
                ));
                let shape = file.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{usage})"));
                let transform = file.add(format!(
                    "ITEM_DEFINED_TRANSFORMATION('','',#{placement},#{})",
                    locations[i + 1]
                ));
                let relation=file.add(format!("(REPRESENTATION_RELATIONSHIP('','',#{root},#{repr}) REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{transform}) SHAPE_REPRESENTATION_RELATIONSHIP())"));
                file.add(format!(
                    "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{relation},#{shape})"
                ));
            }
        }
    } else {
        items.insert(0, placement);
        let (_, exact, shape) = product(
            &mut file,
            1,
            &items,
            bodies.iter().all(|b| b.kind() == BodyKind::Solid),
        );
        if let (Some(faces), Extra::Pmi(pmi, datums)) = (file.pmi_faces.take(), &extra) {
            let mut aspects = HashMap::new();
            let mut systems = HashMap::new();
            for (face, magnitude, kind, reference) in pmi
                .iter()
                .map(|s| (s.face, s.magnitude, s.kind.entity(), None))
                .chain(datums.iter().map(|s| {
                    (
                        s.face,
                        s.magnitude,
                        s.kind.entity(),
                        Some((s.datum, s.datum_face)),
                    )
                }))
            {
                let aspect = *aspects.entry(face).or_insert_with(|| {
                    let id = file.add(format!("SHAPE_ASPECT('',$,#{shape},.T.)"));
                    let item = faces[&face];
                    file.add(format!(
                        "GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#{id},#{exact},#{item})"
                    ));
                    id
                });
                let value = file.add(format!(
                    "LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE({}),#{length})",
                    number(magnitude)
                ));
                if let Some((letter, base)) = reference {
                    let system = *systems.entry(letter).or_insert_with(|| {
                        let feature = file.add(format!("DATUM_FEATURE('',$,#{shape},.T.)"));
                        let item = faces[&base];
                        file.add(format!(
                            "GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#{feature},#{exact},#{item})"
                        ));
                        let datum = file.add(format!("DATUM('',$,#{shape},.F.,'{letter}')"));
                        file.add(format!(
                            "SHAPE_ASPECT_RELATIONSHIP('',$,#{feature},#{datum})"
                        ));
                        let compartment = file.add(format!(
                            "DATUM_REFERENCE_COMPARTMENT('',$,#{shape},.F.,#{datum},$)"
                        ));
                        file.add(format!("DATUM_SYSTEM('',$,#{shape},.F.,(#{compartment}))"))
                    });
                    file.add(format!("(GEOMETRIC_TOLERANCE('',$,#{value},#{aspect}) GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE((#{system})) {kind}())"));
                } else {
                    file.add(format!("{kind}('',$,#{value},#{aspect})"));
                }
            }
        }
        if let Extra::Mesh(mesh) = extra {
            file.tessellation(mesh, ctx, exact);
        }
    }
    file.text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    Ok(file.text)
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("({})", items.collect::<Vec<_>>().join(","))
}
fn reals(v: &[f64]) -> String {
    list(v.iter().copied().map(number))
}
fn knot_lists(knots: &openkernel_geom::KnotVector) -> (String, String) {
    let (k, m) = knots.distinct();
    (list(m.iter().map(usize::to_string)), reals(&k))
}
impl File {
    fn spline_curve(
        &mut self,
        c: &openkernel_geom::NurbsCurve,
        support: Option<&Surface>,
    ) -> String {
        let poles = list(c.points().iter().map(|&p| {
            let id = if support.is_some() {
                let u = p.x;
                self.add(format!(
                    "CARTESIAN_POINT('',({},{}))",
                    number(u),
                    number(p.y)
                ))
            } else {
                self.point(p)
            };
            format!("#{id}")
        }));
        let (m, k) = knot_lists(c.knots());
        let base = format!(
            "{},{poles},.UNSPECIFIED.,{},.U.",
            c.degree(),
            flag(c.is_closed())
        );
        let knots = format!("{m},{k},.UNSPECIFIED.");
        if let Some(weights) = c.weights() {
            format!("(BOUNDED_CURVE() B_SPLINE_CURVE({base}) B_SPLINE_CURVE_WITH_KNOTS({knots}) CURVE() GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE({}) REPRESENTATION_ITEM(''))",reals(weights))
        } else {
            format!("B_SPLINE_CURVE_WITH_KNOTS('',{base},{knots})")
        }
    }

    fn spline_surface(&mut self, s: &openkernel_geom::NurbsSurface) -> String {
        let (_, nv) = s.counts();
        let grid = list(
            s.points()
                .chunks(nv)
                .map(|row| list(row.iter().map(|&p| format!("#{}", self.point(p))))),
        );
        let (mu, u) = knot_lists(s.u_knots());
        let (mv, v) = knot_lists(s.v_knots());
        let (cu, cv) = s.is_closed();
        let base = format!(
            "{},{},{grid},.UNSPECIFIED.,{},{},.U.",
            s.u_degree(),
            s.v_degree(),
            flag(cu),
            flag(cv)
        );
        let knots = format!("{mu},{mv},{u},{v},.UNSPECIFIED.");
        if let Some(w) = s.weights() {
            let weights = list(w.chunks(nv).map(reals));
            format!("(BOUNDED_SURFACE() B_SPLINE_SURFACE({base}) B_SPLINE_SURFACE_WITH_KNOTS({knots}) GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_SURFACE({weights}) REPRESENTATION_ITEM('') SURFACE())")
        } else {
            format!("B_SPLINE_SURFACE_WITH_KNOTS('',{base},{knots})")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_and_exponential_reals_remain_exact_in_the_file_buffer() {
        for x in [
            -0.,
            0.,
            1.,
            -1.,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
            f64::MAX,
            0.1,
            -1e-40,
            1.25e80,
            1e26,
        ] {
            let mut file = String::from("DIRECTION('',(");
            let start = file.len();
            push_number(&mut file, x);
            let value = &file[start..];
            assert!(value.contains('.') && !value.contains('e'), "{value}");
            assert_eq!(value.parse::<f64>().unwrap().to_bits(), x.to_bits());
        }
    }
}
