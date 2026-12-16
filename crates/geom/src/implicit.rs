//! Surfaces as level sets: how far a point is from a surface and on which side.

use crate::Surface;
use openkernel_math::{Aabb, Interval, Point3, Vec3};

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
                // The radius grows away from the apex, which is along +axis.
                let radius_here = s.radius + along * s.sin_half_angle / s.cos_half_angle;
                // The natural normal points away from the axis.
                (radial - radius_here) * s.cos_half_angle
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

    /// Bounds on [`Surface::signed_distance`] over a box: every point of
    /// the box gives a value within them. `None` for a NURBS surface, for
    /// which no such bounds are worked out.
    ///
    /// The bounds are exact for a plane, a sphere and a cylinder. For a
    /// cone and a torus they are those of the same formula with the height
    /// along the axis and the distance from it ranging freely over what
    /// the box allows of each, so they may be wider than the truth. A box
    /// whose bounds keep clear of zero holds no point of the surface.
    pub fn distance_range(&self, bounds: &Aabb) -> Option<Interval> {
        let corners = corners(bounds);
        let over = |values: [f64; 8]| {
            let low = values.iter().copied().fold(f64::INFINITY, f64::min);
            let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            Interval::new(low, high)
        };
        Some(match self {
            Surface::Plane(s) => over(corners.map(|p| (p - s.point).dot(s.normal))),
            Surface::Sphere(s) => {
                let nearest = Vec3::new(
                    s.centre.x.clamp(bounds.min.x, bounds.max.x),
                    s.centre.y.clamp(bounds.min.y, bounds.max.y),
                    s.centre.z.clamp(bounds.min.z, bounds.max.z),
                );
                let furthest = over(corners.map(|p| p.distance(s.centre))).high;
                Interval::new(nearest.distance(s.centre) - s.radius, furthest - s.radius)
            }
            Surface::Cylinder(s) => {
                let radial = radial_range(bounds, s.point, s.axis);
                Interval::new(radial.low - s.radius, radial.high - s.radius)
            }
            Surface::Cone(s) => {
                let radial = radial_range(bounds, s.point, s.axis);
                let slope = s.sin_half_angle / s.cos_half_angle;
                // How much the radius has grown at each height.
                let grown = over(corners.map(|p| (p - s.point).dot(s.axis) * slope));
                Interval::new(
                    (radial.low - s.radius - grown.high) * s.cos_half_angle,
                    (radial.high - s.radius - grown.low) * s.cos_half_angle,
                )
            }
            Surface::Torus(s) => {
                let radial = radial_range(bounds, s.centre, s.axis);
                let along = over(corners.map(|p| (p - s.centre).dot(s.axis)));
                // From the tube's centre line, across and along the axis.
                let across =
                    Interval::new(radial.low - s.major_radius, radial.high - s.major_radius);
                let least = |range: Interval| range.low.max(-range.high).max(0.0);
                let most = |range: Interval| range.low.abs().max(range.high.abs());
                Interval::new(
                    least(across).hypot(least(along)) - s.minor_radius,
                    most(across).hypot(most(along)) - s.minor_radius,
                )
            }
            Surface::Nurbs(_) => return None,
        })
    }

    /// The natural unit normal of the surface at the point of it nearest
    /// to `p`, or `None` where the surface has no normal there.
    pub fn normal_near(&self, p: Point3) -> Option<Vec3> {
        let (u, v) = self.parameters_of(p);
        self.normal(u, v)
    }

    /// The same distance and normal as the separate queries, sharing the
    /// nearest-point search and final evaluation for free-form surfaces.
    pub(crate) fn distance_and_normal(&self, p: Point3) -> (f64, Option<Vec3>) {
        if let Surface::Nurbs(s) = self {
            let (u, v) = s.parameters_of(p);
            let (point, normal) = s.point_and_normal(u, v);
            let offset = p - point;
            (
                normal.map_or_else(|| offset.norm(), |n| offset.dot(n)),
                normal,
            )
        } else {
            (self.signed_distance(p), self.normal_near(p))
        }
    }
}

/// The corners of a box. Two corners whose indices differ in one bit are
/// joined by an edge.
fn corners(bounds: &Aabb) -> [Point3; 8] {
    std::array::from_fn(|i| {
        let pick = |bit: usize, low: f64, high: f64| if i >> bit & 1 == 0 { low } else { high };
        Vec3::new(
            pick(0, bounds.min.x, bounds.max.x),
            pick(1, bounds.min.y, bounds.max.y),
            pick(2, bounds.min.z, bounds.max.z),
        )
    })
}

/// The least and the greatest distance from the line through `origin`
/// along the unit vector `axis` to the points of a box.
fn radial_range(bounds: &Aabb, origin: Point3, axis: Vec3) -> Interval {
    // Each corner as seen along the line: its offset less the part along.
    let seen = corners(bounds).map(|p| {
        let offset = p - origin;
        offset - axis * offset.dot(axis)
    });
    // Distance from a line is convex, so it is greatest at a corner.
    let high = seen.iter().map(|d| d.norm()).fold(0.0, f64::max);
    // The line meets the box if some part of it is within all three slabs.
    let (mut enters, mut leaves) = (f64::NEG_INFINITY, f64::INFINITY);
    for d in 0..3 {
        let (from, rate) = (origin[d], axis[d]);
        if rate == 0.0 {
            if from < bounds.min[d] || from > bounds.max[d] {
                leaves = f64::NEG_INFINITY;
            }
        } else {
            let (a, b) = ((bounds.min[d] - from) / rate, (bounds.max[d] - from) / rate);
            enters = enters.max(a.min(b));
            leaves = leaves.min(a.max(b));
        }
    }
    if enters <= leaves {
        return Interval::new(0.0, high);
    }
    // Seen along a line that misses it, the box is a polygon whose sides
    // are edges of the box, and its nearest point is on one of them.
    let mut low = f64::INFINITY;
    for i in 0..8 {
        for bit in 0..3 {
            let j = i ^ (1 << bit);
            if i < j {
                let (a, side) = (seen[i], seen[j] - seen[i]);
                let length = side.norm_squared();
                let t = if length > 0.0 {
                    (-a.dot(side) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                low = low.min((a + side * t).norm());
            }
        }
    }
    Interval::new(low, high)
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
    fn shared_projection_preserves_distance_and_normal() {
        use crate::{KnotVector, NurbsDirection, NurbsSurface};
        for rational in [false, true] {
            for degree in [1, 3, 9] {
                let dir = NurbsDirection {
                    degree,
                    knots: KnotVector::bezier(degree, -2., 3.).unwrap(),
                    count: degree + 1,
                };
                for degenerate in [false, true] {
                    let points: Vec<_> = (0..=degree)
                        .flat_map(|i| {
                            (0..=degree).map(move |j| {
                                if degenerate {
                                    Vec3::new(0.3, -0.2, 0.7)
                                } else {
                                    Vec3::new(i as f64, j as f64, ((i + 2 * j) as f64).sin())
                                }
                            })
                        })
                        .collect();
                    let weights =
                        rational.then(|| (0..points.len()).map(|i| 0.5 + (i % 5) as f64).collect());
                    let surface = Surface::Nurbs(
                        NurbsSurface::new(dir.clone(), dir.clone(), points, weights).unwrap(),
                    );
                    for u in [-2.1, -2., -1., 0.3, 2.8, 3., 3.1] {
                        for v in [-2., -0.4, 3.] {
                            let point = surface.point(u, v);
                            for offset in [Vec3::ZERO, Vec3::new(0.01, -0.03, 0.02)] {
                                let p = point + offset;
                                assert_eq!(
                                    surface.distance_and_normal(p),
                                    (surface.signed_distance(p), surface.normal_near(p))
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn distance_ranges_hold_every_point_of_their_box() {
        let tilt = Vec3::new(1.0, 2.0, 2.0) / 3.0;
        let across = Vec3::new(2.0, 1.0, -2.0) / 3.0;
        let origin = Vec3::new(0.5, -1.0, 2.0);
        let surfaces: Vec<Surface> = vec![
            Plane::new(origin, tilt, across).unwrap().into(),
            Cylinder::new(origin, tilt, 1.5, across).unwrap().into(),
            Cylinder::new(origin, Vec3::Z, 1.5, Vec3::X).unwrap().into(),
            Cone::new(origin, tilt, 2.0, 0.4, across).unwrap().into(),
            Sphere::new(origin, 1.25, tilt, across).unwrap().into(),
            Torus::new(origin, tilt, 3.0, 0.75, across).unwrap().into(),
        ];
        // Boxes of many sizes and places, from a fixed sequence.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        for round in 0..400 {
            let centre = Vec3::new(next() - 0.5, next() - 0.5, next() - 0.5) * 12.0 + origin;
            let reach = if round % 4 == 0 { 0.05 } else { 3.0 };
            let half = Vec3::new(next(), next(), next()) * reach;
            let bounds = Aabb {
                min: centre - half,
                max: centre + half,
            };
            for surface in &surfaces {
                let range = surface.distance_range(&bounds).unwrap();
                let exact = matches!(
                    surface,
                    Surface::Plane(_) | Surface::Sphere(_) | Surface::Cylinder(_)
                );
                let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
                const GRID: usize = 12;
                for i in 0..=GRID {
                    for j in 0..=GRID {
                        for k in 0..=GRID {
                            let at = |low: f64, high: f64, n: usize| {
                                low + (high - low) * n as f64 / GRID as f64
                            };
                            let p = Vec3::new(
                                at(bounds.min.x, bounds.max.x, i),
                                at(bounds.min.y, bounds.max.y, j),
                                at(bounds.min.z, bounds.max.z, k),
                            );
                            let d = surface.signed_distance(p);
                            assert!(
                                d >= range.low - 1e-12 && d <= range.high + 1e-12,
                                "{surface:?} {bounds:?} {d} {range:?}"
                            );
                            least = least.min(d);
                            most = most.max(d);
                        }
                    }
                }
                if exact {
                    // The greatest is at a corner, which the grid has, and
                    // the least is within a grid step of a grid point.
                    let step = half.norm() * 2.0 / GRID as f64;
                    assert!((most - range.high).abs() < 1e-12, "{surface:?}");
                    assert!(least - range.low <= step, "{surface:?} {least} {range:?}");
                }
            }
        }
        // A box beside a cylinder: its nearest edge is 2 from the axis.
        let rod: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 0.5, Vec3::X)
            .unwrap()
            .into();
        let beside = Aabb {
            min: Vec3::new(2.0, -1.0, -1.0),
            max: Vec3::new(3.0, 1.0, 1.0),
        };
        let range = rod.distance_range(&beside).unwrap();
        assert!(
            (range.low - 1.5).abs() < 1e-15 && (range.high - (10.0_f64.sqrt() - 0.5)).abs() < 1e-15
        );
        // And no bounds for a spline surface.
        let ring = crate::NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
        let above = crate::NurbsCurve::conic(Vec3::Z, Vec3::X, Vec3::Y).unwrap();
        let wall: Surface = crate::NurbsSurface::skin(&[ring, above], None, 1)
            .unwrap()
            .into();
        assert!(wall.distance_range(&beside).is_none());
    }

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
