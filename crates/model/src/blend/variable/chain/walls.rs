//! Remove a subdivision only when its two supports can be represented
//! by one surface. Keep the original end vertices of all other trims.
mod compose;
use super::super::surface_of;
use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId, Sense, VertexId};

pub(super) fn cross(body: &mut Body, v: VertexId, a: EdgeId, b: EdgeId) -> Option<()> {
    for e in body.edges_at(v) {
        if e == a || e == b {
            continue;
        }
        let [x, y] = <[_; 2]>::try_from(body.faces_of_edge(e)).ok()?;
        let connects =
            |a, b| body.faces_of_edge(a).contains(&x) && body.faces_of_edge(b).contains(&y);
        if x == y || !(connects(a, b) || connects(b, a)) {
            return None;
        }
        let (sx, sy) = (surface_of(body, x)?, surface_of(body, y)?);
        let (ox, oy) = (body.face_orientation(x)?, body.face_orientation(y)?);
        let (line, _) = body.edge_curve(e)?;
        let span = body.edge_interval(e)?;
        let tol = body.res_linear();
        for i in 0..=16 {
            let p = line.point(span.at(i as f64 / 16.));
            if (sx.normal_near(p)? * ox.sign()).distance(sy.normal_near(p)? * oy.sign()) > 1e-8 {
                return None;
            }
        }
        let merged = match (sx, sy) {
            _ if sx == sy => None,
            (Surface::Plane(p), Surface::Plane(q))
                if (q.point - p.point).dot(p.normal).abs() < tol =>
            {
                None
            }
            (Surface::Nurbs(l), Surface::Nurbs(r)) => {
                let [start, end] = body.edge_ends(e)?.map(|id| body.position(id));
                let (l, sign) = oriented(l, start, end, true, tol)?;
                let (r, other) = oriented(r, start, end, false, tol)?;
                if sign * ox != other * oy {
                    return None;
                }
                Some((join(&l, &r, tol)?, sign * ox))
            }
            _ => return None,
        };
        let old = [body.face(x).surface?, body.face(y).surface?];
        let kept = body.kill_edge_face(e).ok()?;
        if let Some((net, way)) = merged {
            let id = body.add_surface(Surface::Nurbs(net), Sense::Positive);
            body.set_face_surface(kept, Some(id), way);
        }
        for id in old {
            if body.contains(id) {
                body.discard_if_unused(id);
            }
        }
    }
    Some(())
}

// Put the shared boundary at high U on the first patch and low U
// on the second. Orient V along the dividing edge on both patches.
fn oriented(
    net: &NurbsSurface,
    from: Vec3,
    to: Vec3,
    high: bool,
    tol: f64,
) -> Option<(NurbsSurface, Sense)> {
    if net.is_periodic() != (false, false) {
        return None;
    }
    let net = net.clamped().ok()?;
    let (nu, nv) = net.counts();
    for swap in [false, true] {
        let (n, m) = if swap { (nv, nu) } else { (nu, nv) };
        for flip in [false, true] {
            for reverse in [false, true] {
                let index = |i, j| {
                    let i = if flip { n - 1 - i } else { i };
                    let j = if reverse { m - 1 - j } else { j };
                    if swap {
                        j * nv + i
                    } else {
                        i * nv + j
                    }
                };
                let k = if high { n - 1 } else { 0 };
                if net.points()[index(k, 0)].distance(from) > tol
                    || net.points()[index(k, m - 1)].distance(to) > tol
                {
                    continue;
                }
                let dir = |v: bool, rev: bool, count| {
                    let (degree, knots) = if v {
                        (net.v_degree(), net.v_knots())
                    } else {
                        (net.u_degree(), net.u_knots())
                    };
                    let t = knots.as_slice();
                    let d = t[count] - t[0];
                    let values = (0..t.len())
                        .map(|i| {
                            if rev {
                                (t[count] - t[t.len() - 1 - i]) / d
                            } else {
                                (t[i] - t[0]) / d
                            }
                        })
                        .collect();
                    Some(NurbsDirection {
                        degree,
                        knots: KnotVector::new(values).ok()?,
                        count,
                    })
                };
                let ids = (0..n).flat_map(|i| (0..m).map(move |j| index(i, j)));
                let points = ids.clone().map(|i| net.points()[i]).collect();
                let weights = net.weights().map(|w| ids.map(|i| w[i]).collect());
                let net = NurbsSurface::new(
                    dir(swap, flip, n)?,
                    dir(!swap, reverse, m)?,
                    points,
                    weights,
                )
                .ok()?;
                return Some((
                    net,
                    if swap ^ flip ^ reverse {
                        Sense::Negative
                    } else {
                        Sense::Positive
                    },
                ));
            }
        }
    }
    None
}

// First try a change of basis alone. A geometrically identical
// boundary can also be traversed at a different speed. For a fractional
// linear map fixing both ends, its initial speed fixes the entire map.
// Always verify the resulting boundary in homogeneous coordinates.
fn join(a: &NurbsSurface, b: &NurbsSurface, tol: f64) -> Option<NurbsSurface> {
    let align = |a: &NurbsSurface, r: &NurbsSurface| {
        if a.u_degree() == r.u_degree()
            && a.v_degree() == r.v_degree()
            && a.v_knots() == r.v_knots()
        {
            stitch(a, r, tol)
        } else {
            let (l, r) = compatible(a, r)?;
            stitch(&l, &r, tol)
        }
    };
    align(a, b)
        .or_else(|| {
            let speed = a.derivs(1., 0.).dv.norm() / b.derivs(0., 0.).dv.norm();
            if !speed.is_finite() || speed <= 0. || (speed - 1.).abs() < 1e-12 {
                return None;
            }
            align(a, &rescale(b, speed)?)
        })
        .or_else(|| align(&match_rulings(a, true, b, tol)?, b))
        .or_else(|| align(a, &match_rulings(b, false, a, tol)?))
        .or_else(|| align(a, &retime_spans(b, false, a, tol)?))
        .or_else(|| align(&retime_spans(a, true, b, tol)?, b))
        .or_else(|| {
            let (l, r) = compose::pair(a, true, b, tol)?;
            align(&l, &r)
        })
        .or_else(|| {
            let (r, l) = compose::pair(b, false, a, tol)?;
            align(&l, &r)
        })
}

// At full multiplicity the neighboring spline pieces share just one
// control row. Rescale their intervals independently, preserving the
// relative positions of all lower-multiplicity knots inside each piece.
// Projection proposes the breaks. Stitch still checks the entire seam.
fn retime_spans(
    s: &NurbsSurface,
    high: bool,
    other: &NurbsSurface,
    tol: f64,
) -> Option<NurbsSurface> {
    let (knots, mult) = s.v_knots().distinct();
    let breaks: Vec<_> = (0..knots.len())
        .filter(|&i| mult[i] >= s.v_degree())
        .collect();
    if breaks.len() < 3 {
        return None;
    }
    let src = s.iso_curve(false, if high { 1. } else { 0. }).ok()?;
    let dst = other.iso_curve(false, if high { 0. } else { 1. }).ok()?;
    let target_knots = other.v_knots().distinct().0;
    let mut moved = knots.clone();
    let mut start = 0.;
    for pair in breaks.windows(2) {
        let [i, j] = [pair[0], pair[1]];
        let end = if j + 1 == knots.len() {
            1.
        } else {
            let p = src.point(knots[j]);
            let mut t = dst.parameter_of(p);
            // Do not create a sliver when both bases already break here.
            let near = target_knots.partition_point(|&k| k < t);
            for &k in &target_knots[near.saturating_sub(1)..(near + 1).min(target_knots.len())] {
                if (k - t).abs() < 1e-12 {
                    t = k;
                    break;
                }
            }
            if dst.point(t).distance(p) > tol {
                return None;
            }
            t
        };
        if end <= start {
            return None;
        }
        for k in i + 1..j {
            moved[k] = start + (end - start) * (knots[k] - knots[i]) / (knots[j] - knots[i]);
        }
        moved[j] = end;
        start = end;
    }
    if moved == knots {
        return None;
    }
    let (n, m) = s.counts();
    let u = NurbsDirection {
        degree: s.u_degree(),
        knots: s.u_knots().clone(),
        count: n,
    };
    let v = NurbsDirection {
        degree: s.v_degree(),
        knots: KnotVector::from_distinct(&moved, &mult).ok()?,
        count: m,
    };
    NurbsSurface::new(u, v, s.points().to_vec(), s.weights().map(|w| w.to_vec())).ok()
}

// A ruled patch with a common transverse parameter has the form
// (1-f(v))L(u) + f(v)R(u). Verify this identity on the complete
// homogeneous net before substituting the other seam's speed for f.
// A bowed interior with a straight boundary alone is insufficient.
fn match_rulings(
    s: &NurbsSurface,
    high: bool,
    other: &NurbsSurface,
    tol: f64,
) -> Option<NurbsSurface> {
    let (n, m) = s.counts();
    let (r, k) = other.counts();
    let weight = |net: &NurbsSurface, i: usize| net.weights().map_or(1., |w| w[i]);
    let seam = |net: &NurbsSurface, start: usize, count: usize| {
        let row = &net.points()[start..start + count];
        let d = row[count - 1] - row[0];
        if d.norm() <= tol {
            return None;
        }
        let mut f = Vec::with_capacity(count);
        for (j, &p) in row.iter().enumerate() {
            let t = (p - row[0]).dot(d) / d.norm_squared();
            if f.last().is_some_and(|&prev| prev >= t) || p.distance(row[0] + d * t) > tol {
                return None;
            }
            f.push(t);
            if weight(net, start + j) <= 0. {
                return None;
            }
        }
        Some(f)
    };
    let a = if high { (n - 1) * m } else { 0 };
    let b = if high { 0 } else { (r - 1) * k };
    let from = seam(s, a, m)?;
    let to = seam(other, b, k)?;
    let mut points = Vec::with_capacity(n * k);
    let mut weights = Vec::with_capacity(n * k);
    for i in (0..n * m).step_by(m) {
        let p = s.points()[i];
        let d = s.points()[i + m - 1] - p;
        let w = weight(s, i);
        for (j, &t) in from.iter().enumerate() {
            let ratio = weight(s, i + j) / w;
            let expected = weight(s, a + j) / weight(s, a);
            if s.points()[i + j].distance(p + d * t) > tol || (ratio / expected - 1.).abs() > 1e-12
            {
                return None;
            }
        }
        for (j, &t) in to.iter().enumerate() {
            points.push(p + d * t);
            weights.push(w * (weight(other, b + j) / weight(other, b)));
        }
    }
    let u = NurbsDirection {
        degree: s.u_degree(),
        knots: s.u_knots().clone(),
        count: n,
    };
    let v = NurbsDirection {
        degree: other.v_degree(),
        knots: other.v_knots().clone(),
        count: k,
    };
    NurbsSurface::new(
        u,
        v,
        points,
        (s.is_rational() || other.is_rational()).then_some(weights),
    )
    .ok()
}

// Substitute v = k*t/(1-t+k*t) throughout a normalized rational patch.
// Move each knot by the inverse map. In the homogeneous numerator
// and denominator the common factor cancels, leaving a product over
// the p interior knots of each basis function's support.
fn rescale(b: &NurbsSurface, k: f64) -> Option<NurbsSurface> {
    let (n, m) = b.counts();
    let p = b.v_degree();
    let knots = b.v_knots().as_slice();
    let denom = |v: f64| k * (1. - v) + v;
    let factors: Vec<f64> = (0..m)
        .map(|i| knots[i + 1..=i + p].iter().map(|&t| k / denom(t)).product())
        .collect();
    let weights = (0..n * m)
        .map(|i| b.weights().map_or(1., |w| w[i]) * factors[i % m])
        .collect();
    let u = NurbsDirection {
        degree: b.u_degree(),
        knots: b.u_knots().clone(),
        count: n,
    };
    let v = NurbsDirection {
        degree: p,
        knots: KnotVector::new(knots.iter().map(|&t| t / denom(t)).collect()).ok()?,
        count: m,
    };
    NurbsSurface::new(u, v, b.points().to_vec(), Some(weights)).ok()
}

// A tensor-product patch changes basis one control polygon at a time.
// Elevate along the roll independently. Across it, every row must use
// the same degree and knots so the two boundary rows can be compared.
fn compatible(a: &NurbsSurface, b: &NurbsSurface) -> Option<(NurbsSurface, NurbsSurface)> {
    let p = a.u_degree().max(b.u_degree());
    let mut rows = Vec::new();
    let mut directions = Vec::new();
    for s in [a, b] {
        let (n, m) = s.counts();
        let mut columns = Vec::with_capacity(m);
        for j in 0..m {
            let ids = (0..n).map(|i| i * m + j);
            let points = ids.clone().map(|i| s.points()[i]).collect();
            let weights = s.weights().map(|w| ids.map(|i| w[i]).collect());
            let c = NurbsCurve::new(s.u_degree(), s.u_knots().clone(), points, weights).ok()?;
            columns.push(c.elevated(p).ok()?);
        }
        let count = columns[0].points().len();
        directions.push(NurbsDirection {
            degree: p,
            knots: columns[0].knots().clone(),
            count,
        });
        for i in 0..count {
            let points = columns.iter().map(|c| c.points()[i]).collect();
            let weights = s.weights().map(|_| {
                columns
                    .iter()
                    .map(|c| c.weights().map_or(1., |w| w[i]))
                    .collect()
            });
            rows.push(NurbsCurve::new(s.v_degree(), s.v_knots().clone(), points, weights).ok()?);
        }
    }
    let rows = NurbsCurve::made_alike(&rows).ok()?;
    let v = NurbsDirection {
        degree: rows[0].degree(),
        knots: rows[0].knots().clone(),
        count: rows[0].points().len(),
    };
    let patch = |u, curves: &[NurbsCurve]| {
        let points = curves
            .iter()
            .flat_map(|c| c.points().iter().copied())
            .collect();
        let weights = curves.iter().any(|c| c.weights().is_some()).then(|| {
            curves
                .iter()
                .flat_map(|c| (0..v.count).map(move |i| c.weights().map_or(1., |w| w[i])))
                .collect()
        });
        NurbsSurface::new(u, v.clone(), points, weights).ok()
    };
    let (left, right) = rows.split_at(directions[0].count);
    let [u, w] = directions.try_into().ok()?;
    Some((patch(u, left)?, patch(w, right)?))
}

// Share the complete boundary row in homogeneous coordinates.
// Identical transverse bases make that an exact knot join.
fn stitch(a: &NurbsSurface, b: &NurbsSurface, tol: f64) -> Option<NurbsSurface> {
    let (n, m) = a.counts();
    let p = a.u_degree();
    if p != b.u_degree() || a.v_degree() != b.v_degree() || a.v_knots() != b.v_knots() {
        return None;
    }
    let w = |s: &NurbsSurface, i| s.weights().map_or(1., |ws| ws[i]);
    let start = (n - 1) * m;
    let scale = w(a, start) / w(b, 0);
    for j in 0..m {
        if a.points()[start + j].distance(b.points()[j]) > tol
            || (w(b, j) * scale / w(a, start + j) - 1.).abs() > 1e-12
        {
            return None;
        }
    }
    let mut knots = a.u_knots().as_slice()[..n + p].to_vec();
    knots.extend(b.u_knots().as_slice()[p + 1..].iter().map(|x| x + 1.));
    let u = NurbsDirection {
        degree: p,
        knots: KnotVector::new(knots).ok()?,
        count: n + b.counts().0 - 1,
    };
    let v = NurbsDirection {
        degree: a.v_degree(),
        knots: a.v_knots().clone(),
        count: m,
    };
    let mut points = a.points().to_vec();
    points.extend_from_slice(&b.points()[m..]);
    let weights = (a.is_rational() || b.is_rational()).then(|| {
        (0..n * m)
            .map(|i| w(a, i))
            .chain((m..b.points().len()).map(|i| scale * w(b, i)))
            .collect()
    });
    NurbsSurface::new(u, v, points, weights).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curved_seam_with_different_span_lengths() {
        // Two bowed patches meet on a parabolic edge. A simple knot
        // within the first piece must travel with its interval.
        let wall = |x: f64, split: f64, bump: f64| {
            let u = NurbsDirection {
                degree: 2,
                count: 3,
                knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            };
            let v = NurbsDirection {
                degree: 2,
                count: 6,
                knots: KnotVector::from_distinct(&[0., split * 0.5, split, 1.], &[3, 1, 2, 3])
                    .unwrap(),
            };
            let mut pts = vec![];
            for i in 0..3 {
                // y is linear in each piece, z=y², with one inserted knot.
                for (y, z) in [
                    (0., 0.),
                    (0.125, 0.),
                    (0.375, 0.125),
                    (0.5, 0.25),
                    (0.75, 0.5 + bump),
                    (1., 1.),
                ] {
                    pts.push(Vec3::new(
                        x + i as f64 * 0.5,
                        y,
                        z + if i == 1 { 0.2 } else { 0. },
                    ));
                }
            }
            NurbsSurface::new(u, v, pts, None).unwrap()
        };
        let a = wall(0., 0.5, 0.);
        let b = wall(1., 0.2, 0.);
        let joined = join(&a, &b, 1e-9).unwrap();
        for i in 0..=30 {
            let v = i as f64 / 30.;
            let t = if v < 0.5 {
                0.4 * v
            } else {
                0.2 + 1.6 * (v - 0.5)
            };
            for u in [0., 0.4, 1.] {
                assert!(joined.point(u, v).distance(a.point(u, v)) < 1e-12);
                assert!(joined.point(1. + u, v).distance(b.point(u, t)) < 1e-12);
            }
        }
        // Even matching break points cannot justify altering an interior pole.
        assert!(join(&a, &wall(1., 0.2, 0.01), 1e-9).is_none());
    }

    #[test]
    fn transfer_a_rational_speed_only_across_common_rulings() {
        let u = NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        };
        let v = NurbsDirection {
            degree: 2,
            count: 3,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        };
        let wall = |mid: f64, lift: f64, reverse: bool, weight: f64| {
            let pts = (0..2)
                .flat_map(|i| {
                    let x = i as f64;
                    [
                        Vec3::new(x, 0., 0.),
                        Vec3::new(x, mid, if i == 0 { lift } else { 0. }),
                        Vec3::new(x, if reverse { 0.3 } else { 1. }, 0.),
                    ]
                })
                .collect();
            NurbsSurface::new(
                u.clone(),
                v.clone(),
                pts,
                Some(vec![1., weight, 1., 2., 1., 2.]),
            )
            .unwrap()
        };
        let source = wall(0.2, 0., false, 0.5);
        let target = wall(0.6, 0., false, 0.5);
        let transfer = |s: &NurbsSurface| match_rulings(s, true, &target, 1e-9);
        let net = transfer(&source).unwrap();
        for i in 0..=20 {
            let v = i as f64 / 20.;
            for u in [0., 0.25, 0.75, 1.] {
                assert!(net.point(u, v).distance(target.point(u, v)) < 1e-12);
            }
        }
        assert!(transfer(&wall(0.2, 0.01, false, 0.5)).is_none());
        assert!(transfer(&wall(0.6, 0., true, 0.5)).is_none());
        assert!(transfer(&wall(0.2, 0., false, 0.8)).is_none());
    }

    #[test]
    fn fractional_linear_map_preserves_a_weighted_multispan_wall() {
        let u = NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        };
        let v = NurbsDirection {
            degree: 2,
            count: 4,
            knots: KnotVector::from_distinct(&[0., 0.35, 1.], &[3, 1, 3]).unwrap(),
        };
        let points = (0..8)
            .map(|i| Vec3::new((i / 4) as f64, (i % 4) as f64, (i as f64).sin()))
            .collect();
        let net = NurbsSurface::new(
            u,
            v,
            points,
            Some(vec![1., 0.8, 1.3, 2., 0.6, 1., 1.5, 0.9]),
        )
        .unwrap();
        for k in [0.25, 1.8] {
            let mapped = rescale(&net, k).unwrap();
            for i in 0..=30 {
                let t = i as f64 / 30.;
                for u in [0., 0.4, 1.] {
                    assert!(
                        mapped
                            .point(u, t)
                            .distance(net.point(u, k * t / (1. - t + k * t)))
                            < 1e-12
                    );
                }
            }
        }
    }
}
