//! B-spline evaluation shared by curves and surfaces.
//!
//! Control points are homogeneous, `[w·x, w·y, w·z, w]`, so that rational and
//! polynomial splines share one code path. The method is de Boor's algorithm
//! applied to the control points of the derivative splines, which follow from
//! the standard difference formula for the derivative of a B-spline.

use openkernel_math::Vec3;

/// A homogeneous control point or value, `[w·x, w·y, w·z, w]`.
pub(crate) type Homogeneous = [f64; 4];

pub(crate) fn homogeneous(p: Vec3, w: f64) -> Homogeneous {
    [p.x * w, p.y * w, p.z * w, w]
}

fn lerp(a: Homogeneous, b: Homogeneous, t: f64) -> Homogeneous {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The index `s` of the non-empty knot span containing `t`, so that
/// `knots[s] <= t < knots[s + 1]` and `degree <= s < n`.
///
/// `n` is the number of control points. A `t` at or beyond an end of the
/// valid range `[knots[degree], knots[n]]` belongs to the first or last
/// non-empty span.
pub(crate) fn find_span(knots: &[f64], degree: usize, n: usize, t: f64) -> usize {
    let (low, high) = (knots[degree], knots[n]);
    if t >= high {
        let mut s = n - 1;
        while s > degree && knots[s] >= high {
            s -= 1;
        }
        return s;
    }
    if t <= low {
        let mut s = degree;
        while knots[s + 1] <= low {
            s += 1;
        }
        return s;
    }
    // The last knot not above t. It is below index n because t < knots[n].
    knots[..=n].partition_point(|&k| k <= t) - 1
}

/// The value and the first `order` derivatives at `t` of a spline of the
/// given degree, in homogeneous coordinates.
///
/// `span` is the result of [`find_span`] and `active` holds the `degree + 1`
/// control points with indices `span - degree ..= span`.
pub(crate) fn derivs(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
    active: &[Homogeneous],
    order: usize,
) -> Vec<Homogeneous> {
    debug_assert_eq!(active.len(), degree + 1);
    let mut out = Vec::with_capacity(order + 1);
    // Control points of the d-th derivative spline that are active on the span.
    let mut control = active.to_vec();
    for d in 0..=order {
        if d > degree {
            out.push([0.0; 4]);
            continue;
        }
        if d > 0 {
            let scale = (degree - d + 1) as f64;
            for j in 0..=(degree - d) {
                let width = knots[span + j + 1] - knots[span + j + d - degree];
                control[j] =
                    std::array::from_fn(|i| (control[j + 1][i] - control[j][i]) * scale / width);
            }
            control.truncate(degree - d + 1);
        }
        // De Boor's algorithm for a spline of degree q over the same knots.
        let q = degree - d;
        let mut work = control.clone();
        for r in 1..=q {
            for j in (r..=q).rev() {
                let start = knots[j + span - q];
                let alpha = (t - start) / (knots[j + 1 + span - r] - start);
                work[j] = lerp(work[j - 1], work[j], alpha);
            }
        }
        out.push(work[q]);
    }
    out
}

/// The first three components of a homogeneous value.
pub(crate) fn xyz(h: Homogeneous) -> Vec3 {
    Vec3::new(h[0], h[1], h[2])
}

/// The non-empty knot spans `[low, high]` of the valid range.
pub(crate) fn spans(
    knots: &[f64],
    degree: usize,
    n: usize,
) -> impl Iterator<Item = (f64, f64)> + '_ {
    (degree..n)
        .map(|i| (knots[i], knots[i + 1]))
        .filter(|(a, b)| b > a)
}

/// A parameter brought into a domain for evaluation: wrapped round when
/// the geometry is periodic there, and otherwise held at the nearer end.
pub(crate) fn settle(t: f64, low: f64, high: f64, periodic: bool) -> f64 {
    if periodic && !(low..=high).contains(&t) && t.is_finite() {
        low + (t - low).rem_euclid(high - low)
    } else {
        t.clamp(low, high)
    }
}

/// The `degree + 1` basis functions that are not zero at `t`, those of
/// control points `span - degree ..= span`, by the Cox–de Boor recurrence.
pub(crate) fn basis(knots: &[f64], degree: usize, span: usize, t: f64) -> Vec<f64> {
    let mut values = vec![0.0; degree + 1];
    values[0] = 1.0;
    let (mut left, mut right) = (vec![0.0; degree + 1], vec![0.0; degree + 1]);
    for j in 1..=degree {
        left[j] = t - knots[span + 1 - j];
        right[j] = knots[span + j] - t;
        let mut saved = 0.0;
        for r in 0..j {
            let share = values[r] / (right[r + 1] + left[j - r]);
            values[r] = saved + right[r + 1] * share;
            saved = left[j - r] * share;
        }
        values[j] = saved;
    }
    values
}
