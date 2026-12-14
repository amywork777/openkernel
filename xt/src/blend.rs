//! Regular rolling-ball records, public XT reference pp. 62–65, 80.
use crate::geometry;
use crate::{attribute::Payload, Error, Index, LimitKind, Node::*, Part, Result, Seen};
use openkernel_math::{tol, Vec3};

impl Part {
    /// Express the contact displacement from a circular spine in a
    /// meridian of the roll. Rotational symmetry makes it independent
    /// of the position on the spine. Use the signed offset to distinguish
    /// the intended side of the basis surface.
    pub(crate) fn circular_contact(
        &self,
        spine: Index,
        support: Index,
        distance: f64,
        res: f64,
    ) -> Result<(f64, f64)> {
        let unsupported = Error::Unsupported("blend needs coaxial contact rings");
        let Circle {
            center,
            normal,
            x_axis,
            radius,
            ..
        } = self.node(spine)?
        else {
            return Err(unsupported);
        };
        let c = Vec3::from(center);
        let z = Vec3::from(normal);
        let x = Vec3::from(x_axis);
        let on_axis = |point| (Vec3::from(point) - c).cross(z).norm() <= res;
        let parallel = |axis| z.cross(Vec3::from(axis)).norm() <= tol::UNIT;
        let symmetric = match self.node(support)? {
            Plane { normal, .. } => parallel(normal),
            Sphere { center, .. } => on_axis(center),
            Torus {
                center,
                axis,
                major_radius,
                minor_radius,
                ..
            } => major_radius > minor_radius && on_axis(center) && parallel(axis),
            Cylinder { origin, axis, .. } | Cone { origin, axis, .. } => {
                on_axis(origin) && parallel(axis)
            }
            _ => false,
        };
        if !symmetric {
            return Err(unsupported);
        }
        let (surface, sense) = self.support(support)?;
        let centre = c + x * radius;
        let n = match &surface {
            // The cone inverse is exact on its surface. The ball
            // centre is off it, so take the normal of the generator
            // on the positive sheet in this meridian directly.
            openkernel_geom::Surface::Cone(cone) => {
                -(x * cone.cos_half_angle + cone.axis * cone.sin_half_angle)
            }
            _ => {
                let (u, v) = surface.parameters_of(centre);
                surface.normal(u, v).ok_or(unsupported)?
            }
        };
        let delta = n * (-distance * sense.sign());
        let (r, h) = (delta.dot(x), delta.dot(z));
        let point = centre + x * r + z * h;
        let (u, v) = surface.parameters_of(point);
        let gap = point.distance(surface.point(u, v));
        if radius + r <= res || !gap.is_finite() || gap > res {
            return Err(Error::InvalidNode(support, "invalid rolling contact"));
        }
        Ok((r, h))
    }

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
    pub(crate) fn rolling_surface(
        &self,
        i: Index,
        res: f64,
    ) -> Result<(u32, openkernel_geom::Surface, crate::Sense)> {
        let unsupported = Error::Unsupported("unsupported rolling-ball patch");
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
            dependent,
            ..
        } = self.node(i)?
        else {
            return Err(unsupported);
        };
        let minor = a.abs();
        if minor != b.abs() || owner == 1 || !self.only_boundaries(dependent)? {
            return Err(unsupported);
        }
        let Face {
            loops,
            sense: face,
            next_on_surface: 0,
            ..
        } = self.node(owner)?
        else {
            return Err(unsupported);
        };
        if let Line {
            origin,
            direction,
            sense: travel,
            ..
        } = self.node(spine)?
        {
            let contact = |support, d: f64| {
                let Plane { normal, sense, .. } = self.node(support)? else {
                    return Err(unsupported.clone());
                };
                Ok(Vec3::from(normal) * (-d.signum() * sense.sign()))
            };
            let p = contact(first, a)?;
            let q = contact(second, b)?;
            let z = Vec3::from(direction);
            let turn = p.cross(q).dot(z) * travel.sign();
            if turn.abs() <= tol::ANGULAR {
                return Err(unsupported);
            }
            // XT u follows the axis, v runs between the contacts. The
            // cylinder's natural parameters are in the opposite order.
            let roll = StraightRoll {
                centre: origin.into(),
                axis: z,
                radius: minor,
                contacts: [p, q],
                first_forward: (face * sense * travel).is_positive(),
            };
            roll.check(self, loops, res)?;
            let x = (p + q).normalized().ok_or(unsupported)?;
            let cylinder = openkernel_geom::Cylinder::new(roll.centre, z, minor, x)
                .map_err(|_| Error::InvalidNode(i, "invalid cylindrical blend"))?;
            return Ok((
                id,
                cylinder.into(),
                if turn > 0. { sense.flipped() } else { sense },
            ));
        }
        // A full circular spine between two rotationally symmetric
        // supports sweeps a torus. Require both contact rings.
        let mut loops = loops;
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
        if major <= minor {
            return Err(unsupported);
        }
        // Each displacement from the spine is expressed as (radial,
        // axial). Offsetting toward the spine reverses that vector.
        let p = self.circular_contact(spine, first, a, res)?;
        let q = self.circular_contact(spine, second, b, res)?;
        // The minor arc from the first contact to the second fixes
        // the direction of increasing torus angle. A negative spine
        // interchanges the ends of v (XT p. 63).
        let turn = (p.0 * q.1 - p.1 * q.0) * travel.sign();
        if turn.abs() <= minor * minor * tol::ANGULAR {
            return Err(unsupported);
        }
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
            } = self.contact_or_curve(curve)?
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

struct StraightRoll {
    centre: Vec3,
    axis: Vec3,
    radius: f64,
    contacts: [Vec3; 2],
    first_forward: bool,
}

impl StraightRoll {
    // Require a closed strip with two directed contact lines and two
    // minor circular arcs. A full cylinder also contains the complementary
    // patch, so checking only distances to the support is insufficient.
    fn check(&self, part: &Part, loops: Index, res: f64) -> Result<()> {
        let unsupported = Error::Unsupported("straight blend needs two lines and two end arcs");
        let Loop { fin, next: 0, .. } = part.node(loops)? else {
            return Err(unsupported);
        };
        let position = |v| {
            let Vertex { point, .. } = part.node(v)? else {
                return Err(unsupported.clone());
            };
            let Point { position, .. } = part.node(point)? else {
                return Err(unsupported.clone());
            };
            Ok(Vec3::from(position))
        };
        let z = self.axis;
        let mut current = fin;
        let mut seen = [false; 2];
        let mut lines = 0u8;
        for step in 0..4 {
            let Fin {
                edge, next, sense, ..
            } = part.node(current)?
            else {
                return Err(unsupported);
            };
            let Edge {
                curve,
                tolerance: None,
                ..
            } = part.node(edge)?
            else {
                return Err(unsupported);
            };
            let mut ends = part.endpoints(edge)?;
            if !sense.is_positive() {
                ends.swap(0, 1);
            }
            let [a, b] = [position(ends[0])?, position(ends[1])?];
            match part.contact_or_curve(curve)? {
                Line {
                    direction,
                    sense: travel,
                    ..
                } => {
                    let d = Vec3::from(direction) * (sense * travel).sign();
                    let side = usize::from((d.dot(z) > 0.) != self.first_forward);
                    let base = self.centre + self.contacts[side] * self.radius;
                    if seen[side]
                        || d.cross(z).norm() > tol::UNIT
                        || (b - a).dot(d) <= res
                        || [a, b].iter().any(|&p| (p - base).cross(z).norm() > res)
                    {
                        return Err(Error::InvalidNode(edge, "blend contact line or direction"));
                    }
                    seen[side] = true;
                    lines |= 1 << step;
                }
                Circle {
                    center,
                    normal,
                    radius,
                    sense: travel,
                    ..
                } => {
                    let c = Vec3::from(center);
                    let n = Vec3::from(normal) * (sense * travel).sign();
                    if n.cross(z).norm() > tol::UNIT
                        || (c - self.centre).cross(z).norm() > res
                        || (radius - self.radius).abs() > res
                        || (a - c).cross(b - c).dot(n) <= 0.
                        || [a, b].iter().any(|&p| (p - c).dot(n).abs() > res)
                    {
                        return Err(Error::InvalidNode(edge, "blend end arc or direction"));
                    }
                }
                _ => return Err(unsupported),
            }
            current = next;
        }
        if current != fin || !matches!(lines, 0b0101 | 0b1010) {
            return Err(unsupported);
        }
        Ok(())
    }
}
