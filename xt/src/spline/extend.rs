//! XT 125 (printed pp. 70–72). Materialise an implicit spline range
//! as an ordinary net in the same UV coordinates. Record rewrites leave
//! the input poles and both sets of bounds alone.
use crate::{Error, Result};
use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};

pub(super) fn materialize(s: &NurbsSurface, bounds: [f64; 4]) -> Result<NurbsSurface> {
    let (nu, nv) = s.counts();
    let (pu, pv) = s.is_periodic();
    let [a, b, c, d] = bounds;
    let mut u = NurbsDirection {
        degree: s.u_degree(),
        count: nu,
        knots: s.u_knots().clone(),
    };
    let mut v = NurbsDirection {
        degree: s.v_degree(),
        count: nv,
        knots: s.v_knots().clone(),
    };
    let (dim, mut net) = s.to_homogeneous();
    // The affine blends apply to Cartesian triples and weighted
    // quadruples alike. Only the latter need denominator checks.
    for (dir, range, periodic, stride, step) in
        [(&mut u, [a, b], pu, nv, 1), (&mut v, [c, d], pv, 1, nv)]
    {
        let p = dir.degree;
        let n = dir.count;
        let mut k = dir.knots.as_slice().to_vec();
        for (high, target) in [(false, range[0]), (true, range[1])] {
            let idx = |i: usize| if high { n + p - i } else { i };
            let old = k[idx(p)];
            if old == target {
                continue;
            }
            if periodic || old == k[idx(p + 1)] {
                return Err(Error::Unsupported(
                    "implicit extension needs a nonempty open end span",
                ));
            }
            let mut blend = |j: usize, ratio: f64| {
                let current = if high { n - 1 - j } else { j };
                let adjacent = if high { current - 1 } else { current + 1 };
                for line in 0..nu * nv / n {
                    let pole = |i: usize| dim * (line * step + i * stride);
                    let a = pole(current);
                    let b = pole(adjacent);
                    for axis in 0..dim {
                        let value = net[a + axis];
                        net[a + axis] = ratio.mul_add(value - net[b + axis], value);
                    }
                }
            };
            // Clamp an open end without increasing the net size. Insert
            // the first valid parameter, then discard the knot and pole
            // that now lie entirely outside the domain. Each pass moves
            // one more exterior knot onto the endpoint. Computing in the
            // inward direction leaves the next pole intact for each blend.
            while k[idx(0)] != old {
                for j in 0..p {
                    let left = k[idx(j + 1)];
                    if left == old {
                        break;
                    }
                    let right = k[idx(p + 1 + j)];
                    blend(j, (left - old) / (right - left));
                }
                for j in 0..p {
                    k[idx(j)] = k[idx(j + 1)];
                }
            }
            // Inserting the old endpoint p times into an enlarged span
            // would restore the original clamped poles. Undo the affine
            // blends one diagonal at a time. At step j the new pole is
            // A + (A-B) * (old-target)/(next-old), where next is the
            // opposite knot of the current insertion interval.
            for width in (1..=p).rev() {
                for j in 0..width {
                    let ratio = (old - target) / (k[idx(p + 1 + j)] - old);
                    blend(j, ratio);
                }
            }
            for j in 0..=p {
                k[idx(j)] = target;
            }
        }
        dir.knots =
            KnotVector::new(k).map_err(|_| Error::Unsupported("implicit extension knots"))?;
    }
    if dim == 4 {
        refine_weights(
            &mut u,
            &mut v,
            &mut net,
            [
                a != s.u_domain().low || b != s.u_domain().high,
                c != s.v_domain().low || d != s.v_domain().high,
            ],
        )?;
    }
    let result = NurbsSurface::from_homogeneous(u, v, dim, &net)
        .and_then(|n| n.with_periodic(pu, pv))
        .map_err(|_| Error::Unsupported("implicit extension has invalid poles or weights"))?;
    if s.is_closed() != result.is_closed() {
        return Err(Error::Unsupported("implicit extension changes closure"));
    }
    Ok(result)
}

// Extrapolation can give a negative Bernstein coefficient even when
// the denominator stays positive. In that case subdivide a span of
// the offending basis function in homogeneous coordinates. Only
// strictly positive coefficients certify a usable final net.
fn refine_weights(
    u: &mut NurbsDirection,
    v: &mut NurbsDirection,
    net: &mut Vec<f64>,
    changed: [bool; 2],
) -> Result<()> {
    let limit = net.len().saturating_mul(4);
    let unsupported = || Error::Unsupported("cannot certify positive extension weights");
    for attempt in 0..24 {
        let Some(index) = net.chunks_exact(4).position(|p| p[3] <= 0.) else {
            return Ok(());
        };
        let (i, j) = (index / v.count, index % v.count);
        let span = |d: &NurbsDirection, pole: usize, active: bool| {
            if !active || d.degree < 2 || pole == 0 || pole + 1 == d.count {
                return None;
            }
            let k = d.knots.as_slice();
            (pole.max(d.degree)..(pole + d.degree + 1).min(d.count))
                .filter(|&a| k[a] < k[a + 1])
                .max_by(|&a, &b| (k[a + 1] - k[a]).total_cmp(&(k[b + 1] - k[b])))
        };
        let su = span(u, i, changed[0]);
        let sv = span(v, j, changed[1]);
        let (dir, s, step, lines) = match (su, sv) {
            (Some(a), b) if b.is_none() || attempt % 2 == 0 => (&mut *u, a, v.count, v.count),
            (_, Some(b)) => (&mut *v, b, 1, u.count),
            _ => return Err(unsupported()),
        };
        let k = dir.knots.as_slice();
        let t = k[s] * 0.5 + k[s + 1] * 0.5;
        let size = net.len().saturating_add(lines * 4);
        if size > limit || !(k[s] < t && t < k[s + 1]) {
            return Err(unsupported());
        }
        let mut next = vec![0.; size];
        let stride = 4 * step;
        for (idx, pole) in next.chunks_exact_mut(4).enumerate() {
            let pos = idx / step;
            let a = pos % (dir.count + 1);
            let base = 4 * idx - stride * (pos / (dir.count + 1));
            if a <= s - dir.degree {
                pole.copy_from_slice(&net[base..base + 4]);
            } else if a > s {
                pole.copy_from_slice(&net[base - stride..base - stride + 4]);
            } else {
                let alpha = (t - k[a]) / (k[a + dir.degree] - k[a]);
                for axis in 0..4 {
                    pole[axis] =
                        alpha * net[base + axis] + (1. - alpha) * net[base - stride + axis];
                }
            }
        }
        let mut knots = k.to_vec();
        knots.insert(s + 1, t);
        dir.knots = KnotVector::new(knots).map_err(|_| unsupported())?;
        dir.count += 1;
        *net = next;
    }
    Err(unsupported())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_math::Vec3;
    #[test]
    fn subdivide_either_direction_or_both_and_refuse_a_true_zero() {
        let dir = || NurbsDirection {
            degree: 2,
            count: 3,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        };
        let mut points = Vec::new();
        let mut weights = Vec::new();
        for i in 0..3 {
            for j in 0..3 {
                points.push(Vec3::new(i as f64, j as f64, (i * j) as f64));
                weights.push([4., 1., 1.][i] * [4., 1., 1.][j]);
            }
        }
        let patch = NurbsSurface::new(dir(), dir(), points.clone(), Some(weights)).unwrap();
        for (a, b) in [(2., 1.), (1., 2.), (2., 2.)] {
            let extended = materialize(&patch, [0., a, 0., b]).unwrap();
            let coord = |t: f64| 2. * t / (1. + 3. * (1. - t).powi(2));
            for i in 0..=20 {
                for j in 0..=20 {
                    let u = i as f64 * a / 20.;
                    let v = j as f64 * b / 20.;
                    let (x, y) = (coord(u), coord(v));
                    assert!(extended.point(u, v).distance(Vec3::new(x, y, x * y)) < 1e-11);
                }
            }
        }
        // w(t)=(3-2t)^2 vanishes at 1.5 despite positive end values.
        let singular =
            NurbsSurface::new(dir(), dir(), points, Some([9., 3., 1.].repeat(3))).unwrap();
        assert!(materialize(&singular, [0., 1., 0., 2.]).is_err());
    }

    #[test]
    fn nonuniform_tensor_net_survives_overlapping_end_changes() {
        check_continuation(
            &[0., 0., 0., 0., 0.3, 1., 1., 1., 1.],
            &[0., 0., 0., 0., 0.2, 0.2, 0.8, 1., 1., 1., 1.],
        );
        check_continuation(
            &[-0.7, -0.3, -0.1, 0., 0.3, 1., 1., 1.2, 1.3],
            &[-1., -0.1, 0., 0., 0.2, 0.2, 0.8, 1., 1.15, 1.3, 1.55],
        );
        check_continuation(
            &[-0.2, -0.15, -0.1, 0., 1., 1.1, 1.2, 1.3],
            &[-1., -0.1, 0., 0., 1., 1., 1., 1.25],
        );
    }

    fn check_continuation(ku: &[f64], kv: &[f64]) {
        let dir = |p: usize, knots: &[f64]| NurbsDirection {
            degree: p,
            count: knots.len() - p - 1,
            knots: KnotVector::new(knots.to_vec()).unwrap(),
        };
        let u = dir(3, ku);
        let v = dir(3, kv);
        let mut points = Vec::new();
        let mut weights = Vec::new();
        for i in 0..u.count {
            for j in 0..v.count {
                points.push(Vec3::new(i as f64, j as f64, ((i + 2 * j) % 5) as f64));
                weights.push(1. + 0.01 * (i * j) as f64);
            }
        }
        let old = NurbsSurface::new(u, v, points, Some(weights)).unwrap();
        for bounds in [
            [-0.01, 1., 0., 1.1],
            [0., 1.15, -0.12, 1.],
            [-0.1, 1.2, -0.15, 1.1],
        ] {
            let new = materialize(&old, bounds).unwrap();
            for i in 0..=20 {
                for j in 0..=20 {
                    let (u, v) = (i as f64 / 20., j as f64 / 20.);
                    assert!(old.point(u, v).distance(new.point(u, v)) < 1e-11, "{u} {v}");
                }
            }
        }
    }
}
