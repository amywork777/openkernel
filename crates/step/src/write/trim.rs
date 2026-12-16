//! Convert an explicit spline interval to a bounded STEP spline.
//! Only the edge's own path should survive, including for a basis
//! that visits an endpoint more than once.
use crate::{Error, Result};
use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve, SpCurve, TrimmedCurve};
use openkernel_math::Vec3;

fn invalid() -> Error {
    Error::Unsupported("cannot isolate STEP spline interval".into())
}

fn slice(c: &NurbsCurve, low: f64, high: f64) -> Result<NurbsCurve> {
    let domain = c.domain();
    if !(domain.low <= low && low < high && high <= domain.high) {
        return Err(invalid());
    }
    if low == domain.low && high == domain.high {
        return Ok(c.clone());
    }
    let mut net = c.clone();
    let p = net.degree();
    // At multiplicity p the two spans share a single control point.
    for t in [low, high] {
        let count = net.knots().as_slice().iter().filter(|&&k| k == t).count();
        for _ in count..p {
            net = net.insert_knot(t).map_err(|_| invalid())?;
        }
    }
    let k = net.knots().as_slice();
    let after = k.partition_point(|&x| x <= low);
    let before = k.partition_point(|&x| x < high);
    let poles = after - p - 1..before;
    let mut knots = vec![low; p + 1];
    knots.extend_from_slice(&k[after..before]);
    knots.resize(knots.len() + p + 1, high);
    NurbsCurve::new(
        p,
        KnotVector::new(knots).map_err(|_| invalid())?,
        net.points()[poles.clone()].to_vec(),
        net.weights().map(|w| w[poles].to_vec()),
    )
    .map_err(|_| invalid())
}

// A periodic interval crossing the seam consists of two clamped
// pieces. Share the endpoint and give the interior join multiplicity
// p. Uniform scaling of one piece's weights leaves its locus and
// parametrisation unchanged.
fn segment(
    c: &NurbsCurve,
    low: f64,
    high: f64,
    support: Option<&openkernel_geom::Surface>,
) -> Result<NurbsCurve> {
    let d = c.domain();
    if high <= d.high {
        return slice(c, low, high);
    }
    // A closed space curve can have different UV endpoints. Only
    // translate the second piece by whole support periods. Other
    // discontinuities (such as switches of chart at a pole) need
    // separate representations.
    let shift = if c.is_closed() {
        openkernel_math::Vec3::ZERO
    } else {
        let s = support.ok_or_else(invalid)?;
        let delta = c.point(d.high) - c.point(d.low);
        let wrap = |x: f64, p: Option<f64>| p.map_or(0., |w| w * (x / w).round());
        let step = openkernel_math::Vec3::new(
            wrap(delta.x, s.u_range().period()),
            wrap(delta.y, s.v_range().period()),
            0.,
        );
        if step.distance(delta) > 64. * f64::EPSILON * delta.norm().max(1.) {
            return Err(invalid());
        }
        step
    };
    let left = slice(c, low, d.high)?;
    let right = slice(c, d.low, d.low + (high - d.high))?;
    let p = c.degree();
    let mut points = left.points().to_vec();
    points.extend(right.points()[1..].iter().map(|p| *p + shift));
    let weights = match (left.weights(), right.weights()) {
        (Some(a), Some(b)) => {
            let scale = a.last().unwrap() / b[0];
            let mut w = a.to_vec();
            w.extend(b[1..].iter().map(|x| x * scale));
            Some(w)
        }
        (None, None) => None,
        _ => return Err(invalid()),
    };
    let mut k = left.knots().as_slice().to_vec();
    k.pop();
    k.extend(
        right.knots().as_slice()[p + 1..]
            .iter()
            .map(|x| d.high + (x - d.low)),
    );
    NurbsCurve::new(
        p,
        KnotVector::new(k).map_err(|_| invalid())?,
        points,
        weights,
    )
    .map_err(|_| invalid())
}

pub(super) fn extract(trim: &TrimmedCurve) -> Result<Curve> {
    let r = trim.interval();
    let range = trim.basis().range();
    if trim.is_whole() {
        return Ok(trim.basis().clone());
    }
    let interval = range.interval;
    let (low, high) = if let Some(period) = range.period() {
        let lo = interval.low + (r.low - interval.low).rem_euclid(period);
        (lo, lo + r.length())
    } else {
        (interval.clamp(r.low), interval.clamp(r.high))
    };
    match trim.basis() {
        Curve::Nurbs(c) => Ok(Curve::Nurbs(segment(c, low, high, None)?)),
        Curve::Sp(sp) => {
            let uv = segment(sp.uv_curve(), low, high, Some(sp.surface()))?;
            let piece = SpCurve::new(sp.surface().clone(), uv).map_err(|_| invalid())?;
            Ok(Curve::Sp(piece))
        }
        _ => Err(invalid()),
    }
}

// An affine map of a rational circular arc is the exact ellipse arc. The
// parameter values agree at the arc segment ends, not between them; any
// accompanying UV trace must therefore follow the returned spline.
pub(super) fn ellipse_arc(ellipse: &Ellipse, low: f64, high: f64) -> Result<NurbsCurve> {
    let unit = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).map_err(|_| invalid())?;
    let arc = NurbsCurve::arc(&unit, low, high).map_err(|_| invalid())?;
    let points = arc
        .points()
        .iter()
        .map(|p| {
            ellipse.centre
                + ellipse.x_axis * (ellipse.major_radius * p.x)
                + ellipse.y_axis() * (ellipse.minor_radius * p.y)
        })
        .collect();
    NurbsCurve::new(
        arc.degree(),
        arc.knots().clone(),
        points,
        arc.weights().map(|w| w.to_vec()),
    )
    .map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{NurbsSurface, Surface};
    use openkernel_math::Vec3;

    #[test]
    fn periodic_surface_trim_can_cross_a_uv_seam() {
        let axis = NurbsCurve::segment(Vec3::X, Vec3::X + Vec3::Z).unwrap();
        let wall = NurbsSurface::revolve(&axis, Vec3::ZERO, Vec3::Z).unwrap();
        let end = wall.u_domain().high;
        let uv = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::Y, Vec3::new(end / 2., 1., 0.), Vec3::new(end, 1., 0.)],
            Some(vec![1., 0.75, 1.25]),
        )
        .unwrap();
        let sp = SpCurve::new(Surface::Nurbs(wall), uv).unwrap();
        assert!(sp.range().periodic);
        let t = TrimmedCurve::new(Curve::Sp(sp), 0.625, 1.375).unwrap();
        let piece = extract(&t).unwrap();
        for i in 0..=30 {
            let u = 0.625 + i as f64 / 40.;
            assert!(piece.point(u).distance(t.basis().point(u)) < 1e-11);
        }
    }
}
