//! Exact boundary contact between different clamped rational B-spline supports.
//! Opposite open coordinate halfspaces exclude every non-boundary point.
use super::super::chart_vertices::linear_trace;
use super::{Body, Surface};
use openkernel_geom::{NurbsCurve, NurbsSurface};
use openkernel_math::Vec3;
use openkernel_topo::{EdgeId, FaceId};

struct Boundary {
    indices: Vec<usize>,
    uv: [Vec3; 2],
    curve: NurbsCurve,
}
fn boundaries(n: &NurbsSurface) -> Option<Vec<Boundary>> {
    let (nu, nv) = n.counts();
    if n.is_periodic() != (false, false) || n.u_degree() == 0 || n.v_degree() == 0 {
        return None;
    }
    // At every parameter away from a clamped end, at least one basis
    // coefficient outside that end's control row is positive. Thus strict
    // halfspace membership of all other rows excludes interior contact.
    for (knots, degree, range) in [
        (n.u_knots(), n.u_degree(), n.u_domain()),
        (n.v_knots(), n.v_degree(), n.v_domain()),
    ] {
        if knots.as_slice()[degree + 1] <= range.low
            || knots.as_slice()[knots.as_slice().len() - degree - 2] >= range.high
            || !knots.as_slice()[..=degree].iter().all(|&t| t == range.low)
            || !knots.as_slice()[knots.as_slice().len() - degree - 1..]
                .iter()
                .all(|&t| t == range.high)
        {
            return None;
        }
    }
    let mut result = Vec::new();
    for (along_u, high) in [(true, false), (true, true), (false, false), (false, true)] {
        let indices: Vec<_> = if along_u {
            (0..nu)
                .map(|i| i * nv + if high { nv - 1 } else { 0 })
                .collect()
        } else {
            (0..nv)
                .map(|j| if high { (nu - 1) * nv + j } else { j })
                .collect()
        };
        let (degree, knots, run, held) = if along_u {
            (n.u_degree(), n.u_knots(), n.u_domain(), n.v_domain())
        } else {
            (n.v_degree(), n.v_knots(), n.v_domain(), n.u_domain())
        };
        let fixed = if high { held.high } else { held.low };
        let uv = [run.low, run.high].map(|t| {
            if along_u {
                Vec3::new(t, fixed, 0.)
            } else {
                Vec3::new(fixed, t, 0.)
            }
        });
        let curve = NurbsCurve::new(
            degree,
            knots.clone(),
            indices.iter().map(|&i| n.points()[i]).collect(),
            n.weights().map(|w| indices.iter().map(|&i| w[i]).collect()),
        )
        .ok()?;
        result.push(Boundary { indices, uv, curve });
    }
    Some(result)
}
// Error-free addition detects whether a reflected knot is representable
// exactly. A rounded knot reversal cannot establish equality of curve images.
fn exact_sum(a: f64, b: f64) -> Option<f64> {
    let sum = a + b;
    let bv = sum - a;
    let av = sum - bv;
    let error = (a - av) + (b - bv);
    (sum.is_finite() && bv.is_finite() && av.is_finite() && error == 0.).then_some(sum)
}
fn same_curve(a: &NurbsCurve, b: &NurbsCurve) -> bool {
    if a == b {
        return true;
    }
    let knots = b.knots().as_slice();
    let (low, high) = (knots[0], knots[knots.len() - 1]);
    if knots.iter().any(|&k| {
        k != low
            && k != high
            && exact_sum(low, high)
                .and_then(|sum| exact_sum(sum, -k))
                .is_none()
    }) {
        return false;
    }
    a == &b.reversed()
}

fn owns(body: &Body, e: EdgeId, s: &Surface, boundary: &Boundary) -> bool {
    let Some(ends) = body.edge(e).ends else {
        return false;
    };
    if ends.iter().any(|&v| body.vertex(v).tolerance.is_some()) {
        return false;
    }
    let Some(span) = body.edge_interval(e) else {
        return false;
    };
    let Some((curve, _)) = body.edge_curve(e) else {
        return false;
    };
    let range = curve.range().interval;
    if span.start.min(span.end) != range.low || span.start.max(span.end) != range.high {
        return false;
    }
    let mut basis = curve;
    while let openkernel_geom::Curve::Trimmed(t) = basis {
        basis = t.basis();
    }
    let p = match basis {
        openkernel_geom::Curve::Nurbs(c)
            if same_curve(c, &boundary.curve) && range == c.domain() =>
        {
            [c.point(range.low), c.point(range.high)]
        }
        _ => {
            let Some(uv) = linear_trace(body, e, s) else {
                return false;
            };
            if uv != boundary.uv && uv != [boundary.uv[1], boundary.uv[0]] {
                return false;
            }
            uv.map(|p| s.point(p.x, p.y))
        }
    };
    let q = ends.map(|v| body.position(v));
    p == q || p == [q[1], q[0]]
}

pub(super) fn separate(body: &Body, a: FaceId, b: FaceId, sa: &Surface, sb: &Surface) -> bool {
    let (Surface::Nurbs(na), Surface::Nurbs(nb)) = (sa, sb) else {
        return false;
    };
    let (Some(ba), Some(bb)) = (boundaries(na), boundaries(nb)) else {
        return false;
    };
    let shared: Vec<_> = body
        .edges()
        .filter(|&e| {
            let faces = body.faces_of_edge(e);
            faces.contains(&a) && faces.contains(&b) && body.edge(e).tolerance.is_none()
        })
        .collect();
    for a in &ba {
        for b in &bb {
            if !same_curve(&a.curve, &b.curve) {
                continue;
            }
            if !shared
                .iter()
                .any(|&e| owns(body, e, sa, a) || owns(body, e, sb, b))
            {
                continue;
            }
            for axis in 0..3 {
                let at = a.curve.points()[0][axis];
                if !a.curve.points().iter().all(|p| p[axis] == at) {
                    continue;
                }
                for positive in [false, true] {
                    let side = |n: &NurbsSurface, boundary: &Boundary, sign: bool| {
                        n.points().iter().enumerate().all(|(i, p)| {
                            boundary.indices.contains(&i)
                                || if sign { p[axis] > at } else { p[axis] < at }
                        })
                    };
                    if side(na, a, positive) && side(nb, b, !positive) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::KnotVector;
    #[test]
    fn rounded_reversed_knots_do_not_prove_exact_contact() {
        for (k, exact) in [(0.1, false), (0.5, true)] {
            let c = NurbsCurve::new(
                2,
                KnotVector::new(vec![0., 0., 0., k, 1., 1., 1.]).unwrap(),
                vec![Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
                None,
            )
            .unwrap();
            assert!(same_curve(&c, &c));
            assert_eq!(same_curve(&c.reversed(), &c), exact);
        }
        assert!(exact_sum(f64::MAX, f64::MAX).is_none());
    }
}
