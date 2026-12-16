//! Additive sheet bindings, deliberately separate from solid Boolean builders.
use super::*;
use openkernel::math::Interval;

#[pyclass(frozen)]
#[derive(Clone)]
pub struct Sheet {
    body: Body,
}
#[pymethods]
impl Sheet {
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
    fn from_text(text: &str, format: &str, unit: &str) -> PyResult<Self> {
        let mut bodies = match format {
            "xt" => xt::read_text(text).map_err(err)?,
            "step" => openkernel_step::read_text(text).map_err(err)?,
            _ => return Err(err("unknown format")),
        };
        if bodies.len() != 1 || bodies[0].kind() != BodyKind::Sheet {
            return Err(err("expected exactly one sheet body"));
        }
        let mut body = bodies.remove(0);
        if format == "step" {
            let factor = match unit {
                "mm" => 1000.,
                "cm" => 100.,
                "m" => 1.,
                _ => return Err(err("STEP unit must be mm, cm, or m")),
            };
            body.transform(&Transform::scaling(Vec3::ZERO, factor).expect("positive scale"));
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
