//! Resolve a linear extrusion over a finite interval enclosing every trim.
//! The face supplies the finite interval missing from the support.
use super::{invalid, Curve, Error, Model, NurbsCurve, NurbsSurface, Result, Surface, Vec3};
use openkernel_math::{tol, Transform};

impl Model<'_> {
    fn rim_point(&self, bound: u32) -> Result<Vec3> {
        let l = self.get(bound)?.link(bound, 1)?;
        let [u] = self.expect(l, "EDGE_LOOP")?.links(l, 1)?[..] else {
            return Err(invalid(l));
        };
        let e = self.expect(u, "ORIENTED_EDGE")?.link(u, 3)?;
        let edge = self.expect(e, "EDGE_CURVE")?;
        let vertex = edge.link(e, 1)?;
        if edge.link(e, 2)? != vertex {
            return Err(invalid(e));
        }
        self.vertex_point(vertex)
    }

    pub(super) fn bounded_extrusion(
        &self,
        id: u32,
        profile: Curve,
        dir: Vec3,
        bounds: &[u32],
    ) -> Result<Surface> {
        let unsupported = || {
            Error::Unsupported(
                "extrusion requires a planar profile and bounded spatial trims".into(),
            )
        };
        profile.validate().map_err(|_| invalid(id))?;
        let (c, normal) = match profile {
            Curve::Circle(c) => (NurbsCurve::circle(&c).map_err(|_| invalid(id))?, c.normal),
            Curve::Ellipse(e) => (
                NurbsCurve::conic(
                    e.centre,
                    e.x_axis * e.major_radius,
                    e.y_axis() * e.minor_radius,
                )
                .map_err(|_| invalid(id))?,
                e.normal,
            ),
            Curve::Nurbs(n) => {
                let origin = n.points()[0];
                let chord = n
                    .points()
                    .iter()
                    .map(|p| *p - origin)
                    .max_by(|a, b| a.norm().total_cmp(&b.norm()))
                    .ok_or_else(unsupported)?;
                let axis = chord.normalized().ok_or_else(unsupported)?;
                let normal = n
                    .points()
                    .iter()
                    .map(|p| axis.cross(*p - origin))
                    .max_by(|a, b| a.norm().total_cmp(&b.norm()))
                    .filter(|v| v.norm() > 64. * f64::EPSILON * chord.norm())
                    .and_then(Vec3::normalized)
                    // A straight spline has no unique profile plane. Choose
                    // the plane normal perpendicular to its line and facing
                    // the sweep. The skin still retains the original curve.
                    .or_else(|| (dir - axis * dir.dot(axis)).normalized())
                    .ok_or_else(unsupported)?;
                (n, normal)
            }
            _ => return Err(unsupported()),
        };
        let projection = dir.dot(normal);
        let origin = c.points()[0];
        let res = self.body.res_linear();
        if projection.abs() <= tol::ANGULAR
            || c.points()
                .iter()
                .any(|&p| (p - origin).dot(normal).abs() > res)
        {
            return Err(unsupported());
        }
        // A STEP support can be shared by several faces. Its cached finite
        // replacement must enclose every use, not only the first face read.
        let mut all_bounds = bounds.to_vec();
        for (&face, parts) in &self.data.document.data {
            for r in parts {
                if matches!(r.name.as_str(), "ADVANCED_FACE" | "FACE_SURFACE")
                    && r.link(face, 2)? == id
                {
                    all_bounds.extend(r.links(face, 1)?);
                }
            }
        }
        all_bounds.sort_unstable();
        all_bounds.dedup();
        let mut stations = [f64::INFINITY, f64::NEG_INFINITY];
        let mut include = |p: Vec3| {
            let t = (p - origin).dot(normal) / projection;
            stations[0] = stations[0].min(t);
            stations[1] = stations[1].max(t);
        };
        if all_bounds.iter().all(|&b| self.rim_point(b).is_ok()) {
            if !c.is_periodic() {
                return Err(unsupported());
            }
            for bound in all_bounds {
                include(self.rim_point(bound)?);
            }
        } else {
            for bound in all_bounds {
                let loop_id = self.get(bound)?.link(bound, 1)?;
                for use_id in self.expect(loop_id, "EDGE_LOOP")?.links(loop_id, 1)? {
                    let edge_id = self.expect(use_id, "ORIENTED_EDGE")?.link(use_id, 3)?;
                    let edge = self.expect(edge_id, "EDGE_CURVE")?;
                    for endpoint in [1, 2] {
                        include(self.vertex_point(edge.link(edge_id, endpoint)?)?);
                    }
                    // Inspect only the 3-D carrier: resolving a PCURVE here
                    // could recurse back into the extrusion under construction.
                    let mut geometry = edge.link(edge_id, 3)?;
                    let mut visited = std::collections::BTreeSet::new();
                    loop {
                        if !visited.insert(geometry) {
                            return Err(invalid(geometry));
                        }
                        match self.data.parts(geometry) {
                            Some([r])
                                if matches!(
                                    r.name.as_str(),
                                    "SURFACE_CURVE"
                                        | "SEAM_CURVE"
                                        | "INTERSECTION_CURVE"
                                        | "TRIMMED_CURVE"
                                ) =>
                            {
                                geometry = r.link(geometry, 1)?;
                            }
                            _ => break,
                        }
                    }
                    // Positive rational weights put the full curve inside its
                    // control hull. Using the untrimmed hull can only enlarge
                    // the exact support; it does not move the trimmed face.
                    match self.curve(geometry)? {
                        Curve::Line(_) => {} // Its finite trim is between endpoints.
                        Curve::Nurbs(n) => n.points().iter().copied().for_each(&mut include),
                        Curve::Circle(c) => {
                            let a = c.x_axis * c.radius;
                            let b = c.y_axis() * c.radius;
                            let radius = normal.dot(a).hypot(normal.dot(b));
                            include(c.centre + normal * radius);
                            include(c.centre - normal * radius);
                        }
                        Curve::Ellipse(e) => {
                            let a = e.x_axis * e.major_radius;
                            let b = e.y_axis() * e.minor_radius;
                            let radius = normal.dot(a).hypot(normal.dot(b));
                            include(e.centre + normal * radius);
                            include(e.centre - normal * radius);
                        }
                        _ => return Err(unsupported()),
                    }
                }
            }
        }
        if !stations.iter().all(|t| t.is_finite()) || stations[1] - stations[0] <= res {
            return Err(invalid(id));
        }
        let sections = stations.map(|t| c.transformed(&Transform::translation(dir * t)));
        NurbsSurface::skin(&sections, Some(&stations), 1)
            .map(Surface::Nurbs)
            .map_err(|_| invalid(id))
    }
}
