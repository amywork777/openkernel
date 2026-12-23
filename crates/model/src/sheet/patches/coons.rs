//! Exact rational classical Coons patches with positive denominator products.
use super::{bad, direction, Body, KnotVector, ModelError, NurbsCurve, NurbsSurface, Vec3};
use crate::sheet::compatible_curves;

// Multiply a polynomial spline by its parameter, span by span. On [a,b],
// the degree-(p+1) Bezier coefficient is
// (1-i/(p+1))*a*w_i + (i/(p+1))*b*w_(i-1).
// Keeping full internal multiplicity avoids fitting or knot removal. The
// represented function retains the original product's actual continuity.
fn parameter_product(weight: &NurbsCurve) -> Result<NurbsCurve, ModelError> {
    let degree = weight.degree() + 1;
    let (values, _) = weight.knots().distinct();
    let mut points = Vec::new();
    for (span, interval) in values.windows(2).enumerate() {
        let piece = weight.restricted(interval[0], interval[1])?;
        for i in usize::from(span != 0)..=degree {
            let t = i as f64 / degree as f64;
            let mut point = Vec3::ZERO;
            if i < degree {
                point += piece.points()[i] * ((1. - t) * interval[0]);
            }
            if i > 0 {
                point += piece.points()[i - 1] * (t * interval[1]);
            }
            points.push(point);
        }
    }
    let repeats: Vec<_> = (0..values.len())
        .map(|i| degree + usize::from(i == 0 || i + 1 == values.len()))
        .collect();
    Ok(NurbsCurve::new(
        degree,
        KnotVector::from_distinct(&values, &repeats)?,
        points,
        None,
    )?)
}

// Polynomial vector numerator and scalar denominator (stored in x).
// Normalization removes arbitrary global homogeneous boundary scaling.
pub(in crate::sheet) fn homogeneous(curve: &NurbsCurve) -> Result<[NurbsCurve; 2], ModelError> {
    let mut weights = curve
        .weights()
        .map_or_else(|| vec![1.; curve.points().len()], <[f64]>::to_vec);
    let maximum = weights.iter().copied().fold(0., f64::max);
    for w in &mut weights {
        *w /= maximum;
    }
    let polynomial = |points| NurbsCurve::new(curve.degree(), curve.knots().clone(), points, None);
    Ok([
        polynomial(
            curve
                .points()
                .iter()
                .zip(&weights)
                .map(|(p, w)| *p * *w)
                .collect(),
        )?,
        polynomial(weights.iter().map(|w| Vec3::X * *w).collect())?,
    ])
}

// Exact Bernstein multiplication on every common span. The second operand
// is scalar, stored in x. Full internal multiplicity preserves the function
// without fitting, knot removal or a claim of promoted continuity.
pub(in crate::sheet) fn product(
    vector: &NurbsCurve,
    scalar: &NurbsCurve,
) -> Result<NurbsCurve, ModelError> {
    let pair = compatible_curves(&[vector.clone(), scalar.clone()])?;
    let p = pair[0].degree();
    let degree = 2 * p;
    let choose = |n: usize, k: usize| {
        (0..k.min(n - k)).fold(1., |value, i| value * (n - i) as f64 / (i + 1) as f64)
    };
    let (values, _) = pair[0].knots().distinct();
    let mut points = Vec::new();
    for (span, interval) in values.windows(2).enumerate() {
        let a = pair[0].restricted(interval[0], interval[1])?;
        let b = pair[1].restricted(interval[0], interval[1])?;
        for k in usize::from(span != 0)..=degree {
            let mut point = Vec3::ZERO;
            for i in k.saturating_sub(p)..=k.min(p) {
                let j = k - i;
                point += a.points()[i]
                    * (b.points()[j].x * choose(p, i) * choose(p, j) / choose(degree, k));
            }
            points.push(point);
        }
    }
    let repeats: Vec<_> = (0..values.len())
        .map(|i| degree + usize::from(i == 0 || i + 1 == values.len()))
        .collect();
    Ok(NurbsCurve::new(
        degree,
        KnotVector::from_distinct(&values, &repeats)?,
        points,
        None,
    )?)
}

// N0,N1,W,t*W in one exact polynomial space. Keep the smaller existing
// space for shared denominators. Otherwise use N0*W1,N1*W0,W0*W1.
fn fields(first: &NurbsCurve, second: &NurbsCurve) -> Result<Vec<NurbsCurve>, ModelError> {
    let pair = compatible_curves(&[first.over(0., 1.)?, second.over(0., 1.)?])?;
    let [n0, w0] = homogeneous(&pair[0])?;
    let [n1, w1] = homogeneous(&pair[1])?;
    let shared = w0
        .points()
        .iter()
        .zip(w1.points())
        .all(|(a, b)| (a.x - b.x).abs() <= 64. * f64::EPSILON * a.x.max(b.x));
    let (n0, n1, weight) = if shared {
        // Match the original shared-denominator construction, including its
        // relative roundoff allowance on aligned weights.
        let n1 = NurbsCurve::new(
            pair[1].degree(),
            pair[1].knots().clone(),
            pair[1]
                .points()
                .iter()
                .zip(w0.points())
                .map(|(p, w)| *p * w.x)
                .collect(),
            None,
        )?;
        (n0, n1, w0)
    } else {
        (product(&n0, &w1)?, product(&n1, &w0)?, product(&w0, &w1)?)
    };
    let parameter = parameter_product(&weight)?;
    Ok(compatible_curves(&[n0, n1, weight, parameter])?)
}

// A rational curve can acquire a nonconstant homogeneous factor without
// changing its geometry, so comparing aligned weights is insufficient here.
// Bound the entire polynomial cross-product Nw*Wa-Na*Ww by its control hull,
// then divide by a positive lower bound for Ww*Wa. No sampled-only check.
pub(in crate::sheet) fn check_boundary(
    wanted: &NurbsCurve,
    actual: NurbsCurve,
) -> Result<(), ModelError> {
    let aligned = compatible_curves(&[wanted.over(0., 1.)?, actual])?;
    let [nw, ww] = homogeneous(&aligned[0])?;
    let [na, wa] = homogeneous(&aligned[1])?;
    let cross = compatible_curves(&[product(&nw, &wa)?, product(&na, &ww)?])?;
    let lower = |w: &NurbsCurve| w.points().iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let denominator = lower(&ww) * lower(&wa);
    let error = cross[0]
        .points()
        .iter()
        .zip(cross[1].points())
        .map(|(a, b)| a.distance(*b))
        .fold(0., f64::max);
    let bound = error / denominator;
    if denominator <= 0. || !bound.is_finite() || bound > 1e-8 {
        return Err(bad("Coons whole-boundary residual exceeds tolerance"));
    }
    Ok(())
}

pub(super) fn boundary_sheet(
    bottom: &NurbsCurve,
    right: &NurbsCurve,
    top: &NurbsCurve,
    left: &NurbsCurve,
) -> Result<Body, ModelError> {
    if [bottom, right, top, left]
        .iter()
        .any(|c| c.is_periodic() || c.is_closed())
    {
        return Err(bad("rational Coons boundaries must be open"));
    }
    let u = fields(bottom, top)?;
    let v = fields(left, right)?;
    let endpoints = |c: &NurbsCurve| [c.point(c.domain().low), c.point(c.domain().high)];
    let [a, b] = endpoints(bottom);
    let [c, d] = endpoints(top);
    let [la, lc] = endpoints(left);
    let [rb, rd] = endpoints(right);
    if [a, b, c, d]
        .iter()
        .zip([la, rb, lc, rd])
        .any(|(p, q)| p.distance(q) > 1e-9)
    {
        return Err(bad("boundary corners do not meet"));
    }
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for i in 0..u[0].points().len() {
        let wu = u[2].points()[i].x;
        let tu = u[3].points()[i].x;
        for j in 0..v[0].points().len() {
            let wv = v[2].points()[j].x;
            let tv = v[3].points()[j].x;
            let numerator = u[0].points()[i] * (wv - tv)
                + u[1].points()[i] * tv
                + v[0].points()[j] * (wu - tu)
                + v[1].points()[j] * tu
                - a * ((wu - tu) * (wv - tv))
                - b * (tu * (wv - tv))
                - c * ((wu - tu) * tv)
                - d * (tu * tv);
            let weight = wu * wv;
            points.push(numerator / weight);
            weights.push(weight);
        }
    }
    let surface = NurbsSurface::new(direction(&u[0]), direction(&v[0]), points, Some(weights))?;
    for (wanted, actual) in [bottom, right, top, left].into_iter().zip([
        surface.iso_curve(true, 0.)?,
        surface.iso_curve(false, 1.)?,
        surface.iso_curve(true, 1.)?,
        surface.iso_curve(false, 0.)?,
    ]) {
        check_boundary(wanted, actual)?;
    }
    super::sheet(surface)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_boundary_bound_accepts_homogeneous_factors_but_rejects_interior_motion() {
        let wanted = NurbsCurve::segment(Vec3::ZERO, Vec3::X).unwrap();
        // (t,0,0) represented with denominator 1+t, in quadratic Bernstein form.
        let actual = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::ZERO, Vec3::X / 3., Vec3::X],
            Some(vec![1., 1.5, 2.]),
        )
        .unwrap();
        check_boundary(&wanted, actual.clone()).unwrap();
        let mut points = actual.points().to_vec();
        points[1].y = 1e-3;
        let changed = NurbsCurve::new(
            actual.degree(),
            actual.knots().clone(),
            points,
            actual.weights().map(<[f64]>::to_vec),
        )
        .unwrap();
        assert_eq!(wanted.point(0.), changed.point(0.));
        assert_eq!(wanted.point(1.), changed.point(1.));
        assert!(check_boundary(&wanted, changed).is_err());
    }
}
