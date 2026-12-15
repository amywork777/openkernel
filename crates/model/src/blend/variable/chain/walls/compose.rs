//! Change a transverse Bezier parameter by exact rational composition.
//! The seam must have a linear coordinate in some direction, though
//! it can curve in the other two. No surface fitting is used.
use super::{KnotVector, NurbsDirection, NurbsSurface, Vec3};

fn binomial(n: usize, k: usize) -> f64 {
    (1..=k).fold(1., |x, i| x * (n + 1 - i) as f64 / i as f64)
}

// Bernstein coefficients of a product, including constant polynomials.
fn product(a: &[f64], b: &[f64]) -> Vec<f64> {
    let (p, q) = (a.len() - 1, b.len() - 1);
    let mut result = vec![0.; p + q + 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            result[i + j] += x * y * binomial(p, i) * binomial(q, j) / binomial(p + q, i + j);
        }
    }
    result
}

fn weight(s: &NurbsSurface, i: usize) -> f64 {
    s.weights().map_or(1., |w| w[i])
}

// Find a linear functional on the boundary control points whose
// Bernstein coefficients are 0, 1/p, ..., 1. Remove the directions
// in which the control polygon departs from constant velocity.
fn coordinate(row: &[Vec3], tol: f64) -> Option<Vec3> {
    let p = row.len() - 1;
    let chord = row[p] - row[0];
    let mut basis: Vec<Vec3> = vec![];
    for (i, &point) in row.iter().enumerate().take(p).skip(1) {
        let mut d = point - row[0] - chord * (i as f64 / p as f64);
        for &n in &basis {
            d -= n * d.dot(n);
        }
        if d.norm() > tol * 0.01 {
            if basis.len() == 2 {
                return None;
            }
            basis.push(d.normalized()?);
        }
    }
    let mut axis = chord;
    for n in basis {
        axis -= n * axis.dot(n);
    }
    if axis.norm() <= tol {
        return None;
    }
    Some(axis / axis.dot(chord))
}

// Each row of the change of basis expresses one old basis function
// in the new parameter, with its common denominator cleared.
fn change(net: &NurbsSurface, map: &[Vec<f64>]) -> Option<NurbsSurface> {
    let (n, m) = net.counts();
    let count = map[0].len();
    let mut pts = Vec::with_capacity(n * count);
    let mut weights = Vec::with_capacity(n * count);
    for i in 0..n {
        for j in 0..count {
            let mut p = Vec3::ZERO;
            let mut w = 0.;
            for (k, row) in map.iter().enumerate() {
                let index = i * m + k;
                let c = weight(net, index) * row[j];
                p += net.points()[index] * c;
                w += c;
            }
            if w <= 0. || !w.is_finite() {
                return None;
            }
            pts.push(p / w);
            weights.push(w);
        }
    }
    let u = NurbsDirection {
        degree: net.u_degree(),
        knots: net.u_knots().clone(),
        count: n,
    };
    let v = NurbsDirection {
        degree: count - 1,
        knots: KnotVector::bezier(count - 1, 0., 1.).ok()?,
        count,
    };
    NurbsSurface::new(u, v, pts, Some(weights)).ok()
}

pub(super) fn pair(
    s: &NurbsSurface,
    high: bool,
    other: &NurbsSurface,
    tol: f64,
) -> Option<(NurbsSurface, NurbsSurface)> {
    let (n, m) = s.counts();
    let (r, k) = other.counts();
    let (p, q) = (s.v_degree(), other.v_degree());
    if m != p + 1 || k != q + 1 || p.checked_mul(q)? > 16 {
        return None;
    }
    let a = if high { (n - 1) * m } else { 0 };
    let b = if high { 0 } else { (r - 1) * k };
    if (1..m).any(|i| (weight(s, a + i) / weight(s, a) - 1.).abs() > 1e-12) {
        return None;
    }
    let axis = coordinate(&s.points()[a..a + m], tol)?;
    let mut numerator = vec![];
    let mut complement = vec![];
    let mut denominator = vec![];
    let mut last = -1.;
    for i in 0..k {
        let t = if i == 0 {
            0.
        } else if i == q {
            1.
        } else {
            (other.points()[b + i] - s.points()[a]).dot(axis)
        };
        // Strictly ordered controls and positive weights ensure a
        // one-to-one map over the entire interval.
        if !t.is_finite() || t <= last {
            return None;
        }
        last = t;
        let w = weight(other, b + i) / weight(other, b);
        numerator.push(w * t);
        complement.push(w * (1. - t));
        denominator.push(w);
    }
    // Substitute t=N/W into B_i^p(t). Multiplying by W^p gives
    // C(p,i) N^i (W-N)^(p-i). Multiply the other homogeneous patch
    // by W^(p-1) so the two seam weights can also agree.
    let mut left = vec![];
    for i in 0..=p {
        let mut row = vec![binomial(p, i)];
        for j in 0..p {
            row = product(&row, if j < i { &numerator } else { &complement });
        }
        left.push(row);
    }
    let mut factor = vec![1.];
    for _ in 1..p {
        factor = product(&factor, &denominator);
    }
    let right: Vec<_> = (0..k)
        .map(|i| {
            let mut unit = vec![0.; k];
            unit[i] = 1.;
            product(&unit, &factor)
        })
        .collect();
    Some((change(s, &left)?, change(other, &right)?))
}

#[cfg(test)]
mod tests {
    use super::super::join;
    use super::*;

    #[test]
    fn nonlinear_speed_across_a_bowed_seam_preserves_both_patches() {
        let parameter = |t: f64| (t * (0.6 + 0.4 * t)) / (1. + 0.2 * t * (1. - t));
        let patch = |offset: f64, warped: bool, bump: f64| {
            let degree = if warped { 4 } else { 2 };
            NurbsSurface::approximating(
                (2, KnotVector::bezier(2, 0., 1.).unwrap()),
                (degree, KnotVector::bezier(degree, 0., 1.).unwrap()),
                (false, false),
                (false, false),
                1e-10,
                &mut |u, t| {
                    let v = if warped { parameter(t) } else { t };
                    let w = if warped {
                        (1. + 0.2 * t * (1. - t)).powi(2)
                    } else {
                        1.
                    };
                    let z = v * v + 0.4 * u * (1. - u) * v * (1. - v) + bump * v * (1. - v);
                    Some((Vec3::new(offset + u, v, z), w))
                },
            )
            .unwrap()
        };
        for swapped in [false, true] {
            let a = patch(0., swapped, 0.);
            let b = patch(1., !swapped, 0.);
            let joined = join(&a, &b, 1e-8).unwrap();
            for i in 0..=64 {
                let t = i as f64 / 64.;
                for u in [0., 0.3, 0.7, 1.] {
                    assert!(
                        joined
                            .point(u, t)
                            .distance(a.point(u, if swapped { t } else { parameter(t) }))
                            < 1e-11
                    );
                    assert!(
                        joined
                            .point(1. + u, t)
                            .distance(b.point(u, if swapped { parameter(t) } else { t }))
                            < 1e-11
                    );
                }
            }
            assert!(join(&a, &patch(1., !swapped, 0.01), 1e-8).is_none());
        }
    }
}
