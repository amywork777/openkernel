//! Pair two bounded surface curves with the exact lift of a planar one.
use super::{trim, Curve, Error, File, HashMap, Result, Surface};
use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_topo::{Body, EdgeId, SurfaceId};

fn unsupported() -> Error {
    Error::Unsupported("paired fin splines including a plane required".into())
}

// Use the same sense as the edge for both associated curves. Reversal
// reflects knots as well as the homogeneous control polygon.
fn reversed(c: &NurbsCurve) -> Result<NurbsCurve> {
    let d = c.domain();
    let knots = c
        .knots()
        .as_slice()
        .iter()
        .rev()
        .map(|&t| d.low + (d.high - t))
        .collect();
    NurbsCurve::new(
        c.degree(),
        KnotVector::new(knots).map_err(|_| unsupported())?,
        c.points().iter().rev().copied().collect(),
        c.weights().map(|w| w.iter().rev().copied().collect()),
    )
    .map_err(|_| unsupported())
}

impl File {
    pub(super) fn parameter_curve(&mut self, basis: usize, c: &NurbsCurve) -> usize {
        let def = self.spline_curve(c, true);
        let uv = self.add(def);
        let context=self.add("(GEOMETRIC_REPRESENTATION_CONTEXT(2) PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('',''))".into());
        let repr = self.add(format!(
            "DEFINITIONAL_REPRESENTATION('',(#{uv}),#{context})"
        ));
        self.add(format!("PCURVE('',#{basis},#{repr})"))
    }

    pub(super) fn pair(
        &mut self,
        b: &Body,
        e: EdgeId,
        surfaces: &mut HashMap<SurfaceId, usize>,
    ) -> Result<(usize, openkernel_math::Vec3)> {
        let [first, second] = b.edge(e).fins[..] else {
            return Err(unsupported());
        };
        let mut pcs = Vec::new();
        let mut master = None;
        let mut ids = Vec::new();
        for fin in [first, second] {
            let (curve, sense) = b.fin_curve(fin).ok_or_else(unsupported)?;
            let Curve::Trimmed(t) = curve else {
                return Err(unsupported());
            };
            let Curve::Sp(sp) = trim::extract(t)? else {
                return Err(unsupported());
            };
            let sid = b.face(b.fin_face(fin)).surface.ok_or_else(unsupported)?;
            let s = sp.surface();
            if ids.contains(&sid)
                || b.surface(sid).def.as_basic() != Some(s)
                || !matches!(
                    s,
                    Surface::Plane(_) | Surface::Cylinder(_) | Surface::Nurbs(_)
                )
            {
                return Err(unsupported());
            }
            ids.push(sid);
            let basis = match surfaces.entry(sid) {
                std::collections::hash_map::Entry::Occupied(h) => *h.get(),
                std::collections::hash_map::Entry::Vacant(h) => *h.insert(self.surface(s)?),
            };
            let flipped;
            let uv = if sense == b.fin(fin).sense {
                sp.uv_curve()
            } else {
                flipped = reversed(sp.uv_curve())?;
                &flipped
            };
            crate::check_uv(s, uv)?;
            let pc = self.parameter_curve(basis, uv);
            if let Surface::Plane(p) = s {
                if master.is_none() {
                    let poles = uv
                        .points()
                        .iter()
                        .map(|a| p.point + p.x_axis * a.x + p.y_axis() * a.y)
                        .collect();
                    let lift = NurbsCurve::new(
                        uv.degree(),
                        uv.knots().clone(),
                        poles,
                        uv.weights().map(|w| w.to_vec()),
                    )
                    .map_err(|_| unsupported())?;
                    let point = lift.point(lift.domain().low);
                    master = Some((self.curve(&Curve::Nurbs(lift))?, point));
                    pcs.insert(0, pc);
                    continue;
                }
            }
            pcs.push(pc);
        }
        let (g, point) = master.ok_or_else(unsupported)?;
        let wrapper = self.add(format!(
            "SURFACE_CURVE('',#{g},{},.PCURVE_S1.)",
            super::refs(&pcs)
        ));
        Ok((wrapper, point))
    }
}
