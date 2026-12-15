//! Empirical public measurement model for complete cylindrical trims. Never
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
    /// Number of complete cylindrical spans using an empirical trim model.
    pub estimated_spans: usize,
}

impl BooleanMode {
    /// Measure a solid using this mode's reporting policy. The default
    /// returns [mass_properties] values. ParasolidCompat estimates how
    /// public measurements of circular and inclined rims differ from
    /// those integrals. See OFFLINE.md for calibration data and limitations.
    pub fn measure(self, body: &Body) -> Result<Measurements, MassError> {
        let mass = mass_properties(body)?;
        let base = Measurements {
            volume: mass.volume,
            area: mass.area,
            centre: mass.centre,
            estimated_spans: 0,
        };
        if self == Self::Exact || !standard(body) || mass.volume <= 0. {
            return Ok(base);
        }
        if !body.edges().any(|e| body.edge(e).tolerance.is_some()) {
            return Ok(inclined(body, base).unwrap_or(base));
        }
        if !body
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

// Two complete inclined sections of a right circular cylinder, optionally
// bored on axis. Use the change in slope to define a frame, independent
// of wall sense, cap order, or where the cylinder starts its parameters.
fn inclined(body: &Body, base: Measurements) -> Option<Measurements> {
    if body.vertices().next().is_some() || !(3..=4).contains(&body.faces().count()) {
        return None;
    }
    let mut walls = Vec::new();
    let mut caps = Vec::new();
    for id in body.faces() {
        match body.surface(body.face(id).surface?).def.as_basic()? {
            Surface::Plane(p) => caps.push(*p),
            Surface::Cylinder(c) => walls.push((*c, body.face_orientation(id)?.sign())),
            _ => return None,
        }
    }
    let [a, b] = caps[..] else { return None };
    walls.sort_by(|a, b| b.0.radius.total_cmp(&a.0.radius));
    let (outer, sign) = walls[0];
    let r = outer.radius;
    if sign < 0.
        || body.edges().count() != walls.len() * 2
        || body
            .edges()
            .any(|id| !matches!(body.edge_curve(id), Some((Curve::Ellipse(_), _))))
    {
        return None;
    }
    let rho = if let Some(&(bore, sense)) = walls.get(1) {
        if sense > 0.
            || bore.axis.cross(outer.axis).norm() > tol::ANGULAR
            || (bore.point - outer.point).cross(outer.axis).norm() > tol::LINEAR
        {
            return None;
        }
        bore.radius / r
    } else {
        0.
    };
    let meet = |plane: openkernel_geom::Plane| {
        let d = plane.normal.dot(outer.axis);
        if d.abs() < 0.5 {
            return None;
        }
        Some((
            plane.normal.dot(plane.point - outer.point) / d,
            outer.axis - plane.normal / d,
        ))
    };
    let (za, ga) = meet(a)?;
    let (zb, gb) = meet(b)?;
    let h = (zb - za).abs() / r;
    let t = ga.norm().min(gb.norm());
    let delta = (gb - ga) * (zb - za).signum();
    let s = delta.norm();
    // Stay within the observed range of nonparallel, aligned gradients.
    if ga.cross(gb).norm() > tol::ANGULAR
        || ga.dot(gb) <= 0.
        || !(0.2..=0.6).contains(&t)
        || !(0.18..=0.4).contains(&s)
        || !(s..=0.55).contains(&h)
        || (rho > 0. && !(0.25..=0.65).contains(&rho))
    {
        return None;
    }
    let downhill = -delta / s;
    let axial = outer.axis * (ga + gb).dot(downhill).signum();
    // On the archived paired observations the in-plane drift scales
    // with the second radial moment divided by the section thickness.
    // Coefficients in ppm, including a cubic term for steeper gradients.
    let shift = r * 1e-6 * (1. + rho * rho) * t * (1. + 12. * t * t) / h;
    let mut result = base;
    result.centre += (downhill + axial * 0.35) * shift;
    result.volume *= 1. - 0.20e-6;
    if rho == 0. {
        result.area *= 1. - 0.16e-6;
        result.volume -= base.volume * 2.6e-6 * (t * s).powi(2) / h;
    }
    result.estimated_spans = walls.len();
    Some(result)
}
