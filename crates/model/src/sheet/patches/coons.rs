//! Exact rational classical Coons patches with paired shared denominators.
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

// Polynomial numerators N0,N1, shared denominator W, and t*W, all in one
// exact spline space. Normalizing the common weights makes the construction
// invariant under a boundary's global homogeneous weight scaling.
fn fields(first: &NurbsCurve, second: &NurbsCurve) -> Result<Vec<NurbsCurve>, ModelError> {
    let pair = super::blend_fields(&[first.clone(), second.clone()])?;
    let mut weights = pair[0]
        .weights()
        .map_or_else(|| vec![1.; pair[0].points().len()], <[f64]>::to_vec);
    let maximum = weights.iter().copied().fold(0., f64::max);
    for w in &mut weights {
        *w /= maximum;
    }
    let polynomial =
        |points| NurbsCurve::new(pair[0].degree(), pair[0].knots().clone(), points, None);
    let numerator = |c: &NurbsCurve| {
        polynomial(
            c.points()
                .iter()
                .zip(&weights)
                .map(|(p, w)| *p * *w)
                .collect(),
        )
    };
    let weight = polynomial(weights.iter().map(|w| Vec3::X * *w).collect())?;
    let product = parameter_product(&weight)?;
    Ok(compatible_curves(&[
        numerator(&pair[0])?,
        numerator(&pair[1])?,
        weight,
        product,
    ])?)
}

// Positive rational bases give a whole-curve residual bound after exact
// alignment. Check every control and relative weight, not selected samples.
fn check_boundary(wanted: &NurbsCurve, actual: NurbsCurve) -> Result<(), ModelError> {
    let aligned = compatible_curves(&[wanted.over(0., 1.)?, actual])?;
    let (wanted, actual) = (&aligned[0], &aligned[1]);
    let weight = |c: &NurbsCurve, i| c.weights().map_or(1., |w| w[i]);
    let normalization = weight(actual, 0) / weight(wanted, 0);
    let mut error: f64 = 0.;
    let mut reach: f64 = 0.;
    let mut relative: f64 = 0.;
    for (i, (a, b)) in wanted.points().iter().zip(actual.points()).enumerate() {
        error = error.max(a.distance(*b));
        reach = reach.max(a.distance(wanted.points()[0]));
        relative =
            relative.max((weight(actual, i) / (weight(wanted, i) * normalization) - 1.).abs());
    }
    let bound = error + 2. * reach * relative / (1. - relative);
    if relative >= 1. || !bound.is_finite() || bound > 1e-8 {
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
