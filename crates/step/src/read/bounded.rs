//! Convert a STEP trim to an increasing basis interval and a separate sense.
use super::{invalid, list, Curve, Model, Result, Value};
use openkernel_geom::TrimmedCurve;

impl Model<'_> {
    pub(super) fn space_curve(&self, id: u32) -> Result<(Curve, bool)> {
        let Some([r]) = self.data.parts(id) else {
            return Ok((self.curve(id)?, true));
        };
        if r.name != "TRIMMED_CURVE" {
            return Ok((self.curve(id)?, true));
        }
        let basis_id = r.link(id, 1)?;
        // One level only. Nested or cyclic trim references fail in curve().
        let basis = if matches!(self.data.parts(basis_id), Some([p]) if p.name == "PCURVE") {
            self.parameter_master(basis_id)?
        } else {
            self.curve(basis_id)?
        };
        // Kernel lines have unit direction. A STEP line parameter
        // multiplies the entire vector, including its magnitude.
        let factor = if matches!(basis, Curve::Line(_)) {
            let v = self.get(basis_id)?.link(basis_id, 2)?;
            self.expect(v, "VECTOR")?.number(v, 2)? * self.scale
        } else if matches!(basis, Curve::Circle(_) | Curve::Ellipse(_)) {
            self.radians
        } else {
            1.
        };
        self.trim_basis(id, basis, factor, |point| self.point(point))
    }

    pub(super) fn trim_basis(
        &self, id: u32, basis: Curve, factor: f64,
        point_at: impl Fn(u32) -> Result<openkernel_math::Vec3>,
    ) -> Result<(Curve, bool)> {
        let r = self.expect(id, "TRIMMED_CURVE")?;
        let same = r.flag(id, 4)?;
        let Value::Enum(pref) = r.value(id, 5)? else {
            return Err(invalid(id));
        };
        if r.args.len() != 6 || !matches!(pref.as_str(), "PARAMETER" | "CARTESIAN" | "UNSPECIFIED")
        {
            return Err(invalid(id));
        }
        let endpoint = |index| -> Result<f64> {
            let mut parameter = None;
            let mut point = None;
            for field in list(id, r.value(id, index)?)? {
                match field {
                    Value::Ref(p) if point.is_none() => point = Some(point_at(*p)?),
                    Value::Typed(t)
                        if parameter.is_none()
                            && t.name == "PARAMETER_VALUE"
                            && t.args.len() == 1 =>
                    {
                        parameter = Some(t.number(id, 0)? * factor);
                    }
                    _ => return Err(invalid(id)),
                }
            }
            let value = match (pref.as_str(), parameter, point) {
                ("CARTESIAN", _, Some(p)) | ("UNSPECIFIED", None, Some(p)) => basis.parameter_of(p),
                ("PARAMETER" | "UNSPECIFIED", Some(t), _) => t,
                _ => return Err(invalid(id)),
            };
            if !value.is_finite() {
                return Err(invalid(id));
            }
            if let Some(p) = point {
                // Reject conflicting redundant coordinates. Retain an explicit
                // period offset when both select the same point on a ring.
                for t in [Some(value), parameter].into_iter().flatten() {
                    if !t.is_finite() {
                        return Err(invalid(id));
                    }
                    let gap = basis.point(t).distance(p);
                    if !gap.is_finite() || gap > self.body.res_linear() {
                        return Err(invalid(id));
                    }
                }
            }
            Ok(value)
        };
        let (a, b) = (endpoint(2)?, endpoint(3)?);
        let (low, mut high) = if same { (a, b) } else { (b, a) };
        if let Some(period) = basis.range().period() {
            if high <= low {
                high += period;
                if high == low {
                    high += period;
                }
            }
        }
        let t = TrimmedCurve::new(basis, low, high).map_err(|_| invalid(id))?;
        Ok((Curve::Trimmed(t), same))
    }
}
