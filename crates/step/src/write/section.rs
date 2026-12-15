//! Convert conic sections and planar cuts along B-surface parameter lines to STEP.
//! Use the surface's exact control net, never an interpolant of the chart.
use openkernel_geom::{Curve, IntersectionCurve, KnotVector, NurbsCurve, NurbsSurface, Plane};
use openkernel_math::Vec3;

// At fixed v the new homogeneous poles are the rows evaluated at v.
// At fixed u use columns. Evaluate the denominator as an ordinary
// polynomial spline so unequal weights in both directions survive.
fn section(s: &NurbsSurface, fixed_u: bool, t: f64) -> Option<NurbsCurve> {
    let (nu, nv) = s.counts();
    let (count, along, degree, knots, other_degree, other_knots, periodic) = if fixed_u {
        (
            nv,
            nu,
            s.u_degree(),
            s.u_knots(),
            s.v_degree(),
            s.v_knots(),
            s.is_periodic().1,
        )
    } else {
        (
            nu,
            nv,
            s.v_degree(),
            s.v_knots(),
            s.u_degree(),
            s.u_knots(),
            s.is_periodic().0,
        )
    };
    let mut points = Vec::with_capacity(count);
    let mut weights = s.weights().map(|_| Vec::with_capacity(count));
    for i in 0..count {
        let index = |j| if fixed_u { j * nv + i } else { i * nv + j };
        let controls = (0..along).map(|j| s.points()[index(j)]).collect();
        let w = s
            .weights()
            .map(|w| (0..along).map(|j| w[index(j)]).collect::<Vec<_>>());
        if let (Some(held), Some(out)) = (&w, &mut weights) {
            let values = held.iter().map(|&x| Vec3::X * x).collect();
            let denominator = NurbsCurve::new(degree, knots.clone(), values, None).ok()?;
            out.push(denominator.point(t).x);
        }
        let row = NurbsCurve::new(degree, knots.clone(), controls, w).ok()?;
        points.push(row.point(t));
    }
    NurbsCurve::new(other_degree, other_knots.clone(), points, weights)
        .ok()?
        .with_periodic(periodic)
        .ok()
}

fn reverse(c: &NurbsCurve) -> Option<NurbsCurve> {
    // Negating the parameter avoids adding a large shift to tiny knot spans.
    let knots = KnotVector::new(c.knots().as_slice().iter().rev().map(|&k| -k).collect()).ok()?;
    let points = c.points().iter().rev().copied().collect();
    let weights = c.weights().map(|ws| ws.iter().rev().copied().collect());
    NurbsCurve::new(c.degree(), knots, points, weights)
        .ok()?
        .with_periodic(c.is_periodic())
        .ok()
}

pub(super) fn planar(
    s: &NurbsSurface,
    plane: &Plane,
    chart: &IntersectionCurve,
    res: f64,
) -> Option<Curve> {
    let start = chart.chart()[0];
    let (u, v) = s.parameters_of(start.point);
    for (fixed_u, t) in [(false, v), (true, u)] {
        let curve = section(s, fixed_u, t)?;
        // With positive weights the whole section is in the slab
        // if every pole is. Other charts still require a space curve.
        if curve
            .points()
            .iter()
            .any(|&p| (p - plane.point).dot(plane.normal).abs() > res)
            || (chart.is_closed() && !curve.is_periodic())
        {
            continue;
        }
        let d = curve.derivs(curve.parameter_of(start.point)).d1;
        let curve = if d.dot(start.tangent) < 0. {
            reverse(&curve)?
        } else {
            curve
        };
        return Some(Curve::Nurbs(curve));
    }
    None
}

// Write the equation in the cutting plane, x along the projection of
// the axis. At the axis crossing let r be the radius and k the slope.
// (c²-k²s²)x² + 2rks x + y² = r², c and s from the plane normal.
// Completing the square gives a bounded ellipse only for positive D.
pub(super) fn cone(
    q: &openkernel_geom::Cone,
    p: &Plane,
    branch: &IntersectionCurve,
    res: f64,
) -> Option<Curve> {
    use openkernel_geom::{Circle, Ellipse, Line};
    let start = branch.chart()[0];
    let c = p.normal.dot(q.axis);
    let s = p.normal.cross(q.axis).norm();
    let delta = p.point - q.point;
    let offset = delta.dot(p.normal);
    let eps = 8. * f64::EPSILON;
    if c.abs() <= eps {
        // A plane parallel to the axis cuts one hyperbola on the
        // positive sheet. Relative to the projected apex its coordinates
        // are h sinh(t) across the plane and h cosh(t) / slope along
        // the axis. The homogeneous middle pole uses the mean parameter
        // and weight cosh(half span). Recover the span in chart order.
        if offset.abs() > (eps * delta.norm().max(q.radius)).min(res) {
            let h = offset.abs();
            if h <= res {
                return None;
            }
            let across = q.axis.cross(p.normal).normalized()?;
            let origin = q.point + p.normal * offset
                - q.axis * (q.radius * q.cos_half_angle / q.sin_half_angle);
            return crate::hyperbola::span(
                origin,
                q.axis * (h * q.cos_half_angle / q.sin_half_angle),
                across * h,
                [start.point, branch.chart().last()?.point],
                res,
            );
        }
        // A plane through the axis contains two generators. Each
        // regular branch stays on its own side of the apex.
        let cross = q.axis.cross(p.normal).normalized()?;
        let radial = cross * (start.point - q.point).dot(cross).signum();
        let dir = q.axis * q.cos_half_angle + radial * q.sin_half_angle;
        let line = Line::new(
            q.point + radial * q.radius,
            dir * dir.dot(start.tangent).signum(),
        )
        .ok()?;
        return Some(Curve::Line(line));
    }
    let k = q.sin_half_angle / q.cos_half_angle;
    let d = ((c.abs() - k * s) * (c.abs() + k * s)).min(1.);
    if d <= eps {
        return None;
    }
    let h = offset / c;
    let r = q.radius + k * h;
    if r <= 0. {
        return None;
    }
    let origin = q.point + q.axis * h;
    let normal_at = |centre| {
        p.normal
            * (start.point - centre)
                .cross(start.tangent)
                .dot(p.normal)
                .signum()
    };
    if s <= eps {
        let x = (start.point - origin).normalized()?;
        return Some(Curve::Circle(
            Circle::new(origin, normal_at(origin), x, r).ok()?,
        ));
    }
    let major = p.normal.cross(q.axis.cross(p.normal)).normalized()?;
    let centre = origin + major * (r * k * s / d);
    let scale = r * c.abs();
    Some(Curve::Ellipse(
        Ellipse::new(
            centre,
            normal_at(centre),
            major,
            scale / d,
            scale / d.sqrt(),
        )
        .ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::NurbsDirection;

    #[test]
    fn unequal_weights_survive_fixing_either_parameter_and_reversing() {
        let u = NurbsDirection {
            degree: 2,
            count: 4,
            knots: KnotVector::from_distinct(&[1., 1.2, 2.], &[3, 1, 3]).unwrap(),
        };
        let v = NurbsDirection {
            degree: 1,
            count: 3,
            knots: KnotVector::from_distinct(&[-5., -4., -2.], &[2, 1, 2]).unwrap(),
        };
        let points = (0..12)
            .map(|i| Vec3::new((i / 3) as f64, (i % 3) as f64, ((i * 7) % 5) as f64))
            .collect();
        let weights = (0..12).map(|i| 0.25 + ((i * 5) % 7) as f64).collect();
        let s = NurbsSurface::new(u, v, points, Some(weights)).unwrap();
        for (fixed_u, t) in [(true, 1.15), (false, -3.75)] {
            let c = section(&s, fixed_u, t).unwrap();
            let backwards = reverse(&c).unwrap();
            assert!(c.is_rational());
            for k in 0..=64 {
                let f = k as f64 / 64.;
                let x = c.domain().at(f);
                let p = if fixed_u {
                    s.point(t, x)
                } else {
                    s.point(x, t)
                };
                assert!(p.distance(c.point(x)) < 1e-12);
                assert!(p.distance(backwards.point(-x)) < 1e-12);
            }
        }
    }
}
