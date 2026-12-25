//! Surface intersection charts and limits, public XT reference pp. 44–48.
use crate::{
    attribute::Payload, geometry, Error, Index, LimitKind, Node::*, Part, Result, Seen, Sense,
    Vector,
};
use openkernel_geom::Surface;
use openkernel_math::Vec3;

impl Part {
    pub(crate) fn support(&self, i: Index) -> Result<(Surface, Sense)> {
        let pair = match self.node(i)? {
            Offset { .. } => self.parallel(i)?,
            Sweep { .. } | Spin { .. } => {
                let (_, surface, sense) = self.swept(i)?;
                (surface, sense)
            }
            BSurface {
                nurbs, data, sense, ..
            } => (Surface::Nurbs(self.nurbs_surface(nurbs, data)?), sense),
            node => geometry::surface(node)
                .map(|(_, s, sense)| (s, sense))
                .ok_or(Error::InvalidNode(i, "intersection support"))?,
        };
        pair.0
            .validate()
            .map_err(|_| Error::InvalidNode(i, "invalid support"))?;
        Ok(pair)
    }
    fn positions(&self, i: Index) -> Result<&[Vector]> {
        match self.tails.get(&i) {
            Some(Payload::Triples(v)) => Ok(v),
            _ => Err(Error::InvalidNode(i, "missing chart or limit positions")),
        }
    }
    pub(crate) fn check_intersection(&self, i: Index, res: f64, linked: &mut Seen) -> Result<()> {
        let Intersection {
            first,
            second,
            chart,
            start,
            end,
            ..
        } = self.node(i)?
        else {
            unreachable!()
        };
        let Chart {
            count,
            scale,
            chord,
            angle,
            error_u: None,
            error_v: None,
            ..
        } = self.node(chart)?
        else {
            return Err(Error::InvalidNode(chart, "intersection chart"));
        };
        let points = self.positions(chart)?;
        if !linked.insert(chart)
            || first == second
            || count < 2
            || points.len() != count as usize
            || scale <= 0.
            || [chord, angle].into_iter().flatten().any(|v| v < 0.)
        {
            return Err(Error::InvalidNode(chart, "invalid chart data"));
        }
        let resolved = self.contact_or_curve(i)?;
        if !matches!(resolved, Intersection { .. }) {
            return self.check_contact_limits(i, resolved, linked, res);
        }
        let (a, sa) = self.support(first)?;
        let (b, sb) = self.support(second)?;
        let on_both =
            |&p: &Vector| a.distance_to(p.into()) <= res && b.distance_to(p.into()) <= res;
        if !points.iter().all(on_both) {
            return Err(Error::InvalidNode(chart, "chart off support"));
        }
        let tangent = |p: Vec3| -> Option<Vec3> {
            let v = a.normal_near(p)?.cross(b.normal_near(p)?);
            if v.norm() <= openkernel_math::tol::ANGULAR {
                return None;
            }
            Some(if sa == sb { v } else { -v })
        };
        // Both end tangents of a chord must project forward. A branch
        // singularity belongs to a limit, outside the transmitted chart.
        let mut before: Option<(Vec3, Vec3)> = None;
        for &v in points {
            let p = Vec3::from(v);
            let direction =
                tangent(p).ok_or(Error::InvalidNode(chart, "singularity inside chart"))?;
            if let Some((q, last)) = before {
                let step = p - q;
                if !(step.dot(last) > 0. && step.dot(direction) > 0.) {
                    return Err(Error::InvalidNode(chart, "inconsistent branch direction"));
                }
            }
            before = Some((p, direction))
        }
        let mut closed = 0;
        for (k, endpoint) in [(start, points[0]), (end, points[points.len() - 1])] {
            let Limit { kind } = self.node(k)? else {
                return Err(Error::InvalidNode(k, "missing limit"));
            };
            let v = self.positions(k)?;
            let n = match kind {
                LimitKind::Terminator => 2,
                LimitKind::Help => {
                    closed += 1;
                    1
                }
                LimitKind::Arbitrary => 1,
            };
            if !(linked.insert(k) || closed == 2 && start == end)
                || v.len() != n
                || Vec3::from(v[n - 1]).distance(endpoint.into()) > res
                || !v.iter().all(on_both)
                || (kind == LimitKind::Terminator && tangent(v[0].into()).is_some())
            {
                return Err(Error::InvalidNode(k, "invalid intersection limit"));
            }
        }
        if closed != 0
            && (closed != 2
                || count < 4
                || Vec3::from(points[0]).distance(points[points.len() - 1].into()) > res)
        {
            return Err(Error::InvalidNode(chart, "inconsistent closed chart"));
        }
        Ok(())
    }
}

use openkernel_geom::IntersectionCurve;
impl Part {
    pub(crate) fn intersection(&self, i: Index) -> Result<IntersectionCurve> {
        let Intersection {
            first,
            second,
            chart,
            start,
            end,
            ..
        } = self.node(i)?
        else {
            unreachable!()
        };
        let Chart { base, scale, .. } = self.node(chart)? else {
            return Err(Error::InvalidNode(chart, "expected chart"));
        };
        let (mut a, sa) = self.support(first)?;
        let (mut b, sb) = self.support(second)?;
        // XT uses sensed normals, the core uses natural normals. Swapping
        // operands negates their cross product without reparameterising.
        if sa != sb {
            std::mem::swap(&mut a, &mut b)
        }
        let closed = matches!(
            self.node(start)?,
            Limit {
                kind: LimitKind::Help
            }
        );
        let positions = self.positions(chart)?;
        let points = positions.iter().copied().map(Vec3::from).collect();
        // A terminator is a singular point beside the chart, which stops
        // short of it on the branch that is meant (XT pp. 47-48).
        let mut singular = [None; 2];
        for (end, k) in singular.iter_mut().zip([start, end]) {
            if let Limit {
                kind: LimitKind::Terminator,
            } = self.node(k)?
            {
                *end = Some(Vec3::from(self.positions(k)?[0]));
            }
        }
        let curve = if singular == [None; 2] {
            IntersectionCurve::with_base(a, b, points, closed, base, scale)
                .map_err(|_| Error::InvalidNode(chart, "invalid intersection branch"))?
        } else {
            IntersectionCurve::with_touching_ends(a, b, points, singular, base, scale)
                .map_err(|_| Error::Unsupported("singular limits require rewrite_text"))?
        };
        let kept = curve
            .chart()
            .iter()
            .skip(usize::from(singular[0].is_some()));
        if (kept.zip(positions))
            .any(|(p, &v)| p.point != v.into() || !p.t.is_finite() || !p.scale.is_finite())
        {
            return Err(Error::InvalidNode(
                chart,
                "invalid chart order or parameter range",
            ));
        }
        Ok(curve)
    }
}

use crate::{links::Chains, spline::Builder};
use std::collections::BTreeMap;
#[derive(Default)]
pub(crate) struct Dependencies {
    rings: Chains,
    links: Vec<(Index, Index, Index)>,
    pub tails: BTreeMap<Index, Payload>,
}
impl Dependencies {
    pub fn add(&mut self, nets: &mut Builder, owner: Index, shared: Index) -> Result<()> {
        let link = nets.index()?;
        self.rings.push(shared, link);
        self.links.push((link, owner, shared));
        Ok(())
    }
    pub fn finish(&mut self, nodes: &mut crate::nodes::Nodes) {
        self.rings.close_rings();
        for (i, owner, shared) in self.links.drain(..) {
            let (previous, next) = self.rings.pair(i);
            nodes.insert(
                i,
                GeometricOwner {
                    owner,
                    shared,
                    previous,
                    next,
                },
            );
        }
    }
    pub fn first(&self, i: Index) -> Index {
        self.rings.first(i)
    }
    pub fn chart(&mut self, nets: &mut Builder, curve: &IntersectionCurve) -> Result<[Index; 3]> {
        let chart = nets.index()?;
        let start = nets.index()?;
        let end = nets.index()?;
        // The chart holds no singular point. One at an end goes in the
        // limit there, before the end of the chart that shows the branch.
        let touching = curve.ends_where_surfaces_touch();
        let whole = curve.chart();
        let pts = &whole[usize::from(touching[0])..whole.len() - usize::from(touching[1])];
        if pts.len() < 2 {
            return Err(Error::Unsupported("short chart between singular points"));
        }
        let count = u32::try_from(pts.len()).map_err(|_| Error::Unsupported("chart too long"))?;
        self.tails.insert(
            chart,
            Payload::Triples(pts.iter().map(|p| p.point.into()).collect()),
        );
        nets.nodes.insert(
            chart,
            Chart {
                base: pts[0].t,
                scale: pts[0].scale,
                count,
                chord: None,
                angle: None,
                error_u: None,
                error_v: None,
            },
        );
        let kind = if curve.is_closed() {
            LimitKind::Help
        } else {
            LimitKind::Arbitrary
        };
        for (i, p, singular) in [
            (start, pts[0], touching[0].then(|| whole[0])),
            (
                end,
                pts[pts.len() - 1],
                touching[1].then(|| whole[whole.len() - 1]),
            ),
        ] {
            let kind = singular.map_or(kind, |_| LimitKind::Terminator);
            nets.nodes.insert(i, Limit { kind });
            let positions = singular.into_iter().chain([p]);
            self.tails.insert(
                i,
                Payload::Triples(positions.map(|p| p.point.into()).collect()),
            );
        }
        Ok([chart, start, end])
    }
}
