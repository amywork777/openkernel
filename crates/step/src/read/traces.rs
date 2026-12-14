//! Opt-in import of a pair of bounded splines on distinct supports.
use super::{invalid, sense, Curve, Error, Model, Result, Surface, Value};
use openkernel_geom::{SpCurve, TrimmedCurve};

impl Model<'_> {
    pub(super) fn trace_pair(&self, g: u32) -> Result<Option<[u32; 2]>> {
        let Some([r]) = self.data.parts(g) else {
            return Ok(None);
        };
        if r.name != "SURFACE_CURVE" || !matches!(r.value(g,3)?,Value::Enum(v) if v=="PCURVE_S1") {
            return Ok(None);
        }
        let refs = r.links(g, 2)?;
        Ok(refs.try_into().ok())
    }
    pub(super) fn attach_traces(&mut self) -> Result<()> {
        for (&id, &e) in &self.edges {
            if self.body.edge(e).curve.is_some() {
                continue;
            }
            let edge = self.get(id)?;
            let forward = sense(edge.flag(id, 4)?);
            let g = edge.link(id, 3)?;
            let [a, b] = self.trace_pair(g)?.ok_or_else(|| invalid(g))?;
            let master = self.get(g)?.link(g, 1)?;
            let vertices = [
                self.vertex_point(edge.link(id, 1)?)?,
                self.vertex_point(edge.link(id, 2)?)?,
            ];
            let [f1, f2] = self.body.edge(e).fins[..] else {
                return Err(invalid(g));
            };
            let mut used = None;
            let mut direction = None;
            for pc in [a, b] {
                let (basis, curve) = self.parameter_item(pc)?;
                let sid = self
                    .surfaces
                    .get(&basis)
                    .copied()
                    .ok_or_else(|| invalid(pc))?;
                let fin = [f1, f2]
                    .into_iter()
                    .find(|&f| self.body.face(self.body.fin_face(f)).surface == Some(sid))
                    .ok_or_else(|| invalid(pc))?;
                if used == Some(fin) {
                    return Err(invalid(pc));
                }
                used = Some(fin);
                let surface = self
                    .body
                    .surface(sid)
                    .def
                    .as_basic()
                    .ok_or_else(|| invalid(pc))?
                    .clone();
                if pc == a && !matches!(surface, Surface::Plane(_)) {
                    return Err(invalid(pc));
                }
                let fields = self
                    .spline(curve, "CURVE", 5, 3)?
                    .ok_or_else(|| invalid(curve))?;
                let Curve::Sp(sp) = self.parameter_spline(curve, surface, fields)? else {
                    return Err(invalid(curve));
                };
                if pc == a {
                    let (Curve::Nurbs(space), true) = self.space_curve(master)? else {
                        return Err(invalid(g));
                    };
                    self.check_lift(g, &sp, &space)?;
                }
                let d = sp.range().interval;
                if self.body.edge_ends(e).is_none() {
                    // The UV origin of each closed trace is independent.
                    // Locate the common model-space vertex on that trace.
                    let t = sp.parameter_of(vertices[0]);
                    let tangent = sp.derivs(t).d1.normalized().ok_or_else(|| invalid(pc))?;
                    if sp.range().period().is_none()
                        || sp.point(t).distance(vertices[0]) > self.body.res_linear()
                        || direction.is_some_and(|v| tangent.dot(v) <= 0.)
                    {
                        return Err(Error::Invalid(pc, "inconsistent closed trace"));
                    }
                    direction = Some(tangent);
                } else {
                    let mut ends = [sp.point(d.low), sp.point(d.high)];
                    if !forward.is_positive() {
                        ends.reverse();
                    }
                    for (i, position) in ends.into_iter().enumerate() {
                        let original = vertices[i];
                        if original.distance(position) > self.body.res_linear() {
                            return Err(Error::Invalid(pc, "trace direction or endpoint"));
                        }
                    }
                }
                let trim =
                    TrimmedCurve::new(Curve::Sp(sp), d.low, d.high).map_err(|_| invalid(pc))?;
                let c = self
                    .body
                    .add_curve(trim, forward * self.body.fin(fin).sense);
                self.body.set_fin_curve(fin, Some(c));
            }

            self.body
                .set_edge_tolerance(e, Some(self.body.res_linear() / 2.))
                .map_err(|_| invalid(g))?;
        }
        Ok(())
    }

    fn check_lift(&self, id: u32, sp: &SpCurve, space: &super::NurbsCurve) -> Result<()> {
        let uv = sp.uv_curve();
        let Surface::Plane(p) = sp.surface() else {
            return Err(invalid(id));
        };
        if space.degree() != uv.degree()
            || space.knots() != uv.knots()
            || space.weights() != uv.weights()
            || space.points().iter().zip(uv.points()).any(|(&q, t)| {
                q.distance(p.point + p.x_axis * t.x + p.y_axis() * t.y) > self.body.res_linear()
            })
        {
            return Err(Error::Invalid(id, "inconsistent planar space curve"));
        }
        Ok(())
    }
}
