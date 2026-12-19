//! Exact Gordon sums with one common positive denominator per curve family.
use super::{
    align, bad, crossing_grid, direction, homogeneous, product, sheet, transpose, Body, ModelError,
    NurbsCurve, NurbsDirection, NurbsSurface, Vec3,
};
use crate::sheet::{
    compatible_curves,
    lofting::{agree, normalized_weights, same_weights},
};

fn family(curves: &[NurbsCurve]) -> Result<Vec<NurbsCurve>, ModelError> {
    if curves.iter().any(|c| c.is_closed() || c.is_periodic()) {
        return Err(bad("rational network curves must be open"));
    }
    let curves = curves
        .iter()
        .map(|c| c.over(0., 1.))
        .collect::<Result<Vec<_>, _>>()?;
    let curves = compatible_curves(&curves)?;
    if curves[1..].iter().any(|c| !same_weights(&curves[0], c)) {
        return Err(ModelError::Unsupported(
            "rational network families require proportional aligned weights",
        ));
    }
    let weights = normalized_weights(&curves[0]);
    curves
        .iter()
        .map(|c| {
            Ok(NurbsCurve::new(
                c.degree(),
                c.knots().clone(),
                c.points().to_vec(),
                Some(weights.clone()),
            )?)
        })
        .collect()
}

fn directions(s: &NurbsSurface) -> [NurbsDirection; 2] {
    [
        NurbsDirection {
            degree: s.u_degree(),
            knots: s.u_knots().clone(),
            count: s.counts().0,
        },
        NurbsDirection {
            degree: s.v_degree(),
            knots: s.v_knots().clone(),
            count: s.counts().1,
        },
    ]
}

fn numerator(s: &NurbsSurface) -> Result<NurbsSurface, ModelError> {
    let [u, v] = directions(s);
    Ok(NurbsSurface::new(
        u,
        v,
        s.points()
            .iter()
            .zip(s.weights().ok_or(bad("missing rational network weights"))?)
            .map(|(p, w)| *p * *w)
            .collect(),
        None,
    )?)
}

fn multiply_u(s: &NurbsSurface, weight: &NurbsCurve) -> Result<NurbsSurface, ModelError> {
    let (nu, nv) = s.counts();
    let columns = (0..nv)
        .map(|j| {
            product(
                &NurbsCurve::new(
                    s.u_degree(),
                    s.u_knots().clone(),
                    (0..nu).map(|i| s.points()[i * nv + j]).collect(),
                    None,
                )?,
                weight,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let [_, v] = directions(s);
    let points = (0..columns[0].points().len())
        .flat_map(|i| columns.iter().map(move |c| c.points()[i]))
        .collect();
    Ok(NurbsSurface::new(direction(&columns[0]), v, points, None)?)
}

fn multiply_v(s: &NurbsSurface, weight: &NurbsCurve) -> Result<NurbsSurface, ModelError> {
    transpose(&multiply_u(&transpose(s)?, weight)?)
}

// Carry each original rational denominator through the same homogeneous
// elevation/insertion as complete-curve comparison. Independently elevating
// its scalar polynomial can introduce avoidable relative weight drift.
fn aligned_weights(c: &NurbsCurve, d: &NurbsDirection) -> Result<Vec<f64>, ModelError> {
    let space = NurbsCurve::new(d.degree, d.knots.clone(), vec![Vec3::ZERO; d.count], None)?;
    let aligned = compatible_curves(&[c.clone(), space])?;
    Ok(aligned[0]
        .weights()
        .ok_or(bad("missing aligned rational network weights"))?
        .to_vec())
}

pub(super) fn rational(
    u_curves: &[NurbsCurve],
    v_parameters: &[f64],
    v_curves: &[NurbsCurve],
    u_parameters: &[f64],
) -> Result<Body, ModelError> {
    let us = family(u_curves)?;
    let vs = family(v_curves)?;
    for (j, u) in us.iter().enumerate() {
        for (i, v) in vs.iter().enumerate() {
            if u.point(u_parameters[i]).distance(v.point(v_parameters[j])) > 1e-9 {
                return Err(bad(
                    "network curves do not meet at their prescribed parameters",
                ));
            }
        }
    }
    let su = NurbsSurface::skin(&us, Some(v_parameters), 3)?;
    let sv = transpose(&NurbsSurface::skin(&vs, Some(u_parameters), 3)?)?;
    let grid = crossing_grid(&us, v_parameters, u_parameters)?;
    let wu = homogeneous(&us[0])?[1].clone();
    let wv = homogeneous(&vs[0])?[1].clone();
    // Su + Sv - G = (Nu*Wv + Nv*Wu - G*Wu*Wv)/(Wu*Wv).
    let terms = align(&[
        multiply_v(&numerator(&su)?, &wv)?,
        multiply_u(&numerator(&sv)?, &wu)?,
        multiply_v(&multiply_u(&grid, &wu)?, &wv)?,
    ])?;
    let [u, v] = directions(&terms[0]);
    let wu = aligned_weights(&us[0], &u)?;
    let wv = aligned_weights(&vs[0], &v)?;
    let weights: Vec<_> = wu
        .iter()
        .flat_map(|a| wv.iter().map(move |b| a * b))
        .collect();
    let points = weights
        .iter()
        .enumerate()
        .map(|(i, w)| (terms[0].points()[i] + terms[1].points()[i] - terms[2].points()[i]) / *w)
        .collect();
    let surface = NurbsSurface::new(u, v, points, Some(weights))?;
    for (c, &v) in us.iter().zip(v_parameters) {
        agree(c, &surface.iso_curve(true, v)?)?;
    }
    for (c, &u) in vs.iter().zip(u_parameters) {
        agree(c, &surface.iso_curve(false, u)?)?;
    }
    sheet(surface)
}
