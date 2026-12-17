//! Exact analytic second partials in each support's native coordinates.
use crate::{Surface, SurfaceDerivs2};
use openkernel_math::Vec3;
impl Surface {
    /// Position and first/second parameter derivatives, including mixed order.
    pub fn derivs2(&self, u: f64, v: f64) -> SurfaceDerivs2 {
        if let Self::Nurbs(s) = self {
            return s.derivs2(u, v);
        }
        let frame = |axis: Vec3, x: Vec3| {
            let (sn, cs) = u.sin_cos();
            (x * cs + axis.cross(x) * sn, axis.cross(x) * cs - x * sn)
        };
        let (duu, duv, dvv) = match self {
            Self::Plane(_) => (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO),
            Self::Cylinder(s) => {
                let (r, _) = frame(s.axis, s.x_axis);
                (-r * s.radius, Vec3::ZERO, Vec3::ZERO)
            }
            Self::Cone(s) => {
                let (r, t) = frame(s.axis, s.x_axis);
                let a = s.sin_half_angle / s.cos_half_angle;
                (-r * (s.radius + v * a), t * a, Vec3::ZERO)
            }
            Self::Sphere(s) => {
                let (r, t) = frame(s.axis, s.x_axis);
                let (sn, cs) = v.sin_cos();
                (
                    -r * (s.radius * cs),
                    -t * (s.radius * sn),
                    -(r * cs + s.axis * sn) * s.radius,
                )
            }
            Self::Torus(s) => {
                let (r, t) = frame(s.axis, s.x_axis);
                let (sn, cs) = v.sin_cos();
                (
                    -r * (s.major_radius + s.minor_radius * cs),
                    -t * (s.minor_radius * sn),
                    -(r * cs + s.axis * sn) * s.minor_radius,
                )
            }
            Self::Nurbs(_) => unreachable!(),
        };
        SurfaceDerivs2 {
            first: self.derivs(u, v),
            duu,
            duv,
            dvv,
        }
    }
}
