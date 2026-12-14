//! Exact body geometry for selected sweeps and revolutions, XT pp. 73–76.
//! A change of parameterization is safe only without UV dependants.
use crate::{Error, Index, Node::*, Part, Result, Sense};
use openkernel_geom::{
    Cone as ConeSurface, Cylinder as CylinderSurface, NurbsSurface, Plane as PlaneSurface, Surface,
};
use openkernel_math::{tol, Vec3};

impl Part {
    pub(crate) fn swept(&self, i: Index) -> Result<(u32, Surface, Sense)> {
        let invalid = Error::InvalidNode(i, "degenerate swept or spun surface");
        let signed = |s: Sense, flip: bool| if flip { s.flipped() } else { s };
        match self.node(i)? {
            Sweep {
                id,
                profile,
                direction,
                sense,
                dependent: 0,
                ..
            } => {
                let d = Vec3::from(direction);
                match self.node(profile)? {
                    Line {
                        origin, direction, ..
                    } => {
                        let x = Vec3::from(direction);
                        let normal = x.cross(d).normalized().ok_or(invalid.clone())?;
                        let p = PlaneSurface::new(origin.into(), normal, x).map_err(|_| invalid)?;
                        Ok((id, p.into(), sense))
                    }
                    Circle {
                        center,
                        normal,
                        x_axis,
                        radius,
                        ..
                    } => {
                        let n = Vec3::from(normal);
                        if d.cross(n).norm() > tol::UNIT {
                            return Err(Error::Unsupported("oblique circular sweep"));
                        }
                        let c = CylinderSurface::new(center.into(), n, radius, x_axis.into())
                            .map_err(|_| invalid)?;
                        Ok((id, c.into(), signed(sense, n.dot(d) < 0.)))
                    }
                    _ => Err(Error::Unsupported("swept profile")),
                }
            }
            Spin {
                id,
                profile,
                base,
                axis,
                start_param,
                end_param,
                x_axis,
                sense,
                dependent: 0,
                ..
            } => {
                let origin = Vec3::from(base);
                let axis = Vec3::from(axis);
                match self.node(profile)? {
                    Line {
                        origin: p,
                        direction,
                        ..
                    } => {
                        let x = Vec3::from(
                            x_axis.ok_or(Error::Unsupported("skew line of revolution"))?,
                        );
                        let p = Vec3::from(p);
                        let d = Vec3::from(direction);
                        let axial = d.dot(axis);
                        let radial = d - axis * axial;
                        let r = p - origin - axis * (p - origin).dot(axis);
                        if radial.norm() <= tol::UNIT {
                            if start_param.is_some()
                                || end_param.is_some()
                                || !r.normalized().is_some_and(|u| u.distance(x) <= tol::UNIT)
                            {
                                return Err(invalid);
                            }
                            let c = CylinderSurface::new(p - r, axis, r.norm(), x)
                                .map_err(|_| invalid)?;
                            // XT uses (profile, angle). A cylinder uses
                            // (angle, height). Account for descending lines.
                            return Ok((id, c.into(), signed(sense, axial > 0.)));
                        }
                        let (apex, side) = match (start_param, end_param) {
                            (Some(t), None) => (p + d * t, 1.),
                            (None, Some(t)) => (p + d * t, -1.),
                            _ => return Err(Error::Unsupported("spun line without a unique apex")),
                        };
                        if axial.abs() <= tol::UNIT
                            || (radial.normalized().ok_or(invalid.clone())? * side).distance(x)
                                > tol::UNIT
                        {
                            return Err(invalid);
                        }
                        // The cone axis points back toward the apex. Its
                        // natural normal is inward on the valid half-line.
                        let c = ConeSurface::new(
                            apex,
                            axis * (-side * axial.signum()),
                            0.,
                            radial.norm().atan2(axial.abs()),
                            x,
                        )
                        .map_err(|_| invalid)?;
                        Ok((id, c.into(), signed(sense, axial < 0.)))
                    }
                    BCurve { nurbs, .. } if start_param.is_none() && end_param.is_none() => {
                        let c = self.nurbs_curve(nurbs)?;
                        let s = NurbsSurface::revolve(&c, origin, axis).map_err(|_| invalid)?;
                        Ok((id, s.into(), sense.flipped()))
                    }
                    _ => Err(Error::Unsupported("spun profile")),
                }
            }
            _ => Err(Error::Unsupported("sweep with dependent geometry")),
        }
    }
}
