use super::{bad, finish, support, Body, ModelError, Surface};
use openkernel_geom::{Cylinder, NurbsCurve, SpCurve, Sphere, Torus};
use openkernel_topo::Sense;

pub(super) fn offset(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    let surface = support(sheet)?;
    if let Surface::Cone(cone) = surface {
        return super::conical::offset(sheet, cone, distance);
    }
    let shifted: Surface = match surface {
        Surface::Nurbs(s) => s.offset(distance, sheet.res_linear() * 0.25)?.into(),
        Surface::Cylinder(s) => {
            Cylinder::new(s.point, s.axis, s.radius + distance, s.x_axis)?.into()
        }
        Surface::Sphere(s) => Sphere::new(s.centre, s.radius + distance, s.axis, s.x_axis)?.into(),
        Surface::Torus(s) => {
            if s.minor_radius + distance >= s.major_radius {
                return Err(bad("offset torus would intersect itself"));
            }
            Torus::new(
                s.centre,
                s.axis,
                s.major_radius,
                s.minor_radius + distance,
                s.x_axis,
            )?
            .into()
        }
        _ => return Err(ModelError::Unsupported("offset surface support")),
    };
    if let Surface::Nurbs(s) = surface {
        if !s.is_periodic().0 && !s.is_periodic().1 {
            let expected = super::surface_sheet(surface, s.u_domain(), s.v_domain())?;
            if sheet.census() == expected.census()
                && sheet.edges().all(|e| {
                    expected.edges().any(|other| {
                        super::sewing::matching(sheet, e, &expected, other, sheet.res_linear())
                            .is_some()
                    })
                })
            {
                return super::surface_sheet(&shifted, s.u_domain(), s.v_domain());
            }
        }
    }
    // Complete analytic and doubly periodic fitted faces have no boundary.
    // Rebuilding through wire_sheet would reject their empty trim lists.
    if sheet.face(sheet.faces().next().unwrap()).loops.is_empty()
        && (matches!(shifted, Surface::Sphere(_) | Surface::Torus(_))
            || matches!(&shifted, Surface::Nurbs(n) if n.is_periodic() == (true, true)))
    {
        let mut body = Body::new(super::BodyKind::Sheet);
        body.set_resolution(sheet.res_size(), sheet.res_linear())
            .map_err(|_| bad("invalid resolution"))?;
        let shell = body.add_shell(body.exterior());
        let sid = body.add_surface(shifted, Sense::Positive);
        body.add_face(Some(sid), Sense::Positive, shell, shell);
        return finish(body);
    }
    super::trimming::wire_sheet(&shifted, &wires(sheet)?)
}

pub(super) fn wires(sheet: &Body) -> Result<Vec<Vec<NurbsCurve>>, ModelError> {
    let surface = support(sheet)?;
    let face = sheet.face(sheet.faces().next().unwrap());
    let mut wires = Vec::new();
    for &lp in &face.loops {
        let mut wire = Vec::new();
        for &fin in sheet.loop_(lp).fins() {
            let edge = sheet.fin(fin).edge;
            let (curve, range) =
                if let (Some((c, _)), Some(r)) = (sheet.fin_curve(fin), sheet.fin_interval(fin)) {
                    (c, r)
                } else {
                    let (c, _) = sheet.edge_curve(edge).ok_or(bad("missing trim curve"))?;
                    let mut r = sheet
                        .edge_interval(edge)
                        .ok_or(bad("unbounded trim curve"))?;
                    if sheet.fin(fin).sense == Sense::Negative {
                        std::mem::swap(&mut r.start, &mut r.end);
                    }
                    (c, r)
                };
            fn existing_uv<'a>(
                curve: &'a openkernel_geom::Curve,
                surface: &Surface,
            ) -> Option<&'a NurbsCurve> {
                match curve {
                    openkernel_geom::Curve::Sp(c) if c.surface() == surface => Some(c.uv_curve()),
                    openkernel_geom::Curve::Trimmed(c) => existing_uv(c.basis(), surface),
                    _ => None,
                }
            }
            if let Some(uv) = existing_uv(curve, surface) {
                if range.start == uv.domain().low && range.end == uv.domain().high {
                    wire.push(uv.clone());
                    continue;
                }
                if range.start == uv.domain().high && range.end == uv.domain().low {
                    wire.push(uv.reversed());
                    continue;
                }
                let kept = uv.unwrapped(range.start.min(range.end), range.start.max(range.end))?;
                wire.push(if range.start < range.end {
                    kept
                } else {
                    kept.reversed()
                });
                continue;
            }
            // Preserve isoparametric spline boundaries algebraically. A fitted
            // projection can overshoot a finite support domain by roundoff.
            let mut basis = curve;
            while let openkernel_geom::Curve::Trimmed(c) = basis {
                basis = c.basis();
            }
            if let (Surface::Nurbs(s), openkernel_geom::Curve::Nurbs(c)) = (surface, basis) {
                let (u, v) = s.parameters_of(c.point((range.start + range.end) * 0.5));
                let mut found = None;
                for (along, at) in [
                    (true, s.v_domain().low),
                    (true, s.v_domain().high),
                    (false, s.u_domain().low),
                    (false, s.u_domain().high),
                    (true, v),
                    (false, u),
                ] {
                    let iso = s.iso_curve(along, at)?;
                    if iso.degree() == c.degree()
                        && iso.knots() == c.knots()
                        && iso.weights() == c.weights()
                        && iso
                            .points()
                            .iter()
                            .zip(c.points())
                            .all(|(a, b)| a.distance(*b) <= sheet.res_linear() * 0.1)
                    {
                        let point = |t| {
                            if along {
                                openkernel_math::Vec3::new(t, at, 0.)
                            } else {
                                openkernel_math::Vec3::new(at, t, 0.)
                            }
                        };
                        found = Some(NurbsCurve::segment(point(range.start), point(range.end))?);
                        break;
                    }
                }
                if let Some(uv) = found {
                    wire.push(uv);
                    continue;
                }
            }
            let c = SpCurve::project(
                surface,
                curve,
                range.start,
                range.end,
                sheet.res_linear() * 0.1,
            )?;
            wire.push(c.uv_curve().clone());
        }
        wires.push(wire);
    }
    Ok(wires)
}

/// Thicken a complete, regular, nonperiodic rectangular NURBS patch. Caps
/// retain their exact/fitted support; walls are ruled between corresponding
/// isocurves. The offset fitter rejects local curvature inversions. Global
/// self-intersection of distant parts is not certified.
pub(super) fn thicken(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    let Surface::Nurbs(s) = support(sheet)? else {
        return super::thickening::thicken(sheet, distance);
    };
    if s.is_periodic().0 || s.is_periodic().1 {
        return super::thickening::thicken(sheet, distance);
    }
    let (u, v) = (s.u_domain(), s.v_domain());
    let expected = super::surface_sheet(&s.clone().into(), u, v)?;
    // Require the complete natural rectangle, not merely four arbitrary corners.
    if sheet.census() != expected.census() {
        return super::thickening::thicken(sheet, distance);
    }
    let mut used = std::collections::HashSet::new();
    for edge in sheet.edges() {
        let found = expected.edges().find(|&other| {
            super::sewing::matching(sheet, edge, &expected, other, sheet.res_linear()).is_some()
        });
        if !found.is_some_and(|e| used.insert(e)) {
            return super::thickening::thicken(sheet, distance);
        }
    }
    let offset = s.offset(distance, sheet.res_linear() * 0.25)?;
    let mut patches = vec![
        super::oriented_sheet(
            &s.clone().into(),
            u,
            v,
            if distance > 0. {
                Sense::Negative
            } else {
                Sense::Positive
            },
        )?,
        super::oriented_sheet(
            &offset.clone().into(),
            u,
            v,
            if distance > 0. {
                Sense::Positive
            } else {
                Sense::Negative
            },
        )?,
    ];
    for (along, at, reverse) in [
        (true, v.low, false),
        (false, u.high, false),
        (true, v.high, true),
        (false, u.low, true),
    ] {
        let a = s.iso_curve(along, at)?;
        let b = offset.iso_curve(along, at)?;
        let rails = super::compatible_curves(&[a, b])?;
        let wall = openkernel_geom::NurbsSurface::skin(&rails, None, 1)?;
        let sense = if reverse == (distance > 0.) {
            Sense::Negative
        } else {
            Sense::Positive
        };
        patches.push(super::oriented_sheet(
            &wall.clone().into(),
            wall.u_domain(),
            wall.v_domain(),
            sense,
        )?);
    }
    let solid = super::sew_sheets(&patches.iter().collect::<Vec<_>>())?;
    if solid.kind() != openkernel_topo::BodyKind::Solid {
        return Err(bad("thickened patch did not close"));
    }
    finish(solid)
}
