//! Variable-radius sphere envelope along a free-form rail.
use super::super::solve;
mod fan;
mod rail;
// Existing stopping-root search bound, shared with the local chart extension.
const MAX_STOP_EXTENSION: f64 = 0.25;
use super::{arc, boundary_fan, ellipse::length, surface_of, BlendError};
use openkernel_geom::{Curve, KnotVector, NurbsSurface, Surface};
use openkernel_math::{Interval, Vec3};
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

/// The rail and the walls carried on past their own ends.
///
/// Where a stop is not square to the rail, the ball that makes the last
/// of the round rests on a wall past the corner, and its section meets
/// the rail past its end. A spline stops at its border, so the ball
/// cannot be placed there on the wall as it is held.
struct Beyond {
    rail: Option<Curve>,
    walls: [Option<Surface>; 2],
}

impl Beyond {
    /// What a ball of the larger radius can need at the ends where a stop
    /// leans: a few radii of each spline that ends there, and no more of
    /// one than the stop search looks along the rail. Nothing if no stop
    /// leans or no spline ends where one does.
    fn of(body: &Body, edge: EdgeId, curve: &Curve, radii: [f64; 2]) -> Option<Self> {
        let reach = 4. * radii[0].max(radii[1]);
        let span = body.edge_interval(edge)?;
        let ends = body.edge_ends(edge)?;
        let &[a, b] = body.edge(edge).fins.as_slice() else {
            return None;
        };
        let faces = [a, b].map(|fin| body.fin_face(fin));
        let corners = [0., 1.].map(|s| curve.point_and_derivative(span.at(s)));
        let leans = [0, 1].map(|i| {
            let (corner, along) = corners[i];
            let Some(along) = along.normalized() else {
                return false;
            };
            boundary_fan(body, edge, faces, ends[i]).is_some_and(|stops| {
                stops.iter().any(|stop| {
                    (stop.surface.normal_near(corner))
                        .map_or(true, |normal| normal.cross(along).norm() > 1e-6)
                })
            })
        });
        if leans == [false, false] {
            return None;
        }
        let more = |speed: f64, width: f64| {
            (reach / speed.max(f64::MIN_POSITIVE)).min(MAX_STOP_EXTENSION * width)
        };
        let rail = (|| {
            let (spline, part) = match curve {
                Curve::Nurbs(spline) => (spline, false),
                Curve::Trimmed(trimmed) => match trimmed.basis() {
                    Curve::Nurbs(spline) => (spline, true),
                    _ => return None,
                },
                _ => return None,
            };
            if spline.is_periodic() || spline.is_closed() {
                return None;
            }
            let domain = spline.domain();
            let width = domain.high - domain.low;
            // The rail's low end is its start unless it runs against the
            // spline.
            let forward = span.start <= span.end;
            let [first, last] = if forward {
                [span.start, span.end]
            } else {
                [span.end, span.start]
            };
            let low = if leans[usize::from(!forward)] && first - domain.low <= 1e-9 * width {
                domain.low - more(spline.derivative(domain.low).norm(), width)
            } else {
                domain.low
            };
            let high = if leans[usize::from(forward)] && domain.high - last <= 1e-9 * width {
                domain.high + more(spline.derivative(domain.high).norm(), width)
            } else {
                domain.high
            };
            if low == domain.low && high == domain.high {
                // A part of a longer spline has the rest of it to go on along.
                return part.then(|| Curve::Nurbs(spline.clone()));
            }
            let further = spline.extended(Interval::new(low, high)).ok()?;
            Some(Curve::Nurbs(further))
        })();
        let walls = faces.map(|face| {
            let Surface::Nurbs(wall) = surface_of(body, face)? else {
                return None;
            };
            let (periodic, closed) = (wall.is_periodic(), wall.is_closed());
            let domains = [wall.u_domain(), wall.v_domain()];
            let shut = [periodic.0 || closed.0, periodic.1 || closed.1];
            // The borders of the wall that a leaning end is on.
            let mut on = [[false; 2]; 2];
            for i in (0..2).filter(|&i| leans[i]) {
                let (u, v) = wall.parameters_of(corners[i].0);
                for (way, at) in [u, v].into_iter().enumerate() {
                    let width = domains[way].high - domains[way].low;
                    on[way][0] |= !shut[way] && at - domains[way].low <= 1e-9 * width;
                    on[way][1] |= !shut[way] && domains[way].high - at <= 1e-9 * width;
                }
            }
            // The slowest the wall leaves a border, which is where the
            // least parameter covers the reach.
            let slowest = |way: usize, at: f64| {
                (0..=8)
                    .map(|k| {
                        let across = domains[1 - way].at(f64::from(k) / 8.);
                        if way == 0 {
                            wall.derivs(at, across).du.norm()
                        } else {
                            wall.derivs(across, at).dv.norm()
                        }
                    })
                    .fold(f64::INFINITY, f64::min)
            };
            let further = [0, 1].map(|way| {
                let domain = domains[way];
                let width = domain.high - domain.low;
                let by = |side: usize, at: f64| {
                    if on[way][side] {
                        more(slowest(way, at), width)
                    } else {
                        0.
                    }
                };
                Interval::new(
                    domain.low - by(0, domain.low),
                    domain.high + by(1, domain.high),
                )
            });
            if further == domains {
                return None;
            }
            let wider = wall.extended(further[0], further[1]).ok()?;
            Some(Surface::Nurbs(wider))
        });
        (rail.is_some() || walls.iter().any(Option::is_some)).then_some(Self { rail, walls })
    }
}

pub(super) fn roll(
    body: &Body,
    edge: EdgeId,
    curve: &Curve,
    radii: [f64; 2],
) -> Result<Body, BlendError> {
    let first = roll_within(body, edge, curve, radii, None);
    // A roll that found no place for the ball, no end for the round or no
    // smooth strip may have wanted more of a spline than there is. Where a
    // stop leans at a spline's end, carry the spline on and roll once
    // more. The round itself is still held to the walls as they are.
    if !matches!(first, Err(BlendError::TooLarge(_))) {
        return first;
    }
    let Some(beyond) = Beyond::of(body, edge, curve, radii) else {
        return first;
    };
    roll_within(body, edge, curve, radii, Some(&beyond)).or(first)
}

fn roll_within(
    body: &Body,
    edge: EdgeId,
    curve: &Curve,
    radii: [f64; 2],
    beyond: Option<&Beyond>,
) -> Result<Body, BlendError> {
    let curve = beyond.and_then(|b| b.rail.as_ref()).unwrap_or(curve);
    let bad = || BlendError::TooLarge(edge);
    let unsupported =
        || BlendError::Unsupported(edge, "a rail without two regular walls and usable stops");
    let &[a, b] = body.edge(edge).fins.as_slice() else {
        return Err(unsupported());
    };
    let faces = [a, b].map(|h| body.fin_face(h));
    let ends = body.edge_ends(edge);
    let stops = if let Some(ends) = ends {
        let [Some(start), Some(end)] = ends.map(|v| boundary_fan(body, edge, faces, v)) else {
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
    // Where the ball is placed; the finished strip is checked against the
    // walls themselves.
    let reached = [0, 1].map(|k| beyond.and_then(|b| b.walls[k].as_ref()).unwrap_or(walls[k]));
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
        let mut signs = [Vec::new(), Vec::new()];
        for i in 0..2 {
            let (p, d) = curve.point_and_derivative(span.at(i as f64));
            let outward = if i == 0 { -1. } else { 1. };
            for stop in &stops[i] {
                let crossing = stop
                    .surface
                    .normal_near(p)
                    .ok_or_else(bad)?
                    .dot((d * (delta * outward)).normalized().ok_or_else(bad)?);
                signs[i].push(if crossing.abs() > 1e-8 {
                    crossing.signum()
                } else {
                    stop.orientation.sign()
                });
            }
        }
        signs
    } else {
        [Vec::new(), Vec::new()]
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

    // Intersection charts preserve their public parameter but may change
    // speed at a chart join. Fit the rolling strip in a local C2 parameter,
    // keeping the original rail and its distance-based radius unchanged.
    let parameter =
        rail::Parameter::new(curve, span.start, span.end, &breaks, &sums, total).ok_or_else(bad)?;
    let breaks = parameter.breaks().to_vec();

    let station = |u: f64| -> Option<Ball> {
        let mapped = parameter.at(u)?;
        // A constant ball has no distance-dependent radius or derivative.
        // Reintegrating the rail at every trial fitting station can dominate
        // intersection-curve blends without contributing to their geometry.
        let (r, rate) = if radii[0] == radii[1] {
            (radii[0], 0.)
        } else {
            let distance = parameter.distance(mapped.value, integral);
            if ring {
                let (sin, cos) = (std::f64::consts::TAU * distance / total).sin_cos();
                (
                    radii[0] + (radii[1] - radii[0]) * 0.5 * (1. - cos),
                    rate * std::f64::consts::PI * sin,
                )
            } else {
                (radii[0] + rate * distance, rate)
            }
        };
        if r <= tol {
            return None;
        }
        let mut at = curve.derivs(span.at(mapped.value));
        at.d2 = at.d2 * (delta * mapped.first).powi(2) + at.d1 * (delta * mapped.second);
        at.d1 = at.d1 * (delta * mapped.first);
        let speed = at.d1.norm();
        let tangent = at.d1.normalized()?;
        let normal = |k: usize, p| Some(reached[k].normal_near(p)? * signs[k]);
        let normals = [normal(0, at.point)?, normal(1, at.point)?];
        let mut centre = at.point + solve([normals[0], normals[1], tangent], [-r, -r, 0.])?;
        // Solve both offset distances with a third equation fixing the
        // section plane. Differentiate all three for the centre velocity.
        for _ in 0..24 {
            let contact = |k: usize| {
                let (x, y) = super::super::contact_parameters(reached[k], centre);
                let n = reached[k].normal(x, y)? * signs[k];
                Some((n, (reached[k].point(x, y) - centre).dot(n) - r))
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
                let advance = speed - (centre - at.point).dot(at.d2) / speed;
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
            for (j, stop) in [stop.first().unwrap(), stop.last().unwrap()]
                .into_iter()
                .enumerate()
            {
                let e = stop.neighbours[j];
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
        if range.periodic || range.interval.contains(span.at(parameter.at(u)?.value), 0.) {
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
    let root = |i: usize, j: usize| fan::Root {
        cap: stops.as_ref().unwrap()[i][j].surface,
        sign: stop_signs[i][j],
        end: i,
        length: total,
        tolerance: trace_tolerance,
    };

    let plan = if let Some(stops) = &stops {
        match fan::breaks(stops, &mut |i, j, v| root(i, j).evaluate(&mut point, v)) {
            Some(cuts) => fan::Plan::retained(stops, cuts),
            None => {
                if let Some(carrier) = circular_carrier(curve, walls, signs, radii) {
                    return fan::overhang(
                        body,
                        edge,
                        ends.ok_or_else(bad)?,
                        stops,
                        carrier,
                        &mut |i, j, v| {
                            let u = root(i, j).evaluate(&mut point, v)?;
                            let p = point(u, v)?;
                            let cap = stops[i][j].surface;
                            let outward = if i == 0 { -1. } else { 1. };
                            let sign = stop_signs[i][j];
                            let mut crosses = false;
                            for h in [1e-6, 1e-5, 1e-4] {
                                let left = cap.signed_distance(point(u - outward * h, v)?) * sign;
                                let right = cap.signed_distance(point(u + outward * h, v)?) * sign;
                                if left > tol || right < -tol {
                                    return None;
                                }
                                crosses |= left < -tol && right > tol;
                            }
                            crosses.then_some((u, p))
                        },
                    );
                }
                fan::Plan::consumed(stops, &mut |i, j, v| root(i, j).evaluate(&mut point, v))
                    .ok_or_else(bad)?
            }
        }
    } else {
        fan::Plan {
            active: [vec![0], vec![0]],
            cuts: [vec![0., 1.], vec![0., 1.]],
        }
    };
    let cuts = &plan.cuts;

    let mut limits = BTreeMap::new();
    let mut value = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        if stops.is_none() {
            return Some((point(u, v)?, u));
        }
        let mut trim = |i: usize| {
            let j = plan.active[i][fan::part(&cuts[i], v)];
            root(i, j).evaluate(&mut point, v)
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
    let mut splits: Vec<_> = cuts
        .iter()
        .flat_map(|c| c[1..c.len() - 1].iter().copied())
        .collect();
    splits.sort_by(f64::total_cmp);
    splits.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let mut across = vec![0.; 7];
    for v in splits {
        across.extend([v; 6]);
    }
    across.extend([1.; 7]);
    let across = KnotVector::new(across).map_err(|_| bad())?;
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
                        || at.du.dot(
                            curve
                                .derivs(span.at(parameter.at(t).ok_or_else(bad)?.value))
                                .d1
                                * delta,
                        ) <= 0.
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
        // A noncircular fit across a change of stopping face can leave
        // different one-sided normals. Refine these numerical carriers;
        // analytic circles retain their established radius-scaled fit above.
        if !analytic_circle && !smooth_internal_normals(&patch) {
            let finer = fit_tolerance * 0.1;
            let floor = (tol * 1e-5).max(64. * f64::EPSILON * mid.point.norm().max(total));
            if finer < floor {
                return Err(bad());
            }
            fit_tolerance = finer;
            continue 'fit;
        }
        break patch;
    };

    let carrier = circular_carrier(curve, walls, signs, radii).filter(|carrier| {
        (0..=32).all(|i| {
            (0..=8).all(|j| {
                let (u, v) = (i as f64 / 32., j as f64 / 8.);
                let p = patch.point(u, v);
                carrier.distance_to(p) <= 0.25 * tol
                    && carrier
                        .normal_near(p)
                        .zip(patch.normal(u, v))
                        .is_some_and(|(a, b)| a.cross(b).norm() <= 1e-5)
            })
        })
    });
    if let (Some(ends), Some(stops)) = (ends, &stops) {
        // Signed distance to a bounded spline can vanish beyond
        // its edge. Verify the true projection and the branch of the cut.
        for (i, stop) in stops.iter().enumerate() {
            let outward = if i == 0 { -1. } else { 1. };
            for (part, &stop_index) in plan.active[i].iter().enumerate() {
                let stop = &stop[stop_index];
                let [lo, hi] = [cuts[i][part], cuts[i][part + 1]];
                for j in 0..=32 {
                    let across = lo + (hi - lo) * j as f64 / 32.;
                    let d = patch.derivs(i as f64, across);
                    let (u, v) = stop.surface.parameters_of(d.point);
                    let slope = stop
                        .surface
                        .normal(u, v)
                        .ok_or_else(bad)?
                        .dot(d.du.normalized().ok_or_else(bad)?);
                    let crossing = slope * outward * stop_signs[i][stop_index];
                    if stop.surface.point(u, v).distance(d.point) > tol || crossing < -1e-6 {
                        return Err(bad());
                    }
                    if crossing < 1e-6 {
                        if across != 0. && across != 1. {
                            // An isolated stationary inflection still exits
                            // the solid. A mere touch or coincident trace
                            // cannot terminate it. Check both sides of the
                            // root on the original trace, not its tangent.
                            let end = i as f64;
                            let normal = stop.surface.normal(u, v).ok_or_else(bad)?;
                            if normal
                                .cross(patch.normal(end, across).ok_or_else(bad)?)
                                .norm()
                                > 1e-5
                            {
                                return Err(bad());
                            }
                            for side in [-1., 1.] {
                                let d = patch.derivs(end, across + side * (hi - lo) / 64.);
                                let n = stop.surface.normal_near(d.point).ok_or_else(bad)?;
                                if n.dot(d.du.normalized().ok_or_else(bad)?)
                                    * outward
                                    * stop_signs[i][stop_index]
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
                                        stop_signs[i][stop_index]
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
                        let wall = walls[usize::from(across == 1.)]
                            .normal_near(d.point)
                            .ok_or_else(bad)?;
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
        }

        if stops.iter().any(|s| s.len() > 1) {
            return fan::insert(body, edge, ends, stops, &plan, patch, carrier);
        }
        arc::insert(
            body,
            edge,
            ends,
            [stops[0][0].neighbours, stops[1][0].neighbours],
            patch,
            carrier,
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

/// Constant balls rolling between two spherical walls have a circular centre
/// locus: the intersection of their exact offset spheres. Preserve its torus
/// support even when a stopping fan needs a piecewise parameterized trim fit.
fn circular_carrier(
    curve: &Curve,
    walls: [&Surface; 2],
    signs: [f64; 2],
    radii: [f64; 2],
) -> Option<Surface> {
    let Curve::Circle(circle) = curve else {
        return None;
    };
    let [Surface::Sphere(a), Surface::Sphere(b)] = walls else {
        return None;
    };
    if radii[0] != radii[1] {
        return None;
    }
    let r = radii[0];
    let delta = b.centre - a.centre;
    let d = delta.norm();
    let axis = delta.normalized()?;
    if axis.cross(circle.normal).norm() > 1e-10 {
        return None;
    }
    let [ra, rb] = [a.radius - signs[0] * r, b.radius - signs[1] * r];
    if ra <= 0. || rb <= 0. {
        return None;
    }
    let x = 0.5 * (d + (ra - rb) * (ra + rb) / d);
    let rho = ((ra - x) * (ra + x)).sqrt();
    if !rho.is_finite() || rho <= r {
        return None;
    }
    let x_axis = (circle.x_axis - axis * circle.x_axis.dot(axis)).normalized()?;
    openkernel_geom::Torus::new(a.centre + axis * x, axis, rho, r, x_axis)
        .ok()
        .map(Surface::Torus)
}

// Full-degree knots only guarantee C0. Check their geometric normals using
// each nonempty transverse span, including both one-sided knot evaluations.
fn smooth_internal_normals(patch: &NurbsSurface) -> bool {
    for swap in [false, true] {
        let (knots, degree, domain, transverse) = if swap {
            (
                patch.v_knots(),
                patch.v_degree(),
                patch.v_domain(),
                patch.u_knots(),
            )
        } else {
            (
                patch.u_knots(),
                patch.u_degree(),
                patch.u_domain(),
                patch.v_knots(),
            )
        };
        let (values, multiplicities) = knots.distinct();
        for (&t, &mult) in values.iter().zip(&multiplicities) {
            if mult != degree || t <= domain.low || t >= domain.high {
                continue;
            }
            for w in transverse.as_slice().windows(2) {
                if w[0] == w[1] {
                    continue;
                }
                for fraction in [0.25, 0.5, 0.75] {
                    let q = w[0] + fraction * (w[1] - w[0]);
                    let normal = |x| {
                        if swap {
                            patch.normal(q, x)
                        } else {
                            patch.normal(x, q)
                        }
                    };
                    if !normal(rail::adjacent(t, false))
                        .zip(normal(t))
                        .is_some_and(|(a, b)| a.distance(b) <= 0.5 * openkernel_math::tol::UNIT)
                    {
                        return false;
                    }
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod carrier_tests {
    #[test]
    fn internal_normal_check_rejects_a_folded_full_multiplicity_join() {
        use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
        use openkernel_math::Vec3;
        for folded in [false, true] {
            let points = (0..3)
                .flat_map(|i| {
                    (0..2).map(move |j| {
                        Vec3::new(i as f64, j as f64, if folded && i == 2 { 0.1 } else { 0. })
                    })
                })
                .collect();
            let patch = NurbsSurface::new(
                NurbsDirection {
                    degree: 1,
                    knots: KnotVector::new(vec![0., 0., 0.5, 1., 1.]).unwrap(),
                    count: 3,
                },
                NurbsDirection {
                    degree: 1,
                    knots: KnotVector::new(vec![0., 0., 1., 1.]).unwrap(),
                    count: 2,
                },
                points,
                None,
            )
            .unwrap();
            assert_eq!(super::smooth_internal_normals(&patch), !folded);
        }
    }

    use super::*;
    use openkernel_geom::{Circle, Sphere};
    use openkernel_math::Frame;

    #[test]
    fn spherical_offsets_preserve_exact_rolling_carriers() {
        for scale in [0.01, 1., 100.] {
            for rotated in [false, true] {
                let frame = if rotated {
                    Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                let a = Sphere::new(frame.origin(), 8. * scale, frame.z(), frame.x()).unwrap();
                let b = Sphere::new(
                    frame.origin() + frame.z() * (6. * scale),
                    9. * scale,
                    frame.z(),
                    frame.x(),
                )
                .unwrap();
                let x = (36. + 64. - 81.) / 12. * scale;
                let circle = Curve::Circle(
                    Circle::new(
                        frame.origin() + frame.z() * x,
                        frame.z(),
                        frame.x(),
                        (64. * scale * scale - x * x).sqrt(),
                    )
                    .unwrap(),
                );
                let walls = [Surface::Sphere(a), Surface::Sphere(b)];
                for signs in [[1., 1.], [-1., -1.], [1., -1.], [-1., 1.]] {
                    let r = 0.2 * scale;
                    let carrier =
                        circular_carrier(&circle, [&walls[0], &walls[1]], signs, [r, r]).unwrap();
                    let Surface::Torus(t) = &carrier else {
                        panic!("analytic rolling carrier");
                    };
                    for i in 0..32 {
                        let angle = std::f64::consts::TAU * i as f64 / 32.;
                        let centre = t.centre
                            + (t.x_axis * angle.cos() + t.axis.cross(t.x_axis) * angle.sin())
                                * t.major_radius;
                        for (sphere, sign) in [a, b].into_iter().zip(signs) {
                            assert!(
                                (centre.distance(sphere.centre) - (sphere.radius - sign * r)).abs()
                                    < 1e-11 * scale
                            );
                            let contact = sphere.centre
                                + (centre - sphere.centre).normalized().unwrap() * sphere.radius;
                            assert!((contact.distance(centre) - r).abs() < 1e-11 * scale);
                            assert!(carrier.distance_to(contact) < 1e-11 * scale);
                            assert!(
                                carrier
                                    .normal_near(contact)
                                    .unwrap()
                                    .cross((contact - sphere.centre).normalized().unwrap())
                                    .norm()
                                    < 1e-10
                            );
                        }
                    }
                    assert!(
                        circular_carrier(&circle, [&walls[0], &walls[1]], signs, [r, 1.1 * r])
                            .is_none()
                    );
                }
            }
        }
    }
}
