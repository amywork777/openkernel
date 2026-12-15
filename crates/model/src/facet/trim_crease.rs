//! Isolate closely spaced hits on lines and conics. A rational Bezier
//! span cuts a plane at the zeros of its weighted control heights in
//! Bernstein form. Their convex hull can exclude whole subintervals.
use openkernel_geom::{Curve, Ellipse, NurbsCurve};
use openkernel_math::Vec3;

pub(super) fn hits(trim: &Curve, iso: &NurbsCurve, middle: f64, tol: f64, out: &mut Vec<f64>) {
    // Bound the extra knot insertion work. General UV probing still runs.
    let degree = iso.degree();
    if degree > 24 || iso.points().len() > 256 {
        return;
    }
    let Ok(mut curve) = iso.clamped() else {
        return;
    };
    let (knots, counts) = curve.knots().distinct();
    for (&k, &count) in knots.iter().zip(&counts).skip(1).take(knots.len() - 2) {
        for _ in count..degree {
            let Ok(next) = curve.insert_knot(k) else {
                return;
            };
            curve = next;
        }
    }
    for (i, span) in knots.windows(2).enumerate() {
        let offset = i * degree;
        let points = &curve.points()[offset..=offset + degree];
        let weights: Vec<_> = (offset..=offset + degree)
            .map(|j| curve.weights().map_or(1., |w| w[j]))
            .collect();
        let Some(coefficients) = equation(trim, points, &weights, tol) else {
            continue;
        };
        roots(&coefficients, span[0], span[1], 0, &mut |u| {
            let p = iso.point(u);
            let mut t = trim.parameter_of(p);
            if let Some(period) = trim.range().period() {
                t += period * ((middle - t) / period).round();
            }
            if p.distance(trim.point(t)) <= tol {
                out.push(t);
            }
        });
    }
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
    let row = |p: usize| {
        let mut c = vec![1.; p + 1];
        for i in 1..=p {
            c[i] = c[i - 1] * (p + 1 - i) as f64 / i as f64;
        }
        c
    };
    let (choose, product) = (row(n), row(2 * n));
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

fn roots(c: &[f64], a: f64, b: f64, depth: usize, emit: &mut impl FnMut(f64)) {
    if depth == 0 && c[0] == 0. {
        emit(a);
    }
    if depth == 0 && c[c.len() - 1] == 0. {
        emit(b);
    }
    if !c.iter().any(|&h| h > 0.) || !c.iter().any(|&h| h < 0.) {
        return;
    }
    let mid = 0.5 * (a + b);
    if depth == 50 || mid == a || mid == b {
        emit(mid);
        return;
    }
    let n = c.len();
    let mut left = c.to_vec();
    let mut right = c.to_vec();
    // de Casteljau subdivision at one half.
    for i in 1..n {
        for j in (i..n).rev() {
            left[j] = 0.5 * (left[j - 1] + left[j]);
        }
        right[n - 1 - i] = left[n - 1];
    }
    // A root at the split belongs to both children. Emit it once,
    // even when other roots force continued subdivision on both sides.
    if left[n - 1] == 0. {
        emit(mid);
    }
    roots(&left, a, mid, depth + 1, emit);
    roots(&right, mid, b, depth + 1, emit);
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::KnotVector;
    use std::f64::consts::{PI, TAU};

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
