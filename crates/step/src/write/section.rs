//! Convert planar cuts along a B-surface parameter line to STEP curves.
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
