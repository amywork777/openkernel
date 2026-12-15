//! Empirical public measurement model for tolerant full circles. Never
//! used by the Boolean solver, interchange, or physical mass integrals.
use super::*;
use crate::{mass_properties, MassError};
use openkernel_geom::Circle;
use std::f64::consts::{PI, TAU};

/// A volume, area and centroid reading for comparison with a CAD system.
/// Use [mass_properties] for analytic integration and inertia.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurements {
    pub volume: f64,
    pub area: f64,
    pub centre: Vec3,
    /// Number of complete cylindrical spans using the empirical trim model.
    pub estimated_spans: usize,
}

impl BooleanMode {
    /// Measure a solid using this mode's reporting policy. The default
    /// returns [mass_properties] values. ParasolidCompat estimates how
    /// public measurements of certain tolerant circular rims differ from
    /// those integrals. See OFFLINE.md for calibration data and limitations.
    pub fn measure(self, body: &Body) -> Result<Measurements, MassError> {
        let mass = mass_properties(body)?;
        let base = Measurements {
            volume: mass.volume,
            area: mass.area,
            centre: mass.centre,
            estimated_spans: 0,
        };
        if self == Self::Exact
            || !standard(body)
            || mass.volume <= 0.
            || !body
                .edges()
                .any(|e| body.edge(e).tolerance.is_some() && body.edge_ends(e).is_none())
        {
            return Ok(base);
        }
        let mut estimate = base;
        let mut first = Vec3::ZERO;
        for face in body.faces() {
            if let Some(d) = span(body, face, base.centre) {
                estimate.volume += d.volume;
                estimate.area += d.area;
                first += d.first;
                estimate.estimated_spans += 1;
            }
        }
        if estimate.volume <= 0. || estimate.area <= 0. {
            return Ok(base);
        }
        estimate.centre += first / estimate.volume;
        Ok(estimate)
    }
}

struct Change {
    volume: f64,
    area: f64,
    first: Vec3,
}

// A full wall loop and the same edge seen from its adjacent planar cap.
fn trims(body: &Body, fin: openkernel_topo::FinId) -> Option<(Circle, Circle)> {
    let edge = body.fin(fin).edge;
    if body.edge_ends(edge).is_some() {
        return None;
    }
    let [a, b] = body.edge(edge).fins[..] else {
        return None;
    };
    let other = if a == fin { b } else { a };
    let cap = body.fin_face(other);
    let Surface::Plane(p) = body.surface(body.face(cap).surface?).def.as_basic()? else {
        return None;
    };
    let trace = |i| {
        let (Curve::Circle(c), _) = body.fin_curve(i).or_else(|| body.edge_curve(edge))? else {
            return None;
        };
        Some(*c)
    };
    let (wall, rim) = (trace(fin)?, trace(other)?);
    if p.normal.cross(rim.normal).norm() > tol::ANGULAR
        || (rim.centre - p.point).dot(p.normal).abs() > tol::LINEAR
        || wall.normal.cross(rim.normal).norm() > tol::ANGULAR
    {
        return None;
    }
    Some((wall, rim))
}

fn span(body: &Body, face: FaceId, origin: Vec3) -> Option<Change> {
    let Surface::Cylinder(c) = body.surface(body.face(face).surface?).def.as_basic()? else {
        return None;
    };
    let [a, b] = body.face(face).loops[..] else {
        return None;
    };
    let pair = |l| {
        let [fin] = body.loop_(l).fins()[..] else {
            return None;
        };
        let (wall, rim) = trims(body, fin)?;
        if !tol::same_length(wall.radius, c.radius)
            || wall.normal.cross(c.axis).norm() > tol::ANGULAR
            || [wall, rim]
                .iter()
                .any(|t| (t.centre - c.point).cross(c.axis).norm() > tol::LINEAR)
        {
            return None;
        }
        Some((wall, rim))
    };
    let ((wa, ca), (wb, cb)) = (pair(a)?, pair(b)?);
    let h = ca.centre.distance(cb.centre);
    if h < 10. * BAND {
        return None;
    }
    let z = (cb.centre - ca.centre) / h;
    let mid = ca.centre.lerp(cb.centre, 0.5);
    let offset = wa.centre - ca.centre;
    if offset.distance(wb.centre - cb.centre) > tol::LINEAR {
        return None;
    }
    let r = c.radius;
    let sign = body.face_orientation(face)?.sign();
    let radial = [ca.radius - r, cb.radius - r];
    if offset.norm() < tol::LINEAR && sign < 0. {
        // One end has retained an outer imprint. The radial calibration
        // uses the midpoint of the two observed coarse area errors.
        let cap = match radial {
            [x, y] if x.abs() < tol::LINEAR && (tol::LINEAR..BAND).contains(&y) => cb,
            [x, y] if y.abs() < tol::LINEAR && (tol::LINEAR..BAND).contains(&x) => ca,
            _ => return None,
        };
        let area = -PI * cap.radius.powi(2) * 198.5e-6;
        // The residual after midplane flux scales with the missing
        // annulus times its radius. Estimated on a radial gap sweep.
        let annulus = PI * (cap.radius * cap.radius - r * r) - area;
        return Some(Change {
            area,
            volume: area * h / 6. + 0.004 * cap.radius * annulus,
            first: (cap.centre - origin) * (area * h / 8.),
        });
    }
    if !(tol::LINEAR..BAND).contains(&offset.norm()) || radial.iter().any(|d| d.abs() > tol::LINEAR)
    {
        return None;
    }
    // Equal axial offsets at both ends. Infer coarse or refined
    // integration from projected radial excursion and axial displacement.
    let budget = (2. * offset.norm()).clamp(BAND / 2., BAND);
    let disk = sign * PI * r * r;
    let cap = |step: f64| {
        let excursion = (r * 222e-6).hypot(step.max(0.));
        disk * if excursion < budget {
            199.8e-6
        } else {
            12.2e-6
        }
    };
    let (lower, upper) = (cap(offset.dot(z)), cap(-offset.dot(z)));
    let wall = -0.14e-6 * TAU * r * h;
    let volume = ((lower + upper) * h / 2. + sign * r * wall) / 3.;
    // The cap lever arms are +/-h/2. The analytic first moment
    // already includes the axial displacement of the wall.
    let first = (mid - origin) * (((lower + upper) * h / 2. + sign * r * wall) / 4.)
        + z * ((upper - lower) * h * h / 16.);
    Some(Change {
        area: lower + upper + wall,
        volume,
        first,
    })
}
