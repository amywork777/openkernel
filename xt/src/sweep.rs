//! Exact body geometry for selected sweeps and revolutions, XT pp. 73–76.
//! Remap dependent surface curves only for known affine parameter changes.
use crate::{Error, Index, Node::*, Part, Result, Sense};
use openkernel_geom::{
    Cone as ConeSurface, Cylinder as CylinderSurface, NurbsSurface, Plane as PlaneSurface, Surface,
};
use openkernel_math::{tol, Vec3};

impl Part {
    /// Image of the origin followed by the profile and sweep directions
    /// in the analytic surface frame.
    pub(crate) fn sweep_uv(&self, i: Index) -> Result<[Vec3; 3]> {
        let unsupported = Error::Unsupported("non-affine swept UV coordinates");
        match self.node(i)? {
            Sweep {
                profile, direction, ..
            } => {
                let d = Vec3::from(direction);
                match self.node(profile)? {
                    Line { direction, .. } => {
                        let u = Vec3::from(direction);
                        let sine = u.cross(d).norm();
                        if sine <= tol::UNIT {
                            return Err(unsupported);
                        }
                        Ok([Vec3::ZERO, Vec3::X, Vec3::new(u.dot(d), sine, 0.)])
                    }
                    Circle { normal, .. } if Vec3::from(normal).cross(d).norm() <= tol::UNIT => {
                        Ok([
                            Vec3::ZERO,
                            Vec3::X,
                            Vec3::Y * Vec3::from(normal).dot(d).signum(),
                        ])
                    }
                    _ => Err(unsupported),
                }
            }
            Spin {
                profile,
                axis,
                start_param,
                end_param,
                x_axis,
                ..
            } => {
                let z = Vec3::from(axis);
                if let Circle {
                    normal,
                    x_axis: zero,
                    ..
                } = self.node(profile)?
                {
                    // Meridian angle is latitude on a sphere and tube
                    // angle on a torus. Align the equator with the middle
                    // of the transmitted half-circle, even across a seam.
                    let x = Vec3::from(x_axis.ok_or(unsupported.clone())?);
                    let sign = Vec3::from(normal).dot(x.cross(z)).signum();
                    let zero = Vec3::from(zero);
                    let phase = match (start_param, end_param) {
                        (Some(a), Some(b)) => -sign * (a + 0.5 * (b - a)),
                        (None, None) => zero.dot(z).atan2(zero.dot(x)),
                        _ => return Err(unsupported),
                    };
                    return Ok([Vec3::Y * phase, Vec3::Y * sign, Vec3::X]);
                }
                let Line { direction, .. } = self.node(profile)? else {
                    return Err(unsupported);
                };
                let d = Vec3::from(direction);
                let axial = z.dot(d);
                if z.cross(d).norm() <= tol::UNIT {
                    return Ok([Vec3::ZERO, Vec3::Y * axial.signum(), Vec3::X]);
                }
                // Cone height is axial distance from the apex. Reversing
                // the cone axis also reverses the direction of longitude.
                let (t, side) = match (start_param, end_param) {
                    (Some(t), None) => (t, 1.),
                    (None, Some(t)) => (t, -1.),
                    _ => return Err(unsupported),
                };
                let height = Vec3::Y * (side * axial.abs());
                Ok([height * -t, height, Vec3::X * (side * axial.signum())])
            }
            _ => Err(unsupported),
        }
    }

    pub(crate) fn swept(&self, i: Index) -> Result<(u32, Surface, Sense)> {
        let invalid = Error::InvalidNode(i, "degenerate swept or spun surface");
        let signed = |s: Sense, flip: bool| if flip { s.flipped() } else { s };
        // Check every use. Only surface curves require a change of UV
        // coordinates. Intersection charts use positions in model space.
        let safe = |dep| {
            if dep == 0 {
                return true;
            }
            let mut link = dep;
            // Conversion may run before owner ring validation.
            for _ in 0..self.nodes.len() {
                let Ok(GeometricOwner {
                    owner,
                    next,
                    shared,
                    ..
                }) = self.node(link)
                else {
                    return false;
                };
                if shared != i {
                    return false;
                }
                match self.node(owner) {
                    Ok(Offset {
                        basis,
                        dependent: 0,
                        ..
                    }) if basis == i => {}
                    Ok(Intersection { first, second, .. }) if first == i || second == i => {}
                    Ok(SurfaceCurve { surface, .. })
                        if surface == i && self.sweep_uv(i).is_ok() => {}
                    _ => return false,
                }
                if next == dep {
                    return true;
                }
                link = next;
            }
            false
        };
        match self.node(i)? {
            Sweep {
                id,
                owner,
                profile,
                direction,
                sense,
                dependent,
                ..
            } if safe(dependent) => {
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
                            return Ok((id, self.ruled(owner, profile, d)?, sense));
                        }
                        let c = CylinderSurface::new(center.into(), n, radius, x_axis.into())
                            .map_err(|_| invalid)?;
                        Ok((id, c.into(), signed(sense, n.dot(d) < 0.)))
                    }
                    Ellipse { .. } | BCurve { .. } => {
                        Ok((id, self.ruled(owner, profile, d)?, sense))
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
                dependent,
                ..
            } if safe(dependent) => {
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
                        // The cone axis points away from the apex. Its
                        // natural normal is outward on the valid half-line.
                        let c = ConeSurface::new(
                            apex,
                            axis * (side * axial.signum()),
                            0.,
                            radial.norm().atan2(axial.abs()),
                            x,
                        )
                        .map_err(|_| invalid)?;
                        Ok((id, c.into(), signed(sense, axial > 0.)))
                    }
                    Circle {
                        center,
                        normal,
                        radius,
                        ..
                    } => {
                        let x = Vec3::from(x_axis.ok_or(Error::Unsupported("non-meridian spin"))?);
                        let centre = Vec3::from(center);
                        let on_axis = origin + axis * (centre - origin).dot(axis);
                        let radial = centre - on_axis;
                        let y = axis.cross(x);
                        let n = Vec3::from(normal);
                        let Body { resolution, .. } = self.node(1)? else {
                            return Err(invalid);
                        };
                        if n.cross(y).norm() > tol::UNIT || radial.dot(y).abs() > resolution {
                            return Err(invalid);
                        }
                        // At the outermost point, tangent = n × x and
                        // increasing spin moves along y. Their product
                        // points outwards exactly when n points along y.
                        let oriented = signed(sense, n.dot(y) < 0.);
                        match (start_param, end_param) {
                            (None, None) if radial.dot(x) > radius + resolution => {
                                let ring = openkernel_geom::Torus::new(
                                    on_axis,
                                    axis,
                                    radial.dot(x),
                                    radius,
                                    x,
                                )
                                .map_err(|_| invalid)?;
                                Ok((id, ring.into(), oriented))
                            }
                            (Some(a), Some(b))
                                if radial.norm() <= resolution
                                    && ((b - a) - std::f64::consts::PI).abs() <= tol::ANGULAR =>
                            {
                                // Limit positions on the axis have already
                                // been checked against the profile curve.
                                let (_, circle, _) = crate::geometry::curve(self.node(profile)?)
                                    .ok_or(invalid.clone())?;
                                let mid = circle.point(a + 0.5 * (b - a));
                                if mid.distance(centre + x * radius) > resolution {
                                    return Err(invalid);
                                }
                                let sphere = openkernel_geom::Sphere::new(centre, radius, axis, x)
                                    .map_err(|_| invalid)?;
                                Ok((id, sphere.into(), oriented))
                            }
                            _ => Err(invalid),
                        }
                    }
                    Ellipse {
                        center,
                        normal,
                        x_axis: major,
                        major_radius,
                        minor_radius,
                        ..
                    } if start_param.is_none() && end_param.is_none() => {
                        // A closed meridian must stay on the positive side
                        // of the spin axis. Use its projected half-width,
                        // including when the major axis is tilted.
                        let x = Vec3::from(x_axis.ok_or(invalid.clone())?);
                        let n = Vec3::from(normal);
                        let u = Vec3::from(major);
                        let offset = Vec3::from(center) - origin;
                        let y = axis.cross(x);
                        let width =
                            (major_radius * u.dot(x)).hypot(minor_radius * n.cross(u).dot(x));
                        let Body { resolution, .. } = self.node(1)? else {
                            return Err(invalid);
                        };
                        if n.cross(y).norm() > tol::UNIT
                            || offset.dot(y).abs() > resolution
                            || offset.dot(x) <= width + resolution
                        {
                            return Err(invalid);
                        }
                        let curve = self.profile(profile)?;
                        // Core U runs around the axis, XT U around the profile.
                        let patch =
                            NurbsSurface::revolve(&curve, origin, axis).map_err(|_| invalid)?;
                        Ok((id, patch.into(), sense.flipped()))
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
