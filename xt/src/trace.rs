//! Sampled agreement of tolerant fin curves (public XT reference pp. 23–24).
//! Parameter speeds on the two sides need not agree.
use crate::{Error, Index, Node::*, Part, Result};
use openkernel_geom::{SpCurve, Surface};
use openkernel_math::Vec3;

/// Evaluate an SP-curve on its actual parameter domain. The core spline
/// evaluator clamps inputs. That would project an out-of-bounds UV trace
/// onto the boundary and could hide a gap to the other fin.
pub(crate) fn on_surface(s: &Surface, p: Vec3) -> Result<Vec3> {
    let parameter = |x: f64, r: openkernel_geom::ParamRange| {
        let d = r.interval;
        if x.is_finite() {
            if d.low <= x && x <= d.high {
                return Ok(x);
            }
            if let Some(period) = r.period() {
                return Ok(d.low + (x - d.low).rem_euclid(period));
            }
            let boundary = d.clamp(x);
            if (x - boundary).abs() <= 32. * f64::EPSILON * x.abs().max(1.) {
                return Ok(boundary);
            }
        }
        Err(Error::Syntax("SP-curve outside surface domain"))
    };
    let value = s.point(parameter(p.x, s.u_range())?, parameter(p.y, s.v_range())?);
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::Syntax("non-finite SP-curve"))
    }
}

fn crossing(
    at: &impl Fn(f64) -> f64,
    [mut a, mut b]: [f64; 2],
    [start, end]: [f64; 2],
    target: f64,
) -> f64 {
    if start == target {
        return a;
    }
    if end == target {
        return b;
    }
    for _ in 0..64 {
        let mid = a + (b - a) * 0.5;
        if mid == a || mid == b {
            break;
        }
        if (at(mid) < target) == (end > start) {
            a = mid;
        } else {
            b = mid;
        }
    }
    b
}

struct Trace {
    sp: SpCurve,
    samples: Vec<(f64, Vec3)>,
}

impl Trace {
    fn uv_at(&self, t: f64) -> Vec3 {
        let r = self.sp.range();
        let t = if let Some(period) = r.period() {
            r.interval.low + (t - r.interval.low).rem_euclid(period)
        } else {
            t
        };
        self.sp.uv_curve().point(t)
    }

    fn point(&self, t: f64) -> Result<Vec3> {
        on_surface(self.sp.surface(), self.uv_at(t))
    }

    // A single UV span can cross many narrow polynomial pieces of the
    // support. Bracket crossings on the UV sample grid and locate each
    // in parameter space, including for rational (non-affine) traces.
    // This remains a sampled check for reversals between probes.
    fn support_cuts(&self, cuts: &mut Vec<f64>, n: usize) -> Result<()> {
        let Surface::Nurbs(surface) = self.sp.surface() else {
            return Ok(());
        };
        let mut extra = Vec::new();
        for (knots, range, coord) in [
            (
                surface.u_knots(),
                surface.u_range(),
                (|p: Vec3| p.x) as fn(Vec3) -> f64,
            ),
            (surface.v_knots(), surface.v_range(), |p: Vec3| p.y),
        ] {
            let (distinct, _) = knots.distinct();
            let d = range.interval;
            let knots = &distinct[distinct.partition_point(|&k| k < d.low)
                ..distinct.partition_point(|&k| k < d.high)];
            let at = |t| coord(self.uv_at(t));
            for span in cuts.windows(2) {
                let mut a = span[0];
                let mut start = at(a);
                for j in 1..=n {
                    let b = if j == n {
                        span[1]
                    } else {
                        span[0] + (span[1] - span[0]) * (j as f64 / n as f64)
                    };
                    let end = at(b);
                    let (lo, hi) = (start.min(end), start.max(end));
                    let period = range.period().unwrap_or(0.);
                    let mut shift = if range.periodic {
                        ((lo - d.low) / period).floor() * period
                    } else {
                        0.
                    };
                    if !shift.is_finite() || !start.is_finite() || !end.is_finite() {
                        return Err(Error::Syntax("non-finite SP-curve parameter"));
                    }
                    loop {
                        let first = knots.partition_point(|&k| k + shift < lo);
                        for &k in &knots[first..] {
                            let target = k + shift;
                            if target > hi || start == end {
                                break;
                            }
                            extra.push(crossing(&at, [a, b], [start, end], target));
                        }
                        if !range.periodic || shift + d.high > hi {
                            break;
                        }
                        if shift + period <= shift || extra.len() > 65536 {
                            return Err(Error::Unsupported("SP-curve winding count"));
                        }
                        shift += period;
                    }
                    a = b;
                    start = end;
                }
            }
        }
        cuts.extend(extra);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        Ok(())
    }

    fn sample(&mut self, a: f64, b: f64) -> Result<()> {
        let (lo, hi) = (a.min(b), a.max(b));
        if !(lo < hi && (hi - lo).is_finite()) {
            return Err(Error::Syntax("fin parameter span"));
        }
        let mut cuts = vec![lo, hi];
        let period = self.sp.range().period().unwrap_or(0.);
        for &k in self.sp.uv_curve().knots().as_slice() {
            for t in [k - period, k, k + period] {
                if lo < t && t < hi {
                    cuts.push(t)
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let n = 4 * self.sp.uv_curve().degree() + 4;
        self.support_cuts(&mut cuts, n)?;
        for span in cuts.windows(2) {
            for j in 0..n {
                let t = span[0] + (span[1] - span[0]) * (j as f64 / n as f64);
                self.samples.push((t, self.point(t)?));
            }
        }
        self.samples.push((hi, self.point(hi)?));
        if self.samples.iter().any(|(_, p)| !p.is_finite()) {
            return Err(Error::Syntax("non-finite tolerant fin"));
        }
        Ok(())
    }

    // A positive-weight spline lies in the convex hull of its poles.
    // On a plane, lifting the poles is affine. The entire target trace
    // is therefore within r of the line through its trimmed ends. Its
    // continuous projection covers at least the segment between them.
    // This gives a sufficient bound even for unequal parameter speeds.
    fn covers(&self, source: &Trace, tol: f64) -> bool {
        let Surface::Plane(plane) = self.sp.surface() else {
            return false;
        };
        if self.sp.range().periodic {
            return false;
        }
        let a = self.samples[0].1;
        let b = self.samples.last().unwrap().1;
        let ab = b - a;
        let len = ab.norm();
        let Some(axis) = ab.normalized() else {
            return false;
        };
        let mut radius = 0_f64;
        for p in self.sp.uv_curve().points() {
            let q = plane.derivs(p.x, p.y).point;
            let d = (q - a).cross(axis).norm();
            if !d.is_finite() {
                return false;
            }
            // Leave room for roundoff in lifting and projection.
            let scale = 1. + q.norm() + a.norm() + len + plane.point.norm() + p.norm();
            radius = radius.max(d + 64. * f64::EPSILON * scale);
            if radius >= tol {
                return false;
            }
        }
        source.samples.iter().all(|&(_, p)| {
            let along = (p - a).dot(axis).clamp(0., len);
            p.distance(a + axis * along) + radius < tol
        })
    }

    fn near(&self, p: Vec3, tol: f64) -> bool {
        // On a plane every degree-one knot span is the complete
        // segment between its ends, even with nonuniform weights.
        if self.sp.uv_curve().degree() == 1 && matches!(self.sp.surface(), Surface::Plane(_)) {
            return self.samples.windows(2).any(|pair| {
                let a = pair[0].1;
                let delta = pair[1].1 - a;
                let len2 = delta.norm_squared();
                if len2 == 0. {
                    return p.distance(a) <= tol;
                }
                let fraction = ((p - a).dot(delta) / len2).clamp(0., 1.);
                p.distance(a + delta * fraction) <= tol
            });
        }
        // A sample within tolerance is already a witness. Otherwise
        // refine around local minima with a bounded, derivative-free
        // search. Each comparison uses physical distance in 3D.
        let d = |i: usize| self.samples[i].1.distance(p);
        let count = self.samples.len();
        if (0..count).any(|i| d(i) <= tol) {
            return true;
        }
        for i in 0..count {
            let left = i.saturating_sub(1);
            let right = (i + 1).min(count - 1);
            if d(i) > d(left) || d(i) > d(right) {
                continue;
            }
            let (mut lo, mut hi) = (self.samples[left].0, self.samples[right].0);
            for _ in 0..90 {
                let step = (hi - lo) / 3.;
                let (a, b) = (lo + step, hi - step);
                let (Ok(qa), Ok(qb)) = (self.point(a), self.point(b)) else {
                    return false;
                };
                let (da, db) = (qa.distance(p), qb.distance(p));
                if da.min(db) <= tol {
                    return true;
                }
                if a >= b || a <= lo || b >= hi {
                    break;
                }
                if da < db {
                    hi = b
                } else {
                    lo = a
                }
            }
        }
        false
    }
}

impl Part {
    // The period belongs to the path on the surface. A non-closed
    // UV segment can still travel all the way around a cylinder.
    pub(crate) fn sp_curve(&self, surface: Index, uv: Index) -> Result<SpCurve> {
        let BCurve { nurbs, .. } = self.node(uv)? else {
            return Err(Error::InvalidNode(uv, "expected UV curve"));
        };
        let mut net = self.curve_net(nurbs, true)?;
        let support = if matches!(self.node(surface)?, Sweep { .. } | Spin { .. }) {
            let [origin, u, v] = self.sweep_uv(surface)?;
            // An affine change of coordinates acts on the Euclidean
            // control points without changing their rational weights.
            let points = net
                .points()
                .iter()
                .map(|p| origin + u * p.x + v * p.y)
                .collect();
            net = openkernel_geom::NurbsCurve::new(
                net.degree(),
                net.knots().clone(),
                points,
                net.weights().map(|w| w.to_vec()),
            )
            .and_then(|c| c.with_periodic(net.is_periodic()))
            .map_err(|_| Error::InvalidNode(uv, "invalid transformed UV net"))?;
            self.swept(surface)?.1
        } else {
            self.support(surface)?.0
        };
        SpCurve::new(support, net).map_err(|_| Error::InvalidNode(uv, "invalid SP-curve"))
    }
    pub(crate) fn check_sp_basis(&self, surface: Index, uv: Index) -> Result<bool> {
        let sp = self.sp_curve(surface, uv)?;
        let range = sp.range();
        let mut trace = Trace {
            sp,
            samples: Vec::new(),
        };
        trace.sample(range.interval.low, range.interval.high)?;
        Ok(range.periodic)
    }
    fn fin_trace(&self, i: Index) -> Result<Option<Trace>> {
        let Fin {
            curve, parent_loop, ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "expected fin"));
        };
        if parent_loop == 0 {
            return Ok(None);
        }
        let Trim { basis, t0, t1, .. } = self.node(curve)? else {
            return Err(Error::InvalidNode(curve, "expected fin trim"));
        };
        let SurfaceCurve { surface, uv, .. } = self.node(basis)? else {
            return Err(Error::InvalidNode(basis, "expected SP-curve"));
        };
        let mut trace = Trace {
            sp: self.sp_curve(surface, uv)?,
            samples: Vec::new(),
        };
        trace.sample(t0, t1)?;
        Ok(Some(trace))
    }
    // On a non-manifold edge the first two fins need not bound the
    // largest gap. XT p. 23 requires agreement between every pair.
    pub(crate) fn check_traces(
        &self,
        edge: Index,
        first: Index,
        tol: f64,
        general: bool,
    ) -> Result<()> {
        let mut traces = Vec::new();
        let mut fin = first;
        loop {
            let Fin {
                parent_loop,
                curve,
                other,
                ..
            } = self.node(fin)?
            else {
                return Err(Error::InvalidNode(fin, "missing tolerant fin"));
            };
            if (parent_loop == 0) != (curve == 0) {
                return Err(Error::InvalidNode(
                    fin,
                    "missing or unexpected surface curve",
                ));
            }
            if let Some(trace) = self.fin_trace(fin)? {
                for previous in &traces {
                    for (source, target) in [(&trace, previous), (previous, &trace)] {
                        if !target.covers(source, tol)
                            && source.samples.iter().any(|&(_, p)| !target.near(p, tol))
                        {
                            return Err(Error::InvalidNode(
                                edge,
                                "fin traces exceed edge tolerance at a sample",
                            ));
                        }
                    }
                }
                traces.push(trace);
            }
            // General rings have already passed radial_fins. Bound the
            // traversal for manifold edges even before checking reciprocity.
            if !general && fin != first && other != first {
                return Err(Error::InvalidNode(fin, "unpaired tolerant fin"));
            }
            fin = other;
            if fin == first {
                break;
            }
        }
        if traces.is_empty() {
            return Err(Error::InvalidNode(
                edge,
                "tolerant edge without surface curves",
            ));
        }
        Ok(())
    }
}
