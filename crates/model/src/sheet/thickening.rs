//! Build caps and walls with shared topology, retaining arbitrary UV trims.
use super::{bad, finish, support, Body, BodyKind, Curve, ModelError, NurbsSurface, Sense};
use openkernel_geom::{KnotVector, Line, NurbsCurve, SpCurve, TrimmedCurve};

pub(super) fn thicken(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    let source = support(sheet)?;
    let shifted = super::offset_sheet(sheet, distance)?;
    let target = support(&shifted)?;
    let mut wires = super::curved::wires(sheet)?;
    let mut source_chart = source.clone();
    let mut target_chart = target.clone();
    // Keep a wide polar lune away from the support seam. Independent
    // exchange readers otherwise select its narrow periodic complement.
    if wires.len() == 1
        && wires[0]
            .iter()
            .filter(|uv| collapsed_spherical_pole(source, uv))
            .count()
            == 2
    {
        let (low, high) = wires[0]
            .iter()
            .flat_map(|uv| uv.points())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
                (low.min(p.x), high.max(p.x))
            });
        let span = high - low;
        if span > std::f64::consts::PI && span < std::f64::consts::TAU {
            let angle = low - (std::f64::consts::TAU - span) * 0.5;
            for chart in [&mut source_chart, &mut target_chart] {
                if let super::Surface::Sphere(sphere) = chart {
                    sphere.x_axis = sphere.x_axis * angle.cos()
                        + sphere.axis.cross(sphere.x_axis) * angle.sin();
                }
            }
            let shift = openkernel_math::Transform::translation(openkernel_math::Vec3::X * -angle);
            for uv in wires.iter_mut().flatten() {
                *uv = uv.transformed(&shift);
            }
        }
    }
    let source = &source_chart;
    let target = &target_chart;
    // Cone offsets may reanchor their V chart after the reference circle
    // collapses. That constructor retains wire order and curve parameters.
    // Other offsets keep source UV coordinates, regardless of rebuilt loop order.
    let target_wires = if matches!(source, super::Surface::Cone(_)) {
        super::curved::wires(&shifted)?
    } else {
        wires.clone()
    };
    if wires.len() != target_wires.len()
        || wires
            .iter()
            .zip(&target_wires)
            .any(|(a, b)| a.len() != b.len())
    {
        return Err(bad("offset changed boundary correspondence"));
    }
    let mut body = Body::new(BodyKind::Solid);
    body.set_resolution(sheet.res_size(), sheet.res_linear())
        .map_err(|_| bad("invalid resolution"))?;
    let region = body.add_region(true);
    let sign = if distance > 0. {
        Sense::Positive
    } else {
        Sense::Negative
    };
    if wires.is_empty() {
        // Each closed cap is a separate connected shell. Placing two
        // disjoint toroidal skins in one shell violates its Euler topology.
        let cavity = body.add_region(false);
        for (surface, sense) in [(source, sign.flipped()), (target, sign)] {
            let outside = if sense == Sense::Negative {
                cavity
            } else {
                body.exterior()
            };
            let front = body.add_shell(outside);
            let back = body.add_shell(region);
            let id = body.add_surface(surface.clone(), Sense::Positive);
            body.add_face(Some(id), sense, front, back);
        }
        return finish(body);
    }
    let front = body.add_shell(body.exterior());
    let back = body.add_shell(region);
    let mut caps = Vec::new();
    for (surface, sense) in [(source, sign.flipped()), (target, sign)] {
        let id = body.add_surface(surface.clone(), Sense::Positive);
        caps.push(body.add_face(Some(id), sense, front, back));
    }
    for (wire, target_wire) in wires.into_iter().zip(target_wires) {
        // An exact spherical pole is a point, not a rim. Its UV segment
        // spans different longitudes but both endpoints share one physical
        // vertex. Keep the matching cap boundaries and omit the zero-area
        // wall. Near-pole latitude rims remain real geometry.
        let (wire, target_wire): (Vec<_>, Vec<_>) = wire
            .into_iter()
            .zip(target_wire)
            .filter(|(uv, _)| !collapsed_spherical_pole(source, uv))
            .unzip();
        if wire.is_empty() {
            return Err(bad("sheet boundary collapses to a pole"));
        }
        // A closed boundary is divided into four exact parameter intervals.
        // Bounded walls avoid an ambiguous periodic projection at the seam
        // when exchanged with formats that reconstruct adjacent-face UV data.
        let split_ring = wire.len() == 1
            && SpCurve::new(source.clone(), wire[0].clone())?
                .range()
                .period()
                .is_some();
        let split = |wire: Vec<NurbsCurve>| -> Result<Vec<NurbsCurve>, ModelError> {
            if split_ring {
                let c = &wire[0];
                let d = c.domain();
                (0..4)
                    .map(|i| {
                        portion(
                            c,
                            d.low + d.length() * i as f64 / 4.,
                            d.low + d.length() * (i + 1) as f64 / 4.,
                        )
                    })
                    .collect()
            } else {
                Ok(wire)
            }
        };
        let wire = split(wire)?;
        let target_wire = split(target_wire)?;
        let mut vertices = [Vec::new(), Vec::new()];
        for (k, surface) in [source, target].iter().enumerate() {
            for uv in if k == 0 { &wire } else { &target_wire } {
                let p = uv.point(uv.domain().low);
                let p = body.add_point(surface.point(p.x, p.y));
                vertices[k].push(body.add_vertex(p));
            }
        }
        let mut rims = [Vec::new(), Vec::new()];
        for (k, surface) in [source, target].iter().enumerate() {
            for (i, uv) in (if k == 0 { &wire } else { &target_wire })
                .iter()
                .enumerate()
            {
                let analytic = super::conical::circular_rim(surface, uv)?;
                let c = if let Some(circle) = analytic {
                    circle
                } else {
                    let c: Curve = SpCurve::new((*surface).clone(), uv.clone())?.into();
                    TrimmedCurve::new(c, uv.domain().low, uv.domain().high)?
                };
                let c = body.add_curve(c, Sense::Positive);
                let ends = Some([vertices[k][i], vertices[k][(i + 1) % wire.len()]]);
                rims[k].push(body.add_edge(ends, Some(c)));
            }
        }
        let mut uprights = Vec::new();
        for (&bottom, &top) in vertices[0].iter().zip(&vertices[1]) {
            let a = body.position(bottom);
            let b = body.position(top);
            let c = body.add_curve(
                Line::new(a, (b - a).normalized().ok_or(bad("collapsed thickness"))?)?,
                Sense::Positive,
            );
            uprights.push(body.add_edge(Some([bottom, top]), Some(c)));
        }
        for (k, sense) in [sign.flipped(), sign].into_iter().enumerate() {
            let mut uses: Vec<_> = rims[k].iter().map(|&e| (e, sense)).collect();
            if sense == Sense::Negative {
                uses.reverse();
            }
            body.add_loop(caps[k], &uses)
                .map_err(|_| bad("invalid cap loop"))?;
        }
        for (i, uv) in wire.iter().enumerate() {
            let uv = uv.over(0., 1.)?;
            let target_uv = target_wire[i].over(0., 1.)?;
            let mut value = |t: f64, v: f64| {
                let q = uv.point(t);
                let r = target_uv.point(t);
                Some((
                    source.point(q.x, q.y) * (1. - v) + target.point(r.x, r.y) * v,
                    1.,
                ))
            };
            // Exact circular rims share rational weights and angular knots.
            // Their ruled wall needs no fit, even for a very thin small part.
            let circular = super::conical::circular_rim(source, &uv)?
                .zip(super::conical::circular_rim(target, &target_uv)?);
            let wall = if let Some((first, second)) = circular {
                let (Curve::Nurbs(first), Curve::Nurbs(second)) = (first.basis(), second.basis())
                else {
                    return Err(bad("missing rational circular wall rims"));
                };
                NurbsSurface::skin(
                    &[first.over(0., 1.)?, second.over(0., 1.)?],
                    Some(&[0., 1.]),
                    1,
                )?
            } else {
                NurbsSurface::approximating(
                    (5, KnotVector::bezier(5, 0., 1.)?),
                    (1, KnotVector::bezier(1, 0., 1.)?),
                    (false, false),
                    (true, false),
                    sheet.res_linear() * 0.125,
                    &mut value,
                )?
            };
            let sid = body.add_surface(wall, Sense::Positive);
            let face = body.add_face(Some(sid), sign, front, back);
            let mut uses = vec![
                (rims[0][i], Sense::Positive),
                (uprights[(i + 1) % wire.len()], Sense::Positive),
                (rims[1][i], Sense::Negative),
                (uprights[i], Sense::Negative),
            ];
            if sign == Sense::Negative {
                uses.reverse();
                for (_, s) in &mut uses {
                    *s = s.flipped();
                }
            }
            body.add_loop(face, &uses)
                .map_err(|_| bad("invalid wall loop"))?;
        }
    }
    // The outer cap can extend beyond even a correctly sized source box.
    super::fit_size_box(&mut body)?;
    finish(body)
}

// Exact knot insertion keeps rational weights and parameter correspondence.
fn portion(c: &NurbsCurve, low: f64, high: f64) -> Result<NurbsCurve, ModelError> {
    let d = c.domain();
    if !(d.low <= low && low < high && high <= d.high) {
        return Err(bad("curve interval is outside its domain"));
    }
    let mut net = c.clone();
    let p = c.degree();
    for t in [low, high] {
        let count = net.knots().as_slice().iter().filter(|&&k| k == t).count();
        for _ in count..p {
            net = net.insert_knot(t)?;
        }
    }
    let k = net.knots().as_slice();
    let first = k.partition_point(|&t| t <= low);
    let last = k.partition_point(|&t| t < high);
    let poles = first - p - 1..last;
    let mut knots = vec![low; p + 1];
    knots.extend_from_slice(&k[first..last]);
    knots.resize(knots.len() + p + 1, high);
    Ok(NurbsCurve::new(
        p,
        KnotVector::new(knots)?,
        net.points()[poles.clone()].to_vec(),
        net.weights().map(|w| w[poles].to_vec()),
    )?)
}

fn collapsed_spherical_pole(surface: &super::Surface, uv: &NurbsCurve) -> bool {
    matches!(surface, super::Surface::Sphere(_))
        && [-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2]
            .iter()
            .any(|pole| uv.points().iter().all(|p| p.y == *pole))
}
