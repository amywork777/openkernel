//! Variable-radius sphere envelope along a free-form rail.
use super::super::solve;
use super::{arc, boundary, ellipse::length, surface_of, BlendError};
use openkernel_geom::{Curve, KnotVector, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId};
use std::collections::BTreeMap;

pub(super) fn is_spline(c: &Curve) -> bool {
    match c {
        Curve::Trimmed(t) => is_spline(t.basis()),
        Curve::Nurbs(_) | Curve::Sp(_) | Curve::Intersection(_) => true,
        _ => false,
    }
}

#[derive(Clone, Copy)]
struct Ball {
    centre: Vec3,
    velocity: Vec3,
    contacts: [Vec3; 2],
    r: f64,
    dr: f64,
}

pub(super) fn roll(
    body: &Body,
    edge: EdgeId,
    curve: &Curve,
    radii: [f64; 2],
) -> Result<Body, BlendError> {
    let bad = || BlendError::TooLarge(edge);
    let unsupported =
        || BlendError::Unsupported(edge, "a rail without two regular walls and usable stops");
    let &[a, b] = body.edge(edge).fins.as_slice() else {
        return Err(unsupported());
    };
    let faces = [a, b].map(|h| body.fin_face(h));
    let ends = body.edge_ends(edge);
    let stops = if let Some(ends) = ends {
        let [Some(start), Some(end)] = ends.map(|v| boundary(body, edge, faces, v)) else {
            return Err(unsupported());
        };
        Some([start, end])
    } else {
        None
    };
    let ring = ends.is_none();
    let [Some(sa), Some(sb)] = faces.map(|f| surface_of(body, f)) else {
        return Err(unsupported());
    };
    let walls = [sa, sb];
    let [Some(wa), Some(wb)] = faces.map(|f| body.face_orientation(f)) else {
        return Err(unsupported());
    };
    let span = body.edge_interval(edge).ok_or_else(unsupported)?;
    let delta = span.end - span.start;
    let tol = body.res_linear();
    // The stop bounds the retained rail interval, including cavity rails
    // whose material orientation is reversed. Orient the cut by the rail's
    // outward tangent rather than assuming it exits the material.
    let stop_signs = if let Some(stops) = &stops {
        let mut signs = [0.; 2];
        for i in 0..2 {
            let (p, d) = curve.point_and_derivative(span.at(i as f64));
            let outward = if i == 0 { -1. } else { 1. };
            let crossing = stops[i]
                .surface
                .normal_near(p)
                .ok_or_else(bad)?
                .dot((d * (delta * outward)).normalized().ok_or_else(bad)?);
            signs[i] = if crossing.abs() > 1e-8 {
                crossing.signum()
            } else {
                stops[i].orientation.sign()
            };
        }
        signs
    } else {
        [1.; 2]
    };

    let mid = curve.derivs(span.at(0.5));
    let tangent = (mid.d1 * delta).normalized().ok_or_else(unsupported)?;
    let na = sa.normal_near(mid.point).ok_or_else(unsupported)? * wa.sign();
    let nb = sb.normal_near(mid.point).ok_or_else(unsupported)? * wb.sign();
    let rise = nb.dot(na.cross(tangent * body.fin(a).sense.sign()));
    if rise.abs() < 1e-6 {
        return Err(BlendError::Smooth(edge));
    }
    let signs = [wa.sign(), wb.sign()].map(|s| -rise.signum() * s);

    // Integrate each knot span once. Partial spans retain the sign of
    // the extension when a plane cuts beyond the original vertex.
    let mut breaks = vec![0., 1.];
    for t in curve.breaks_within(span.start.min(span.end), span.start.max(span.end)) {
        breaks.push((t - span.start) / delta);
    }
    breaks.sort_by(f64::total_cmp);
    let integral = |u: f64, v: f64| {
        length(
            |s| curve.derivative(span.at(u + s)).norm() * delta.abs(),
            v - u,
        )
    };
    let mut sums = vec![0.];
    for w in breaks.windows(2) {
        sums.push(sums.last().copied().unwrap() + integral(w[0], w[1]));
    }
    let total = *sums.last().unwrap();
    if !total.is_finite() || total <= tol {
        return Err(bad());
    }
    let rate = (radii[1] - radii[0]) / total;

    let station = |u: f64| -> Option<Ball> {
        let i = breaks.partition_point(|&x| x <= u).saturating_sub(1);
        let distance = sums[i] + integral(breaks[i], u);
        let (r, rate) = if ring {
            let (sin, cos) = (std::f64::consts::TAU * distance / total).sin_cos();
            (
                radii[0] + (radii[1] - radii[0]) * 0.5 * (1. - cos),
                rate * std::f64::consts::PI * sin,
            )
        } else {
            (radii[0] + rate * distance, rate)
        };
        if r <= tol {
            return None;
        }
        let at = curve.derivs(span.at(u));
        let speed = at.d1.norm() * delta.abs();
        let tangent = (at.d1 * delta).normalized()?;
        let normal = |k: usize, p| Some(walls[k].normal_near(p)? * signs[k]);
        let normals = [normal(0, at.point)?, normal(1, at.point)?];
        let mut centre = at.point + solve([normals[0], normals[1], tangent], [-r, -r, 0.])?;
        // Solve both offset distances with a third equation fixing the
        // section plane. Differentiate all three for the centre velocity.
        for _ in 0..24 {
            let contact = |k: usize| {
                let (x, y) = walls[k].parameters_of(centre);
                let n = walls[k].normal(x, y)? * signs[k];
                Some((n, (walls[k].point(x, y) - centre).dot(n) - r))
            };
            let (na, da) = contact(0)?;
            let (nb, db) = contact(1)?;
            let contacts = [na, nb];
            let rows = [na, nb, tangent];
            let step = solve(rows, [da, db, (at.point - centre).dot(tangent)])?;
            if !step.is_finite() {
                return None;
            }
            // Loose Newton termination introduces small jumps when adjacent
            // stations take different iteration counts. A positional fit can
            // amplify these jumps into an inaccurate contact normal. Converge
            // below the fitting scale, with a floor for coordinate roundoff.
            let station_tolerance = (tol * 1e-6).max(16. * f64::EPSILON * at.point.norm().max(r));
            if step.norm() <= station_tolerance {
                let dr = rate * speed;
                let advance = speed - (centre - at.point).dot(at.d2) * delta.powi(2) / speed;
                if advance <= 0. {
                    return None;
                }
                let velocity = solve(rows, [-dr, -dr, advance])?;
                return Some(Ball {
                    centre,
                    velocity,
                    contacts,
                    r,
                    dr,
                });
            }
            centre += step;
        }
        None
    };
    // Check clearance at the stops before spending time on a fit.
    if let (Some(stops), Some(ends)) = (&stops, ends) {
        for (i, stop) in stops.iter().enumerate() {
            let b = station(i as f64).ok_or_else(bad)?;
            for (j, &e) in stop.neighbours.iter().enumerate() {
                let [a, z] = body.edge_ends(e).ok_or_else(unsupported)?;
                let p = body.position(ends[i]);
                let d = body.position(if a == ends[i] { z } else { a }) - p;
                let x = b.centre + b.contacts[j] * b.r;
                if (x - p).dot(d) >= d.norm_squared() && stop.surface.signed_distance(x).abs() < tol
                {
                    return Err(bad());
                }
            }
        }
    } else {
        // The moving ball must stay clear of every other trim.
        let centres = (0..=96)
            .map(|i| station(i as f64 / 96.))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(bad)?;
        for face in faces {
            for &l in &body.face(face).loops {
                for &fin in body.loop_(l).fins() {
                    let other = body.fin(fin).edge;
                    if other == edge {
                        continue;
                    }
                    let (c, _) = body.edge_curve(other).ok_or_else(unsupported)?;
                    let extent = body.edge_interval(other).ok_or_else(unsupported)?;
                    for i in 0..=32 {
                        let p = c.point(extent.at(i as f64 / 32.));
                        if centres.windows(2).any(|w| {
                            let (a, b) = (w[0], w[1]);
                            let d = b.centre - a.centre;
                            let t = ((p - a.centre).dot(d)
                                / d.norm_squared().max(f64::MIN_POSITIVE))
                            .clamp(0., 1.);
                            p.distance(a.centre + d * t) <= a.r + t * (b.r - a.r) + tol
                        }) {
                            return Err(bad());
                        }
                    }
                }
            }
        }
    }
    // Repeated trial grids share stations. Bound memoization storage without
    // turning a full cache into a geometric failure. The fitter separately
    // bounds its control grid and still rejects folds and unmet accuracy.
    let mut cache = BTreeMap::new();
    let mut section = |u: f64, v: f64| -> Option<Vec3> {
        if cache.len() >= 65_536 && !cache.contains_key(&u.to_bits()) {
            cache.clear();
        }
        let b = (*cache.entry(u.to_bits()).or_insert_with(|| station(u)))?;
        Some(b.centre + arc::envelope(b.velocity, b.dr, b.contacts, v)? * b.r)
    };
    // A varying radius tips the sphere envelope even at a square
    // stop. Its middle can fall just outside the rail domain while
    // both contacts are inside. Continue that trace from the last
    // smooth span. Limit extrapolation to two sample spacings and
    // check agreement at two spacings before accepting it.
    let mut point = |u: f64, v: f64| -> Option<Vec3> {
        let range = curve.range();
        if range.periodic || range.interval.contains(span.at(u), 0.) {
            return section(u, v);
        }
        let (end, width) = if u < 0. {
            (0., breaks[1])
        } else {
            (1., breaks[breaks.len() - 2] - 1.)
        };
        let step = width.signum() * (width.abs() / 8.).min(0.003);
        if (u - end).abs() > 1.5 * step.abs() {
            return None;
        }
        let mut extend = |h: f64| -> Option<Vec3> {
            let mut p = [Vec3::ZERO; 7];
            for (i, x) in p.iter_mut().enumerate() {
                *x = section(end + h * i as f64, v)?;
            }
            // Neville interpolation of the seven section samples.
            for n in 1..7 {
                for i in 0..7 - n {
                    p[i] = p[i].lerp(p[i + 1], ((u - end) / h - i as f64) / n as f64);
                }
            }
            Some(p[0])
        };
        // Rational rails may change rapidly just inside the endpoint. A
        // fixed sampling interval can fail the agreement check even for a
        // tiny extension. Refine that interval, retaining both the positional
        // tolerance and the bound on how far we extrapolate from its samples.
        let mut step = step;
        for _ in 0..8 {
            if (u - end).abs() > 1.5 * step.abs() {
                break;
            }
            if let (Some(x), Some(y)) = (extend(step), extend(0.75 * step)) {
                if x.distance(y) < tol * 0.05 {
                    return Some(y);
                }
            }
            step *= 0.5;
        }
        None
    };
    // Each trace across the moving section meets a stop at its own
    // parameter. A one-sided derivative avoids probing outside a
    // clamped spline just to confirm a perpendicular stop.
    // Stop roots must be smoother than the finest positional fit. A fixed
    // body-resolution residual can exceed that fit on a small-radius blend.
    let trace_tolerance = (tol * 1e-6).min(radii[0].min(radii[1]) * 1e-9);
    let mut limits = BTreeMap::new();
    let mut value = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        let Some(stops) = &stops else {
            return Some((point(u, v)?, u));
        };
        let mut trim = |i: usize| -> Option<f64> {
            let cap = stops[i].surface;
            let outward = if i == 0 { -1. } else { 1. };
            let mut h = |x| Some(stop_signs[i] * cap.signed_distance(point(x, v)?));
            let origin = i as f64;
            let mut t = origin;
            let step = -outward * 1e-6;
            for _ in 0..15 {
                let d = h(t)?;
                // A small distance residual can still put the trace
                // far from a grazing root. Bound the correction along
                // the rail as well. At an exact wall contact the two
                // branches coincide and the derivative can vanish.
                if d == 0.
                    || (t == origin && d.abs() <= (64. * f64::EPSILON * total).min(trace_tolerance))
                    || (t == origin && (v == 0. || v == 1.) && d.abs() <= trace_tolerance)
                {
                    return Some(t);
                }
                let slope = (h(t + step)? - d) / step;
                if d.abs() <= trace_tolerance * (slope.abs() / total).min(1.) {
                    return Some(t);
                }
                if slope * outward < total * 1e-7 {
                    break;
                }
                t -= d / slope;
                if (t - origin).abs() > 0.25 {
                    break;
                }
            }
            // Near a tangent stop there can be two roots equally
            // close to the vertex. Search towards the outside from a
            // point inside the end face (and vice versa), then bisect.
            let d = h(origin)?;
            let dir = -outward * d.signum();
            let mut a = origin;
            for k in 0..=18 {
                let mut b = origin + dir * 2f64.powi(k - 20);
                if h(b)?.signum() != d.signum() {
                    for _ in 0..48 {
                        let m = (a + b) * 0.5;
                        if h(m)?.signum() == d.signum() {
                            a = m;
                        } else {
                            b = m;
                        }
                    }
                    return Some((a + b) * 0.5);
                }
                a = b;
            }
            None
        };
        let (lo, hi) = *limits
            .entry(v.to_bits())
            .or_insert_with(|| (trim(0), trim(1)));
        let (lo, hi) = (lo?, hi?);
        if hi <= lo {
            return None;
        }
        let t = lo + (hi - lo) * u;
        Some((point(t, v)?, t))
    };
    // Across a cubic rail knot the derivative of curvature can jump.
    // A varying radius carries this jump into the section velocity.
    // Spread two of the six copies symmetrically. The mean of
    // those six knots stays at the station, so the fit samples it
    // exactly once. The narrow transition keeps the normal continuous
    // without forcing a common speed over the full adjacent spans.
    let mut along = vec![0.; 7];
    for w in breaks.windows(3) {
        let u = w[1];
        let width = (u - w[0]).min(w[2] - u);
        let h = (100. * tol / total).min(0.01 * width);
        if ring {
            along.extend([u - h, u, u, u, u, u + h]);
        } else {
            along.extend([u; 5]);
        }
    }
    along.extend([1.; 7]);
    let along = KnotVector::new(along).map_err(|_| bad())?;
    let across = KnotVector::bezier(6, 0., 1.).map_err(|_| bad())?;
    // Analytic circular rails can become support seams of another strip;
    // their exact stations permit a radius-scaled angular fit. Spline rails
    // retain the adaptive budget used by their numerical curvature estimates.
    let analytic_circle =
        matches!(curve, Curve::Circle(_)) && walls.iter().all(|s| !matches!(s, Surface::Nurbs(_)));
    let mut fit_tolerance = if analytic_circle {
        (tol * 0.1).min(radii[0].min(radii[1]) * 1e-8)
    } else {
        tol * 0.1
    };
    let patch = 'fit: loop {
        let patch = NurbsSurface::approximating(
            (6, along.clone()),
            (6, across.clone()),
            (ring, false),
            (true, true),
            fit_tolerance,
            &mut |u, v| Some((value(u, v)?.0, 1.)),
        )
        .map_err(|_| bad())?;
        // Reject folds and contacts outside a bounded surface. Its signed
        // distance alone only measures the normal component at a boundary.
        for pair in breaks.windows(2) {
            for i in 0..=32 {
                let u = pair[0] + (pair[1] - pair[0]) * i as f64 / 32.;
                for j in 0..=8 {
                    let v = j as f64 / 8.;
                    let (p, t) = value(u, v).ok_or_else(bad)?;
                    let at = patch.derivs(u, v);
                    if p.distance(at.point) > tol
                        || at.du.dot(curve.derivs(span.at(t)).d1 * delta) <= 0.
                    {
                        return Err(bad());
                    }
                    if j == 0 || j == 8 {
                        let wall = walls[j / 8];
                        let (x, y) = wall.parameters_of(at.point);
                        if wall.point(x, y).distance(at.point) > tol
                            || patch
                                .normal(u, v)
                                .ok_or_else(bad)?
                                .cross(wall.normal(x, y).ok_or_else(bad)?)
                                .norm()
                                > 1e-5
                        {
                            // A positional fit can miss the normal tolerance on
                            // a small patch. Retry at a radius-scaled precision;
                            // keep the same geometric acceptance checks.
                            let finer = (tol * 0.01).min(radii[0].min(radii[1]) * 1e-6);
                            if fit_tolerance > finer {
                                fit_tolerance = finer;
                                continue 'fit;
                            }
                            return Err(bad());
                        }
                    }
                }
            }
        }
        break patch;
    };
    if let (Some(ends), Some(stops)) = (ends, &stops) {
        // Signed distance to a bounded spline can vanish beyond
        // its edge. Verify the true projection and the branch of the cut.
        for (i, stop) in stops.iter().enumerate() {
            let outward = if i == 0 { -1. } else { 1. };
            for j in 0..=32 {
                let d = patch.derivs(i as f64, j as f64 / 32.);
                let (u, v) = stop.surface.parameters_of(d.point);
                let slope = stop
                    .surface
                    .normal(u, v)
                    .ok_or_else(bad)?
                    .dot(d.du.normalized().ok_or_else(bad)?);
                let crossing = slope * outward * stop_signs[i];
                if stop.surface.point(u, v).distance(d.point) > tol || crossing < -1e-6 {
                    return Err(bad());
                }
                if crossing < 1e-6 {
                    if j != 0 && j != 32 {
                        // An isolated stationary inflection still exits
                        // the solid. A mere touch or coincident trace
                        // cannot terminate it. Check both sides of the
                        // root on the original trace, not its tangent.
                        let end = i as f64;
                        let across = j as f64 / 32.;
                        let normal = stop.surface.normal(u, v).ok_or_else(bad)?;
                        if normal
                            .cross(patch.normal(end, across).ok_or_else(bad)?)
                            .norm()
                            > 1e-5
                        {
                            return Err(bad());
                        }
                        for side in [-1., 1.] {
                            let d = patch.derivs(end, across + side / 64.);
                            let n = stop.surface.normal_near(d.point).ok_or_else(bad)?;
                            if n.dot(d.du.normalized().ok_or_else(bad)?) * outward * stop_signs[i]
                                <= 1e-6
                            {
                                return Err(bad());
                            }
                        }
                        let mut crosses = false;
                        for k in 0..=10 {
                            let h = outward * 2f64.powi(k - 18);
                            let mut residual = |u| {
                                Some(
                                    stop_signs[i]
                                        * stop.surface.signed_distance(value(u, across)?.0),
                                )
                            };
                            let left = residual(end - h).ok_or_else(bad)?;
                            let right = residual(end + h).ok_or_else(bad)?;
                            if left > tol || right < -tol {
                                return Err(bad());
                            }
                            if left < -tol && right > tol {
                                crosses = true;
                                break;
                            }
                        }
                        if !crosses {
                            return Err(bad());
                        }
                        continue;
                    }
                    // At the section boundary the wall and stop
                    // themselves must be tangent.
                    let wall = walls[j / 32].normal_near(d.point).ok_or_else(bad)?;
                    if wall
                        .cross(stop.surface.normal(u, v).ok_or_else(bad)?)
                        .norm()
                        > 1e-6
                    {
                        return Err(bad());
                    }
                }
            }
        }
        arc::insert(
            body,
            edge,
            ends,
            [stops[0].neighbours, stops[1].neighbours],
            patch,
        )
    } else {
        let (x, y) = sa.parameters_of(patch.point(0., 0.));
        let facing = patch
            .normal(0., 0.)
            .ok_or_else(bad)?
            .dot(sa.normal(x, y).ok_or_else(bad)?)
            * wa.sign();
        crate::rolled::insert_ring(body, edge, patch, openkernel_topo::Sense::Positive, facing)
    }
}
