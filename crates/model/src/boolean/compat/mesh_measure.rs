//! Explicit experimental reporting model; never used to alter geometry.
use super::{BooleanMode, Measurements};
use crate::{mass_properties, tessellate, FacetError, FacetOptions, MassError};
use openkernel_math::Vec3;
use openkernel_topo::Body;

/// Global coefficients multiplying mesh-versus-analytic integration residuals.
/// These are measurement parameters, not geometry tolerances. No coefficients
/// are selected automatically: a caller must supply a separately validated fit.
/// A fit on the seen December 16 subset did not improve family-held-out results.
#[derive(Clone, Copy, Debug)]
pub struct MeshMeasurementModel {
    pub volume: f64,
    pub area: f64,
    pub centroid: f64,
}

#[derive(Debug)]
pub enum MeasurementError {
    Mass(MassError),
    Facet(FacetError),
    InvalidModel,
    InvalidMesh,
}
impl std::fmt::Display for MeasurementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mass(e) => e.fmt(f),
            Self::Facet(e) => e.fmt(f),
            Self::InvalidModel => write!(f, "invalid measurement coefficients or result"),
            Self::InvalidMesh => write!(f, "measurement mesh must enclose positive volume"),
        }
    }
}
impl std::error::Error for MeasurementError {}

impl BooleanMode {
    /// Opt-in experimental mesh-bias measurement. Exact mode always returns
    /// analytic measurements. Existing cylindrical-span estimates take precedence.
    ///
    /// The mesh uses chord = cbrt(volume)/1000 and angle = 0.16 radians.
    /// Each coefficient multiplies its mesh integration residual; centroid is
    /// integrated with signed tetrahedra about the analytic centroid. This is a
    /// reproducible approximation hypothesis, not an implementation of a vendor
    /// algorithm. It does not change `measure`, mass properties, or the body.
    pub fn measure_with_mesh(
        self,
        body: &Body,
        model: MeshMeasurementModel,
    ) -> Result<Measurements, MeasurementError> {
        let base = self.measure(body).map_err(MeasurementError::Mass)?;
        if self == Self::Exact {
            return Ok(base);
        }
        if ![model.volume, model.area, model.centroid]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(MeasurementError::InvalidModel);
        }
        if base.estimated_spans > 0 || [model.volume, model.area, model.centroid] == [0.; 3] {
            return Ok(base);
        }
        let exact = mass_properties(body).map_err(MeasurementError::Mass)?;
        if exact.volume <= 0. {
            return Err(MeasurementError::InvalidMesh);
        }
        let mesh = tessellate(body, &FacetOptions::new(exact.volume.cbrt() * 0.001, 0.16))
            .map_err(MeasurementError::Facet)?;
        if !mesh.is_closed() {
            return Err(MeasurementError::InvalidMesh);
        }
        let mut volume = 0.;
        let mut first = Vec3::ZERO;
        for triangle in &mesh.triangles {
            let [a, b, c] = triangle.map(|i| mesh.points[i as usize] - exact.centre);
            let v = a.dot(b.cross(c)) / 6.;
            volume += v;
            first += (a + b + c) * (v / 4.);
        }
        if !volume.is_finite() || volume <= 0. {
            return Err(MeasurementError::InvalidMesh);
        }
        let result = Measurements {
            volume: base.volume * (1. + model.volume * (volume / exact.volume - 1.)),
            area: base.area * (1. + model.area * (mesh.area() / exact.area - 1.)),
            centre: base.centre + first * (model.centroid / volume),
            ..base
        };
        if !result.volume.is_finite()
            || !result.area.is_finite()
            || result.volume <= 0.
            || result.area <= 0.
            || !result.centre.is_finite()
        {
            return Err(MeasurementError::InvalidModel);
        }
        Ok(result)
    }
}
