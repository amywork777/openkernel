//! Explicit UV spline bounds retain the branch at coincident spatial endpoints.
use super::{invalid, Curve, Error, Model, Result, Surface};
use openkernel_geom::{SpCurve, TrimmedCurve};

impl Model<'_> {
    pub(super) fn trimmed_parameter(&self, basis: u32, curve: u32) -> Result<Option<Curve>> {
        let Some([r]) = self.data.parts(curve) else {
            return Ok(None);
        };
        if r.name != "TRIMMED_CURVE" {
            return Ok(None);
        }
        let raw = r.link(curve, 1)?;
        // One spline level only; nested and cyclic references fail explicitly.
        let fields = self
            .spline(raw, "CURVE", 5, 3)?
            .ok_or_else(|| Error::Unsupported("trimmed UV spline basis".into()))?;
        let surface = self.surface(basis, &[])?.0;
        let sp = self.parameter_spline(raw, surface.clone(), fields)?;
        let point = |id| {
            let (u, v) = self.pair(id, "CARTESIAN_POINT")?;
            let (u, v) = match &surface {
                Surface::Plane(_) => (u * self.scale, v * self.scale),
                Surface::Cylinder(_) | Surface::Cone(_) => (u * self.radians, v * self.scale),
                Surface::Sphere(_) | Surface::Torus(_) => (u * self.radians, v * self.radians),
                Surface::Nurbs(_) => (u, v),
                _ => return Err(Error::Unsupported("trimmed parameter coordinates".into())),
            };
            Ok(surface.point(u, v))
        };
        let (trimmed, same) = self.trim_basis(curve, sp, 1., point)?;
        if same {
            return Ok(Some(trimmed));
        }
        let Curve::Trimmed(t) = trimmed else {
            return Err(invalid(curve));
        };
        let Curve::Sp(sp) = t.basis() else {
            return Err(invalid(curve));
        };
        let d = sp.uv_curve().domain();
        let r = t.interval();
        let reversed =
            SpCurve::new(surface, sp.uv_curve().reversed()).map_err(|_| invalid(curve))?;
        let low = d.low + (d.high - r.high);
        let high = d.low + (d.high - r.low);
        let trimmed = TrimmedCurve::new(reversed.into(), low, high).map_err(|_| invalid(curve))?;
        Ok(Some(trimmed.into()))
    }
}
