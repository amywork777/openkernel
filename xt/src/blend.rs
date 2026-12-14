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
