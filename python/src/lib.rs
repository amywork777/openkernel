mod sheets;
use openkernel::{geom::*, math::*, model as m, topo::*, xt};
use pyo3::{exceptions::PyValueError, prelude::*};
fn err(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}
fn v(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}
fn a(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
#[pyclass(frozen)]
#[derive(Clone)]
struct Solid {
    body: Body,
}
type MassData = (f64, f64, [f64; 3], [[f64; 3]; 3]);
type MeshData = (Vec<[f64; 3]>, Vec<[u32; 3]>);
/// An index, a kind, a centre, a direction and the radii that say its size.
type EntityData = (usize, String, [f64; 3], [f64; 3], Vec<f64>);
/// The curve an edge runs along, without the interval of it that it covers.
fn whole(curve: &Curve) -> &Curve {
    match curve {
        Curve::Trimmed(t) if matches!(t.basis(), Curve::Line(_) | Curve::Circle(_)) => t.basis(),
        _ => curve,
    }
}
#[pymethods]
impl Solid {
    fn boolean(&self, other: &Solid, op: &str) -> PyResult<Self> {
        let body = match op {
            "add" => m::unite(&self.body, &other.body),
            "sub" => m::subtract(&self.body, &other.body),
            "and" => m::intersect(&self.body, &other.body),
            _ => return Err(err("unknown boolean")),
        }
        .map_err(err)?;
        Ok(Self { body })
    }
    fn moved(&self, offset: [f64; 3]) -> Self {
        Self {
            body: m::copy_under(&self.body, &Transform::translation(v(offset))),
        }
    }
    fn rotated(&self, origin: [f64; 3], axis: [f64; 3], degrees: f64) -> PyResult<Self> {
        let t = Transform::rotation(v(origin), v(axis), degrees.to_radians())
            .ok_or_else(|| err("invalid rotation"))?;
        Ok(Self {
            body: m::copy_under(&self.body, &t),
        })
    }
    fn mass(&self) -> PyResult<MassData> {
        let p = m::mass_properties(&self.body).map_err(err)?;
        Ok((p.volume, p.area, a(p.centre), p.inertia))
    }
    fn mesh(&self, chord: f64, angle: f64) -> PyResult<MeshData> {
        let mesh = m::tessellate(&self.body, &m::FacetOptions::new(chord, angle.to_radians()))
            .map_err(err)?;
        Ok((mesh.points.into_iter().map(a).collect(), mesh.triangles))
    }
    fn faults(&self) -> Vec<String> {
        m::solid_faults(&self.body)
    }
    fn self_intersections(&self, chord: f64) -> PyResult<sheets::IntersectionData> {
        sheets::surface_report(&self.body, chord)
    }
    fn text(&self, format: &str) -> PyResult<String> {
        match format {
            "xt" => xt::write_text(&[&self.body], &xt::WriteOptions::default()).map_err(err),
            "step" => {
                let write = if self
                    .body
                    .edges()
                    .any(|e| self.body.edge(e).tolerance.is_some())
                {
                    openkernel_step::write_with_traces
                } else {
                    openkernel_step::write_text
                };
                write(&self.body, openkernel_step::Schema::Ap242).map_err(err)
            }
            _ => Err(err("unknown format")),
        }
    }
    fn entities(&self, faces: bool) -> PyResult<Vec<EntityData>> {
        if faces {
            let mesh = m::tessellate(&self.body, &m::FacetOptions::new(0.05, 20_f64.to_radians()))
                .map_err(err)?;
            Ok(self
                .body
                .faces()
                .map(|id| {
                    let mut sum = Vec3::ZERO;
                    let mut normal = Vec3::ZERO;
                    let mut weight = 0.;
                    for (i, t) in mesh.triangles.iter().enumerate() {
                        if mesh.faces[i] != id {
                            continue;
                        }
                        let p = t.map(|j| mesh.points[j as usize]);
                        let n = (p[1] - p[0]).cross(p[2] - p[0]);
                        let w = n.norm();
                        sum += (p[0] + p[1] + p[2]) * (w / 3.);
                        normal += n;
                        weight += w;
                    }
                    let surface = (self.body.face(id).surface)
                        .and_then(|s| self.body.surface(s).def.as_basic());
                    let radii = match surface {
                        Some(Surface::Cylinder(c)) => vec![c.radius],
                        Some(Surface::Sphere(c)) => vec![c.radius],
                        Some(Surface::Torus(c)) => vec![c.major_radius, c.minor_radius],
                        _ => Vec::new(),
                    };
                    let kind = surface
                        .map(|s| match s {
                            Surface::Plane(_) => "PLANE",
                            Surface::Cylinder(_) => "CYLINDER",
                            Surface::Sphere(_) => "SPHERE",
                            Surface::Cone(_) => "CONE",
                            Surface::Torus(_) => "TORUS",
                            _ => "SPLINE",
                        })
                        .unwrap_or("OTHER");
                    (
                        id.index(),
                        kind.into(),
                        a(if weight > 0. {
                            sum / weight
                        } else {
                            Vec3::ZERO
                        }),
                        a(normal.normalized().unwrap_or(Vec3::ZERO)),
                        radii,
                    )
                })
                .collect())
        } else {
            Ok(self
                .body
                .edges()
                .map(|id| {
                    let edge = self.body.edge(id);
                    let curve = (edge.curve)
                        .and_then(|c| self.body.curve(c).def.as_basic())
                        .map(whole);
                    let radii = match curve {
                        Some(Curve::Circle(c)) => vec![c.radius],
                        _ => Vec::new(),
                    };
                    let (kind, centre, dir) = match curve {
                        Some(Curve::Circle(c)) => ("CIRCLE", c.centre, c.normal),
                        Some(Curve::Line(c)) => {
                            let centre = edge
                                .ends
                                .map(|ends| {
                                    let p = ends.map(|e| {
                                        self.body.point(self.body.vertex(e).point).position
                                    });
                                    (p[0] + p[1]) * 0.5
                                })
                                .unwrap_or(c.point);
                            ("LINE", centre, c.direction)
                        }
                        Some(c) => {
                            let t = self
                                .body
                                .edge_interval(id)
                                .map(|i| i.at(0.5))
                                .unwrap_or_else(|| c.range().interval.at(0.5));
                            let (point, tangent) = c.point_and_derivative(t);
                            ("SPLINE", point, tangent.normalized().unwrap_or(Vec3::ZERO))
                        }
                        None => ("OTHER", Vec3::ZERO, Vec3::ZERO),
                    };
                    (id.index(), kind.into(), a(centre), a(dir), radii)
                })
                .collect())
        }
    }
    fn feature(
        &self,
        kind: &str,
        ids: Vec<usize>,
        value: f64,
        origin: [f64; 3],
        axis: [f64; 3],
    ) -> PyResult<Self> {
        let edges: Vec<_> = self
            .body
            .edges()
            .filter(|id| ids.contains(&id.index()))
            .collect();
        let faces: Vec<_> = self
            .body
            .faces()
            .filter(|id| ids.contains(&id.index()))
            .collect();
        let body = match kind {
            "fillet" => m::blend_edges(&self.body, &edges, value).map_err(err)?,
            "chamfer" => m::chamfer_edges(&self.body, &edges, value).map_err(err)?,
            "shell" => m::hollow(&self.body, value, &faces).map_err(err)?,
            "offset" => m::offset_body(&self.body, value).map_err(err)?,
            "draft" => {
                let frame =
                    Frame::from_z(v(origin), v(axis)).ok_or_else(|| err("invalid draft axis"))?;
                let plane = Plane::new(frame.origin(), frame.z(), frame.x()).map_err(err)?;
                m::draft_faces(&self.body, &faces, &plane, v(axis), value.to_radians())
                    .map_err(err)?
            }
            _ => return Err(err("unknown feature")),
        };
        Ok(Self { body })
    }
    /// A blend with a section of its own on edges beside one face.
    #[allow(clippy::too_many_arguments)]
    fn blend(
        &self,
        ids: Vec<usize>,
        face: usize,
        on_face: f64,
        on_other: f64,
        section: &str,
        rho: f64,
        points: Vec<[f64; 2]>,
        weights: Vec<f64>,
    ) -> PyResult<Self> {
        let face = (self.body.faces())
            .find(|f| f.index() == face)
            .ok_or_else(|| err("no such face"))?;
        let edges: Vec<_> = (self.body.edges())
            .filter(|id| ids.contains(&id.index()))
            .map(|edge| (edge, face))
            .collect();
        let section = match section {
            "conic" => m::BlendSection::Conic { rho },
            "elliptic" => m::BlendSection::Elliptic,
            "curvature" => m::BlendSection::Curvature,
            "bezier" => m::BlendSection::Bezier {
                points,
                weights: (!weights.is_empty()).then_some(weights),
            },
            _ => return Err(err("unknown blend section")),
        };
        let body = m::blend_edges_with_section(&self.body, &edges, on_face, on_other, &section)
            .map_err(err)?;
        Ok(Self { body })
    }
    /// A round of one edge whose radius changes along it, from the first of
    /// `radii` at the end of the edge nearer `start` to the second.
    fn graded(&self, kind: &str, edge: usize, radii: [f64; 2], start: [f64; 3]) -> PyResult<Self> {
        let edge = (self.body.edges())
            .find(|e| e.index() == edge)
            .ok_or_else(|| err("no such edge"))?;
        let ends = (self.body.edge_ends(edge)).ok_or_else(|| err("the edge has no ends"))?;
        let [near, far] = ends.map(|end| self.body.position(end).distance(v(start)));
        let radii = if near <= far {
            radii
        } else {
            [radii[1], radii[0]]
        };
        let body = match kind {
            "tapered" => m::blend_tapered(&self.body, edge, radii),
            "variable" => m::blend_variable(&self.body, edge, radii),
            _ => return Err(err("unknown radius law")),
        }
        .map_err(err)?;
        Ok(Self { body })
    }
    /// A round of a run of edges whose radius is given at points of it.
    fn eased(&self, ids: Vec<usize>, points: Vec<[f64; 3]>, radii: Vec<f64>) -> PyResult<Self> {
        if points.len() != radii.len() {
            return Err(err("a radius is given with each point"));
        }
        let points: Vec<Vec3> = points.into_iter().map(v).collect();
        let mut used = vec![false; points.len()];
        let mut laws = Vec::new();
        for edge in self.body.edges().filter(|e| ids.contains(&e.index())) {
            let ends = (self.body.edge_ends(edge)).ok_or_else(|| err("the edge has no ends"))?;
            let [from, to] = ends.map(|end| self.body.position(end));
            let straight = matches!(self.body.edge_curve(edge), Some((Curve::Line(_), _)));
            let (run, near) = (to - from, 1e-9 * (1.0 + from.distance(to)));
            // How far along the edge each point is, if it is on it: at an
            // end, or between the ends of a straight edge.
            let mut places: Vec<(f64, f64)> = Vec::new();
            for (k, &p) in points.iter().enumerate() {
                let along = (p - from).dot(run) / run.dot(run);
                let at = if p.distance(from) <= near {
                    0.0
                } else if p.distance(to) <= near {
                    1.0
                } else if straight && along > 0.0 && along < 1.0 {
                    if (from + run * along).distance(p) > near {
                        continue;
                    }
                    along
                } else {
                    continue;
                };
                used[k] = true;
                if places
                    .iter()
                    .any(|place| place.0 == at && place.1 != radii[k])
                {
                    return Err(err("two radii are given at one point of an edge"));
                }
                places.push((at, radii[k]));
            }
            places.sort_by(|a, b| a.0.total_cmp(&b.0));
            places.dedup();
            if places.first().map(|p| p.0) != Some(0.0) || places.last().map(|p| p.0) != Some(1.0) {
                return Err(err("a radius is needed at each end of every edge"));
            }
            laws.push((edge, places));
        }
        if used.contains(&false) {
            return Err(err(
                "a radius is given at a point that is on none of the edges",
            ));
        }
        let body = m::blend_tapered_chain(&self.body, &laws).map_err(err)?;
        Ok(Self { body })
    }
}
#[pyfunction]
fn primitive(kind: &str, dimensions: Vec<f64>) -> PyResult<Solid> {
    let d = dimensions;
    let f = Frame::world();
    let body = match (kind, d.as_slice()) {
        ("box", [x, y, z]) => m::block(&Frame::at(Vec3::new(*x / 2., *y / 2., 0.)), *x, *y, *z),
        ("cylinder", [r, h]) => m::cylinder(&f, *r, *h),
        ("sphere", [r]) => m::sphere(&f, *r),
        ("cone", [r, s, h]) => m::cone(&f, *r, *s, *h),
        ("torus", [r, s]) => m::torus(&f, *r, *s),
        _ => return Err(err("invalid primitive arguments")),
    }
    .map_err(err)?;
    Ok(Solid { body })
}
#[pyclass(frozen)]
#[derive(Clone)]
struct Outline {
    profile: Option<m::Profile>,
    curve: Curve,
}
#[pymethods]
impl Outline {
    fn extrude(&self, along: [f64; 3]) -> PyResult<Solid> {
        Ok(Solid {
            body: m::extrude(
                self.profile
                    .as_ref()
                    .ok_or_else(|| err("extrude needs a closed outline"))?,
                v(along),
            )
            .map_err(err)?,
        })
    }
    fn revolve(&self, origin: [f64; 3], axis: [f64; 3], degrees: f64) -> PyResult<Solid> {
        Ok(Solid {
            body: m::revolve_through(
                self.profile
                    .as_ref()
                    .ok_or_else(|| err("revolve needs a closed outline"))?,
                v(origin),
                v(axis),
                degrees.to_radians(),
            )
            .map_err(err)?,
        })
    }
    fn sweep(&self, path: &Outline, start: f64, end: f64) -> PyResult<Solid> {
        Ok(Solid {
            body: m::sweep_along(
                &self.curve,
                &path.curve,
                start,
                end,
                &m::SweepOptions::default(),
            )
            .map_err(err)?,
        })
    }
}
#[pyfunction]
fn outline(kind: &str, points: Vec<[f64; 3]>, normal: [f64; 3], radius: f64) -> PyResult<Outline> {
    let p: Vec<_> = points.into_iter().map(v).collect();
    let n = v(normal);
    if kind == "circle" {
        let c = *p.first().ok_or_else(|| err("missing circle centre"))?;
        let x = n.any_perpendicular().ok_or_else(|| err("invalid normal"))?;
        let circle = Circle::new(c, n, x, radius).map_err(err)?;
        let profile = m::Profile::new(
            c + x * radius,
            n,
            &[
                m::ProfileSide::Arc {
                    to: c - x * radius,
                    centre: c,
                    anticlockwise: true,
                },
                m::ProfileSide::Arc {
                    to: c + x * radius,
                    centre: c,
                    anticlockwise: true,
                },
            ],
        )
        .map_err(err)?;
        return Ok(Outline {
            profile: Some(profile),
            curve: circle.into(),
        });
    }
    if kind == "spline" {
        let c = NurbsCurve::interpolate(&p, 3).map_err(err)?;
        let profile = if p.first() == p.last() {
            Some(m::Profile::with_curves(p[0], n, &[c.clone().into()]).map_err(err)?)
        } else {
            None
        };
        return Ok(Outline {
            profile,
            curve: c.into(),
        });
    }
    let profile = m::Profile::polygon(n, &p).map_err(err)?;
    let mut closed = p;
    closed.push(closed[0]);
    let c = NurbsCurve::interpolate(&closed, 1).map_err(err)?;
    Ok(Outline {
        profile: Some(profile),
        curve: c.into(),
    })
}
#[pyfunction]
fn loft(outlines: Vec<PyRef<'_, Outline>>) -> PyResult<Solid> {
    let curves: Vec<_> = outlines.iter().map(|o| o.curve.clone()).collect();
    Ok(Solid {
        body: m::loft(&curves, &m::LoftOptions::default()).map_err(err)?,
    })
}
#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    sheets::register(m)?;
    m.add_class::<Solid>()?;
    m.add_class::<Outline>()?;
    m.add_function(wrap_pyfunction!(primitive, m)?)?;
    m.add_function(wrap_pyfunction!(outline, m)?)?;
    m.add_function(wrap_pyfunction!(loft, m)?)?;
    Ok(())
}
