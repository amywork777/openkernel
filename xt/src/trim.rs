//! Trimmed curve and geometric owner relations, printed pp. 48–50,
//! 80–81, 91 and 99. These checks run before core handle allocation.
use crate::{geometry, Error, Index, Node::*, Part, Result, Seen, Sense, Vector};
use openkernel_geom::Curve;
use openkernel_math::Vec3;

impl Part {
    /// Every referencing curve must occur exactly once in its basis's
    /// doubly linked ring, including when several trims share a basis.
    pub(crate) fn owners(
        &self,
        basis: Index,
        first: Index,
        linked: &mut Seen,
        refs: &mut Seen,
    ) -> Result<()> {
        let mut i = first;
        loop {
            let GeometricOwner {
                owner,
                next,
                previous,
                shared,
            } = self.node(i)?
            else {
                return Err(Error::InvalidNode(i, "missing geometric owner"));
            };
            if shared != basis
                || !linked.insert(i)
                || !refs.insert(owner)
                || !matches!(self.node(owner)?,Trim{basis:b,..} if b==basis)
                || !matches!(self.node(previous)?,GeometricOwner{next:n,..} if n==i)
                || !matches!(self.node(next)?,GeometricOwner{previous:p,..} if p==i)
            {
                return Err(Error::InvalidNode(i, "geometric owner ring"));
            }
            if next == first {
                return Ok(());
            }
            i = next;
        }
    }

    pub(crate) fn check_trim(&self, i: Index, res: f64) -> Result<()> {
        let Trim {
            basis,
            start,
            end,
            t0,
            t1,
            sense: Sense::Positive,
            ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "trim sense"));
        };
        let (curve, sense) = match self.node(basis)? {
            BCurve { nurbs, sense, .. } => (Curve::Nurbs(self.nurbs_curve(nurbs)?), sense),
            node => {
                let (_, c, s) = geometry::curve(node).ok_or(Error::InvalidNode(i, "trim basis"))?;
                (c, s)
            }
        };
        let range = curve.range();
        let inside = |t| range.interval.low <= t && t <= range.interval.high;
        let p = Vec3::from(start);
        let q = Vec3::from(end);
        let span = (t1 - t0).abs();
        let closed = matches!(&curve,Curve::Nurbs(n) if n.is_closed());
        let valid = if let Some(period) = range.period() {
            span <= period && (span != period || p.distance(q) <= res)
        } else {
            inside(t1) && (closed || p.distance(q) > res)
        };
        if !(inside(t0)
            && valid
            && span > 0.
            && span.is_finite()
            && (t1 > t0) == sense.is_positive()
            && curve.point(t0).distance(p) <= res
            && curve.point(t1).distance(q) <= res)
        {
            return Err(Error::InvalidNode(i, "trim domain, direction or endpoint"));
        }
        Ok(())
    }
    pub(crate) fn trim_endpoint(&self, i: Index, position: Vector, res: f64) -> Result<()> {
        let Vertex {
            tolerance, point, ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "trim vertex"));
        };
        let Point { position: p, .. } = self.node(point)? else {
            return Err(Error::InvalidNode(point, "trim point"));
        };
        if Vec3::from(p).distance(position.into()) > tolerance.unwrap_or(0.5 * res) {
            return Err(Error::InvalidNode(i, "trim outside vertex tolerance"));
        }
        Ok(())
    }
}
