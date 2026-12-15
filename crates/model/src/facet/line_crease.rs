//! Isolate closely spaced hits on a straight trim. A rational Bezier
//! span cuts a plane at the zeros of its weighted control heights in
//! Bernstein form. Their convex hull can exclude whole subintervals.
use openkernel_geom::{Line, NurbsCurve};

pub(super) fn hits(line: &Line, iso: &NurbsCurve, tol: f64, out: &mut Vec<f64>) {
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
        // Select the plane through the line with the greatest spread
        // of the controls relative to it. Check each root in 3D too.
        let radial = points
            .iter()
            .map(|&p| p - line.point(line.parameter_of(p)))
            .max_by(|a, b| a.norm_squared().total_cmp(&b.norm_squared()))
            .unwrap();
        if radial.norm() <= tol {
            continue;
        }
        let Some(normal) = line
            .direction
            .cross(radial)
            .cross(line.direction)
            .normalized()
        else {
            continue;
        };
        let coefficients: Vec<_> = points
            .iter()
            .enumerate()
            .map(|(j, &p)| {
                (p - line.point).dot(normal) * curve.weights().map_or(1., |w| w[offset + j])
            })
            .collect();
        roots(&coefficients, span[0], span[1], 0, &mut |u| {
            let p = iso.point(u);
            let t = line.parameter_of(p);
            if p.distance(line.point(t)) <= tol {
                out.push(t);
            }
        });
    }
}

fn roots(c: &[f64], a: f64, b: f64, depth: usize, emit: &mut impl FnMut(f64)) {
    if c[0] == 0. {
        emit(a);
    }
    if c[c.len() - 1] == 0. {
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
    roots(&left, a, mid, depth + 1, emit);
    roots(&right, mid, b, depth + 1, emit);
}
