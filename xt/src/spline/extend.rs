//! XT 125 (printed pp. 70–72). Materialise an implicit rational range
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
    if dim != 4 {
        return Err(Error::Unsupported("implicit polynomial extension"));
    }
    // Each row/column consists of four homogeneous components per pole.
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
                    let pole = |i: usize| 4 * (line * step + i * stride);
                    let a = pole(current);
                    let b = pole(adjacent);
                    for axis in 0..4 {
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
    let result = NurbsSurface::from_homogeneous(u, v, 4, &net)
        .and_then(|n| n.with_periodic(pu, pv))
        .map_err(|_| Error::Unsupported("implicit extension has invalid poles or weights"))?;
    if s.is_closed() != result.is_closed() {
        return Err(Error::Unsupported("implicit extension changes closure"));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_math::Vec3;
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
