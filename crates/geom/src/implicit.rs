//! Surfaces as level sets: how far a point is from a surface and on which side.

use crate::Surface;
use openkernel_math::{Point3, Vec3};

impl Surface {
    /// The distance from `p` to the surface, positive on the side the
    /// natural normal points to and negative on the other.
    ///
    /// Exact for planes, cylinders, spheres and tori. For a cone it is the
    /// distance to the infinite cone through the half in use, and for a
    /// NURBS surface the distance to the point found by
    /// [`Surface::parameters_of`], signed by the normal there.
    pub fn signed_distance(&self, p: Point3) -> f64 {
        match self {
            Surface::Plane(s) => (p - s.point).dot(s.normal),
            Surface::Cylinder(s) => {
                let d = p - s.point;
                (d - s.axis * d.dot(s.axis)).norm() - s.radius
            }
            Surface::Cone(s) => {
                let d = p - s.point;
                let along = d.dot(s.axis);
                let radial = (d - s.axis * along).norm();
                // The radius shrinks towards the apex, which is along +axis.
                let radius_here = s.radius - along * s.sin_half_angle / s.cos_half_angle;
                // The natural normal points at the axis.
                (radius_here - radial) * s.cos_half_angle
            }
            Surface::Sphere(s) => (p - s.centre).norm() - s.radius,
            Surface::Torus(s) => {
                let d = p - s.centre;
                let along = d.dot(s.axis);
                let radial = (d - s.axis * along).norm();
                (radial - s.major_radius).hypot(along) - s.minor_radius
            }
            Surface::Nurbs(s) => {
                let (u, v) = s.parameters_of(p);
                let offset = p - s.point(u, v);
                match s.normal(u, v) {
                    Some(normal) => offset.dot(normal),
                    None => offset.norm(),
                }
            }
        }
    }

    /// The natural unit normal of the surface at the point of it nearest
    /// to `p`, or `None` where the surface has no normal there.
    pub fn normal_near(&self, p: Point3) -> Option<Vec3> {
        let (u, v) = self.parameters_of(p);
        self.normal(u, v)
    }
}

/// Solves the three equations `rows[i] · x = rhs[i]`, or returns `None`
/// when the rows are not independent.
pub(crate) fn solve3(rows: [Vec3; 3], rhs: [f64; 3]) -> Option<Vec3> {
    let [a, b, c] = rows;
    let det = a.dot(b.cross(c));
    let scale = a.norm() * b.norm() * c.norm();
    if det.is_nan() || det.abs() <= 1e-14 * scale {
        return None;
    }
    Some((b.cross(c) * rhs[0] + c.cross(a) * rhs[1] + a.cross(b) * rhs[2]) / det)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cone, Cylinder, Plane, Sphere, Torus};

    #[test]
    fn signed_distance_is_zero_on_the_surface_and_grows_along_the_normal() {
        let (z, x) = (Vec3::Z, Vec3::X);
        let origin = Vec3::new(0.5, -1.0, 2.0);
        let surfaces: Vec<Surface> = vec![
            Plane::new(origin, z, x).unwrap().into(),
            Cylinder::new(origin, z, 1.5, x).unwrap().into(),
            Cone::new(origin, z, 2.0, 0.4, x).unwrap().into(),
            Sphere::new(origin, 1.25, z, x).unwrap().into(),
            Torus::new(origin, z, 3.0, 0.75, x).unwrap().into(),
        ];
        for surface in &surfaces {
            for (u, v) in [(0.3, 0.2), (2.0, -0.4), (4.5, 0.7)] {
                let on = surface.point(u, v);
                let normal = surface.normal(u, v).unwrap();
                assert!(surface.signed_distance(on).abs() < 1e-12, "{surface:?}");
                for step in [-0.1, 0.05, 0.2] {
                    let found = surface.signed_distance(on + normal * step);
                    assert!(
                        (found - step).abs() < 1e-12,
                        "{surface:?} at {step}: {found}"
                    );
                }
                assert!(
                    surface
                        .normal_near(on + normal * 0.1)
                        .unwrap()
                        .distance(normal)
                        < 1e-12
                );
            }
        }
    }

    #[test]
    fn solve3_inverts_and_refuses_dependent_rows() {
        let rows = [
            Vec3::new(2.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, -1.0),
            Vec3::new(1.0, 0.0, 3.0),
        ];
        let x = Vec3::new(0.5, -2.0, 4.0);
        let rhs = rows.map(|row| row.dot(x));
        assert!(solve3(rows, rhs).unwrap().distance(x) < 1e-14);
        assert!(solve3([rows[0], rows[1], rows[0] + rows[1]], rhs).is_none());
    }
}
