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

/// A few homogeneous values in a row: the control points active on a
/// span, or the workings of an evaluation. Up to [`Row::INLINE`] of them
/// are held in place, so evaluating a spline of ordinary degree asks the
/// allocator for nothing.
pub(crate) struct Row {
    inline: [Homogeneous; Row::INLINE],
    spilled: Vec<Homogeneous>,
    len: usize,
}

impl Row {
    pub const INLINE: usize = 8;

    pub fn new() -> Row {
        Row {
            inline: [[0.0; 4]; Row::INLINE],
            spilled: Vec::new(),
            len: 0,
        }
    }

    pub fn from_slice(values: &[Homogeneous]) -> Row {
        let mut row = Row::new();
        if values.len() <= Row::INLINE {
            row.inline[..values.len()].copy_from_slice(values);
        } else {
            row.spilled.extend_from_slice(values);
        }
        row.len = values.len();
        row
    }

    pub fn push(&mut self, value: Homogeneous) {
        if self.len < Row::INLINE {
            self.inline[self.len] = value;
        } else {
            if self.len == Row::INLINE {
                self.spilled.extend_from_slice(&self.inline);
            }
            self.spilled.push(value);
        }
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[Homogeneous] {
        if self.len <= Row::INLINE {
            &self.inline[..self.len]
        } else {
            &self.spilled
        }
    }

    fn as_mut_slice(&mut self) -> &mut [Homogeneous] {
        if self.len <= Row::INLINE {
            &mut self.inline[..self.len]
        } else {
            &mut self.spilled
        }
    }
}

/// The value and the first derivatives at `t` of a spline of the given
/// degree, in homogeneous coordinates: `out[0]` is the value, `out[1]` the
/// first derivative, and so on for as many as `out` holds.
///
/// `span` is the result of [`find_span`] and `active` holds the `degree + 1`
/// control points with indices `span - degree ..= span`.
pub(crate) fn derivs(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
    active: &[Homogeneous],
    out: &mut [Homogeneous],
) {
    debug_assert_eq!(active.len(), degree + 1);
    // Ordinary evaluation orders/degrees have fixed-size work arrays. Keeping
    // both dimensions visible to the compiler removes dynamic slice copies
    // and lets it unroll the same de Boor arithmetic used by the fallback.
    macro_rules! fixed {
        ($n:literal) => {
            match out.len() {
                1 => derivs_fixed::<$n, 1>(knots, span, t, active, out.try_into().unwrap()),
                2 => derivs_fixed::<$n, 2>(knots, span, t, active, out.try_into().unwrap()),
                3 => derivs_fixed::<$n, 3>(knots, span, t, active, out.try_into().unwrap()),
                _ => derivs_dynamic(knots, degree, span, t, active, out),
            }
        };
    }
    match degree {
        0 => fixed!(1),
        1 => fixed!(2),
        2 => fixed!(3),
        3 => fixed!(4),
        4 => fixed!(5),
        5 => fixed!(6),
        6 => fixed!(7),
        7 => fixed!(8),
        _ => derivs_dynamic(knots, degree, span, t, active, out),
    }
}

fn derivs_fixed<const N: usize, const ORDER: usize>(
    knots: &[f64],
    span: usize,
    t: f64,
    active: &[Homogeneous],
    out: &mut [Homogeneous; ORDER],
) {
    let degree = N - 1;
    let mut control: [Homogeneous; N] = std::array::from_fn(|i| active[i]);
    let mut work = control;
    for (d, value) in out.iter_mut().enumerate() {
        if d > degree {
            *value = [0.; 4];
            continue;
        }
        if d > 0 {
            let scale = (degree - d + 1) as f64;
            for j in 0..=(degree - d) {
                let width = knots[span + j + 1] - knots[span + j + d - degree];
                control[j] =
                    std::array::from_fn(|i| (control[j + 1][i] - control[j][i]) * scale / width);
            }
        }
        let q = degree - d;
        work[..=q].copy_from_slice(&control[..=q]);
        for r in 1..=q {
            for j in (r..=q).rev() {
                let start = knots[j + span - q];
                let alpha = (t - start) / (knots[j + 1 + span - r] - start);
                work[j] = lerp(work[j - 1], work[j], alpha);
            }
        }
        *value = work[q];
    }
}

fn derivs_dynamic(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
    active: &[Homogeneous],
    out: &mut [Homogeneous],
) {
    // Control points of the d-th derivative spline that are active on the
    // span: the first `degree - d + 1` of these.
    let mut control = Row::from_slice(active);
    let control = control.as_mut_slice();
    let mut work = Row::from_slice(active);
    let work = work.as_mut_slice();
    for (d, value) in out.iter_mut().enumerate() {
        if d > degree {
            *value = [0.0; 4];
            continue;
        }
        if d > 0 {
            let scale = (degree - d + 1) as f64;
            for j in 0..=(degree - d) {
                let width = knots[span + j + 1] - knots[span + j + d - degree];
                control[j] =
                    std::array::from_fn(|i| (control[j + 1][i] - control[j][i]) * scale / width);
            }
        }
        // De Boor's algorithm for a spline of degree q over the same knots.
        let q = degree - d;
        work[..=q].copy_from_slice(&control[..=q]);
        for r in 1..=q {
            for j in (r..=q).rev() {
                let start = knots[j + span - q];
                let alpha = (t - start) / (knots[j + 1 + span - r] - start);
                work[j] = lerp(work[j - 1], work[j], alpha);
            }
        }
        *value = work[q];
    }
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

/// The basis functions that are not zero at `t` and their first
/// derivatives, for a degree below [`Row::INLINE`]: the first
/// `degree + 1` of each array, for control points `span - degree ..= span`.
///
/// The values come by the Cox–de Boor recurrence, and the derivatives from
/// the values one degree down, which the recurrence passes through: the
/// derivative of a basis function is the difference of the two below it,
/// each over the width of its support, times the degree.
pub(crate) fn basis_and_slopes(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
) -> ([f64; Row::INLINE], [f64; Row::INLINE]) {
    basis_inline::<true>(knots, degree, span, t)
}

/// Only the basis values, with the same arithmetic as `basis_and_slopes`.
pub(crate) fn basis_values(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
) -> [f64; Row::INLINE] {
    basis_inline::<false>(knots, degree, span, t).0
}

fn basis_inline<const SLOPES: bool>(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
) -> ([f64; Row::INLINE], [f64; Row::INLINE]) {
    // Ordinary degrees are known at compile time in each branch. This lets
    // the recurrence unroll and removes bounds checks in hot surface/strip
    // evaluations without changing its arithmetic or knot conventions.
    match degree {
        0 => basis_fixed::<0, SLOPES>(knots, span, t),
        1 => basis_fixed::<1, SLOPES>(knots, span, t),
        2 => basis_fixed::<2, SLOPES>(knots, span, t),
        3 => basis_fixed::<3, SLOPES>(knots, span, t),
        4 => basis_fixed::<4, SLOPES>(knots, span, t),
        5 => basis_fixed::<5, SLOPES>(knots, span, t),
        6 => basis_fixed::<6, SLOPES>(knots, span, t),
        7 => basis_fixed::<7, SLOPES>(knots, span, t),
        _ => unreachable!("degree exceeds inline basis capacity"),
    }
}

fn basis_fixed<const DEGREE: usize, const SLOPES: bool>(
    knots: &[f64],
    span: usize,
    t: f64,
) -> ([f64; Row::INLINE], [f64; Row::INLINE]) {
    let degree = DEGREE;
    let mut values = [0.0; Row::INLINE];
    let mut slopes = [0.0; Row::INLINE];
    let (mut left, mut right) = ([0.0; Row::INLINE], [0.0; Row::INLINE]);
    values[0] = 1.0;
    for j in 1..=degree {
        if SLOPES && j == degree {
            // The values are now those of one degree down.
            let scale = degree as f64;
            for r in 0..=degree {
                let mut slope = 0.0;
                if r > 0 {
                    slope += values[r - 1] / (knots[span + r] - knots[span + r - degree]);
                }
                if r < degree {
                    slope -= values[r] / (knots[span + r + 1] - knots[span + r + 1 - degree]);
                }
                slopes[r] = scale * slope;
            }
        }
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
    (values, slopes)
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

/// The means of `degree` successive knots, one for each control value:
/// the places at which splines on these knots are best asked to take
/// given values (Greville's abscissae).
pub(crate) fn sites(knots: &[f64], degree: usize) -> Vec<f64> {
    let n = knots.len() - degree - 1;
    (0..n)
        .map(|k| knots[k + 1..=k + degree].iter().sum::<f64>() / degree as f64)
        .collect()
}

/// Finds the control values of the splines on `knots` that take the
/// values in `rows` at `sites`, one spline for each place along a row,
/// and leaves them in `rows`. Site `k` must lie where basis function `k`
/// is not zero, as the means of successive knots do, which keeps the
/// equations within a band about the diagonal and lets them be solved
/// without pivoting. Returns false if they cannot be solved.
pub(crate) fn fit_through(
    knots: &[f64],
    degree: usize,
    sites: &[f64],
    rows: &mut [Vec<Homogeneous>],
) -> bool {
    let n = sites.len();
    if rows.len() != n || knots.len() != n + degree + 1 {
        return false;
    }
    // Row k holds columns k - degree ..= k + degree.
    let width = 2 * degree + 1;
    let mut band = vec![0.0; n * width];
    for (k, &t) in sites.iter().enumerate() {
        let span = find_span(knots, degree, n, t);
        if span < k || span > k + degree {
            return false;
        }
        for (r, value) in basis(knots, degree, span, t).into_iter().enumerate() {
            band[k * width + (span - degree + r) + degree - k] = value;
        }
    }
    for i in 0..n {
        let pivot = band[i * width + degree];
        if pivot.abs() < 1e-14 {
            return false;
        }
        let (above, below) = rows.split_at_mut(i + 1);
        let held = &above[i];
        for r in i + 1..(i + degree + 1).min(n) {
            let factor = band[r * width + i + degree - r] / pivot;
            if factor == 0.0 {
                continue;
            }
            for c in i..(i + degree + 1).min(n) {
                band[r * width + c + degree - r] -= factor * band[i * width + c + degree - i];
            }
            for (value, over) in below[r - i - 1].iter_mut().zip(held) {
                for part in 0..4 {
                    value[part] -= factor * over[part];
                }
            }
        }
    }
    for i in (0..n).rev() {
        let (upto, after) = rows.split_at_mut(i + 1);
        let row = &mut upto[i];
        for c in i + 1..(i + degree + 1).min(n) {
            let factor = band[i * width + c + degree - i];
            for (value, known) in row.iter_mut().zip(&after[c - i - 1]) {
                for part in 0..4 {
                    value[part] -= factor * known[part];
                }
            }
        }
        let pivot = band[i * width + degree];
        for value in row.iter_mut() {
            *value = value.map(|x| x / pivot);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_derivatives_preserve_de_boor_at_knots_and_all_orders() {
        for degree in 0..=10 {
            let mut knots = vec![0.; degree + 1];
            knots.push(0.13);
            knots.extend(std::iter::repeat(0.37).take(degree.max(1)));
            knots.push(0.81);
            knots.extend(std::iter::repeat(1.).take(degree + 1));
            let count = knots.len() - degree - 1;
            let poles: Vec<_> = (0..count)
                .map(|i| {
                    let x = i as f64;
                    homogeneous(Vec3::new(x.sin(), x.cos(), x * x), 0.3 + x / 7.)
                })
                .collect();
            for t in [0., 0.01, 0.13, 0.37 - 1e-10, 0.37, 0.37 + 1e-10, 0.81, 1.] {
                let span = find_span(&knots, degree, count, t);
                let active = &poles[span - degree..=span];
                for order in 0..=degree + 3 {
                    let mut expected = vec![[0.; 4]; order];
                    let mut actual = expected.clone();
                    derivs_dynamic(&knots, degree, span, t, active, &mut expected);
                    derivs(&knots, degree, span, t, active, &mut actual);
                    assert_eq!(actual, expected, "degree={degree}, order={order}, t={t}");
                }
            }
        }
    }

    #[test]
    fn inline_basis_matches_de_boor_at_nonuniform_repeated_knots() {
        for degree in 1..Row::INLINE {
            let mut knots = vec![0.; degree + 1];
            knots.push(0.13);
            knots.extend(std::iter::repeat(0.37).take(degree));
            knots.push(0.81);
            knots.extend(std::iter::repeat(1.).take(degree + 1));
            let count = knots.len() - degree - 1;
            for t in [
                0.,
                0.01,
                0.13,
                0.22,
                0.37 - 1e-10,
                0.37,
                0.37 + 1e-10,
                0.6,
                0.81,
                0.99,
                1.,
            ] {
                let span = find_span(&knots, degree, count, t);
                let (values, slopes) = basis_and_slopes(&knots, degree, span, t);
                assert_eq!(basis_values(&knots, degree, span, t), values);
                for active in 0..=degree {
                    let mut poles = vec![[0.; 4]; degree + 1];
                    poles[active][0] = 1.;
                    let mut reference = [[0.; 4]; 2];
                    derivs(&knots, degree, span, t, &poles, &mut reference);
                    assert!((values[active] - reference[0][0]).abs() < 1e-13);
                    assert!((slopes[active] - reference[1][0]).abs() < 1e-11);
                }
                assert!((values.iter().sum::<f64>() - 1.).abs() < 1e-13);
                assert!(slopes.iter().sum::<f64>().abs() < 1e-11);
            }
        }
    }
}
