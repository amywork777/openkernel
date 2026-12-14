//! Resolve a linear extrusion between two parallel, complete rims.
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
        let unsupported = || Error::Unsupported("extrusion needs two closed planar rims".into());
        let [a, b] = bounds else {
            return Err(unsupported());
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
            Curve::Nurbs(n) if n.is_periodic() => {
                let normal = n
                    .points()
                    .windows(3)
                    .find_map(|p| (p[1] - p[0]).cross(p[2] - p[0]).normalized())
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
        // One vertex fixes each rim plane. The body checker validates
        // the edge geometry against the resulting wall. Use axial
        // travel lengths instead of the arbitrary VECTOR magnitude.
        let mut stations = [self.rim_point(*a)?, self.rim_point(*b)?]
            .map(|p| (p - origin).dot(normal) / projection);
        stations.sort_by(f64::total_cmp);
        if stations[1] - stations[0] <= res {
            return Err(invalid(id));
        }
        let sections = stations.map(|t| c.transformed(&Transform::translation(dir * t)));
        NurbsSurface::skin(&sections, Some(&stations), 1)
            .map(Surface::Nurbs)
            .map_err(|_| invalid(id))
    }
}
