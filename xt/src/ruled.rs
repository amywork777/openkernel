//! XT 67, pp. 73–74. Encode C(u) + v D as two translated rows of
//! homogeneous poles. The unbounded support is only needed between
//! the extreme rulings of the faces that use it.
use crate::{Error, Index, Node::*, Part, Result};
use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{tol, Vec3};

fn unsupported() -> Error {
    Error::Unsupported("unbounded or degenerate swept face")
}

impl Part {
    fn profile(&self, index: Index) -> Result<NurbsCurve> {
        let (center, normal, x, a, b) = match self.node(index)? {
            BCurve { nurbs, .. } => return self.nurbs_curve(nurbs),
            Circle {
                center,
                normal,
                x_axis,
                radius,
                ..
            } => (center, normal, x_axis, radius, radius),
            Ellipse {
                center,
                normal,
                x_axis,
                major_radius,
                minor_radius,
                ..
            } => (center, normal, x_axis, major_radius, minor_radius),
            _ => return Err(unsupported()),
        };
        let n = Vec3::from(normal);
        let centre = Vec3::from(center);
        let x = Vec3::from(x);
        let y = n.cross(x);
        // Scale a rational unit circle in its own frame.
        let circle = openkernel_geom::Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.)
            .map_err(|_| unsupported())?;
        let unit = NurbsCurve::circle(&circle).map_err(|_| unsupported())?;
        let points = unit
            .points()
            .iter()
            .map(|p| centre + x * (a * p.x) + y * (b * p.y))
            .collect();
        NurbsCurve::new(
            2,
            unit.knots().clone(),
            points,
            unit.weights().map(|w| w.to_vec()),
        )
        .and_then(|c| c.with_periodic(true))
        .map_err(|_| unsupported())
    }

    // Bound the projections of closed rims on the supplied vector. Positive weights put
    // a spline inside its pole hull. For conics the projected radius is
    // bounded by the major radius times the length of the vector in the plane.
    fn rim_bounds(&self, curve: Index, d: Vec3) -> Result<(f64, f64)> {
        let (centre, normal, r) = match self.node(curve)? {
            Circle {
                center,
                normal,
                radius,
                ..
            } => (center, normal, radius),
            Ellipse {
                center,
                normal,
                major_radius,
                ..
            } => (center, normal, major_radius),
            BCurve { nurbs, .. } => return Ok(extremes(&self.nurbs_curve(nurbs)?, d)),
            _ => return Err(unsupported()),
        };
        let mid = Vec3::from(centre).dot(d);
        let delta = Vec3::from(normal).cross(d).norm() * r;
        Ok((mid - delta, mid + delta))
    }

    pub(super) fn ruled(&self, owner: Index, profile: Index, d: Vec3) -> Result<Surface> {
        let c = self.profile(profile)?;
        if !c.is_periodic() {
            return Err(unsupported());
        }
        let Face {
            mut loops,
            next_on_surface: 0,
            previous_on_surface: 0,
            ..
        } = self.node(owner)?
        else {
            return Err(unsupported());
        };
        // For planar sections choose the normal so the parameter
        // bounds coincide with the physical end caps even if D is oblique.
        let n = match self.node(profile)? {
            Circle { normal, .. } | Ellipse { normal, .. } => Vec3::from(normal),
            _ => c
                .points()
                .windows(3)
                .find_map(|p| (p[1] - p[0]).cross(p[2] - p[0]).normalized())
                .ok_or_else(unsupported)?,
        };
        if n.dot(d).abs() <= tol::ANGULAR {
            return Err(unsupported());
        }
        let project = n / n.dot(d);
        let Body { resolution, .. } = self.node(1)? else {
            return Err(unsupported());
        };
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for _ in 0..2 {
            let Loop { fin, next, .. } = self.node(loops)? else {
                return Err(unsupported());
            };
            let Fin {
                edge,
                vertex: 0,
                next: again,
                ..
            } = self.node(fin)?
            else {
                return Err(unsupported());
            };
            if again != fin {
                return Err(unsupported());
            }
            let Edge { curve, .. } = self.node(edge)? else {
                return Err(unsupported());
            };
            let (a, b) = self.rim_bounds(curve, project)?;
            if b - a > resolution {
                return Err(unsupported());
            }
            low = low.min(a);
            high = high.max(b);
            loops = next;
        }
        if loops != 0 {
            return Err(unsupported());
        }
        let (a, b) = extremes(&c, project);
        // v = (P-C(u))·n/(D·n). Conservative end bounds also cover oblique profiles.
        let (lo, hi) = (low - b, high - a);
        if hi - lo <= resolution || b - a > resolution {
            return Err(unsupported());
        }
        let u = NurbsDirection {
            degree: c.degree(),
            knots: c.knots().clone(),
            count: c.points().len(),
        };
        let v = NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, lo, hi).map_err(|_| unsupported())?,
            count: 2,
        };
        let poles = c
            .points()
            .iter()
            .flat_map(|&p| [p + d * lo, p + d * hi])
            .collect();
        let weights = c
            .weights()
            .map(|ws| ws.iter().flat_map(|&w| [w, w]).collect());
        NurbsSurface::new(u, v, poles, weights)
            .and_then(|s| s.with_periodic(true, false))
            .map(Surface::Nurbs)
            .map_err(|_| unsupported())
    }
}

fn extremes(c: &NurbsCurve, d: Vec3) -> (f64, f64) {
    c.points()
        .iter()
        .map(|p| p.dot(d))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| {
            (a.min(t), b.max(t))
        })
}
