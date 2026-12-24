use super::{bad, surface_sheet, Body, ModelError, NurbsCurve, NurbsSurface};
use openkernel_geom::{KnotVector, NurbsDirection};
use openkernel_math::Vec3;

mod coons;
mod network;
pub(super) use coons::{check_boundary, homogeneous, minimal_product, product, Product};
pub(super) use network::rational as rational_network;

fn polynomial(curves: &[NurbsCurve]) -> Result<Vec<NurbsCurve>, ModelError> {
    if curves.iter().any(|c| c.is_rational() || c.is_periodic()) {
        return Err(ModelError::Unsupported(
            "patch constraints require nonperiodic polynomial splines",
        ));
    }
    let curves = curves
        .iter()
        .map(|c| c.over(0., 1.))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(super::compatible_curves(&curves)?)
}
fn direction(c: &NurbsCurve) -> NurbsDirection {
    NurbsDirection {
        degree: c.degree(),
        knots: c.knots().clone(),
        count: c.points().len(),
    }
}
fn greville(c: &NurbsCurve, i: usize) -> f64 {
    c.knots().as_slice()[i + 1..=i + c.degree()]
        .iter()
        .sum::<f64>()
        / c.degree() as f64
}
pub(super) fn sheet(s: NurbsSurface) -> Result<Body, ModelError> {
    let (u, v) = (s.u_domain(), s.v_domain());
    if s.is_periodic() == (true, false) {
        // A periodic section has two boundary rings, not four sides joined
        // by an artificial seam. The surface's periodic flag closes each rim.
        let low = NurbsCurve::segment(Vec3::new(u.low, v.low, 0.), Vec3::new(u.high, v.low, 0.))?;
        let high =
            NurbsCurve::segment(Vec3::new(u.high, v.high, 0.), Vec3::new(u.low, v.high, 0.))?;
        return super::trimming::wire_sheet(&s.into(), &[vec![low], vec![high]]);
    }
    if s.is_periodic() == (false, true) {
        // A band round a closed path: the start and the end of the section
        // each run once round it, with the face on their left.
        let start = NurbsCurve::segment(Vec3::new(u.low, v.high, 0.), Vec3::new(u.low, v.low, 0.))?;
        let end = NurbsCurve::segment(Vec3::new(u.high, v.low, 0.), Vec3::new(u.high, v.high, 0.))?;
        let hull = s.points().iter().fold(0., |size: f64, p| {
            size.max(p.x.abs()).max(p.y.abs()).max(p.z.abs())
        });
        let mut body = super::trimming::wire_sheet(&s.into(), &[vec![end], vec![start]])?;
        // Rims have no vertices to measure the size box by.
        let size = body.res_size().max(2. * hull);
        body.set_resolution(size, body.res_linear())
            .map_err(|_| bad("invalid sheet size box"))?;
        return super::finish(body);
    }
    surface_sheet(&s.into(), u, v)
}

/// Exact classical Coons patch. Bottom/top run in increasing normalized u;
/// left/right in increasing normalized v. Adjacent endpoints must agree.
/// Rational open boundaries retain positive denominator products, including
/// unrelated weights in opposite pairs. Cartesian blending remains linear
/// in the normalized parameters; product spaces may increase spline degree.
/// This interpolates all four boundaries; it imposes no cross-boundary
/// derivative constraints or global regularity/intersection certificate.
pub fn boundary_sheet(
    bottom: &NurbsCurve,
    right: &NurbsCurve,
    top: &NurbsCurve,
    left: &NurbsCurve,
) -> Result<Body, ModelError> {
    if [bottom, right, top, left].iter().any(|c| c.is_rational()) {
        return coons::boundary_sheet(bottom, right, top, left);
    }
    let u = polynomial(&[bottom.clone(), top.clone()])?;
    let v = polynomial(&[left.clone(), right.clone()])?;
    let corners = [
        u[0].point(0.),
        u[0].point(1.),
        u[1].point(0.),
        u[1].point(1.),
    ];
    if corners
        .iter()
        .zip([
            v[0].point(0.),
            v[1].point(0.),
            v[0].point(1.),
            v[1].point(1.),
        ])
        .any(|(a, b)| a.distance(b) > 1e-9)
    {
        return Err(bad("boundary corners do not meet"));
    }
    let mut points = Vec::new();
    for i in 0..u[0].points().len() {
        let a = greville(&u[0], i);
        for j in 0..v[0].points().len() {
            let b = greville(&v[0], j);
            let ruled_u = u[0].points()[i] * (1. - b) + u[1].points()[i] * b;
            let ruled_v = v[0].points()[j] * (1. - a) + v[1].points()[j] * a;
            let bilinear = corners[0] * ((1. - a) * (1. - b))
                + corners[1] * (a * (1. - b))
                + corners[2] * ((1. - a) * b)
                + corners[3] * (a * b);
            points.push(ruled_u + ruled_v - bilinear);
        }
    }
    sheet(NurbsSurface::new(
        direction(&u[0]),
        direction(&v[0]),
        points,
        None,
    )?)
}

/// A boundary curve and transverse derivative fields for a blend patch.
/// Fields use the same parameter direction as `position`, and are vectors
/// represented as polynomial B-splines. The end jet's tangent points in the
/// patch's increasing transverse direction (not outward from that edge).
#[derive(Clone, Debug)]
pub struct SheetJet {
    pub position: NurbsCurve,
    pub tangent: NurbsCurve,
    pub curvature: Option<NurbsCurve>,
}

// A Hermite combination of rational vector fields has the same denominator
// when their aligned weights are proportional. Combine Cartesian controls
// only in that case; unrelated denominators need a different spline space.
fn blend_fields(curves: &[NurbsCurve]) -> Result<Vec<NurbsCurve>, ModelError> {
    let normalized = curves
        .iter()
        .map(|curve| curve.over(0., 1.))
        .collect::<Result<Vec<_>, _>>()?;
    let fields = super::compatible_curves(&normalized)?;
    let weights = |curve: &NurbsCurve| {
        let mut weights = curve
            .weights()
            .map_or_else(|| vec![1.; curve.points().len()], <[f64]>::to_vec);
        let maximum = weights.iter().copied().fold(0., f64::max);
        for weight in &mut weights {
            *weight /= maximum;
        }
        weights
    };
    let common = weights(&fields[0]);
    for field in &fields[1..] {
        if weights(field)
            .iter()
            .zip(&common)
            .any(|(a, b)| (a - b).abs() > 64. * f64::EPSILON * a.max(*b))
        {
            return Err(ModelError::Unsupported(
                "blend fields require proportional aligned rational weights",
            ));
        }
    }
    Ok(fields)
}

/// Exact Hermite blend between two boundary jets. Cubic without curvature,
/// quintic with both curvature fields. It matches first or first-and-second
/// transverse derivatives exactly (C1/C2, hence G1/G2 at regular boundaries
/// when jets come from compatible neighboring supports). Mixed derivatives
/// follow by differentiating the supplied fields. Open or periodic fields must
/// have consistent periodicity and proportional weights after exact spline
/// alignment. This includes shared-denominator rational rings. Periodic blends
/// have only two boundary rims, no physical seam. No global injectivity test.
pub fn blend_sheet(first: &SheetJet, second: &SheetJet) -> Result<Body, ModelError> {
    if first.curvature.is_some() != second.curvature.is_some() {
        return Err(bad(
            "both blend boundaries must provide the same continuity order",
        ));
    }
    let mut fields = vec![
        first.position.clone(),
        first.tangent.clone(),
        second.position.clone(),
        second.tangent.clone(),
    ];
    if let (Some(a), Some(b)) = (&first.curvature, &second.curvature) {
        fields.push(a.clone());
        fields.push(b.clone());
    }
    let fields = blend_fields(&fields)?;
    let degree = if fields.len() == 6 { 5 } else { 3 };
    let mut points = Vec::new();
    for i in 0..fields[0].points().len() {
        let (p, d, q, e) = (
            fields[0].points()[i],
            fields[1].points()[i],
            fields[2].points()[i],
            fields[3].points()[i],
        );
        if degree == 3 {
            points.extend([p, p + d / 3., q - e / 3., q]);
        } else {
            points.extend([
                p,
                p + d / 5.,
                p + d * (2. / 5.) + fields[4].points()[i] / 20.,
                q - e * (2. / 5.) + fields[5].points()[i] / 20.,
                q - e / 5.,
                q,
            ]);
        }
    }
    sheet(
        NurbsSurface::new(
            direction(&fields[0]),
            NurbsDirection {
                degree,
                knots: KnotVector::bezier(degree, 0., 1.)?,
                count: degree + 1,
            },
            points,
            fields[0].weights().map(|weights| {
                weights
                    .iter()
                    .flat_map(|&weight| std::iter::repeat(weight).take(degree + 1))
                    .collect()
            }),
        )?
        .with_periodic(fields[0].is_periodic(), false)?,
    )
}

pub(super) fn transpose(s: &NurbsSurface) -> Result<NurbsSurface, ModelError> {
    let (nu, nv) = s.counts();
    let points = (0..nv)
        .flat_map(|j| (0..nu).map(move |i| s.points()[i * nv + j]))
        .collect();
    Ok(NurbsSurface::new(
        NurbsDirection {
            degree: s.v_degree(),
            knots: s.v_knots().clone(),
            count: nv,
        },
        NurbsDirection {
            degree: s.u_degree(),
            knots: s.u_knots().clone(),
            count: nu,
        },
        points,
        s.weights().map(|weights| {
            (0..nv)
                .flat_map(|j| (0..nu).map(move |i| weights[i * nv + j]))
                .collect()
        }),
    )?)
}

// Put several polynomial tensor-product nets into exactly the same spaces by
// applying the existing curve degree-elevation/knot-insertion machinery to
// each control column and then each row.
pub(super) fn align(surfaces: &[NurbsSurface]) -> Result<Vec<NurbsSurface>, ModelError> {
    let mut columns = Vec::new();
    for s in surfaces {
        let (nu, nv) = s.counts();
        for j in 0..nv {
            columns.push(NurbsCurve::new(
                s.u_degree(),
                s.u_knots().clone(),
                (0..nu).map(|i| s.points()[i * nv + j]).collect(),
                None,
            )?);
        }
    }
    let columns = super::compatible_curves(&columns)?;
    let mut rows = Vec::new();
    let mut start = 0;
    let nu = columns[0].points().len();
    for s in surfaces {
        let nv = s.counts().1;
        for i in 0..nu {
            rows.push(NurbsCurve::new(
                s.v_degree(),
                s.v_knots().clone(),
                (0..nv).map(|j| columns[start + j].points()[i]).collect(),
                None,
            )?);
        }
        start += nv;
    }
    let rows = super::compatible_curves(&rows)?;
    (0..surfaces.len())
        .map(|k| {
            Ok(NurbsSurface::new(
                direction(&columns[0]),
                direction(&rows[0]),
                rows[k * nu..(k + 1) * nu]
                    .iter()
                    .flat_map(|c| c.points().iter().copied())
                    .collect(),
                None,
            )?)
        })
        .collect()
}

/// Gordon surface through two crossing families of open curves. Both may be
/// polynomial or rational, with proportional aligned weights within each
/// rational family. Exact numerator/denominator products preserve the curves;
/// degree and multiplicity may increase. Periodic networks are unsupported.
/// Curves along u are supplied
/// at `v_parameters`; curves along v at `u_parameters`. Both parameter lists
/// span [0,1]. Every crossing must agree. Initial transverse interpolants have
/// degree at most three; exact products can raise the final degree.
pub fn network_sheet(
    u_curves: &[NurbsCurve],
    v_parameters: &[f64],
    v_curves: &[NurbsCurve],
    u_parameters: &[f64],
) -> Result<Body, ModelError> {
    let valid = |p: &[f64], n| {
        p.len() == n
            && n >= 2
            && p[0] == 0.
            && p[n - 1] == 1.
            && p.windows(2).all(|p| p[1] > p[0])
            && p.iter().all(|p| p.is_finite())
    };
    if !valid(v_parameters, u_curves.len()) || !valid(u_parameters, v_curves.len()) {
        return Err(bad("network parameters must increase from zero to one"));
    }
    let rational = (
        u_curves.iter().any(NurbsCurve::is_rational),
        v_curves.iter().any(NurbsCurve::is_rational),
    );
    if rational.0 && rational.1 {
        return network::rational(u_curves, v_parameters, v_curves, u_parameters, 3, product);
    }
    if rational.0 || rational.1 {
        // A guided loft is the same Gordon sum: its residual family subtracts
        // the section interpolant on each crossing. Reuse its exact products
        // and complete-curve checks in whichever family is rational.
        let (sections, stations, guides, at) = if rational.0 {
            (u_curves, v_parameters, v_curves, u_parameters)
        } else {
            (v_curves, u_parameters, u_curves, v_parameters)
        };
        let body = super::loft_sheet(
            sections,
            &super::SheetLoftOptions {
                degree: 3,
                parameters: Some(stations.to_vec()),
                guides: guides
                    .iter()
                    .zip(at)
                    .map(|(curve, &parameter)| super::SheetGuide {
                        curve: curve.clone(),
                        parameter,
                    })
                    .collect(),
            },
        )?;
        if rational.0 {
            return Ok(body);
        }
        // Restore the caller's U/V chart, carrying the rational weights with
        // the poles instead of turning the transposed support polynomial.
        let face = body.faces().next().ok_or(bad("missing network face"))?;
        let support = body
            .face(face)
            .surface
            .ok_or(bad("missing network support"))?;
        let Some(super::Surface::Nurbs(surface)) = body.surface(support).def.as_basic() else {
            return Err(bad("network support must be a spline"));
        };
        return sheet(transpose(surface)?);
    }
    let us = polynomial(u_curves)?;
    let vs = polynomial(v_curves)?;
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
    let grid = crossing_grid(&us, v_parameters, u_parameters, 3)?;
    let aligned = align(&[su, sv, grid])?;
    let a = &aligned[0];
    let (nu, nv) = a.counts();
    let points = (0..nu * nv)
        .map(|i| aligned[0].points()[i] + aligned[1].points()[i] - aligned[2].points()[i])
        .collect::<Vec<Vec3>>();
    sheet(NurbsSurface::new(
        NurbsDirection {
            degree: a.u_degree(),
            knots: a.u_knots().clone(),
            count: nu,
        },
        NurbsDirection {
            degree: a.v_degree(),
            knots: a.v_knots().clone(),
            count: nv,
        },
        points,
        None,
    )?)
}

fn crossing_grid(
    us: &[NurbsCurve],
    v_parameters: &[f64],
    u_parameters: &[f64],
    degree: usize,
) -> Result<NurbsSurface, ModelError> {
    // Interpolate the crossing grid using degenerate constant sections. Skin
    // uses explicit parameters, so constant sections are well-defined.
    let mut grid_rows = Vec::new();
    for u in us {
        let sections = u_parameters
            .iter()
            .map(|&t| {
                let p = u.point(t);
                NurbsCurve::new(1, KnotVector::bezier(1, 0., 1.)?, vec![p, p], None)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let row = NurbsSurface::skin(&sections, Some(u_parameters), 3)?;
        grid_rows.push(row.iso_curve(false, 0.)?);
    }
    Ok(NurbsSurface::skin(&grid_rows, Some(v_parameters), degree)?)
}
