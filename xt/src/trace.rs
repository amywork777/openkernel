//! Sampled agreement of tolerant fin curves (public XT reference pp. 23–24).
//! Parameter speeds on the two sides need not agree.
use crate::{Error, Index, Node::*, Part, Result};
use openkernel_geom::{NurbsCurve, Surface};
use openkernel_math::Vec3;

struct Trace {
    uv: NurbsCurve,
    surface: Surface,
    samples: Vec<(f64, Vec3)>,
}

impl Trace {
    fn point(&self, t: f64) -> Vec3 {
        let r = self.uv.range();
        let t = if let Some(period) = r.period() {
            r.interval.low + (t - r.interval.low).rem_euclid(period)
        } else {
            t
        };
        let p = self.uv.point(t);
        self.surface.point(p.x, p.y)
    }

    fn sample(&mut self, a: f64, b: f64) -> Result<()> {
        let (lo, hi) = (a.min(b), a.max(b));
        if !(lo < hi && (hi - lo).is_finite()) {
            return Err(Error::Syntax("fin parameter span"));
        }
        let mut cuts = vec![lo, hi];
        let period = self.uv.range().period().unwrap_or(0.);
        for &k in self.uv.knots().as_slice() {
            for t in [k - period, k, k + period] {
                if lo < t && t < hi {
                    cuts.push(t)
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let n = 4 * self.uv.degree() + 4;
        for span in cuts.windows(2) {
            for j in 0..n {
                let t = span[0] + (span[1] - span[0]) * (j as f64 / n as f64);
                self.samples.push((t, self.point(t)));
            }
        }
        self.samples.push((hi, self.point(hi)));
        if self.samples.iter().any(|(_, p)| !p.is_finite()) {
            return Err(Error::Syntax("non-finite tolerant fin"));
        }
        Ok(())
    }

    fn near(&self, p: Vec3, tol: f64) -> bool {
        // On a plane every degree-one knot span is the complete
        // segment between its ends, even with nonuniform weights.
        if self.uv.degree() == 1 && matches!(self.surface, Surface::Plane(_)) {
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
                let (da, db) = (self.point(a).distance(p), self.point(b).distance(p));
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
        let BCurve { nurbs, .. } = self.node(uv)? else {
            return Err(Error::InvalidNode(uv, "expected UV curve"));
        };
        let mut trace = Trace {
            uv: self.curve_net(nurbs, true)?,
            surface: self.support(surface)?.0,
            samples: Vec::new(),
        };
        trace.sample(t0, t1)?;
        Ok(Some(trace))
    }
    pub(crate) fn check_traces(
        &self,
        edge: Index,
        fin: Index,
        other: Index,
        tol: f64,
    ) -> Result<()> {
        if let (Some(a), Some(b)) = (self.fin_trace(fin)?, self.fin_trace(other)?) {
            for (source, target) in [(&a, &b), (&b, &a)] {
                if source.samples.iter().any(|&(_, p)| !target.near(p, tol)) {
                    return Err(Error::InvalidNode(
                        edge,
                        "fin traces exceed edge tolerance at a sample",
                    ));
                }
            }
        }
        Ok(())
    }
}
