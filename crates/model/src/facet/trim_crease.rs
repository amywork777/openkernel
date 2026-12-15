//! Isolate closely spaced hits on analytic and surface trims. A rational Bezier
//! span cuts a plane at the zeros of its weighted control heights in
//! Bernstein form. Their convex hull can exclude whole subintervals.
pub(super) mod spatial;
use openkernel_geom::{Curve, Ellipse, NurbsCurve};
use openkernel_math::Vec3;

fn spans(iso: &NurbsCurve, mut visit: impl FnMut(&[Vec3], &[f64], f64, f64)) {
    // Each Bezier pole is the spline blossom evaluated with p-j
    // copies of the left knot and j of the right knot. Work only on
    // the p+1 active controls, including at unclamped periodic ends.
    let p = iso.degree();
    let n = iso.points().len();
    let knots = iso.knots().as_slice();
    // Bound both the number of spans and the local de Boor work.
    // General UV probing still runs on larger inputs.
    if p > 32 || n > 4096 || (n - p) * p.pow(3) > 4_000_000 {
        return;
    }
    let mut work = vec![(Vec3::ZERO, 0.); p + 1];
    let mut points = vec![Vec3::ZERO; p + 1];
    let mut weights = vec![1.; p + 1];
    for i in p..n {
        let (a, b) = (knots[i], knots[i + 1]);
        if a == b {
            continue;
        }
        for j in 0..=p {
            for (k, pole) in work.iter_mut().enumerate() {
                let index = i - p + k;
                *pole = (iso.points()[index], iso.weights().map_or(1., |w| w[index]));
            }
            for r in 1..=p {
                let t = if r <= p - j { a } else { b };
                for k in (r..=p).rev() {
                    let low = knots[i - p + k];
                    let high = knots[i + 1 + k - r];
                    let f = (t - low) / (high - low);
                    let (x, w) = work[k - 1];
                    let (y, v) = work[k];
                    let weight = (1. - f) * w + f * v;
                    work[k] = (x.lerp(y, f * v / weight), weight);
                }
            }
            (points[j], weights[j]) = work[p];
        }
        visit(&points, &weights, a, b);
    }
}

fn near(t: f64, middle: f64, period: Option<f64>) -> f64 {
    period.map_or(t, |p| t + p * ((middle - t) / p).round())
}

// A trim defined on this very face already gives the crease equation
// in UV. Keep the curve parameter, including its turn across a seam.
pub(super) fn uv_hits(
    sp: &openkernel_geom::SpCurve,
    axis: usize,
    cuts: &[f64],
    period: Option<f64>,
    middle: f64,
    out: &mut Vec<f64>,
) {
    spans(sp.uv_curve(), |points, weights, a, b| {
        let at = |p: &Vec3| [p.x, p.y][axis];
        let lo = points.iter().map(at).fold(f64::INFINITY, f64::min);
        let hi = points.iter().map(at).fold(f64::NEG_INFINITY, f64::max);
        for &cut in cuts {
            let mut k = period.map_or(cut, |p| cut + ((lo - cut) / p).ceil() * p);
            // Bound additional work on a chart winding many times.
            for _ in 0..256 {
                if k > hi {
                    break;
                }
                if k >= lo && hi > lo {
                    let c: Vec<_> = points
                        .iter()
                        .zip(weights)
                        .map(|(p, w)| (at(p) - k) * w)
                        .collect();
                    roots(&c, a, b, &mut |u| {
                        out.push(near(u, middle, sp.range().period()))
                    });
                }
                let Some(step) = period else {
                    break;
                };
                if k + step == k {
                    break;
                }
                k += step;
            }
        }
    });
}

pub(super) fn hits(trim: &Curve, iso: &NurbsCurve, middle: f64, tol: f64, out: &mut Vec<f64>) {
    spans(iso, |points, weights, a, b| {
        let Some(coefficients) = equation(trim, points, weights, tol) else {
            return;
        };
        roots(&coefficients, a, b, &mut |u| {
            let p = iso.point(u);
            let t = near(trim.parameter_of(p), middle, trim.range().period());
            if p.distance(trim.point(t)) <= tol {
                out.push(t);
            }
        });
    });
}

fn equation(trim: &Curve, points: &[Vec3], weights: &[f64], tol: f64) -> Option<Vec<f64>> {
    let conic = match trim {
        Curve::Line(line) => {
            // Select the plane through the line with the greatest spread
            // of the controls relative to it. Check each root in 3D too.
            let radial = points
                .iter()
                .map(|&p| p - line.point(line.parameter_of(p)))
                .max_by(|a, b| a.norm_squared().total_cmp(&b.norm_squared()))
                .unwrap();
            if radial.norm() <= tol {
                return None;
            }
            let normal = line
                .direction
                .cross(radial)
                .cross(line.direction)
                .normalized()?;
            return Some(
                points
                    .iter()
                    .enumerate()
                    .map(|(j, &p)| (p - line.point).dot(normal) * weights[j])
                    .collect(),
            );
        }
        Curve::Circle(c) => Ellipse {
            centre: c.centre,
            normal: c.normal,
            x_axis: c.x_axis,
            major_radius: c.radius,
            minor_radius: c.radius,
        },
        Curve::Ellipse(e) => *e,
        _ => return None,
    };
    // Non-coplanar spans must intersect the conic plane. Otherwise
    // normalize the axes and clear the rational denominator in x²+y²=1.
    let local: Vec<_> = points.iter().map(|&p| p - conic.centre).collect();
    if local.iter().any(|p| p.dot(conic.normal).abs() > tol) {
        return Some(
            local
                .iter()
                .zip(weights)
                .map(|(p, w)| w * p.dot(conic.normal))
                .collect(),
        );
    }
    let xy: Vec<_> = local
        .iter()
        .map(|p| {
            (
                p.dot(conic.x_axis) / conic.major_radius,
                p.dot(conic.y_axis()) / conic.minor_radius,
            )
        })
        .collect();
    // B_i^p B_j^p = C(p,i) C(p,j) / C(2p,i+j) B_{i+j}^{2p}.
    let n = points.len() - 1;
    let (choose, product) = (binomial(n), binomial(2 * n));
    let mut c = vec![0.; 2 * n + 1];
    for (i, &(x, y)) in xy.iter().enumerate() {
        for (j, &(u, v)) in xy.iter().enumerate() {
            c[i + j] += (x * u + y * v - 1.) * weights[i] * weights[j] * choose[i] * choose[j]
                / product[i + j];
        }
    }
    // Avoid turning rounding noise on a coincident arc into roots.
    let scale = weights.iter().copied().fold(0., f64::max);
    c.iter()
        .any(|v| v.abs() > 64. * f64::EPSILON * scale * scale)
        .then_some(c)
}

fn binomial(n: usize) -> Vec<f64> {
    let mut row = vec![1.; n + 1];
    for i in 1..=n {
        row[i] = row[i - 1] * (n + 1 - i) as f64 / i as f64;
    }
    row
}

// Isolate stationary points first. Between consecutive extrema a
// sign change gives one crossing. At an extremum a double contact
// can round to either a small gap or two spurious crossings.
fn roots(c: &[f64], a: f64, b: f64, emit: &mut impl FnMut(f64)) {
    if c[0] == 0. {
        emit(a);
    }
    for t in interior(c) {
        emit(a + (b - a) * t);
    }
    if c[c.len() - 1] == 0. {
        emit(b);
    }
}

fn interior(c: &[f64]) -> Vec<f64> {
    let mut out = Vec::new();
    // Bernstein sign variation bounds the number of interior roots.
    let mut signs = c.iter().filter(|&&x| x != 0.).map(|x| x.is_sign_positive());
    let Some(first) = signs.next() else {
        return out;
    };
    if !signs.any(|s| s != first) {
        return out;
    }
    let extrema = if c[0] == 0. || c[c.len() - 1] == 0. || signs.any(|s| s == first) {
        // Bernstein derivative up to a positive constant.
        let derivative: Vec<_> = c.windows(2).map(|w| w[1] - w[0]).collect();
        interior(&derivative)
    } else {
        Vec::new()
    };
    let mut work = c.to_vec();
    let mut value = |t: f64| {
        work.copy_from_slice(c);
        for n in (1..c.len()).rev() {
            for j in 0..n {
                work[j] = (1. - t) * work[j] + t * work[j + 1];
            }
        }
        work[0]
    };
    let noise = 64. * f64::EPSILON * c.iter().map(|x| x.abs()).fold(0., f64::max);
    let (mut left, mut lo) = (0., c[0]);
    for right in extrema.into_iter().chain([1.]) {
        let mut hi = value(right);
        if right < 1. && hi.abs() <= noise {
            out.push(right);
            hi = 0.;
        } else if (lo < 0. && hi > 0.) || (lo > 0. && hi < 0.) {
            let (mut l, mut r) = (left, right);
            for _ in 0..52 {
                let m = 0.5 * (l + r);
                let v = value(m);
                if v == 0. {
                    l = m;
                    r = m;
                    break;
                }
                if (v < 0.) == (lo < 0.) {
                    l = m;
                } else {
                    r = m;
                }
            }
            out.push(0.5 * (l + r));
        }
        (left, lo) = (right, hi);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::KnotVector;
    use std::f64::consts::{PI, TAU};

    #[test]
    fn long_unclamped_rational_spline_has_exact_local_spans() {
        let n = 400;
        let knots = KnotVector::new((0..n + 4).map(|i| (i as f64).powi(2)).collect()).unwrap();
        let points = (0..n)
            .map(|i| Vec3::new((i as f64).sin(), i as f64 * 0.01, (i as f64 * 0.6).cos()))
            .collect();
        let weights = (0..n).map(|i| 1. + (i % 7) as f64).collect();
        let curve = NurbsCurve::new(3, knots, points, Some(weights)).unwrap();
        let mut count = 0;
        spans(&curve, |p, w, a, b| {
            let segment = NurbsCurve::new(
                3,
                KnotVector::bezier(3, a, b).unwrap(),
                p.to_vec(),
                Some(w.to_vec()),
            )
            .unwrap();
            for i in 0..=6 {
                let t = a + (b - a) * i as f64 / 6.;
                assert!(segment.point(t).distance(curve.point(t)) < 1e-12);
            }
            count += 1;
        });
        assert_eq!(count, n - 3);
    }

    #[test]
    fn rational_surface_trim_crosses_a_shifted_crease_four_times() {
        check_uv([0.45, 0.46, 0.47, 0.48], &[0.45, 0.46, 0.47, 0.48]);
    }

    #[test]
    fn rational_surface_trim_grazes_a_shifted_crease_twice() {
        check_uv([0.451, 0.451, 0.479, 0.479], &[0.451, 0.479]);
        check_uv([0.451, 0.465, 0.465, 0.493], &[0.451, 0.465, 0.493]);
    }

    #[test]
    fn higher_order_uv_contacts() {
        check_uv([0.473; 4], &[0.473]);
        check_uv([0.451, 0.451, 0.451, 0.493], &[0.451, 0.493]);
    }

    fn check_uv(factors: [f64; 4], expected: &[f64]) {
        use openkernel_geom::{Plane, SpCurve, Surface};
        // Construct the weighted numerator from four linear factors.
        // Put the roots at v=2, one turn above a cut at v=0.
        let mut c = vec![1.];
        for r in factors {
            let n = c.len();
            let mut next = vec![0.; n + 1];
            for (i, v) in c.into_iter().enumerate() {
                next[i] -= v * r * (n - i) as f64 / n as f64;
                next[i + 1] += v * (1. - r) * (i + 1) as f64 / n as f64;
            }
            c = next;
        }
        let w = vec![1., 0.5, 1.5, 2., 1.];
        let pts = c
            .iter()
            .enumerate()
            .map(|(i, t)| Vec3::new(i as f64, 2. + t / w[i], 0.))
            .collect();
        let uv = NurbsCurve::new(4, KnotVector::bezier(4, 0., 1.).unwrap(), pts, Some(w)).unwrap();
        let base = Surface::Plane(Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap());
        let sp = SpCurve::new(base, uv).unwrap();
        let mut out = vec![];
        uv_hits(&sp, 1, &[0.], Some(2.), 0.5, &mut out);
        assert_eq!(out.len(), expected.len(), "{out:?}");
        for (a, b) in out.iter().zip(expected) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn contacts_at_endpoints_and_close_misses() {
        let mut found = vec![];
        roots(&[0., -1., 1., 0.], -2., 4., &mut |t| found.push(t));
        assert_eq!(found, [-2., 1., 4.]);
        // (t - 0.5)^2 with a resolvable gap or two distinct crossings.
        assert!(interior(&[0.25, -0.25 + 1e-11, 0.25]).is_empty());
        let hits = interior(&[0.25, -0.25 - 1e-11, 0.25]);
        assert_eq!(hits.len(), 2);
        assert!(hits[0] < 0.5 && hits[1] > 0.5);
    }

    #[test]
    fn weighted_chord_crosses_ellipse_across_angle_wrap() {
        let ellipse = Curve::Ellipse(Ellipse::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2., 1.).unwrap());
        let span = |x: f64, z: f64| {
            NurbsCurve::new(
                1,
                KnotVector::bezier(1, 0., 1.).unwrap(),
                vec![Vec3::new(x, -1., -z), Vec3::new(x, 1., z)],
                Some(vec![1., 3.]),
            )
            .unwrap()
        };
        let mut roots = vec![];
        hits(&ellipse, &span(3_f64.sqrt(), 0.), TAU, 1e-9, &mut roots);
        roots.sort_by(f64::total_cmp);
        assert_eq!(roots.len(), 2);
        assert!((roots[0] - (TAU - PI / 6.)).abs() < 1e-10);
        assert!((roots[1] - (TAU + PI / 6.)).abs() < 1e-10);
        roots.clear();
        // A crossing of the plane alone must not count.
        hits(&ellipse, &span(1., 1.), 0., 1e-9, &mut roots);
        assert!(roots.is_empty());
        hits(&ellipse, &span(2., 1.), 0., 1e-9, &mut roots);
        assert_eq!(roots, [0.]);
    }
}
