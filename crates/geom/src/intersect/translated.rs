//! Parallel tensor translations intersect along common ruling lines.
use super::{intersect_curve_surface, Curve, IntersectError, Line, Surface};
use crate::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
use openkernel_math::Vec3;

fn monotone(c: &NurbsCurve) -> bool {
    let first = c.derivative(c.domain().low).normalized();
    let last = c.derivative(c.domain().high).normalized();
    let mut axes = vec![
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        *c.points().last().unwrap() - c.points()[0],
    ];
    if let (Some(a), Some(b)) = (first, last) {
        axes.push(a + b);
    }
    axes.into_iter()
        .any(|axis| c.points().windows(2).all(|p| (p[1] - p[0]).dot(axis) > 0.))
}

/// Contact parameters of two spline profiles projected perpendicular to an
/// axis. Each projected control polygon must be strictly monotone in some
/// fixed direction, excluding multivalued nearest-point charts. Uses the
/// native numerical root solver; this is not an interval clearance proof.
/// Coincident or unsupported charts return `Singular`.
pub fn projected_spline_contacts(
    a: &NurbsCurve,
    b: &NurbsCurve,
    axis: Vec3,
    tolerance: f64,
) -> Result<Vec<(f64, f64)>, IntersectError> {
    let fail = || IntersectError::Singular;
    let axis = axis.normalized().ok_or_else(fail)?;
    if !(tolerance.is_finite() && tolerance > 0.) {
        return Err(IntersectError::BadWindow);
    }
    let origin = a.points()[0];
    let project = |c: &NurbsCurve| {
        NurbsCurve::new(
            c.degree(),
            c.knots().clone(),
            c.points()
                .iter()
                .map(|&p| {
                    let q = p - origin;
                    q - axis * q.dot(axis)
                })
                .collect(),
            c.weights().map(<[f64]>::to_vec),
        )
        .map_err(|_| fail())
    };
    let ca = project(a)?;
    let cb = project(b)?;
    if !monotone(&ca) || !monotone(&cb) {
        return Err(fail());
    }
    let extent = ca
        .points()
        .iter()
        .chain(cb.points())
        .map(|p| p.norm())
        .fold(tolerance * 100., f64::max);
    let support: Surface = NurbsSurface::new(
        NurbsDirection {
            degree: cb.degree(),
            knots: cb.knots().clone(),
            count: cb.points().len(),
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, -1., 1.).map_err(|_| fail())?,
            count: 2,
        },
        cb.points()
            .iter()
            .flat_map(|&p| [p - axis * extent, p + axis * extent])
            .collect(),
        cb.weights()
            .map(|w| w.iter().flat_map(|&w| [w, w]).collect()),
    )
    .map_err(|_| fail())?
    .into();
    let roots = intersect_curve_surface(&ca.clone().into(), ca.domain(), &support, tolerance * 0.1);
    if roots.lies_on {
        return Err(fail());
    }
    let mut contacts = Vec::new();
    for mut t in roots.parameters {
        let mut p = ca.point(t);
        for end in [ca.domain().low, ca.domain().high] {
            if p.distance(ca.point(end)) <= tolerance {
                t = end;
                p = ca.point(t);
            }
        }
        let Surface::Nurbs(n) = &support else {
            unreachable!()
        };
        let (mut s, _) = n.parameters_of(p);
        for end in [cb.domain().low, cb.domain().high] {
            if p.distance(cb.point(end)) <= tolerance {
                s = end;
            }
        }
        let refined = tangent_root(&ca, &cb, axis, (t, s), tolerance, extent);
        (t, s) = refined;
        if ca.point(t).distance(cb.point(s)) <= tolerance
            && !contacts.iter().any(|&(u, v)| {
                ca.point(u).distance(ca.point(t)) <= tolerance
                    && cb.point(v).distance(cb.point(s)) <= tolerance
            })
        {
            contacts.push((t, s));
        }
    }
    Ok(contacts)
}

// A multiple signed-distance root can have a tiny residual while lying far
// along the common tangent. Deflate it using equality along a fixed tangent
// and parallelism of the two curve tangents. This remains a numerical contact
// finder, not an exclusion or multiplicity certificate.
fn tangent_root(
    a: &NurbsCurve,
    b: &NurbsCurve,
    axis: Vec3,
    initial: (f64, f64),
    tolerance: f64,
    extent: f64,
) -> (f64, f64) {
    let (mut t, mut s) = initial;
    let (ta, tb) = (a.derivs(t), b.derivs(s));
    let (Some(direction), Some(other)) = (ta.d1.normalized(), tb.d1.normalized()) else {
        return initial;
    };
    if direction.cross(other).norm() > 1e-7 {
        return initial;
    }
    let radius = (tolerance * extent).sqrt();
    for _ in 0..64 {
        let (pa, pb) = (a.derivs(t), b.derivs(s));
        let f = (pa.point - pb.point).dot(direction);
        let g = pa.d1.cross(pb.d1).dot(axis);
        let (x, y) = (pa.d1.dot(direction), -pb.d1.dot(direction));
        let (c, d) = (pa.d2.cross(pb.d1).dot(axis), pa.d1.cross(pb.d2).dot(axis));
        let det = x * d - y * c;
        if det == 0. || !det.is_finite() {
            break;
        }
        let (dt, ds) = ((-f * d + y * g) / det, (-x * g + c * f) / det);
        if !(dt.is_finite() && ds.is_finite()) {
            break;
        }
        let (nt, ns) = (t + dt, s + ds);
        if nt < a.domain().low
            || nt > a.domain().high
            || ns < b.domain().low
            || ns > b.domain().high
            || a.point(nt).distance(ta.point) > radius
            || b.point(ns).distance(tb.point) > radius
        {
            break;
        }
        (t, s) = (nt, ns);
        if dt.abs() <= 16. * f64::EPSILON * a.domain().length()
            && ds.abs() <= 16. * f64::EPSILON * b.domain().length()
        {
            break;
        }
    }
    if a.point(t).distance(b.point(s)) <= tolerance {
        (t, s)
    } else {
        initial
    }
}

pub(super) fn intersections(a: &Surface, b: &Surface, tolerance: f64) -> Option<Vec<Curve>> {
    let (Surface::Nurbs(a), Surface::Nurbs(b)) = (a, b) else {
        return None;
    };
    let scale = a
        .points()
        .iter()
        .chain(b.points())
        .map(|p| p.norm())
        .fold(1., f64::max);
    let budget = (64. * f64::EPSILON * scale).min(0.01 * tolerance);
    let (ca, da, _) = a.translation_profile(budget)?;
    let (cb, db, _) = b.translation_profile(budget)?;
    let axis = da.normalized()?;
    if axis.cross(db.normalized()?).norm() > 64. * f64::EPSILON {
        return None;
    }
    let contacts = projected_spline_contacts(&ca, &cb, axis, tolerance).ok()?;
    let mut lines: Vec<Curve> = Vec::new();
    for (t, s) in contacts {
        let p = ca.point(t);
        let na = ca.derivative(t).cross(axis).normalized()?;
        let nb = cb.derivative(s).cross(axis).normalized()?;
        // SurfaceMeeting reports transverse branches. Tangent boundaries
        // remain ordinary coincident input edges in the topology arrangement.
        if na.cross(nb).norm() <= super::SINGULAR {
            continue;
        }
        if lines
            .iter()
            .any(|c| (c.point(0.) - p).cross(axis).norm() <= tolerance)
        {
            continue;
        }
        lines.push(Line::new(p, axis).ok()?.into());
    }
    Some(lines)
}
