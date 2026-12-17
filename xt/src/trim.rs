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
        refs: &mut std::collections::HashSet<(Index, Index)>,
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
                || !refs.insert((owner, basis))
                || !(matches!(self.node(owner)?,Intersection{first,second,..} if first==basis || second==basis)
                    || matches!(self.node(owner)?,Blend{first,second,spine,..} if [first,second,spine].contains(&basis))
                    || matches!(self.node(owner)?,BlendBoundary{blend,..} if blend==basis)
                    || matches!(self.node(owner)?,Trim{basis:b,..}|SurfaceCurve{surface:b,..}|Offset{basis:b,..}|Sweep{profile:b,..}|Spin{profile:b,..} if b==basis))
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
            SurfaceCurve {
                uv, surface, sense, ..
            } => (Curve::Sp(self.sp_curve(surface, uv)?), sense),
            Intersection { sense, .. } => (Curve::Intersection(self.intersection(basis)?), sense),
            BCurve { nurbs, sense, .. } => (Curve::Nurbs(self.nurbs_curve(nurbs)?), sense),
            node => {
                let (_, c, s) = geometry::curve(node).ok_or(Error::InvalidNode(i, "trim basis"))?;
                (c, s)
            }
        };
        let range = curve.range();
        let point = |t: f64| {
            // XT permits the second parameter to cross a periodic
            // seam. Wrap the SP-curve before looking up its UV point.
            let t = match range.period() {
                Some(period) if t < range.interval.low || t > range.interval.high => {
                    range.interval.low + (t - range.interval.low).rem_euclid(period)
                }
                _ => t,
            };
            match &curve {
                Curve::Sp(sp) => crate::trace::on_surface(sp.surface(), sp.uv_curve().point(t)),
                _ => Ok(curve.point(t)),
            }
        };
        let inside = |t| range.interval.low <= t && t <= range.interval.high;
        let p = Vec3::from(start);
        let q = Vec3::from(end);
        let span = (t1 - t0).abs();
        let closed = match &curve {
            Curve::Nurbs(n) => n.is_closed(),
            Curve::Sp(c) => c.is_closed(),
            _ => false,
        };
        let valid = if let Some(period) = range.period() {
            // Subtracting two shifted parameters can round a full turn one
            // ulp above its period. This is arithmetic slack, independent
            // of the geometric resolution; larger extra turns stay invalid.
            let roundoff = 4. * f64::EPSILON * t0.abs().max(t1.abs()).max(period);
            span <= period + roundoff && (span < period - roundoff || p.distance(q) <= res)
        } else {
            inside(t1) && (closed || p.distance(q) > res)
        };
        if !(inside(t0)
            && valid
            && span > 0.
            && span.is_finite()
            && (t1 > t0) == sense.is_positive()
            && point(t0)?.distance(p) <= res
            && point(t1)?.distance(q) <= res)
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

    /// True if the basis must run backwards to follow this fin.
    pub(crate) fn check_fin_curve(&self, i: Index, res: f64) -> Result<bool> {
        let Fin {
            edge,
            curve,
            parent_loop,
            vertex,
            sense,
            ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "fin curve"));
        };
        if !matches!(
            self.node(edge)?,
            Edge {
                tolerance: Some(_),
                ..
            }
        ) || parent_loop == 0
        {
            return Err(Error::InvalidNode(i, "unexpected fin curve"));
        }
        let Trim {
            basis,
            owner,
            start,
            end,
            ..
        } = self.node(curve)?
        else {
            return Err(Error::InvalidNode(curve, "expected fin trim"));
        };
        let Loop { face, .. } = self.node(parent_loop)? else {
            return Err(Error::InvalidNode(i, "missing loop"));
        };
        let Face { surface, .. } = self.node(face)? else {
            return Err(Error::InvalidNode(face, "missing face"));
        };
        if owner != i || !matches!(self.node(basis)?,SurfaceCurve{surface:s,..} if s==surface) {
            return Err(Error::InvalidNode(i, "trim owner or support mismatch"));
        }
        if vertex == 0 {
            if Vec3::from(start).distance(end.into()) > res {
                return Err(Error::InvalidNode(i, "open ring trim"));
            }
        } else {
            // The next fin around a general edge can have the same
            // sense. Only the first pair determines both endpoints.
            let from = self.endpoints(edge)?[usize::from(!sense.is_positive())];
            // XT constrains the endpoints but does not require an
            // ordering relative to the fin. Prefer the written order
            // for a closed curve or if both assignments are possible.
            if self.trim_endpoint(from, start, res).is_err()
                || self.trim_endpoint(vertex, end, res).is_err()
            {
                self.trim_endpoint(from, end, res)?;
                self.trim_endpoint(vertex, start, res)?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Part {
    // Public reference pp. 65–67 and 73–76. Limit the dependency graph
    // to basic profiles and single offsets, without flattening the result.
    pub(crate) fn check_dependent(&self, i: Index, res: f64) -> Result<()> {
        let bad = Error::InvalidNode(i, "dependent surface parameters");
        let unit = |v: Vector| Vec3::from(v).is_unit(openkernel_math::tol::UNIT);
        match self.node(i)? {
            Offset {
                basis,
                sense,
                distance,
                ..
            } => {
                let base = match self.node(basis)? {
                    BSurface { sense, .. } | Sweep { sense, .. } | Spin { sense, .. } => sense,
                    n => {
                        geometry::surface(n)
                            .ok_or(Error::InvalidNode(i, "offset basis"))?
                            .2
                    }
                };
                if distance.abs() <= res || sense != base {
                    return Err(bad);
                }
            }
            Sweep {
                profile, direction, ..
            } => {
                if !unit(direction)
                    || !matches!(
                        self.node(profile)?,
                        Line { .. } | Circle { .. } | Ellipse { .. } | BCurve { .. }
                    )
                {
                    return Err(bad);
                }
            }
            Spin {
                profile,
                base,
                axis,
                start,
                end,
                start_param,
                end_param,
                x_axis,
                ..
            } => {
                if !unit(axis)
                    || x_axis.is_some_and(|x| {
                        !unit(x)
                            || Vec3::from(axis).dot(x.into()).abs() > openkernel_math::tol::UNIT
                    })
                    || matches!((start_param,end_param),(Some(a),Some(b)) if a>=b)
                {
                    return Err(bad);
                }
                let c = match self.node(profile)? {
                    BCurve { nurbs, .. } => Curve::Nurbs(self.nurbs_curve(nurbs)?),
                    n => {
                        geometry::curve(n)
                            .ok_or(Error::InvalidNode(i, "spin profile"))?
                            .1
                    }
                };
                // A profile line and the axis define a common plane
                // unless they are skew. Only then is the X axis absent.
                if let Curve::Line(line) = &c {
                    let z = Vec3::from(axis);
                    let v = line.point - Vec3::from(base);
                    let normal = z.cross(line.direction);
                    let coplanar = normal.normalized().map_or(true, |n| v.dot(n).abs() <= res);
                    if coplanar != x_axis.is_some() {
                        return Err(bad);
                    }
                    if let Some(x) = x_axis {
                        let plane_normal = z.cross(Vec3::from(x));
                        if plane_normal.dot(line.direction).abs() > openkernel_math::tol::UNIT
                            || plane_normal.dot(v).abs() > res
                        {
                            return Err(bad);
                        }
                    }
                }
                for pair in [(start, start_param), (end, end_param)] {
                    match pair {
                        (None, None) => {}
                        (Some(p), Some(t)) => {
                            let p = Vec3::from(p);
                            if !((p - Vec3::from(base)).cross(axis.into()).norm() <= res
                                && c.point(t).distance(p) <= res)
                            {
                                return Err(bad);
                            }
                        }
                        _ => return Err(bad),
                    }
                }
            }
            _ => return Err(bad),
        }
        Ok(())
    }
}
