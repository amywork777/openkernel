//! Surface intersection charts and limits, public XT reference pp. 44–48.
use crate::{
    attribute::Payload, geometry, Error, Index, LimitKind, Node::*, Part, Result, Seen, Sense,
    Vector,
};
use openkernel_geom::Surface;
use openkernel_math::Vec3;

impl Part {
    fn support(&self, i: Index) -> Result<(Surface, Sense)> {
        let pair = match self.node(i)? {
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
        let (a, _) = self.support(first)?;
        let (b, _) = self.support(second)?;
        let on_both =
            |&p: &Vector| a.distance_to(p.into()) <= res && b.distance_to(p.into()) <= res;
        if !points.iter().all(on_both) {
            return Err(Error::InvalidNode(chart, "chart off support"));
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
