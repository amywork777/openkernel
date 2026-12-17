//! Additive sheet bindings, deliberately separate from solid Boolean builders.
use super::*;
use openkernel::math::Interval;

#[pyclass(frozen)]
#[derive(Clone)]
pub struct Sheet {
    body: Body,
}
fn bezier(points: Vec<[f64; 3]>) -> PyResult<NurbsCurve> {
    if points.len() < 2 || points.len() > 17 {
        return Err(err("Bezier curves need 2 to 17 control points"));
    }
    let degree = points.len() - 1;
    NurbsCurve::new(
        degree,
        KnotVector::bezier(degree, 0., 1.).map_err(err)?,
        points.into_iter().map(v).collect(),
        None,
    )
    .map_err(err)
}
fn weighted_bezier(points: Vec<[f64; 3]>, weights: Option<Vec<f64>>) -> PyResult<NurbsCurve> {
    let c = bezier(points)?;
    NurbsCurve::new(c.degree(), c.knots().clone(), c.points().to_vec(), weights).map_err(err)
}
type SheetEdgeData = Vec<(usize, bool, Vec<[f64; 3]>)>;
type VectorJet = (Vec<[f64; 3]>, Vec<[f64; 3]>, Option<Vec<[f64; 3]>>);
type WeightJet = (Vec<f64>, Vec<f64>, Option<Vec<f64>>);
pub(crate) type IntersectionData = (usize, usize, Vec<([usize; 2], [f64; 3])>);
pub(crate) fn surface_report(body: &Body, chord: f64) -> PyResult<IntersectionData> {
    let report = m::sheet_self_intersections(body, chord).map_err(err)?;
    let faces: Vec<_> = body.faces().collect();
    Ok((
        report.triangles,
        report.candidate_pairs,
        report
            .intersections
            .into_iter()
            .map(|p| {
                (
                    p.faces.map(|f| faces.iter().position(|&q| q == f).unwrap()),
                    a(p.point),
                )
            })
            .collect(),
    ))
}
#[pymethods]
impl Sheet {
    fn fillet(&self, edge: usize, radius: f64) -> PyResult<Self> {
        let e = self
            .body
            .edges()
            .nth(edge)
            .ok_or_else(|| err("edge index out of range"))?;
        Ok(Self {
            body: m::fillet_sheet_edge(&self.body, e, radius).map_err(err)?,
        })
    }
    #[staticmethod]
    fn certify_together(sheets: Vec<PyRef<'_, Sheet>>) -> PyResult<bool> {
        let bodies: Vec<_> = sheets.iter().map(|s| &s.body).collect();
        Ok(m::certify_sheets_injective(&bodies).map_err(err)? == m::SheetInjectivity::Certified)
    }
    fn canonicalize_charts(&self) -> PyResult<Self> {
        Ok(Self {
            body: m::canonicalize_sheet_charts(&self.body).map_err(err)?,
        })
    }
    fn certify_injective(&self) -> PyResult<bool> {
        Ok(m::certify_sheet_injective(&self.body).map_err(err)? == m::SheetInjectivity::Certified)
    }
    fn certify_offset(&self, distance: f64) -> PyResult<bool> {
        Ok(m::certify_sheet_offset(&self.body, distance).map_err(err)?
            == m::SheetOffsetRegularity::Certified)
    }
    fn imprint(&self, tool: &Sheet) -> PyResult<Self> {
        Ok(Self {
            body: m::imprint_sheet(&self.body, &tool.body).map_err(err)?,
        })
    }
    fn arrange_self_intersections(&self) -> PyResult<Self> {
        Ok(Self {
            body: m::arrange_sheet_self_intersections(&self.body).map_err(err)?,
        })
    }
    #[staticmethod]
    fn arrange(sheets: Vec<PyRef<'_, Sheet>>) -> PyResult<Vec<Self>> {
        let bodies: Vec<_> = sheets.iter().map(|s| &s.body).collect();
        Ok(m::arrange_sheets(&bodies)
            .map_err(err)?
            .into_iter()
            .map(|body| Self { body })
            .collect())
    }
    fn self_intersections(&self, chord: f64) -> PyResult<IntersectionData> {
        surface_report(&self.body, chord)
    }
    fn thicken_checked(&self, distance: f64, chord: f64) -> PyResult<Solid> {
        Ok(Solid {
            body: m::thicken_sheet_checked(&self.body, distance, chord).map_err(err)?,
        })
    }
    #[staticmethod]
    fn fillet_between(first: &Sheet, second: &Sheet, radius: f64, side: i8) -> PyResult<Self> {
        Ok(Self {
            body: m::fillet_sheets(&first.body, &second.body, radius, side).map_err(err)?,
        })
    }
    #[staticmethod]
    fn blend_between(
        first: &Sheet,
        first_edge: usize,
        second: &Sheet,
        second_edge: usize,
        length: f64,
        order: usize,
    ) -> PyResult<Self> {
        let a = first
            .body
            .edges()
            .nth(first_edge)
            .ok_or_else(|| err("first edge index out of range"))?;
        let b = second
            .body
            .edges()
            .nth(second_edge)
            .ok_or_else(|| err("second edge index out of range"))?;
        Ok(Self {
            body: m::blend_sheet_edges(&first.body, a, &second.body, b, length, order)
                .map_err(err)?,
        })
    }
    #[staticmethod]
    fn fill_adjacent(
        sheets: Vec<PyRef<'_, Sheet>>,
        edges: Vec<usize>,
        polygon: Vec<[f64; 2]>,
        degree: usize,
    ) -> PyResult<Self> {
        if sheets.len() != edges.len() {
            return Err(err("fill sheet and edge counts differ"));
        }
        let sides = sheets
            .iter()
            .zip(edges)
            .map(|(s, e)| {
                Ok((
                    &s.body,
                    s.body
                        .edges()
                        .nth(e)
                        .ok_or_else(|| err("fill edge index out of range"))?,
                ))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::fill_sheet_edges(&sides, &polygon, degree).map_err(err)?,
        })
    }
    fn with_tolerance(&self, tolerance: f64) -> PyResult<Self> {
        Ok(Self {
            body: m::tolerant_sheet(&self.body, tolerance).map_err(err)?,
        })
    }

    fn variable_offset(&self, values: Vec<Vec<f64>>, u: [f64; 2], w: [f64; 2]) -> PyResult<Self> {
        let nu = values.len();
        let nv = values.first().map_or(0, Vec::len);
        if !(2..=17).contains(&nu)
            || !(2..=17).contains(&nv)
            || values.iter().any(|r| r.len() != nv)
        {
            return Err(err(
                "offset control grid must be rectangular, 2..17 rows/columns",
            ));
        }
        let dir = |n, b: [f64; 2]| {
            Ok::<_, PyErr>(NurbsDirection {
                degree: n - 1,
                knots: KnotVector::bezier(n - 1, b[0], b[1]).map_err(err)?,
                count: n,
            })
        };
        let field = NurbsSurface::new(
            dir(nu, u)?,
            dir(nv, w)?,
            values.into_iter().flatten().map(|x| Vec3::X * x).collect(),
            None,
        )
        .map_err(err)?;
        Ok(Self {
            body: m::variable_offset_sheet(&self.body, &field).map_err(err)?,
        })
    }
    fn extend_g2(&self, u: [f64; 2], w: [f64; 2]) -> PyResult<Self> {
        Ok(Self {
            body: m::extend_sheet_g2(
                &self.body,
                Interval::new(u[0], u[1]),
                Interval::new(w[0], w[1]),
            )
            .map_err(err)?,
        })
    }
    #[staticmethod]
    fn draft(points: Vec<[f64; 3]>, pull: [f64; 3], height: f64, angle: f64) -> PyResult<Self> {
        Ok(Self {
            body: m::draft_sheet(&bezier(points)?, v(pull), height, angle.to_radians())
                .map_err(err)?,
        })
    }
    #[staticmethod]
    fn rational_fill(
        polygon: Vec<[f64; 2]>,
        numerators: Vec<VectorJet>,
        weights: Vec<WeightJet>,
        degree: usize,
    ) -> PyResult<Self> {
        if numerators.len() != weights.len() {
            return Err(err("homogeneous field counts differ"));
        }
        let scalar = |w: Vec<f64>| bezier(w.into_iter().map(|w| [w, 0., 0.]).collect());
        let jets = numerators
            .into_iter()
            .zip(weights)
            .map(|((p, d, k), (w, dw, kw))| {
                Ok(m::RationalSheetJet {
                    numerator: m::SheetJet {
                        position: bezier(p)?,
                        tangent: bezier(d)?,
                        curvature: k.map(bezier).transpose()?,
                    },
                    weight: m::SheetJet {
                        position: scalar(w)?,
                        tangent: scalar(dw)?,
                        curvature: kw.map(scalar).transpose()?,
                    },
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::rational_fill_sheet(&polygon, &jets, degree).map_err(err)?,
        })
    }
    #[staticmethod]
    fn bezier_surface(
        points: Vec<Vec<[f64; 3]>>,
        weights: Option<Vec<Vec<f64>>>,
    ) -> PyResult<Self> {
        let nu = points.len();
        let nv = points.first().map_or(0, Vec::len);
        if !(2..=17).contains(&nu)
            || !(2..=17).contains(&nv)
            || points.iter().any(|r| r.len() != nv)
        {
            return Err(err("expected rectangular 2..17 control rows and columns"));
        }
        if weights
            .as_ref()
            .is_some_and(|w| w.len() != nu || w.iter().any(|r| r.len() != nv))
        {
            return Err(err("weight grid differs from control net"));
        }
        let dir = |n| {
            Ok::<_, PyErr>(NurbsDirection {
                degree: n - 1,
                knots: KnotVector::bezier(n - 1, 0., 1.).map_err(err)?,
                count: n,
            })
        };
        let s = NurbsSurface::new(
            dir(nu)?,
            dir(nv)?,
            points.into_iter().flatten().map(v).collect(),
            weights.map(|w| w.into_iter().flatten().collect()),
        )
        .map_err(err)?;
        Ok(Self {
            body: m::surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.))
                .map_err(err)?,
        })
    }
    #[staticmethod]
    #[pyo3(signature=(sections,weights,parameters,degree,guides,guide_parameters))]
    fn loft(
        sections: Vec<Vec<[f64; 3]>>,
        weights: Option<Vec<Vec<f64>>>,
        parameters: Option<Vec<f64>>,
        degree: usize,
        guides: Vec<Vec<[f64; 3]>>,
        guide_parameters: Vec<f64>,
    ) -> PyResult<Self> {
        if weights.as_ref().is_some_and(|w| w.len() != sections.len())
            || guides.len() != guide_parameters.len()
        {
            return Err(err(
                "loft section weights or guide parameters differ in count",
            ));
        }
        let sections = sections
            .into_iter()
            .enumerate()
            .map(|(i, p)| weighted_bezier(p, weights.as_ref().map(|w| w[i].clone())))
            .collect::<PyResult<Vec<_>>>()?;
        let guides = guides
            .into_iter()
            .zip(guide_parameters)
            .map(|(p, parameter)| {
                Ok(m::SheetGuide {
                    curve: bezier(p)?,
                    parameter,
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::loft_sheet(
                &sections,
                &m::SheetLoftOptions {
                    parameters,
                    degree,
                    guides,
                },
            )
            .map_err(err)?,
        })
    }
    #[staticmethod]
    #[pyo3(signature=(profile,weights,path,twist,scale,x_axis,tolerance))]
    fn sweep(
        profile: Vec<[f64; 3]>,
        weights: Option<Vec<f64>>,
        path: Vec<[f64; 3]>,
        twist: Vec<f64>,
        scale: Vec<f64>,
        x_axis: [f64; 3],
        tolerance: f64,
    ) -> PyResult<Self> {
        let section = weighted_bezier(profile, weights)?;
        let path = bezier(path)?;
        Ok(Self {
            body: m::sweep_sheet(
                &section,
                &path.into(),
                0.,
                1.,
                &m::SheetSweepOptions {
                    twist,
                    scale,
                    x_axis: v(x_axis),
                    tolerance,
                },
            )
            .map_err(err)?,
        })
    }
    fn reversed(&self) -> Self {
        let mut body = self.body.clone();
        body.reverse_orientation();
        Self { body }
    }
    fn area(&self) -> PyResult<f64> {
        Ok(m::mass_properties(&self.body).map_err(err)?.area)
    }
    fn parameter_domain(&self) -> PyResult<([f64; 2], [f64; 2])> {
        if self.body.faces().count() != 1 {
            return Err(err("parameter domain needs one face"));
        }
        let f = self.body.faces().next().unwrap();
        let s = self
            .body
            .face(f)
            .surface
            .and_then(|s| self.body.surface(s).def.as_basic())
            .ok_or_else(|| err("missing surface"))?;
        let u = s.u_range().interval;
        let w = s.v_range().interval;
        Ok(([u.low, u.high], [w.low, w.high]))
    }
    fn surface_point(&self, u: f64, w: f64) -> PyResult<[f64; 3]> {
        if !u.is_finite() || !w.is_finite() || self.body.faces().count() != 1 {
            return Err(err(
                "surface evaluation needs one face and finite parameters",
            ));
        }
        let f = self.body.faces().next().unwrap();
        let s = self
            .body
            .face(f)
            .surface
            .and_then(|s| self.body.surface(s).def.as_basic())
            .ok_or_else(|| err("missing surface"))?;
        Ok(a(s.point(u, w)))
    }
    fn edge_samples(&self, count: usize) -> PyResult<SheetEdgeData> {
        if !(2..=1000).contains(&count) {
            return Err(err("edge sample count must be 2..1000"));
        }
        self.body
            .edges()
            .enumerate()
            .map(|(index, e)| {
                let (c, _) = self
                    .body
                    .edge_curve(e)
                    .ok_or_else(|| err("missing edge curve"))?;
                let span = self
                    .body
                    .edge_interval(e)
                    .ok_or_else(|| err("unbounded edge"))?;
                Ok((
                    index,
                    self.body.edge(e).fins.len() == 1,
                    (0..count)
                        .map(|i| a(c.point(span.at(i as f64 / (count - 1) as f64))))
                        .collect(),
                ))
            })
            .collect()
    }
    fn subset(&self, indices: Vec<usize>) -> PyResult<Self> {
        let faces: Vec<_> = self.body.faces().collect();
        let selected = indices
            .into_iter()
            .map(|i| {
                faces
                    .get(i)
                    .copied()
                    .ok_or_else(|| err("face index out of range"))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::extract_sheet(&self.body, &selected).map_err(err)?,
        })
    }
    #[staticmethod]
    fn revolve(points: Vec<[f64; 3]>, origin: [f64; 3], axis: [f64; 3]) -> PyResult<Self> {
        Ok(Self {
            body: m::revolved_sheet(&bezier(points)?, v(origin), v(axis)).map_err(err)?,
        })
    }

    #[staticmethod]
    #[pyo3(signature=(polygon, positions, tangents, curvatures=None, degree=3))]
    fn fill(
        polygon: Vec<[f64; 2]>,
        positions: Vec<Vec<[f64; 3]>>,
        tangents: Vec<Vec<[f64; 3]>>,
        curvatures: Option<Vec<Vec<[f64; 3]>>>,
        degree: usize,
    ) -> PyResult<Self> {
        if positions.len() != tangents.len()
            || curvatures
                .as_ref()
                .is_some_and(|c| c.len() != positions.len())
        {
            return Err(err("fill field counts differ"));
        }
        let mut jets = Vec::new();
        for (i, (p, d)) in positions.into_iter().zip(tangents).enumerate() {
            jets.push(m::SheetJet {
                position: bezier(p)?,
                tangent: bezier(d)?,
                curvature: curvatures
                    .as_ref()
                    .map(|c| bezier(c[i].clone()))
                    .transpose()?,
            });
        }
        Ok(Self {
            body: m::fill_sheet(&polygon, &jets, degree).map_err(err)?,
        })
    }

    #[staticmethod]
    fn boundary(
        bottom: Vec<[f64; 3]>,
        right: Vec<[f64; 3]>,
        top: Vec<[f64; 3]>,
        left: Vec<[f64; 3]>,
    ) -> PyResult<Self> {
        Ok(Self {
            body: m::boundary_sheet(
                &bezier(bottom)?,
                &bezier(right)?,
                &bezier(top)?,
                &bezier(left)?,
            )
            .map_err(err)?,
        })
    }
    #[staticmethod]
    fn network(
        u_curves: Vec<Vec<[f64; 3]>>,
        v_parameters: Vec<f64>,
        v_curves: Vec<Vec<[f64; 3]>>,
        u_parameters: Vec<f64>,
    ) -> PyResult<Self> {
        let u = u_curves
            .into_iter()
            .map(bezier)
            .collect::<PyResult<Vec<_>>>()?;
        let w = v_curves
            .into_iter()
            .map(bezier)
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::network_sheet(&u, &v_parameters, &w, &u_parameters).map_err(err)?,
        })
    }
    #[staticmethod]
    #[pyo3(signature=(first, second, first_tangents, second_tangents, first_curvatures=None, second_curvatures=None))]
    fn blend(
        first: Vec<[f64; 3]>,
        second: Vec<[f64; 3]>,
        first_tangents: Vec<[f64; 3]>,
        second_tangents: Vec<[f64; 3]>,
        first_curvatures: Option<Vec<[f64; 3]>>,
        second_curvatures: Option<Vec<[f64; 3]>>,
    ) -> PyResult<Self> {
        let a = m::SheetJet {
            position: bezier(first)?,
            tangent: bezier(first_tangents)?,
            curvature: first_curvatures.map(bezier).transpose()?,
        };
        let b = m::SheetJet {
            position: bezier(second)?,
            tangent: bezier(second_tangents)?,
            curvature: second_curvatures.map(bezier).transpose()?,
        };
        Ok(Self {
            body: m::blend_sheet(&a, &b).map_err(err)?,
        })
    }
    fn trim_wires(&self, wires: Vec<Vec<Vec<[f64; 2]>>>) -> PyResult<Self> {
        let wires = wires
            .into_iter()
            .map(|wire| {
                wire.into_iter()
                    .map(|points| bezier(points.into_iter().map(|p| [p[0], p[1], 0.]).collect()))
                    .collect::<PyResult<Vec<_>>>()
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::trim_sheet_wires(&self.body, &wires).map_err(err)?,
        })
    }

    #[staticmethod]
    fn from_faces(solid: &Solid, indices: Vec<usize>) -> PyResult<Self> {
        let faces: Vec<_> = solid.body.faces().collect();
        let selected = indices
            .into_iter()
            .map(|i| {
                faces
                    .get(i)
                    .copied()
                    .ok_or_else(|| err("face index out of range"))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(Self {
            body: m::extract_sheet(&solid.body, &selected).map_err(err)?,
        })
    }

    #[staticmethod]
    #[pyo3(signature=(text,format,unit,faces=None))]
    fn from_text(
        text: &str,
        format: &str,
        unit: &str,
        faces: Option<Vec<usize>>,
    ) -> PyResult<Self> {
        let mut bodies = match format {
            "xt" => xt::read_text(text).map_err(err)?,
            "step" => openkernel_step::read_text(text).map_err(err)?,
            _ => return Err(err("unknown format")),
        };
        if bodies.len() != 1 {
            return Err(err("expected exactly one body"));
        }
        let mut body = bodies.remove(0);
        if let Some(indices) = faces {
            let all: Vec<_> = body.faces().collect();
            let selected = indices
                .into_iter()
                .map(|i| {
                    all.get(i)
                        .copied()
                        .ok_or_else(|| err("face index out of range"))
                })
                .collect::<PyResult<Vec<_>>>()?;
            body = m::extract_sheet(&body, &selected).map_err(err)?;
        } else if body.kind() != BodyKind::Sheet {
            return Err(err("expected a sheet body; select solid faces explicitly"));
        }
        if format == "step" {
            let factor = match unit {
                "mm" => 1000.,
                "cm" => 100.,
                "m" => 1.,
                _ => return Err(err("STEP unit must be mm, cm, or m")),
            };
            let resolution = (body.res_size() * factor, body.res_linear() * factor);
            body.transform(&Transform::scaling(Vec3::ZERO, factor).expect("positive scale"));
            body.set_resolution(resolution.0, resolution.1)
                .map_err(err)?;
            body = m::canonicalize_sheet_charts(&body).map_err(err)?;
        }
        Ok(Self { body })
    }

    #[staticmethod]
    fn plane(
        origin: [f64; 3],
        normal: [f64; 3],
        x_axis: [f64; 3],
        u: [f64; 2],
        w: [f64; 2],
    ) -> PyResult<Self> {
        let s = Plane::new(v(origin), v(normal), v(x_axis)).map_err(err)?;
        Ok(Self {
            body: m::surface_sheet(
                &s.into(),
                Interval::new(u[0], u[1]),
                Interval::new(w[0], w[1]),
            )
            .map_err(err)?,
        })
    }
    #[staticmethod]
    fn ruled(first: Vec<[f64; 3]>, second: Vec<[f64; 3]>, degree: usize) -> PyResult<Self> {
        let a = NurbsCurve::interpolate(&first.into_iter().map(v).collect::<Vec<_>>(), degree)
            .map_err(err)?;
        let b = NurbsCurve::interpolate(&second.into_iter().map(v).collect::<Vec<_>>(), degree)
            .map_err(err)?;
        Ok(Self {
            body: m::ruled_sheet(&a, &b).map_err(err)?,
        })
    }
    fn trim(&self, u: [f64; 2], w: [f64; 2]) -> PyResult<Self> {
        Ok(Self {
            body: m::trim_sheet(
                &self.body,
                Interval::new(u[0], u[1]),
                Interval::new(w[0], w[1]),
            )
            .map_err(err)?,
        })
    }
    fn extend(&self, u: [f64; 2], w: [f64; 2]) -> PyResult<Self> {
        Ok(Self {
            body: m::extend_sheet(
                &self.body,
                Interval::new(u[0], u[1]),
                Interval::new(w[0], w[1]),
            )
            .map_err(err)?,
        })
    }
    fn untrim(&self) -> PyResult<Self> {
        Ok(Self {
            body: m::untrim_sheet(&self.body).map_err(err)?,
        })
    }
    fn offset(&self, distance: f64) -> PyResult<Self> {
        Ok(Self {
            body: m::offset_sheet(&self.body, distance).map_err(err)?,
        })
    }
    fn thicken(&self, distance: f64) -> PyResult<Solid> {
        Ok(Solid {
            body: m::thicken_sheet(&self.body, distance).map_err(err)?,
        })
    }
    fn valid(&self) -> bool {
        check(&self.body).is_empty()
    }
    fn text(&self, format: &str) -> PyResult<String> {
        Solid {
            body: self.body.clone(),
        }
        .text(format)
    }

    fn mesh(&self, chord: f64, angle: f64) -> PyResult<MeshData> {
        Solid {
            body: self.body.clone(),
        }
        .mesh(chord, angle)
    }
    fn counts(&self) -> (usize, usize, usize) {
        let c = self.body.census();
        (c.faces, c.edges, c.vertices)
    }
}
#[pyfunction]
fn sew(sheets: Vec<PyRef<'_, Sheet>>, py: Python<'_>) -> PyResult<Py<PyAny>> {
    let bodies: Vec<_> = sheets.iter().map(|s| &s.body).collect();
    let body = m::sew_sheets(&bodies).map_err(err)?;
    if body.kind() == BodyKind::Solid {
        Ok(Py::new(py, Solid { body })?.into_any())
    } else {
        Ok(Py::new(py, Sheet { body })?.into_any())
    }
}
pub fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Sheet>()?;
    module.add_function(wrap_pyfunction!(sew, module)?)?;
    Ok(())
}
