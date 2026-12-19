//! Resolve supported manifold entities into typed, checked OpenKernel bodies.
use crate::{
    part21::{self, Document, Record, Value},
    Error, Result,
};
use openkernel_geom::{
    Circle, Cone, Curve, Cylinder, Ellipse, Line, Plane, Sphere, Surface, Torus,
};
use openkernel_math::{tol, Vec3};
use openkernel_topo::{Body, BodyKind, EdgeId, Sense, VertexId};
use std::collections::{BTreeMap, BTreeSet};

fn sense(positive: bool) -> Sense {
    if positive {
        Sense::Positive
    } else {
        Sense::Negative
    }
}
fn invalid(id: u32) -> Error {
    Error::Invalid(id, "unexpected arguments or reference type")
}
impl Record {
    fn value(&self, id: u32, n: usize) -> Result<&Value> {
        self.args.get(n).ok_or_else(|| invalid(id))
    }
    fn link(&self, id: u32, n: usize) -> Result<u32> {
        match self.value(id, n)? {
            Value::Ref(i) => Ok(*i),
            _ => Err(invalid(id)),
        }
    }
    fn links(&self, id: u32, n: usize) -> Result<Vec<u32>> {
        let Value::List(items) = self.value(id, n)? else {
            return Err(invalid(id));
        };
        items
            .iter()
            .map(|v| match v {
                Value::Ref(i) => Ok(*i),
                _ => Err(invalid(id)),
            })
            .collect()
    }
    fn flag(&self, id: u32, n: usize) -> Result<bool> {
        match self.value(id, n)? {
            Value::Enum(v) if v == "T" => Ok(true),
            Value::Enum(v) if v == "F" => Ok(false),
            _ => Err(invalid(id)),
        }
    }
    fn number(&self, id: u32, n: usize) -> Result<f64> {
        match self.value(id, n)? {
            Value::Real(v) => Ok(*v),
            _ => Err(invalid(id)),
        }
    }
}

// A view shared by all shapes in a file. Keep the public sorted
// document and avoid repeated tree walks for ordinary small labels.
// Storage depends on record count, never on the largest label.
struct Lookup<'a> {
    document: &'a Document,
    slots: Vec<Option<&'a Vec<Record>>>,
    junctions: BTreeSet<u32>,
}

impl<'a> Lookup<'a> {
    fn new(document: &'a Document) -> Self {
        let mut slots = vec![None; document.data.len()];
        for (&id, record) in &document.data {
            let Some(slot) = slots.get_mut(id as usize - 1) else {
                break;
            };
            *slot = Some(record);
        }
        // A closed edge's STEP vertex is artificial only when no other
        // physical edge meets it. Explicit parameter seams are removed by
        // periodic_bound and do not make physical junctions.
        let mut incident = BTreeMap::<u32, usize>::new();
        for (&id, records) in &document.data {
            for r in records {
                if r.name != "EDGE_CURVE" {
                    continue;
                }
                let (Ok(a), Ok(b), Ok(g)) = (r.link(id, 1), r.link(id, 2), r.link(id, 3)) else {
                    continue; // The shape decoder reports malformed records.
                };
                if matches!(document.data.get(&g).map(Vec::as_slice), Some([r]) if r.name == "SEAM_CURVE")
                {
                    continue;
                }
                *incident.entry(a).or_default() += 1;
                if b != a {
                    *incident.entry(b).or_default() += 1;
                }
            }
        }
        Self {
            document,
            slots,
            junctions: incident
                .into_iter()
                .filter_map(|(v, n)| (n > 1).then_some(v))
                .collect(),
        }
    }

    fn parts(&self, id: u32) -> Option<&'a [Record]> {
        let n = (id as usize).checked_sub(1)?;
        match self.slots.get(n) {
            Some(slot) => *slot,
            None => self.document.data.get(&id),
        }
        .map(Vec::as_slice)
    }
}

struct Model<'a> {
    data: &'a Lookup<'a>,
    scale: f64,
    radians: f64,
    body: Body,
    vertices: BTreeMap<u32, VertexId>,
    curves: BTreeMap<(u32, bool), openkernel_topo::CurveId>,
    surfaces: BTreeMap<u32, openkernel_topo::SurfaceId>,
    edges: BTreeMap<u32, EdgeId>,
    keep_vertices: BTreeSet<u32>,
    for_healing: bool,
}
mod assembly;
mod bounded;
mod extrusion;
mod parameter_trim;
mod periodic;
mod revolution;
mod tessellation;
mod traces;
pub use assembly::{read_assembly, read_graph, read_graph_for_healing};
pub use tessellation::{read_tessellated, TessellatedMesh};
impl<'a> Model<'a> {
    fn new(data: &'a Lookup<'a>, scale: f64, radians: f64, sheet: bool) -> Self {
        Self {
            data,
            scale,
            radians,
            body: Body::new(if sheet {
                BodyKind::Sheet
            } else {
                BodyKind::Solid
            }),
            vertices: BTreeMap::new(),
            curves: BTreeMap::new(),
            surfaces: BTreeMap::new(),
            edges: BTreeMap::new(),
            keep_vertices: data.junctions.clone(),
            for_healing: false,
        }
    }
    fn get(&self, i: u32) -> Result<&Record> {
        let Some(parts) = self.data.parts(i) else {
            return Err(Error::Invalid(i, "dangling reference"));
        };
        if parts.len() != 1 {
            return Err(Error::Unsupported(format!("complex entity #{i}")));
        }
        Ok(&parts[0])
    }
    fn expect(&self, i: u32, name: &str) -> Result<&Record> {
        let r = self.get(i)?;
        if r.name != name {
            return Err(invalid(i));
        }
        Ok(r)
    }
    fn xyz(&self, i: u32, name: &str) -> Result<Vec3> {
        let Value::List(coords) = self.expect(i, name)?.value(i, 1)? else {
            return Err(invalid(i));
        };
        let [Value::Real(x), Value::Real(y), Value::Real(z)] = coords.as_slice() else {
            return Err(invalid(i));
        };
        Ok(Vec3::new(*x, *y, *z))
    }
    fn point(&self, i: u32) -> Result<Vec3> {
        Ok(self.xyz(i, "CARTESIAN_POINT")? * self.scale)
    }
    fn dir(&self, i: u32) -> Result<Vec3> {
        self.xyz(i, "DIRECTION")?
            .normalized()
            .ok_or_else(|| invalid(i))
    }
    fn axes(&self, i: u32) -> Result<(Vec3, Vec3, Vec3)> {
        let r = self.expect(i, "AXIS2_PLACEMENT_3D")?;
        let p = self.point(r.link(i, 1)?)?;
        let z = if r.value(i, 2)? == &Value::Omitted {
            Vec3::Z
        } else {
            self.dir(r.link(i, 2)?)?
        };
        let x = if r.value(i, 3)? == &Value::Omitted {
            if z.x.abs() > 1. - tol::UNIT {
                Vec3::Y
            } else {
                Vec3::X
            }
        } else {
            self.dir(r.link(i, 3)?)?
        };
        Ok((
            p,
            z,
            (x - z * z.dot(x)).normalized().ok_or_else(|| invalid(i))?,
        ))
    }
    fn surface(&self, i: u32, bounds: &[u32]) -> Result<(Surface, Sense)> {
        if let Some([r]) = self.data.parts(i) {
            if r.name == "OFFSET_SURFACE" {
                return self.offset(i, r).map(|s| (s, Sense::Positive));
            }
            if r.name == "SURFACE_OF_REVOLUTION" {
                return self.revolution(i, r);
            }
            if r.name == "SURFACE_OF_LINEAR_EXTRUSION" {
                let vector = r.link(i, 2)?;
                let v = self.expect(vector, "VECTOR")?;
                if v.number(vector, 2)? <= 0. {
                    return Err(invalid(vector));
                }
                let dir = self.dir(v.link(vector, 1)?)?;
                return match self.curve(r.link(i, 1)?)? {
                    Curve::Line(line) => {
                        let n = line
                            .direction
                            .cross(dir)
                            .normalized()
                            .ok_or_else(|| invalid(i))?;
                        let plane =
                            Plane::new(line.point, n, line.direction).map_err(|_| invalid(i))?;
                        Ok((Surface::Plane(plane), Sense::Positive))
                    }
                    Curve::Circle(c) if c.normal.cross(dir).norm() <= tol::ANGULAR => {
                        // The natural cylinder normal points outwards.
                        // Profile tangent × sweep vector can point inwards.
                        let s = Cylinder::new(c.centre, c.normal, c.radius, c.x_axis)
                            .map_err(|_| invalid(i))?;
                        Ok((Surface::Cylinder(s), sense(c.normal.dot(dir) > 0.)))
                    }
                    profile => self
                        .bounded_extrusion(i, profile, dir, bounds)
                        .map(|s| (s, Sense::Positive)),
                };
            }
        }
        self.basic_surface(i).map(|s| (s, Sense::Positive))
    }

    fn revolution(&self, i: u32, r: &Record) -> Result<(Surface, Sense)> {
        let axis = r.link(i, 2)?;
        let placement = self.expect(axis, "AXIS1_PLACEMENT")?;
        let origin = self.point(placement.link(axis, 1)?)?;
        let dir = if placement.value(axis, 2)? == &Value::Omitted {
            Vec3::Z
        } else {
            self.dir(placement.link(axis, 2)?)?
        };
        let foot = |p: Vec3| origin + dir * dir.dot(p - origin);
        // The first parameter follows the rotation. At the outer
        // meridian the second runs along the profile's own tangent.
        match self.curve(r.link(i, 1)?)? {
            Curve::Nurbs(profile) => NurbsSurface::revolve(&profile, origin, dir)
                .map(|s| (Surface::Nurbs(s), Sense::Positive))
                .map_err(|_| invalid(i)),
            Curve::Line(line) if line.direction.cross(dir).norm() <= tol::ANGULAR => {
                let centre = foot(line.point);
                let delta = line.point - centre;
                let x = delta.normalized().ok_or_else(|| invalid(i))?;
                let cylinder =
                    Cylinder::new(centre, dir, delta.norm(), x).map_err(|_| invalid(i))?;
                Ok((
                    Surface::Cylinder(cylinder),
                    sense(dir.dot(line.direction) > 0.),
                ))
            }
            Curve::Circle(c) => {
                let centre = foot(c.centre);
                let delta = c.centre - centre;
                let x = delta.normalized().ok_or_else(|| invalid(i))?;
                let y = dir.cross(x);
                if c.normal.cross(y).norm() > tol::ANGULAR {
                    return Err(Error::Unsupported("expected a torus meridian".into()));
                }
                // Torus retains the positive-radius branch for horn/apple profiles;
                // the imported trims still have to pass the usual topology checks.
                let torus =
                    Torus::new(centre, dir, delta.norm(), c.radius, x).map_err(|_| invalid(i))?;
                Ok((Surface::Torus(torus), sense(c.normal.dot(y) < 0.)))
            }
            _ => Err(Error::Unsupported("revolution profile".into())),
        }
    }
    // Retain a parallel analytic surface in the same local frame. A
    // second offset wrapper is not a basic surface, bounding recursion.
    fn offset(&self, i: u32, r: &Record) -> Result<Surface> {
        if r.args.len() != 4 || !matches!(r.value(i,3)?, Value::Enum(v) if v=="F" || v=="U") {
            return Err(invalid(i));
        }
        let basis = r.link(i, 1)?;
        let mut s = self.basic_surface(basis)?;
        s.validate().map_err(|_| invalid(basis))?;
        let d = r.number(i, 2)? * self.scale;
        match &mut s {
            Surface::Plane(p) => p.point += p.normal * d,
            Surface::Cylinder(c) => c.radius += d,
            Surface::Sphere(b) => b.radius += d,
            Surface::Torus(t)
                if t.minor_radius < t.major_radius && t.minor_radius + d < t.major_radius =>
            {
                t.minor_radius += d
            }
            Surface::Cone(c) => {
                // The normal points out on the positive sheet and back
                // towards the apex. The perpendicular shift moves both
                // the origin and the reference radius.
                c.point -= c.axis * (d * c.sin_half_angle);
                c.radius += d * c.cos_half_angle;
            }
            _ => return Err(Error::Unsupported("offset basis or singularity".into())),
        }
        s.validate().map_err(|_| invalid(i))?;
        Ok(s)
    }
    fn basic_surface(&self, i: u32) -> Result<Surface> {
        if let Some(fields) = self.spline(i, "SURFACE", 7, 5)? {
            return self.spline_surface(i, fields);
        }
        let r = self.get(i)?;
        let (p, z, x) = self.axes(r.link(i, 1)?)?;
        let len = |n| r.number(i, n).map(|v| v * self.scale);
        Ok(match r.name.as_str() {
            "PLANE" => Surface::Plane(Plane {
                point: p,
                normal: z,
                x_axis: x,
            }),
            "SPHERICAL_SURFACE" => Surface::Sphere(Sphere {
                centre: p,
                axis: z,
                x_axis: x,
                radius: len(2)?,
            }),
            "CYLINDRICAL_SURFACE" => Surface::Cylinder(Cylinder {
                point: p,
                axis: z,
                x_axis: x,
                radius: len(2)?,
            }),
            "CONICAL_SURFACE" => Surface::Cone(
                Cone::new(p, z, len(2)?, r.number(i, 3)? * self.radians, x)
                    .map_err(|_| invalid(i))?,
            ),
            "TOROIDAL_SURFACE" => Surface::Torus(Torus {
                centre: p,
                axis: z,
                x_axis: x,
                major_radius: len(2)?,
                minor_radius: len(3)?,
            }),
            _ => return Err(Error::Unsupported(r.name.clone())),
        })
    }
    fn curve(&self, i: u32) -> Result<Curve> {
        self.curve_in(i, None)
    }

    // In a plane the lift from UV coordinates is affine, so even
    // rational controls can be mapped exactly with unchanged weights.
    fn pair(&self, i: u32, name: &str) -> Result<(f64, f64)> {
        let coords = list(i, self.expect(i, name)?.value(i, 1)?)?;
        let [Value::Real(u), Value::Real(v)] = coords else {
            return Err(invalid(i));
        };
        Ok((*u, *v))
    }
    fn planar_vector(&self, i: u32, name: &str, plane: &Plane) -> Result<Vec3> {
        let (u, v) = self.pair(i, name)?;
        Ok(plane.x_axis * u + plane.y_axis() * v)
    }
    fn point_in(&self, i: u32, plane: Option<&Plane>) -> Result<Vec3> {
        match plane {
            None => self.point(i),
            Some(p) => Ok(p.point + self.planar_vector(i, "CARTESIAN_POINT", p)? * self.scale),
        }
    }
    fn dir_in(&self, i: u32, plane: Option<&Plane>) -> Result<Vec3> {
        match plane {
            None => self.dir(i),
            Some(p) => self
                .planar_vector(i, "DIRECTION", p)?
                .normalized()
                .ok_or_else(|| invalid(i)),
        }
    }
    fn curve_in(&self, i: u32, plane: Option<&Plane>) -> Result<Curve> {
        if let Some(fields) = self.spline(i, "CURVE", 5, 3)? {
            let points = self.control_row(i, &fields.base[1], plane)?;
            return self.spline_curve(i, fields, points).map(Curve::Nurbs);
        }
        let r = self.get(i)?;
        match r.name.as_str() {
            "POLYLINE" => {
                let points = r
                    .links(i, 1)?
                    .into_iter()
                    .map(|p| self.point_in(p, plane))
                    .collect::<Result<Vec<_>>>()?;
                if points.len() < 2 || points.windows(2).any(|w| w[0] == w[1]) {
                    return Err(invalid(i));
                }
                let end = points.len() - 1;
                let knots = std::iter::once(0.)
                    .chain((0..=end).map(|k| k as f64))
                    .chain(std::iter::once(end as f64))
                    .collect();
                let knots = KnotVector::new(knots).map_err(|_| invalid(i))?;
                NurbsCurve::new(1, knots, points, None)
                    .map(Curve::Nurbs)
                    .map_err(|_| invalid(i))
            }
            "LINE" => {
                let v = r.link(i, 2)?;
                let vector = self.expect(v, "VECTOR")?;
                if vector.number(v, 2)? <= 0. {
                    return Err(invalid(v));
                }
                Ok(Curve::Line(Line {
                    point: self.point_in(r.link(i, 1)?, plane)?,
                    direction: self.dir_in(vector.link(v, 1)?, plane)?,
                }))
            }
            "CIRCLE" | "ELLIPSE" => {
                let axes = r.link(i, 1)?;
                let (centre, normal, x_axis) = if let Some(p) = plane {
                    let frame = self.expect(axes, "AXIS2_PLACEMENT_2D")?;
                    let origin = self.point_in(frame.link(axes, 1)?, plane)?;
                    let x = match frame.value(axes, 2)? {
                        Value::Omitted => p.x_axis,
                        Value::Ref(axis) => self.dir_in(*axis, plane)?,
                        _ => return Err(invalid(axes)),
                    };
                    (origin, p.normal, x)
                } else {
                    self.axes(axes)?
                };
                let radius = r.number(i, 2)? * self.scale;
                if r.name == "CIRCLE" {
                    Ok(Curve::Circle(Circle {
                        centre,
                        normal,
                        x_axis,
                        radius,
                    }))
                } else {
                    Ok(Curve::Ellipse(Ellipse {
                        centre,
                        normal,
                        x_axis,
                        major_radius: radius,
                        minor_radius: r.number(i, 3)? * self.scale,
                    }))
                }
            }
            _ => Err(Error::Unsupported(r.name.clone())),
        }
    }
    fn parameter_item(&self, id: u32) -> Result<(u32, u32)> {
        let p = self.expect(id, "PCURVE")?;
        let basis = p.link(id, 1)?;
        let repr = p.link(id, 2)?;
        let r = self.expect(repr, "DEFINITIONAL_REPRESENTATION")?;
        let [curve] = r.links(repr, 1)?[..] else {
            return Err(invalid(repr));
        };
        let context = r.link(repr, 2)?;
        let parts = self.data.parts(context).ok_or_else(|| invalid(context))?;
        if !parts
            .iter()
            .any(|p| p.name == "PARAMETRIC_REPRESENTATION_CONTEXT")
            || !parts.iter().any(|p| {
                p.name == "GEOMETRIC_REPRESENTATION_CONTEXT" && p.args == [Value::Real(2.)]
            })
        {
            return Err(invalid(context));
        }
        Ok((basis, curve))
    }
    fn parameter_master(&self, id: u32) -> Result<Curve> {
        let (basis, curve) = self.parameter_item(id)?;
        if let Some(trimmed) = self.trimmed_parameter(basis, curve)? {
            return Ok(trimmed);
        }
        // Match explicit supports. A converted sweep can have different parameters.
        if let Some(net) = self.spline(basis, "SURFACE", 7, 5)? {
            let surface = self.spline_surface(basis, net)?;
            if let Some(fields) = self.spline(curve, "CURVE", 5, 3)? {
                return self.parameter_spline(curve, surface, fields);
            }
            let Surface::Nurbs(net) = surface else {
                return Err(invalid(basis));
            };
            return self.spline_parameter_line(curve, net);
        }
        match (self.get(basis)?.name.as_str(), self.surface(basis, &[])?.0) {
            ("PLANE", Surface::Plane(plane)) => self.curve_in(curve, Some(&plane)),
            ("CYLINDRICAL_SURFACE", Surface::Cylinder(c)) => {
                if let Some(fields) = self.spline(curve, "CURVE", 5, 3)? {
                    self.parameter_spline(curve, Surface::Cylinder(c), fields)
                } else {
                    self.cylinder_line(curve, c)
                }
            }
            ("SPHERICAL_SURFACE" | "TOROIDAL_SURFACE" | "CONICAL_SURFACE", surface) => {
                if let Some(fields) = self.spline(curve, "CURVE", 5, 3)? {
                    self.parameter_spline(curve, surface, fields)
                } else {
                    self.angular_line(curve, &surface)
                }
            }
            _ => Err(Error::Unsupported("parameter curve support".into())),
        }
    }
    fn parameter_spline(&self, i: u32, surface: Surface, fields: Spline<'_>) -> Result<Curve> {
        let mut points = list(i, &fields.base[1])?
            .iter()
            .map(|item| {
                let Value::Ref(p) = item else {
                    return Err(invalid(i));
                };
                let (u, v) = self.pair(*p, "CARTESIAN_POINT")?;
                let (u, v) = match &surface {
                    Surface::Plane(_) => (u * self.scale, v * self.scale),
                    Surface::Cylinder(_) | Surface::Cone(_) => (u * self.radians, v * self.scale),
                    Surface::Sphere(_) | Surface::Torus(_) => (u * self.radians, v * self.radians),
                    Surface::Nurbs(_) => (u, v),
                    _ => return Err(Error::Unsupported("parameter coordinates".into())),
                };
                // Rounded angular limits and cone semi-angles can put
                // a pole just beyond the singular end of its chart.
                let v = match &surface {
                    Surface::Cone(c)
                        if v < c.apex_parameter()
                            && (c.apex_parameter() - v) / c.cos_half_angle
                                <= self.body.res_linear() =>
                    {
                        c.apex_parameter()
                    }
                    Surface::Sphere(s)
                        if v.abs() > std::f64::consts::FRAC_PI_2
                            && (v.abs() - std::f64::consts::FRAC_PI_2) * s.radius
                                <= self.body.res_linear() =>
                    {
                        std::f64::consts::FRAC_PI_2.copysign(v)
                    }
                    _ => v,
                };
                Ok(Vec3::new(u, v, 0.))
            })
            .collect::<Result<Vec<_>>>()?;
        // A torus' trigonometric chart repeats every turn even when its
        // valid radial branch is bounded by poles. Translate the whole
        // UV control hull together; pointwise wrapping could fold a trim
        // across a singularity or exchange the selected spindle lobe.
        if let Surface::Torus(torus) = &surface {
            if !torus.v_range().periodic {
                let (low, high) = points
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
                        (low.min(p.y), high.max(p.y))
                    });
                let turn = std::f64::consts::TAU;
                let shift = ((low * 0.5 + high * 0.5) / turn).round() * turn;
                // Bound floating-point phase loss in model units before
                // translating a chart with an extreme angular origin.
                let phase_error = 8. * f64::EPSILON * low.abs().max(high.abs()).max(shift.abs());
                if !shift.is_finite()
                    || (shift != 0. && phase_error * torus.minor_radius > self.body.res_linear())
                {
                    return Err(invalid(i));
                }
                for point in &mut points {
                    point.y -= shift;
                }
            }
        }
        let uv = self.spline_curve(i, fields, points)?;
        crate::check_uv(&surface, &uv)?;
        openkernel_geom::SpCurve::new(surface, uv)
            .map(Curve::Sp)
            .map_err(|_| invalid(i))
    }
    // A STEP UV LINE is unbounded. Intersect it with the finite spline
    // rectangle and keep its affine parameter, rather than sampling a 3D fit.
    fn spline_parameter_line(&self, id: u32, surface: NurbsSurface) -> Result<Curve> {
        let line = self.expect(id, "LINE")?;
        let (u, v) = self.pair(line.link(id, 1)?, "CARTESIAN_POINT")?;
        let vector = line.link(id, 2)?;
        let r = self.expect(vector, "VECTOR")?;
        let (du, dv) = self.pair(r.link(vector, 1)?, "DIRECTION")?;
        let magnitude = r.number(vector, 2)?;
        let norm = du.hypot(dv);
        if !(magnitude > 0. && norm > 0. && norm.is_finite()) {
            return Err(invalid(vector));
        }
        let velocity = [du / norm * magnitude, dv / norm * magnitude];
        let origin = [u, v];
        let domains = [surface.u_domain(), surface.v_domain()];
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        for axis in 0..2 {
            let d = domains[axis];
            if velocity[axis] == 0. {
                if origin[axis] < d.low || origin[axis] > d.high {
                    return Err(invalid(id));
                }
            } else {
                let a = (d.low - origin[axis]) / velocity[axis];
                let b = (d.high - origin[axis]) / velocity[axis];
                low = low.max(a.min(b));
                high = high.min(a.max(b));
            }
        }
        if !(low.is_finite() && high.is_finite() && low < high) {
            return Err(invalid(id));
        }
        let point = |t: f64| {
            Vec3::new(
                velocity[0]
                    .mul_add(t, u)
                    .clamp(domains[0].low, domains[0].high),
                velocity[1]
                    .mul_add(t, v)
                    .clamp(domains[1].low, domains[1].high),
                0.,
            )
        };
        let uv = NurbsCurve::new(
            1,
            KnotVector::bezier(1, low, high).map_err(|_| invalid(id))?,
            vec![point(low), point(high)],
            None,
        )
        .map_err(|_| invalid(id))?;
        openkernel_geom::SpCurve::new(Surface::Nurbs(surface), uv)
            .map(Curve::Sp)
            .map_err(|_| invalid(id))
    }
    fn cylinder_line(&self, i: u32, c: Cylinder) -> Result<Curve> {
        // The horizontal coordinate is a plane angle. Only
        // the vertical coordinate takes the file's length scale.
        let line = self.expect(i, "LINE")?;
        let (u, v) = self.pair(line.link(i, 1)?, "CARTESIAN_POINT")?;
        let vector = line.link(i, 2)?;
        let r = self.expect(vector, "VECTOR")?;
        let (du, dv) = self.pair(r.link(vector, 1)?, "DIRECTION")?;
        if r.number(vector, 2)? <= 0. || (du == 0. && dv == 0.) {
            return Err(invalid(vector));
        }
        let centre = c.point + c.axis * (v * self.scale);
        let radial = c.normal(u * self.radians);
        if dv == 0. {
            Ok(Curve::Circle(Circle {
                centre,
                normal: c.axis * du.signum(),
                x_axis: radial,
                radius: c.radius,
            }))
        } else if du == 0. {
            Ok(Curve::Line(Line {
                point: centre + radial * c.radius,
                direction: c.axis * dv.signum(),
            }))
        } else {
            Err(Error::Unsupported("helical parameter line".into()))
        }
    }
    // Resolve exactly one level so cyclic or nested wrappers fail.
    fn edge_geometry(&self, i: u32, edge_id: u32) -> Result<(Curve, bool)> {
        let space_curve = |id| {
            let Some([r]) = self.data.parts(id) else {
                return self.space_curve(id);
            };
            if r.name != "HYPERBOLA" {
                return self.space_curve(id);
            }
            let (origin, normal, x) = self.axes(r.link(id, 1)?)?;
            let y = normal.cross(x);
            let a = r.number(id, 2)? * self.scale;
            let b = r.number(id, 3)? * self.scale;
            let edge = self.expect(edge_id, "EDGE_CURVE")?;
            let mut vertices = [
                self.vertex_point(edge.link(edge_id, 1)?)?,
                self.vertex_point(edge.link(edge_id, 2)?)?,
            ];
            if !edge.flag(edge_id, 4)? {
                vertices.reverse();
            }
            if !(a > 0. && b > 0.) || (vertices[1] - vertices[0]).dot(y) <= 0. {
                return Err(invalid(id));
            }
            let arc =
                crate::hyperbola::span(origin, x * a, y * b, vertices, self.body.res_linear())
                    .ok_or_else(|| invalid(id))?;
            Ok((arc, true))
        };
        let Some([wrapper]) = self.data.parts(i) else {
            return space_curve(i);
        };
        let name = wrapper.name.as_str();
        if name == "PCURVE" {
            return Ok((self.parameter_master(i)?, true));
        }
        if !matches!(name, "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE") {
            return space_curve(i);
        }
        let refs = wrapper.links(i, 2)?;
        if refs.is_empty() || refs.len() > 2 || (name != "SURFACE_CURVE" && refs.len() != 2) {
            return Err(invalid(i));
        }
        let mut supports = Vec::new();
        for &id in &refs {
            let support = match self.data.parts(id) {
                Some([p]) if p.name == "PCURVE" => {
                    self.expect(p.link(id, 2)?, "DEFINITIONAL_REPRESENTATION")?;
                    p.link(id, 1)?
                }
                _ if name == "SEAM_CURVE" => return Err(invalid(i)),
                _ => id,
            };
            if !self.surfaces.contains_key(&support) {
                self.surface(support, &[])?;
            }
            supports.push(support);
        }
        if name == "SEAM_CURVE" && supports[0] != supports[1] {
            return Err(invalid(i));
        }
        let space = space_curve(wrapper.link(i, 1)?)?;
        match wrapper.value(i, 3)? {
            Value::Enum(v) if v == "CURVE_3D" => Ok(space),
            Value::Enum(v) if v == "PCURVE_S1" => Ok((self.parameter_master(refs[0])?, true)),
            Value::Enum(v) if v == "PCURVE_S2" && refs.len() == 2 => {
                Ok((self.parameter_master(refs[1])?, true))
            }
            _ => Err(invalid(i)),
        }
    }

    fn vertex_point(&self, i: u32) -> Result<Vec3> {
        self.point(self.expect(i, "VERTEX_POINT")?.link(i, 1)?)
    }
    fn vertex(&mut self, i: u32) -> Result<VertexId> {
        if let Some(&v) = self.vertices.get(&i) {
            return Ok(v);
        }
        let p = self.body.add_point(self.vertex_point(i)?);
        let v = self.body.add_vertex(p);
        self.vertices.insert(i, v);
        Ok(v)
    }
    fn edge(&mut self, i: u32, traces: bool) -> Result<EdgeId> {
        if let Some(&e) = self.edges.get(&i) {
            return Ok(e);
        }
        let r = self.expect(i, "EDGE_CURVE")?;
        let (a, b) = (r.link(i, 1)?, r.link(i, 2)?);
        let forward = r.flag(i, 4)?;
        // A curve's sense belongs to the geometry in OpenKernel, so
        // opposite STEP edge directions require separate handles.
        let geometry = r.link(i, 3)?;
        if traces && self.trace_pair(geometry)?.is_some() {
            // Once both faces exist the two associated curves can be
            // assigned to the fins. Do not create an orphan space curve.
            let ends = if a == b {
                None
            } else {
                Some([self.vertex(a)?, self.vertex(b)?])
            };
            let e = self.body.add_edge(ends, None);
            self.edges.insert(i, e);
            return Ok(e);
        }
        // A HYPERBOLA is unbounded. Its rational representation covers
        // only this edge, even when multiple edges use the same basis.
        let basis = match self.data.parts(geometry) {
            Some([r])
                if matches!(
                    r.name.as_str(),
                    "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE"
                ) =>
            {
                r.link(geometry, 1)?
            }
            _ => geometry,
        };
        let bounded_here = matches!(self.data.parts(basis),Some([r]) if r.name=="HYPERBOLA");
        let key = (if bounded_here { i } else { geometry }, forward);
        let curve = if let Some(&id) = self.curves.get(&key) {
            id
        } else {
            let (def, same) = self.edge_geometry(geometry, i)?;
            let id = self.body.add_curve(def, sense(forward == same));
            self.curves.insert(key, id);
            id
        };
        let c = self
            .body
            .curve(curve)
            .def
            .as_basic()
            .ok_or_else(|| invalid(i))?;
        if let Curve::Trimmed(t) = c {
            if a != b || !t.is_whole() {
                let mut ends = t.ends();
                if self.body.curve(curve).sense == Sense::Negative {
                    ends.reverse();
                }
                for (v, p) in [a, b].into_iter().zip(ends) {
                    let gap = self.vertex_point(v)?.distance(p);
                    if !gap.is_finite() || gap > self.body.res_linear() {
                        return Err(invalid(i));
                    }
                }
            }
        }
        let ends = if a == b && c.range().period().is_some() && !self.keep_vertices.contains(&a) {
            if c.distance_to(self.vertex_point(a)?) > self.body.res_linear() {
                return Err(invalid(i));
            }
            None
        } else {
            Some([self.vertex(a)?, self.vertex(b)?])
        };
        let e = self.body.add_edge(ends, Some(curve));
        self.edges.insert(i, e);
        Ok(e)
    }
    fn load(self, i: u32, linear: f64, traces: bool) -> Result<Body> {
        self.load_faces(i, linear, traces, None)
    }
    fn load_faces(
        self,
        i: u32,
        linear: f64,
        traces: bool,
        ids: Option<&mut BTreeMap<u32, openkernel_topo::FaceId>>,
    ) -> Result<Body> {
        self.load_roots(&[i], linear, traces, ids)
    }
    fn load_roots(
        mut self,
        roots: &[u32],
        linear: f64,
        traces: bool,
        mut ids: Option<&mut BTreeMap<u32, openkernel_topo::FaceId>>,
    ) -> Result<Body> {
        let &i = roots
            .first()
            .ok_or_else(|| Error::Unsupported("empty part definition".into()))?;
        self.body
            .set_resolution(self.body.res_size(), linear)
            .map_err(|_| invalid(i))?;
        let sheet = self.body.kind() == BodyKind::Sheet;
        let general = self.body.kind() == BodyKind::General;
        if (sheet || general) && roots.len() != 1 {
            return Err(invalid(i));
        }
        let mut seen = BTreeSet::new();
        let mut closed_sheet = false;
        for &i in roots {
            let root = self.get(i)?;
            let mut shells = if sheet || general {
                let ids = root.links(i, 1)?;
                if !general && ids.len() != 1 {
                    return Err(Error::Unsupported("expected a single sheet".into()));
                }
                ids.into_iter().map(|id| (id, false)).collect()
            } else {
                vec![(root.link(i, 1)?, false)]
            };
            if root.name == "BREP_WITH_VOIDS" {
                for id in root.links(i, 2)? {
                    let r = self.expect(id, "ORIENTED_CLOSED_SHELL")?;
                    shells.push((r.link(id, 2)?, !r.flag(id, 3)?));
                }
            }
            let region = (!sheet && !general).then(|| self.body.add_region(true));
            for (slot, (shell, reverse)) in shells.into_iter().enumerate() {
                let kind = if sheet && self.get(shell)?.name == "CLOSED_SHELL" {
                    closed_sheet = true;
                    "CLOSED_SHELL"
                } else if sheet || general {
                    "OPEN_SHELL"
                } else {
                    "CLOSED_SHELL"
                };
                let faces = self.expect(shell, kind)?.links(shell, 1)?;
                if faces.is_empty() {
                    return Err(invalid(shell));
                }
                let void = if slot == 0 || general {
                    self.body.exterior()
                } else {
                    self.body.add_region(false)
                };
                let outside = self.body.add_shell(void);
                let inside = region.map_or(outside, |r| self.body.add_shell(r));
                let single_face = faces.len() == 1;
                for f in faces {
                    let r = self.get(f)?;
                    if !matches!(r.name.as_str(), "ADVANCED_FACE" | "FACE_SURFACE")
                        || !seen.insert(f)
                    {
                        return Err(invalid(f));
                    }
                    let bounds = r.links(f, 1)?;
                    let surface = r.link(f, 2)?;
                    let same = r.flag(f, 3)?;
                    let s = if let Some(&id) = self.surfaces.get(&surface) {
                        id
                    } else {
                        let (def, orientation) = self.surface(surface, &bounds)?;
                        let id = self.body.add_surface(def, orientation);
                        self.surfaces.insert(surface, id);
                        id
                    };
                    let s = self.revolution_branch(surface, s, &bounds)?;
                    let def = self
                        .body
                        .surface(s)
                        .def
                        .as_basic()
                        .ok_or_else(|| invalid(f))?;
                    let closed = matches!(def, Surface::Sphere(_) | Surface::Torus(_));
                    let periodic = closed || matches!(def, Surface::Cone(_) | Surface::Cylinder(_));
                    // A closed sweep, like a torus, can use a single point-on-surface
                    // bound. Only analytic supports use the seam-pair decoder below.
                    let full_support = closed
                        || matches!(def, Surface::Nurbs(n) if n.is_periodic() == (true, true));
                    let polar_support =
                        matches!(def, Surface::Nurbs(n) if n.is_periodic().0 || n.is_periodic().1);
                    let forward = reverse ^ same;
                    let face = self.body.add_face(Some(s), sense(forward), outside, inside);
                    // A periodic ring in either chart direction plus two collapsed ends
                    // closes the support just as two periodic directions do.
                    // Do not discard a point bound on an ordinary open band.
                    let full_support = full_support
                        || (polar_support
                            && self.body.face_chart_from(face, |_| None).is_some_and(
                                |(_, outline)| outline.poles.iter().all(Option::is_some),
                            ));
                    if let Some(map) = &mut ids {
                        map.insert(f, face);
                    }
                    let whole = full_support && bounds.len() == 1;
                    if !closed && bounds.is_empty() {
                        return Err(invalid(f));
                    }
                    for bound in bounds {
                        let r = self.get(bound)?;
                        if !matches!(r.name.as_str(), "FACE_BOUND" | "FACE_OUTER_BOUND") {
                            return Err(invalid(bound));
                        }
                        let l = r.link(bound, 1)?;
                        let direction = reverse ^ r.flag(bound, 2)?;
                        let boundary = self.get(l)?;
                        if boundary.name == "VERTEX_LOOP" {
                            let v = boundary.link(l, 1)?;
                            let p = self.expect(v, "VERTEX_POINT")?.link(v, 1)?;
                            if whole
                                && self.get(p)?.name == "POINT_ON_SURFACE"
                                && self.get(p)?.link(p, 1)? == surface
                            {
                                continue;
                            }
                            if single_face && whole && self.get(p)?.name == "CARTESIAN_POINT" {
                                let point = self.vertex_point(v)?;
                                if let Some(Surface::Sphere(sphere)) =
                                    self.body.surface(s).def.as_basic()
                                {
                                    if (point.distance(sphere.centre) - sphere.radius).abs()
                                        <= linear
                                    {
                                        continue;
                                    }
                                }
                            }
                            let vertex = self.vertex(v)?;
                            self.body.add_vertex_loop(face, vertex);
                            continue;
                        }
                        let mut refs = self.expect(l, "EDGE_LOOP")?.links(l, 1)?;
                        if !direction {
                            refs.reverse()
                        }
                        if periodic
                            && !general
                            && refs.len() >= 2
                            && self.periodic_bound(face, surface, &refs, direction, traces)?
                        {
                            continue;
                        }
                        let mut uses = Vec::new();
                        for u in refs {
                            let use_ = self.expect(u, "ORIENTED_EDGE")?;
                            let sign = use_.flag(u, 4)? == direction;
                            let e = self.edge(use_.link(u, 3)?, traces)?;
                            uses.push((e, sense(sign)));
                        }
                        self.body.add_loop(face, &uses).map_err(|_| invalid(l))?;
                    }
                }
            }
        }
        if closed_sheet && self.body.edges().any(|e| self.body.edge(e).fins.len() != 2) {
            return Err(invalid(i));
        }
        if traces {
            self.attach_traces()?;
        }
        if !self.for_healing {
            crate::check(&self.body)?;
        }
        Ok(self.body)
    }
}

mod cut;
pub use cut::read_plane_cut;
mod pmi;
pub use pmi::{read_with_datums, read_with_pmi};
mod units;
use units::units;

/// Read an explicit non-manifold STEP surface representation as a General
/// surface body. Faces retain orientation and shared topology; all regions
/// are void because this representation does not describe material regions.
pub fn read_general_boundary(text: &str) -> Result<Vec<Body>> {
    let d = part21::parse(text)?;
    let (scale, radians, linear) = units(&d)?;
    let lookup = Lookup::new(&d);
    let model = Model::new(&lookup, scale, radians, true);
    let mut roots = BTreeSet::new();
    for (&id, records) in &d.data {
        for r in records {
            if r.name == "NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION" {
                for item in r.links(id, 1)? {
                    let entity = model.get(item)?;
                    match entity.name.as_str() {
                        "AXIS2_PLACEMENT_3D" => (),
                        "SHELL_BASED_SURFACE_MODEL" => {
                            roots.insert(item);
                        }
                        _ => return Err(Error::Unsupported(entity.name.clone())),
                    }
                }
            }
            if r.name == "NEXT_ASSEMBLY_USAGE_OCCURRENCE" {
                return Err(Error::Unsupported("General boundary assemblies".into()));
            }
        }
    }
    if roots.is_empty() {
        return Err(Error::Unsupported(
            "no non-manifold surface representation".into(),
        ));
    }
    // STEP requires a vertex even for a vertexless circular ring. Remove
    // only that artificial ring vertex; a junction shared by distinct edges
    // must remain, including an edge that runs once around to itself.
    let mut incident = BTreeMap::<u32, usize>::new();
    for (&id, records) in &d.data {
        for r in records {
            if r.name == "EDGE_CURVE" {
                let (a, b) = (r.link(id, 1)?, r.link(id, 2)?);
                *incident.entry(a).or_default() += 1;
                if b != a {
                    *incident.entry(b).or_default() += 1;
                }
            }
        }
    }
    let junctions: BTreeSet<_> = incident
        .into_iter()
        .filter_map(|(v, n)| (n > 1).then_some(v))
        .collect();
    roots
        .into_iter()
        .map(|id| {
            let mut model = Model::new(&lookup, scale, radians, true);
            model.body.set_kind(BodyKind::General);
            model.keep_vertices = junctions.clone();
            model.load(id, linear, false)
        })
        .collect()
}

/// Read independent manifold solids and open sheets in one length unit context.
pub fn read_text(text: &str) -> Result<Vec<Body>> {
    read_parts(text, false, None, false)
}
/// Recover paired fin splines using half the STEP uncertainty as edge tolerance.
pub fn read_with_traces(text: &str) -> Result<Vec<Body>> {
    read_parts(text, true, None, false)
}
/// Import independent parts with an explicit tolerance repair budget in metres.
///
/// Raises an understated file uncertainty to `tolerance` before validation.
/// Geometry is not moved. In particular, redundant closed-edge vertices may
/// be removed only within this budget. This does not sew disconnected shells,
/// remove slivers, rebuild pcurves or reparameterize splines. The strict reader
/// remains unchanged. Existing larger file uncertainties are preserved.
pub fn read_with_tolerance(text: &str, tolerance: f64) -> Result<Vec<Body>> {
    if !tolerance.is_finite() || tolerance <= 0. {
        return Err(Error::Invalid(0, "invalid import tolerance"));
    }
    read_parts(text, false, Some(tolerance), false)
}
/// Decode geometry/topology for explicit repair. Returned bodies may fail
/// `openkernel_topo::check`; callers must validate after healing. Syntax,
/// reference and unsupported-geometry errors are still rejected normally.
pub fn read_for_healing(text: &str, tolerance: f64) -> Result<Vec<Body>> {
    if !tolerance.is_finite() || tolerance <= 0. {
        return Err(Error::Invalid(0, "invalid import tolerance"));
    }
    read_parts(text, false, Some(tolerance), true)
}
// Presentation views may map the same model for drawing purposes. They do
// not instantiate physical geometry. Only exclude mapped items demonstrably
// owned by a presentation representation and absent from geometric ones.
fn presentation_items(d: &Document) -> BTreeSet<u32> {
    fn identified(value: &Value, result: &mut BTreeSet<u32>) {
        match value {
            Value::Ref(id) => {
                result.insert(*id);
            }
            Value::List(items) => {
                for item in items {
                    identified(item, result);
                }
            }
            Value::Typed(r)
                if matches!(
                    r.name.as_str(),
                    "SET_REPRESENTATION_ITEM" | "LIST_REPRESENTATION_ITEM"
                ) =>
            {
                for item in &r.args {
                    identified(item, result);
                }
            }
            _ => {}
        }
    }
    let mut presentation = BTreeSet::new();
    let mut geometry = BTreeSet::new();
    for (&id, parts) in &d.data {
        let drawing = parts.iter().any(|p| {
            matches!(
                p.name.as_str(),
                "DRAUGHTING_MODEL" | "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION"
            )
        });
        for r in parts {
            // Feature/PMI associations identify representation items without
            // placing a new physical occurrence. Direct geometric ownership
            // below always takes precedence over this metadata association.
            if r.name == "ITEM_IDENTIFIED_REPRESENTATION_USAGE" {
                if let Some(value) = r.args.get(4) {
                    identified(value, &mut presentation);
                }
            }
            if !(drawing
                || matches!(
                    r.name.as_str(),
                    "SHAPE_REPRESENTATION"
                        | "ADVANCED_BREP_SHAPE_REPRESENTATION"
                        | "MANIFOLD_SURFACE_SHAPE_REPRESENTATION"
                ))
            {
                continue;
            }
            let r = if r.args.is_empty() {
                parts
                    .iter()
                    .find(|p| p.name == "REPRESENTATION")
                    .unwrap_or(r)
            } else {
                r
            };
            if let Ok(items) = r.links(id, 1) {
                if drawing {
                    presentation.extend(items);
                } else {
                    geometry.extend(items);
                }
            }
        }
    }
    // A style wrapper does not change ownership. Walk both sets so a styled
    // physical map cannot be mistaken for a presentation-only occurrence.
    for owned in [&mut presentation, &mut geometry] {
        let mut pending = owned.iter().copied().collect::<Vec<_>>();
        while let Some(id) = pending.pop() {
            if let Some(parts) = d.data.get(&id) {
                for r in parts {
                    if r.name == "STYLED_ITEM" {
                        if let Ok(item) = r.link(id, 2) {
                            if owned.insert(item) {
                                pending.push(item);
                            }
                        }
                    }
                }
            }
        }
    }
    presentation.retain(|id| !geometry.contains(id));
    presentation
}

fn read_parts(
    text: &str,
    traces: bool,
    tolerance: Option<f64>,
    for_healing: bool,
) -> Result<Vec<Body>> {
    let d = part21::parse(text)?;
    let (scale, radians, linear) = units(&d)?;
    let linear = tolerance.map_or(linear, |budget| linear.max(budget));
    let lookup = Lookup::new(&d);
    let mut shapes = Vec::new();
    let presentation = presentation_items(&d);
    for (&id, parts) in &d.data {
        for part in parts {
            if part.name == "MAPPED_ITEM" && presentation.contains(&id) {
                continue;
            }
            let sheet = match part.name.as_str() {
                "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" => Ok(false),
                "SHELL_BASED_SURFACE_MODEL" => Ok(true),
                "BOOLEAN_RESULT"
                | "CSG_SOLID"
                | "MAPPED_ITEM"
                | "NEXT_ASSEMBLY_USAGE_OCCURRENCE"
                | "FACETED_BREP" => Err(Error::Unsupported(part.name.clone())),
                _ => continue,
            };
            shapes.push((id, sheet));
        }
    }
    if shapes.is_empty() {
        return Err(Error::Unsupported("no supported shape".into()));
    }
    let load = |(id, sheet): (u32, Result<bool>)| {
        let mut model = Model::new(&lookup, scale, radians, sheet?);
        model.for_healing = for_healing;
        model.load(id, linear, traces)
    };
    #[cfg(feature = "rayon")]
    if shapes.len() > 1 && text.len() >= 128 * 1024 && rayon::current_num_threads() > 1 {
        use rayon::prelude::*;
        // Ordered reduction preserves the first failing shape.
        let decoded: Vec<_> = shapes.into_par_iter().map(load).collect();
        return decoded.into_iter().collect();
    }
    shapes.into_iter().map(load).collect()
}

use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};

// STEP gives a closure flag, not a separate periodic flag. Infer
// periodicity only with matching positions and seam directions.
fn closure(i: u32, value: &Value, actual: bool) -> Result<bool> {
    match value {
        Value::Enum(s) if s == "T" && actual => Ok(true),
        Value::Enum(s) if s == "F" => Ok(false),
        Value::Enum(s) if s == "U" => Ok(actual),
        _ => Err(Error::Invalid(i, "invalid spline closure")),
    }
}
fn continuous_surface_seam(s: &NurbsSurface, swap: bool) -> bool {
    let (domain, across, k) = if swap {
        (s.v_domain(), s.u_domain(), s.u_knots())
    } else {
        (s.u_domain(), s.v_domain(), s.v_knots())
    };
    k.as_slice()
        .windows(2)
        .filter(|w| w[0] >= across.low && w[1] <= across.high && w[0] < w[1])
        .all(|w| {
            [0.25, 0.5, 0.75].into_iter().all(|f| {
                let t = w[0] + f * (w[1] - w[0]);
                let eval = |p| if swap { s.normal(t, p) } else { s.normal(p, t) };
                eval(domain.low)
                    .zip(eval(domain.high))
                    .is_some_and(|(x, y)| x.distance(y) <= tol::UNIT)
            })
        })
}

struct Spline<'a> {
    base: &'a [Value],
    knots: &'a [Value],
    form: KnotForm,
    weights: Option<&'a Value>,
}
fn list(i: u32, v: &Value) -> Result<&[Value]> {
    if let Value::List(v) = v {
        Ok(v)
    } else {
        Err(invalid(i))
    }
}
fn scalar(i: u32, v: &Value) -> Result<f64> {
    if let Value::Real(n) = v {
        Ok(*n)
    } else {
        Err(invalid(i))
    }
}
fn integer(i: u32, v: &Value) -> Result<usize> {
    let n = scalar(i, v)?;
    if n < 1. || n.fract() != 0. || n > i32::MAX as f64 {
        return Err(invalid(i));
    }
    Ok(n as usize)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum KnotForm {
    Explicit,
    Bezier,
    Uniform,
    QuasiUniform,
}

impl Spline<'_> {
    fn direction(
        &self,
        i: u32,
        count: usize,
        axis: usize,
        dimensions: usize,
    ) -> Result<NurbsDirection> {
        let degree = integer(i, &self.base[axis])?;
        if count <= degree {
            return Err(invalid(i));
        }
        // STEP uniform directions have exterior knots. The first
        // valid parameter is the degree, not zero. Quasi-uniform
        // directions instead repeat each end degree+1 times.
        let knots = match self.form {
            KnotForm::Explicit => {
                return explicit_direction(
                    i,
                    count,
                    degree,
                    &self.knots[axis],
                    &self.knots[axis + dimensions],
                )
            }
            KnotForm::Bezier if count == degree + 1 => KnotVector::bezier(degree, 0., 1.),
            KnotForm::Bezier => return Err(invalid(i)),
            KnotForm::Uniform => KnotVector::new((0..=count + degree).map(|j| j as f64).collect()),
            KnotForm::QuasiUniform => KnotVector::new(
                (0..=count + degree)
                    .map(|j| (j.clamp(degree, count) - degree) as f64)
                    .collect(),
            ),
        }
        .map_err(|_| invalid(i))?;
        Ok(NurbsDirection {
            degree,
            count,
            knots,
        })
    }
}

fn explicit_direction(
    i: u32,
    count: usize,
    degree: usize,
    m: &Value,
    k: &Value,
) -> Result<NurbsDirection> {
    let mult = list(i, m)?
        .iter()
        .map(|v| integer(i, v))
        .collect::<Result<Vec<_>>>()?;
    let values = list(i, k)?
        .iter()
        .map(|v| scalar(i, v))
        .collect::<Result<Vec<_>>>()?;
    if count <= degree
        || mult.iter().any(|&v| v > degree + 1)
        || mult.iter().sum::<usize>() != count + degree + 1
    {
        return Err(invalid(i));
    }
    let knots = KnotVector::from_distinct(&values, &mult).map_err(|_| invalid(i))?;
    Ok(NurbsDirection {
        degree,
        count,
        knots,
    })
}
impl Model<'_> {
    fn spline(
        &self,
        i: u32,
        kind: &str,
        base_len: usize,
        knot_len: usize,
    ) -> Result<Option<Spline<'_>>> {
        let parts = self.data.parts(i).ok_or_else(|| invalid(i))?;
        let (base_kind, with_knots, rational) = match kind {
            "CURVE" => (
                "B_SPLINE_CURVE",
                "B_SPLINE_CURVE_WITH_KNOTS",
                "RATIONAL_B_SPLINE_CURVE",
            ),
            "SURFACE" => (
                "B_SPLINE_SURFACE",
                "B_SPLINE_SURFACE_WITH_KNOTS",
                "RATIONAL_B_SPLINE_SURFACE",
            ),
            _ => return Err(invalid(i)),
        };
        let mut variants = parts.iter().filter_map(|r| {
            let form = if r.name == with_knots {
                KnotForm::Explicit
            } else {
                match r.name.strip_suffix(kind)? {
                    "BEZIER_" => KnotForm::Bezier,
                    "QUASI_UNIFORM_" => KnotForm::QuasiUniform,
                    "UNIFORM_" => KnotForm::Uniform,
                    _ => return None,
                }
            };
            Some((r, form))
        });
        let Some((ks, form)) = variants.next() else {
            return Ok(None);
        };
        if variants.next().is_some() {
            return Err(invalid(i));
        }
        let knot_len = if form == KnotForm::Explicit {
            knot_len
        } else {
            0
        };
        let result = if parts.len() == 1 {
            if ks.args.len() != 1 + base_len + knot_len {
                return Err(invalid(i));
            }
            let (base, knots) = ks.args[1..].split_at(base_len);
            Spline {
                form,
                base,
                knots,
                weights: None,
            }
        } else {
            let base = parts
                .iter()
                .find(|r| r.name == base_kind)
                .ok_or_else(|| invalid(i))?;
            let weights = parts
                .iter()
                .find(|r| r.name == rational)
                .map(|r| r.value(i, 0))
                .transpose()?;
            Spline {
                form,
                base: &base.args,
                knots: &ks.args,
                weights,
            }
        };
        if result.base.len() != base_len || result.knots.len() != knot_len {
            return Err(invalid(i));
        }
        Ok(Some(result))
    }
    fn control_row(&self, i: u32, row: &Value, plane: Option<&Plane>) -> Result<Vec<Vec3>> {
        list(i, row)?
            .iter()
            .map(|v| match v {
                Value::Ref(p) => self.point_in(*p, plane),
                _ => Err(invalid(i)),
            })
            .collect()
    }
    fn spline_curve(&self, i: u32, fields: Spline<'_>, points: Vec<Vec3>) -> Result<NurbsCurve> {
        let d = fields.direction(i, points.len(), 0, 1)?;
        let weights = fields
            .weights
            .map(|w| {
                list(i, w)?
                    .iter()
                    .map(|v| scalar(i, v))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?;
        let c = NurbsCurve::new(d.degree, d.knots, points, weights).map_err(|_| invalid(i))?;
        let d = c.domain();
        let periodic = closure(i, &fields.base[3], c.is_closed())?
            && c.derivs(d.low)
                .d1
                .normalized()
                .zip(c.derivs(d.high).d1.normalized())
                .is_some_and(|(a, b)| a.distance(b) <= tol::UNIT);
        c.with_periodic(periodic).map_err(|_| invalid(i))
    }
    fn spline_surface(&self, i: u32, fields: Spline<'_>) -> Result<Surface> {
        let rows = list(i, &fields.base[2])?;
        let nv = list(i, rows.first().ok_or_else(|| invalid(i))?)?.len();
        let u = fields.direction(i, rows.len(), 0, 2)?;
        let v = fields.direction(i, nv, 1, 2)?;
        let mut points = vec![];
        for row in rows {
            let pts = self.control_row(i, row, None)?;
            if pts.len() != nv {
                return Err(invalid(i));
            }
            points.extend(pts);
        }
        let weights = if let Some(w) = fields.weights {
            let mut weights = vec![];
            let grid = list(i, w)?;
            if grid.len() != rows.len() {
                return Err(invalid(i));
            }
            for row in grid {
                let values = list(i, row)?;
                if values.len() != nv {
                    return Err(invalid(i));
                }
                for value in values {
                    weights.push(scalar(i, value)?);
                }
            }
            Some(weights)
        } else {
            None
        };
        let s = NurbsSurface::new(u, v, points, weights).map_err(|_| invalid(i))?;
        let (cu, cv) = s.is_closed();
        let pu = closure(i, &fields.base[4], cu)? && continuous_surface_seam(&s, false);
        let pv = closure(i, &fields.base[5], cv)? && continuous_surface_seam(&s, true);
        s.with_periodic(pu, pv)
            .map(Surface::Nurbs)
            .map_err(|_| invalid(i))
    }
}
