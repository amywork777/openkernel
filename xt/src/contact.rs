//! An XT blend boundary (pp. 64–65) identifies one contact by index.
//! Recover its curve directly, without inventing the construction surface.
use crate::{attribute::Payload, Error, Index, LimitKind, Node, Node::*, Part, Result, Seen};
use openkernel_math::{tol, Vec3};

impl Part {
    // The public contact construction is usable even when the normal of
    // the implicit surface is unknown. Chart order orients the curve.
    pub(crate) fn contact_or_curve(&self, i: Index) -> Result<Node> {
        let node = self.node(i)?;
        let Intersection {
            id,
            attributes,
            owner,
            next,
            previous,
            dependent,
            sense,
            first,
            second,
            chart,
            ..
        } = node
        else {
            return Ok(node);
        };
        let (blend, side, support) = match (self.node(first)?, self.node(second)?) {
            (BlendBoundary { blend, side, .. }, _) => (blend, side, second),
            (_, BlendBoundary { blend, side, .. }) => (blend, side, first),
            _ => return Ok(node),
        };
        let Blend {
            first,
            second,
            spine,
            a,
            b,
            ..
        } = self.node(blend)?
        else {
            return Err(Error::InvalidNode(blend, "contact needs a blend"));
        };
        let d = match side {
            1 if first == support => a,
            0 if second == support => b,
            _ => return Err(Error::InvalidNode(i, "wrong contact support")),
        };
        let Body {
            resolution: res, ..
        } = self.node(1)?
        else {
            return Err(Error::InvalidNode(i, "contact body"));
        };
        let Some(Payload::Triples(points)) = self.tails.get(&chart) else {
            return Err(Error::InvalidNode(chart, "missing contact chart"));
        };
        let bad = Error::InvalidNode(chart, "invalid contact traversal");
        let unsupported = Error::Unsupported("unresolved blend contact");
        let Some(&head) = points.first() else {
            return Err(bad);
        };
        let p = Vec3::from(head);
        let support = self.node(support)?;
        match self.node(spine)? {
            Circle {
                center,
                normal,
                radius,
                x_axis,
                ..
            } => {
                let z = Vec3::from(normal);
                let c = Vec3::from(center);
                let (centre, radius) = match support {
                    Plane { normal, sense, .. } if z.cross(normal.into()).norm() <= tol::UNIT => {
                        (c - Vec3::from(normal) * (sense.sign() * d), radius)
                    }
                    Cylinder {
                        origin,
                        axis,
                        sense,
                        ..
                    } if z.cross(axis.into()).norm() <= tol::UNIT
                        && (Vec3::from(origin) - c).cross(z).norm() <= res =>
                    {
                        (c, radius - sense.sign() * d)
                    }
                    _ => return Err(unsupported),
                };
                if radius <= res
                    || points.len() < 4
                    || p.distance(Vec3::from(*points.last().unwrap())) > res
                {
                    return Err(bad);
                }
                let mut turn = 0.;
                let mut prev = p - centre;
                for (j, &v) in points.iter().enumerate() {
                    let radial = Vec3::from(v) - centre;
                    if (radial.norm() - radius).abs() > res || radial.dot(z).abs() > res {
                        return Err(bad);
                    }
                    if j != 0 {
                        let step = prev.cross(radial).dot(z).atan2(prev.dot(radial));
                        if !step.is_finite()
                            || step == 0.
                            || step.abs() >= std::f64::consts::PI
                            || step * turn < 0.
                        {
                            return Err(bad);
                        }
                        turn += step;
                    }
                    prev = radial;
                }
                if (turn.abs() - std::f64::consts::TAU).abs()
                    > 2. * res / radius + points.len() as f64 * 1e-14
                {
                    return Err(bad);
                }
                Ok(Circle {
                    id,
                    attributes,
                    owner,
                    next,
                    previous,
                    dependent,
                    sense,
                    center: centre.into(),
                    normal: (z * turn.signum()).into(),
                    x_axis,
                    radius,
                })
            }
            Line {
                origin, direction, ..
            } => {
                let Plane {
                    normal,
                    sense: orientation,
                    ..
                } = support
                else {
                    return Err(unsupported);
                };
                let base = Vec3::from(origin) - Vec3::from(normal) * (orientation.sign() * d);
                let z = Vec3::from(direction);
                let last = Vec3::from(*points.last().unwrap());
                let axis = z * (last - p).dot(z).signum();
                let mut previous_t = f64::NEG_INFINITY;
                for &v in points {
                    let delta = Vec3::from(v) - base;
                    let t = delta.dot(axis);
                    if !t.is_finite() || t <= previous_t || delta.cross(axis).norm() > res {
                        return Err(bad);
                    }
                    previous_t = t;
                }
                Ok(Line {
                    id,
                    attributes,
                    owner,
                    next,
                    previous,
                    dependent,
                    sense,
                    origin: p.into(),
                    direction: axis.into(),
                })
            }
            _ => Err(unsupported),
        }
    }

    pub(crate) fn check_contact_limits(
        &self,
        i: Index,
        curve: Node,
        linked: &mut Seen,
        res: f64,
    ) -> Result<()> {
        let Intersection {
            chart, start, end, ..
        } = self.node(i)?
        else {
            unreachable!()
        };
        let Some(Payload::Triples(points)) = self.tails.get(&chart) else {
            return Err(Error::InvalidNode(i, "contact positions"));
        };
        let closed = matches!(curve, Circle { .. });
        let expected = if closed {
            LimitKind::Help
        } else {
            LimitKind::Arbitrary
        };
        for (k, point) in [(start, points[0]), (end, points[points.len() - 1])] {
            if !matches!(self.node(k)?,Limit{kind} if kind==expected)
                || !matches!(self.tails.get(&k),Some(Payload::Triples(v)) if v.len()==1 && Vec3::from(point).distance(v[0].into())<=res)
                || !linked.insert(k)
            {
                return Err(Error::InvalidNode(k, "invalid contact chart limit"));
            }
            if closed && start == end {
                break;
            }
        }
        Ok(())
    }

    // Called only after owner rings have been validated. Ordinary analytic
    // reduction changes UV, so keep it restricted to boundary dependants.
    pub(crate) fn only_boundaries(&self, start: Index) -> Result<bool> {
        let mut k = start;
        while k != 0 {
            let GeometricOwner { owner, next, .. } = self.node(k)? else {
                return Ok(false);
            };
            if !matches!(self.node(owner)?, BlendBoundary { .. }) {
                return Ok(false);
            }
            k = next;
            if k == start {
                break;
            }
        }
        Ok(true)
    }
}
