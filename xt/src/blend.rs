//! Regular rolling-ball records, public XT reference pp. 62–65, 80.
use crate::geometry;
use crate::{attribute::Payload, Error, Index, LimitKind, Node::*, Part, Result, Seen};
use openkernel_math::{tol, Vec3};

impl Part {
    pub(crate) fn check_blend(&self, i: Index, res: f64, linked: &mut Seen) -> Result<()> {
        let Blend {
            first,
            second,
            spine,
            a,
            b,
            weight_a: 1.,
            weight_b: 1.,
            boundary_a: 0,
            boundary_b: 0,
            start,
            end,
            ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "blend weights or reserved links"));
        };
        if first == second || a.abs() <= res || b.abs() <= res || (a.abs() - b.abs()).abs() > res {
            return Err(Error::InvalidNode(i, "invalid rolling radius or supports"));
        }
        let path = self.node(spine)?;
        if !matches!(
            path,
            Line { .. } | Circle { .. } | Ellipse { .. } | BCurve { .. } | Intersection { .. }
        ) {
            return Err(Error::InvalidNode(spine, "blend spine"));
        }
        for (support, distance) in [(first, a), (second, b)] {
            let node = self.node(support)?;
            if let Some((_, curve, _)) = geometry::curve(path) {
                // Check the spine against the signed offsets, not the
                // original faces. Only use projections that have a
                // unique nearby branch on these simple supports.
                if matches!(node, Plane { .. } | Cylinder { .. } | Sphere { .. }) {
                    let (surface, sense) = self.support(support)?;
                    for k in 0..8 {
                        let p = curve.point(std::f64::consts::TAU * k as f64 / 8.);
                        let (u, v) = surface.parameters_of(p);
                        let n = surface
                            .normal(u, v)
                            .ok_or(Error::InvalidNode(support, "singular blend support"))?;
                        let centre = surface.point(u, v) + n * (distance * sense.sign());
                        if !centre.is_finite() || p.distance(centre) > res {
                            return Err(Error::InvalidNode(i, "spine off signed offset"));
                        }
                    }
                }
            }
            match node {
                Plane {
                    origin,
                    normal,
                    sense,
                    ..
                } => {
                    if let Line {
                        origin: p,
                        direction,
                        ..
                    } = path
                    {
                        let n = Vec3::from(normal) * sense.sign();
                        if (n.dot(Vec3::from(p) - Vec3::from(origin)) - distance).abs() > res
                            || n.dot(direction.into()).abs() > tol::ANGULAR
                        {
                            return Err(Error::InvalidNode(i, "spine off signed plane offset"));
                        }
                    }
                }
                Sphere { .. } | Cylinder { .. } | Cone { .. } | Torus { .. } | BSurface { .. } => {}
                _ => return Err(Error::Unsupported("blend support type")),
            }
        }
        if start != 0 || end != 0 {
            let periodic = match path {
                Circle { .. } | Ellipse { .. } => true,
                BCurve { nurbs, .. } => self.nurbs_curve(nurbs)?.is_periodic(),
                Intersection { .. } => self.intersection(spine)?.is_closed(),
                _ => false,
            };
            for k in [start, end] {
                if !periodic
                    || !linked.insert(k)
                    || !matches!(
                        self.node(k)?,
                        Limit {
                            kind: LimitKind::Arbitrary
                        }
                    )
                    || !matches!(self.tails.get(&k),Some(Payload::Triples(v)) if v.len()==1)
                {
                    return Err(Error::InvalidNode(i, "unpaired blend limits or open spine"));
                }
                if let (Some((_, curve, _)), Some(Payload::Triples(points))) =
                    (geometry::curve(path), self.tails.get(&k))
                {
                    if curve.distance_to(points[0].into()) > res {
                        return Err(Error::InvalidNode(k, "limit off blend spine"));
                    }
                }
            }
        }
        Ok(())
    }
}

impl Part {
    /// A full circle rolling between a perpendicular plane and a coaxial
    /// cylinder has an exact torus as its support. Require both complete
    /// contact rings so no inferred angular limit can change the face.
    pub(crate) fn rolling_torus(
        &self,
        i: Index,
        res: f64,
    ) -> Result<(u32, openkernel_geom::Surface, crate::Sense)> {
        let unsupported = Error::Unsupported("blend outside full circular plane-cylinder case");
        let Blend {
            id,
            owner,
            first,
            second,
            spine,
            a,
            b,
            sense,
            start: 0,
            end: 0,
            dependent: 0,
            ..
        } = self.node(i)?
        else {
            return Err(unsupported);
        };
        let Circle {
            center,
            normal,
            x_axis,
            radius: major,
            sense: travel,
            ..
        } = self.node(spine)?
        else {
            return Err(unsupported);
        };
        let centre = Vec3::from(center);
        let z = Vec3::from(normal);
        let minor = a.abs();
        if minor != b.abs() || major <= minor || owner == 1 {
            return Err(unsupported);
        }
        // Each displacement from the spine is expressed as (radial,
        // axial). Offsetting toward the spine reverses that vector.
        let contact = |support, d: f64| -> Result<(f64, f64)> {
            match self.node(support)? {
                Plane {
                    normal,
                    sense,
                    origin,
                    ..
                } => {
                    let n = Vec3::from(normal);
                    if n.cross(z).norm() > tol::UNIT {
                        return Err(unsupported.clone());
                    }
                    let h = -d * sense.sign() * n.dot(z);
                    if ((Vec3::from(origin) - centre).dot(z) - h).abs() > res {
                        return Err(unsupported.clone());
                    }
                    Ok((0., h))
                }
                Cylinder {
                    origin,
                    axis,
                    radius,
                    sense,
                    ..
                } => {
                    let r = -d * sense.sign();
                    if Vec3::from(axis).cross(z).norm() > tol::UNIT
                        || (Vec3::from(origin) - centre).cross(z).norm() > res
                        || (major + r - radius).abs() > res
                    {
                        return Err(unsupported.clone());
                    }
                    Ok((r, 0.))
                }
                _ => Err(unsupported.clone()),
            }
        };
        let p = contact(first, a)?;
        let q = contact(second, b)?;
        // The sign of the quarter-turn from the first radius to the
        // second tells whether increasing v increases the torus angle.
        // A negative spine interchanges the two ends of v (XT p. 63).
        let turn = (p.0 * q.1 - p.1 * q.0) * travel.sign();
        if turn == 0. {
            return Err(unsupported);
        }
        let Face {
            mut loops,
            sense: face,
            next_on_surface: 0,
            ..
        } = self.node(owner)?
        else {
            return Err(unsupported);
        };
        let mut seen = [false; 2];
        while loops != 0 {
            let Loop { fin, next, .. } = self.node(loops)? else {
                return Err(unsupported);
            };
            let Fin {
                edge,
                sense: usage,
                vertex: 0,
                next: again,
                ..
            } = self.node(fin)?
            else {
                return Err(unsupported);
            };
            let Edge {
                curve,
                tolerance: None,
                ..
            } = self.node(edge)?
            else {
                return Err(unsupported);
            };
            let Circle {
                normal,
                center,
                radius,
                sense: direction,
                ..
            } = self.node(curve)?
            else {
                return Err(unsupported);
            };
            let n = Vec3::from(normal);
            if again != fin || n.cross(z).norm() > tol::UNIT {
                return Err(unsupported);
            }
            let forward = (usage * direction).sign() * n.dot(z) > 0.;
            let side = usize::from(forward != (face * sense * travel).is_positive());
            let (r, h) = [p, q][side];
            if seen[side]
                || (major + r - radius).abs() > res
                || (centre + z * h).distance(center.into()) > res
            {
                return Err(Error::InvalidNode(i, "blend contact circle or direction"));
            }
            seen[side] = true;
            loops = next;
        }
        if seen != [true, true] {
            return Err(unsupported);
        }
        let torus = openkernel_geom::Torus::new(centre, z, major, minor, x_axis.into())
            .map_err(|_| Error::InvalidNode(i, "invalid toroidal blend"))?;
        Ok((
            id,
            torus.into(),
            if turn < 0. { sense.flipped() } else { sense },
        ))
    }
}
