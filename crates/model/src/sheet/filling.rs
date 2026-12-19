use super::{bad, Body, ModelError, SheetJet};
use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
use openkernel_math::Vec3;

fn choose(n: usize, i: usize) -> f64 {
    (0..i).fold(1., |v, k| v * (n - k) as f64 / (k + 1) as f64)
}
fn product(a: &[f64], b: &[f64]) -> Vec<f64> {
    let (n, m) = (a.len() - 1, b.len() - 1);
    (0..=n + m)
        .map(|k| {
            (0..=n)
                .filter(|&i| k >= i && k - i <= m)
                .map(|i| a[i] * b[k - i] * choose(n, i) * choose(m, k - i) / choose(n + m, k))
                .sum()
        })
        .collect()
}
fn restricted(n: usize, i: isize, a: f64, b: f64) -> Vec<f64> {
    if i < 0 || i as usize > n {
        return vec![0.; n + 1];
    }
    let i = i as usize;
    let mut coefficients = vec![choose(n, i)];
    for _ in 0..i {
        coefficients = product(&coefficients, &[a, b]);
    }
    for _ in i..n {
        coefficients = product(&coefficients, &[1. - a, 1. - b]);
    }
    coefficients
}
fn basis(n: usize, a: f64, b: f64, order: usize) -> Vec<Vec<f64>> {
    (0..=n)
        .map(|i| {
            let i = i as isize;
            let mut out = restricted(n - order, i, a, b);
            if order == 1 {
                let left = restricted(n - 1, i - 1, a, b);
                for (x, y) in out.iter_mut().zip(left) {
                    *x = n as f64 * (y - *x);
                }
            } else if order == 2 {
                let left = restricted(n - 2, i - 2, a, b);
                let middle = restricted(n - 2, i - 1, a, b);
                for ((x, y), z) in out.iter_mut().zip(left).zip(middle) {
                    *x = (n * (n - 1)) as f64 * (y - 2. * z + *x);
                }
            }
            out
        })
        .collect()
}
fn elevate(mut a: Vec<f64>, degree: usize) -> Vec<f64> {
    while a.len() <= degree {
        let n = a.len();
        a = (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                if i == 0 {
                    a[0]
                } else if i == n {
                    a[n - 1]
                } else {
                    t * a[i - 1] + (1. - t) * a[i]
                }
            })
            .collect();
    }
    a
}
fn polynomial(c: &NurbsCurve) -> Result<NurbsCurve, ModelError> {
    if c.is_rational() || c.is_periodic() {
        return Err(ModelError::Unsupported(
            "fill jets must be nonperiodic polynomial fields",
        ));
    }
    Ok(c.over(0., 1.)?.clamped()?)
}

/// Fill a convex N-sided parameter polygon from polynomial boundary jets.
/// Each polygon edge maps linearly from t=0 to t=1 to its position curve.
/// Tangent fields are derivatives in the inward UV direction (-dv,du),
/// without normalizing that vector; curvature fields are second derivatives
/// in that same direction. All edges must supply the same order (C1 or C2).
///
/// A tensor polynomial of `degree` (2..=8) is solved against the complete
/// boundary polynomial identities in Bernstein form on every normalized knot
/// span. Refined polynomial fields are supported; the fill remains one global
/// tensor polynomial, so incompatible piecewise fields are refused. A coefficient residual
/// bound of 1e-8 bounds each complete position/derivative field, not just samples. Compatible neighboring jets therefore give
/// G1/G2 joins at regular boundaries. Inconsistent/ill-conditioned constraints
/// are refused, not relaxed. This is a constrained polynomial fill, not an
/// unrestricted fairing solver; global self-intersections are not certified.
pub fn fill_sheet(
    polygon: &[[f64; 2]],
    jets: &[SheetJet],
    degree: usize,
) -> Result<Body, ModelError> {
    bounded(solve(polygon, jets, degree)?, polygon)
}

pub(super) fn solve(
    polygon: &[[f64; 2]],
    jets: &[SheetJet],
    degree: usize,
) -> Result<NurbsSurface, ModelError> {
    let n = polygon.len();
    if n < 3 || jets.len() != n || !(2..=8).contains(&degree) {
        return Err(bad(
            "fill needs at least three sides and degree 2 through 8",
        ));
    }
    if polygon
        .iter()
        .flatten()
        .any(|t| !t.is_finite() || !(0. ..=1.).contains(t))
    {
        return Err(bad("fill UV polygon must lie in the unit square"));
    }
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        for (j, p) in polygon.iter().enumerate() {
            if j != i
                && j != (i + 1) % n
                && (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) <= 1e-12
            {
                return Err(bad(
                    "fill polygon must be strictly convex and counterclockwise",
                ));
            }
        }
    }
    let second = jets[0].curvature.is_some();
    if jets.iter().any(|j| j.curvature.is_some() != second) {
        return Err(bad("fill continuity orders must agree"));
    }
    let count = (degree + 1) * (degree + 1);
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    for (edge, jet) in jets.iter().enumerate() {
        let mut fields = vec![polynomial(&jet.position)?, polynomial(&jet.tangent)?];
        if let Some(c) = &jet.curvature {
            fields.push(polynomial(c)?);
        }
        let a = polygon[edge];
        let b = polygon[(edge + 1) % n];
        let (nx, ny) = (-(b[1] - a[1]), b[0] - a[0]);
        for (order, field) in fields.iter().enumerate() {
            let target_degree = (2 * degree - order).max(field.degree());
            for span in field.knots().distinct().0.windows(2) {
                let field = field
                    .restricted(span[0], span[1])?
                    .elevated(target_degree)?;
                let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let (start, end) = (at(span[0]), at(span[1]));
                let us = [
                    basis(degree, start[0], end[0], 0),
                    basis(degree, start[0], end[0], 1),
                    basis(degree, start[0], end[0], 2),
                ];
                let vs = [
                    basis(degree, start[1], end[1], 0),
                    basis(degree, start[1], end[1], 1),
                    basis(degree, start[1], end[1], 2),
                ];
                // Restrict the polynomial identities, retaining derivatives in
                // the original full-edge normal rather than scaling by span.
                let mut columns = Vec::new();
                for (u0, (u1, u2)) in us[0].iter().zip(us[1].iter().zip(&us[2])) {
                    for (v0, (v1, v2)) in vs[0].iter().zip(vs[1].iter().zip(&vs[2])) {
                        let coefficients = match order {
                            0 => product(u0, v0),
                            1 => product(u1, v0)
                                .iter()
                                .zip(product(u0, v1))
                                .map(|(a, b)| nx * a + ny * b)
                                .collect(),
                            _ => product(u2, v0)
                                .iter()
                                .zip(product(u1, v1))
                                .zip(product(u0, v2))
                                .map(|((a, b), c)| nx * nx * a + 2. * nx * ny * b + ny * ny * c)
                                .collect(),
                        };
                        columns.push(elevate(coefficients, target_degree));
                    }
                }
                for k in 0..=target_degree {
                    rows.push(columns.iter().map(|c| c[k]).collect::<Vec<_>>());
                    targets.push(field.points()[k]);
                }
            }
        }
    }
    let original = rows.clone();
    let values = targets.clone();
    let mut pivot_row = 0;
    let mut pivots = Vec::new();
    for col in 0..count {
        let best = (pivot_row..rows.len())
            .max_by(|&a, &b| rows[a][col].abs().total_cmp(&rows[b][col].abs()))
            .unwrap();
        let pivot = rows[best][col];
        if pivot.abs() < 1e-11 {
            continue;
        }
        rows.swap(pivot_row, best);
        targets.swap(pivot_row, best);
        for x in &mut rows[pivot_row][col..] {
            *x /= pivot;
        }
        targets[pivot_row] = targets[pivot_row] / pivot;
        let r = rows[pivot_row].clone();
        let q = targets[pivot_row];
        for i in 0..rows.len() {
            if i == pivot_row {
                continue;
            }
            let factor = rows[i][col];
            for (x, y) in rows[i][col..].iter_mut().zip(&r[col..]) {
                *x -= factor * y;
            }
            targets[i] -= q * factor;
        }
        pivots.push(col);
        pivot_row += 1;
        if pivot_row == rows.len() {
            break;
        }
    }
    let mut points = vec![Vec3::ZERO; count];
    for (i, &col) in pivots.iter().enumerate() {
        points[col] = targets[i];
    }
    for (row, value) in original.iter().zip(values) {
        let actual = row
            .iter()
            .zip(&points)
            .fold(Vec3::ZERO, |sum, (w, p)| sum + *p * *w);
        if !actual.is_finite() || actual.distance(value) > 1e-8 {
            return Err(bad("fill boundary jets are incompatible at this degree"));
        }
    }
    let dir = NurbsDirection {
        degree,
        knots: KnotVector::bezier(degree, 0., 1.)?,
        count: degree + 1,
    };
    let surface = NurbsSurface::new(dir.clone(), dir, points, None)?;
    Ok(surface)
}

pub(super) fn bounded(surface: NurbsSurface, polygon: &[[f64; 2]]) -> Result<Body, ModelError> {
    let n = polygon.len();
    let wire = (0..n)
        .map(|i| {
            let a = polygon[i];
            let b = polygon[(i + 1) % n];
            NurbsCurve::segment(Vec3::new(a[0], a[1], 0.), Vec3::new(b[0], b[1], 0.))
        })
        .collect::<Result<Vec<_>, _>>()?;
    super::trimming::wire_sheet(&surface.into(), &[wire])
}
