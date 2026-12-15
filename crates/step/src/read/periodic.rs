//! Periodic analytic supports. STEP cuts the surface along paired
//! seams. A core band instead has a separate loop at each end.
use super::{invalid, Circle, Curve, Error, Line, Model, Result, Surface};
use openkernel_topo::FaceId;
use std::collections::BTreeMap;

impl Model<'_> {
    pub(super) fn angular_line(&self, id: u32, surface: &Surface) -> Result<Curve> {
        let line = self.expect(id, "LINE")?;
        let (u, v) = self.pair(line.link(id, 1)?, "CARTESIAN_POINT")?;
        let vector = line.link(id, 2)?;
        let r = self.expect(vector, "VECTOR")?;
        let (du, dv) = self.pair(r.link(vector, 1)?, "DIRECTION")?;
        if r.number(vector, 2)? <= 0. || (du == 0. && dv == 0.) {
            return Err(invalid(vector));
        }
        let u = u * self.radians;
        let v = v * if matches!(surface, Surface::Cone(_)) {
            self.scale
        } else {
            self.radians
        };
        let d = surface.derivs(u, v);
        if dv == 0. {
            // A parallel on any surface of revolution.
            let (o, axis) = match surface {
                Surface::Sphere(s) => (s.centre, s.axis),
                Surface::Cone(c) => (c.point, c.axis),
                Surface::Torus(t) => (t.centre, t.axis),
                _ => return Err(invalid(id)),
            };
            let centre = o + axis * (d.point - o).dot(axis);
            let radial = d.point - centre;
            return Circle::new(
                centre,
                axis * du.signum(),
                radial.normalized().ok_or_else(|| invalid(id))?,
                radial.norm(),
            )
            .map(Curve::Circle)
            .map_err(|_| invalid(id));
        }
        if du != 0. {
            return Err(Error::Unsupported("oblique angular parameter line".into()));
        }
        // A meridian, with orientation determined by increasing v.
        let centre = match surface {
            Surface::Cone(_) => {
                return Line::new(
                    d.point,
                    (d.dv * dv.signum())
                        .normalized()
                        .ok_or_else(|| invalid(id))?,
                )
                .map(Curve::Line)
                .map_err(|_| invalid(id))
            }
            Surface::Sphere(s) => s.centre,
            Surface::Torus(t) => {
                let radial = (t.derivs(u, 0.).point - t.centre)
                    .normalized()
                    .ok_or_else(|| invalid(id))?;
                t.centre + radial * t.major_radius
            }
            _ => return Err(invalid(id)),
        };
        let radial = d.point - centre;
        let normal = radial
            .cross(d.dv * dv.signum())
            .normalized()
            .ok_or_else(|| invalid(id))?;
        Circle::new(
            centre,
            normal,
            radial.normalized().ok_or_else(|| invalid(id))?,
            radial.norm(),
        )
        .map(Curve::Circle)
        .map_err(|_| invalid(id))
    }

    // Recognise only explicit seam pairs on the same surface and bound.
    // Keep every physical ring. The singular end of a cone is a vertex
    // loop, while a sphere pole is just a coordinate singularity.
    pub(super) fn periodic_bound(
        &mut self,
        face: FaceId,
        sid: u32,
        refs: &[u32],
        direction: bool,
        traces: bool,
    ) -> Result<bool> {
        let mut seams = BTreeMap::new();
        let mut rings = Vec::new();
        for &id in refs {
            let use_ = self.expect(id, "ORIENTED_EDGE")?;
            let eid = use_.link(id, 3)?;
            let edge = self.expect(eid, "EDGE_CURVE")?;
            let g = edge.link(eid, 3)?;
            let sign = use_.flag(id, 4)? == direction;
            if !matches!(self.data.parts(g),Some([w]) if w.name=="SEAM_CURVE") {
                rings.push((eid, sign));
                continue;
            }
            let entry = seams.entry(eid).or_insert([0, 0]);
            entry[usize::from(sign)] += 1;
        }
        if seams.is_empty() {
            return Ok(false);
        }
        let support = self
            .body
            .surface(self.surfaces[&sid])
            .def
            .as_basic()
            .ok_or_else(|| invalid(sid))?;
        let valid = match support {
            Surface::Torus(_) => {
                (seams.len() == 2 && rings.is_empty()) || (seams.len() == 1 && rings.len() == 2)
            }
            Surface::Sphere(_) => seams.len() == 1 && (1..=2).contains(&rings.len()),
            Surface::Cone(_) => seams.len() == 1 && (1..=2).contains(&rings.len()),
            Surface::Cylinder(_) => seams.len() == 1 && rings.len() == 2,
            _ => false,
        };
        if !valid {
            return Err(Error::Unsupported("complex periodic boundary".into()));
        }
        // A seam must close a continuous original walk before we
        // remove it. A pair of unrelated references is not a band.
        let mut end = None;
        for &id in refs.iter().chain(refs.first()) {
            let use_ = self.expect(id, "ORIENTED_EDGE")?;
            let eid = use_.link(id, 3)?;
            let edge = self.get(eid)?;
            let (a, b) = if use_.flag(id, 4)? == direction {
                (1, 2)
            } else {
                (2, 1)
            };
            let start = edge.link(eid, a)?;
            if end.is_some_and(|v| v != start) {
                return Err(invalid(eid));
            }
            end = Some(edge.link(eid, b)?);
        }
        let mut apex = None;
        let mut inward = BTreeMap::new();
        for (eid, uses) in seams {
            let edge = self.get(eid)?;
            let g = edge.link(eid, 3)?;
            let pc = self.get(g)?.links(g, 2)?;
            if uses != [1, 1]
                || pc.len() != 2
                || pc[0] == pc[1]
                || self.parameter_item(pc[0])?.0 != sid
                || self.parameter_item(pc[1])?.0 != sid
            {
                return Err(invalid(eid));
            }
            let (curve, same) = self.edge_geometry(g, eid)?;
            for j in [1, 2] {
                let vertex = edge.link(eid, j)?;
                let p = self.vertex_point(vertex)?;
                let tol = self.body.res_linear();
                if curve.distance_to(p) > tol || support.signed_distance(p).abs() > tol {
                    return Err(invalid(eid));
                }
                if let Surface::Torus(t) = support {
                    if rings.len() == 2 {
                        // The meridian heads into the band at each rim.
                        // This determines each ring's orientation even
                        // when the two seam uses cancel in a reversed bound.
                        let tangent = curve
                            .tangent(curve.parameter_of(p))
                            .ok_or_else(|| invalid(eid))?;
                        let sign = if (edge.flag(eid, 4)? == same) == (j == 1) {
                            1.
                        } else {
                            -1.
                        };
                        let (u, v) = t.parameters_of(p);
                        let normal = self
                            .body
                            .face_normal(face, u, v)
                            .ok_or_else(|| invalid(eid))?;
                        inward.insert(vertex, (p, (tangent * sign).cross(normal)));
                    }
                }
                if let Surface::Cone(c) = support {
                    if p.distance(c.point + c.axis * c.apex_parameter()) <= tol {
                        apex = Some(vertex)
                    }
                }
            }
        }
        if matches!(support, Surface::Cone(_)) && (rings.len() == 1) != apex.is_some() {
            return Err(invalid(sid));
        }
        let mut flip = None;
        for (eid, mut forward) in rings {
            let vertex = self.get(eid)?.link(eid, 1)?;
            let edge = self.edge(eid, traces)?;
            if let Some((p, direction)) = inward.remove(&vertex) {
                let (basis, sense) = self.body.edge_curve(edge).ok_or_else(|| invalid(eid))?;
                let t = basis
                    .tangent(basis.parameter_of(p))
                    .ok_or_else(|| invalid(eid))?;
                let dot = t.dot(direction) * sense.sign();
                if dot.abs() < 0.999999 {
                    return Err(invalid(eid));
                }
                let reversed = forward != (dot > 0.);
                if flip.is_some_and(|x| x != reversed) {
                    return Err(invalid(eid));
                }
                flip = Some(reversed);
                forward = dot > 0.;
            }
            if self.body.edge(edge).ends.is_some() {
                return Err(Error::Unsupported("open arc on periodic band".into()));
            }
            self.body
                .add_loop(face, &[(edge, super::sense(forward))])
                .map_err(|_| invalid(eid))?;
        }
        if !inward.is_empty() {
            return Err(invalid(sid));
        }
        if let Some(v) = apex {
            let vertex = self.vertex(v)?;
            self.body.add_vertex_loop(face, vertex);
        }
        Ok(true)
    }
}
