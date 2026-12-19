//! Support edits preserve imported orientation, resolution and face/body notes.
use super::{bad, finish, Body, BodyKind, ModelError, NurbsCurve, Sense, Surface};
use openkernel_math::{Interval, Vec3};
use openkernel_topo::Owner;

pub(super) fn support(sheet: &Body) -> Result<&Surface, ModelError> {
    if sheet.kind() != BodyKind::Sheet
        || sheet.faces().count() != 1
        || !openkernel_topo::check(sheet).is_empty()
    {
        return Err(bad("support edit needs a valid single-face sheet"));
    }
    let face = sheet.faces().next().unwrap();
    sheet
        .face(face)
        .surface
        .and_then(|s| sheet.surface(s).def.as_basic())
        .ok_or(bad("missing editable support"))
}
// Existing sheet builders operate in a positive support chart. Normalize a
// private copy only, retaining the original UV map and boundary geometry.
pub(super) fn canonical(source: &Body) -> Result<Option<(Body, f64)>, ModelError> {
    let surface = support(source)?;
    let face = source.faces().next().unwrap();
    let entity = source.surface(source.face(face).surface.unwrap());
    if source.face(face).sense == Sense::Positive && entity.sense == Sense::Positive {
        return Ok(None);
    }
    let sign = source
        .face_orientation(face)
        .ok_or(bad("missing sheet orientation"))?
        .sign();
    let mut result = source.clone();
    if sign < 0. {
        result.reverse_orientation();
    }
    let sid = result.add_surface(surface.clone(), Sense::Positive);
    result.set_face_surface(face, Some(sid), Sense::Positive);
    Ok(Some((finish(result)?, sign)))
}

pub(super) fn inherit(source: &Body, mut result: Body) -> Result<Body, ModelError> {
    let old = source.faces().next().ok_or(bad("missing source face"))?;
    let new = result.faces().next().ok_or(bad("missing result face"))?;
    if source.face_orientation(old) == Some(Sense::Negative) {
        result.reverse_orientation();
    }
    result
        .set_resolution(
            result.res_size().max(source.res_size()),
            source.res_linear(),
        )
        .map_err(|_| bad("invalid edited sheet resolution"))?;
    for (old, new) in [(Owner::Body, Owner::Body), (old.into(), new.into())] {
        for &id in source.attributes_of(old) {
            let attr = source.attribute(id);
            let def = result
                .add_attribute_def(source.attribute_def(attr.def).clone())
                .map_err(|_| bad("edited sheet attribute definition"))?;
            result
                .add_attribute(def, new, attr.fields.clone())
                .map_err(|_| bad("edited sheet attribute"))?;
        }
    }
    finish(result)
}
fn rectangle(
    source: &Body,
    surface: &Surface,
    u: Interval,
    v: Interval,
) -> Result<Body, ModelError> {
    if !super::interval(u) || !super::interval(v) {
        return Err(bad("invalid parameter rectangle"));
    }
    if matches!(surface, Surface::Plane(_))
        || matches!(surface,Surface::Nurbs(s) if s.is_periodic()==(false,false))
    {
        return super::surface_sheet(surface, u, v);
    }
    let a = Vec3::new(u.low, v.low, 0.);
    let b = Vec3::new(u.high, v.low, 0.);
    let c = Vec3::new(u.high, v.high, 0.);
    let d = Vec3::new(u.low, v.high, 0.);
    let whole = |range: openkernel_geom::ParamRange, span: Interval| {
        range
            .period()
            .is_some_and(|p| (span.length() - p).abs() <= 32. * f64::EPSILON * p)
    };
    let u_whole = whole(surface.u_range(), u);
    let v_whole = whole(surface.v_range(), v);
    // Classify collapsed ends through the topology layer's canonical chart,
    // including transposed splines. Classification never rewrites stored UVs.
    let mut u_poles = [None, None];
    let mut v_poles = [None, None];
    match surface {
        Surface::Sphere(_) => {
            let range = surface.v_range().interval;
            v_poles = [Some(range.low), Some(range.high)];
        }
        Surface::Nurbs(n) if (u_whole || v_whole) && n.is_periodic() != (true, true) => {
            let mut probe = Body::new(BodyKind::Sheet);
            let shell = probe.add_shell(probe.exterior());
            let sid = probe.add_surface(surface.clone(), Sense::Positive);
            let face = probe.add_face(Some(sid), Sense::Positive, shell, shell);
            if let Some((_, outline)) = probe.face_chart_from(face, |_| None) {
                if n.is_periodic().0 {
                    v_poles = outline.poles;
                } else {
                    u_poles = outline.poles;
                }
            }
        }
        _ => {}
    }
    let full_polar = (u_whole && v_poles == [Some(v.low), Some(v.high)])
        || (v_whole && u_poles == [Some(u.low), Some(u.high)]);
    if (u_whole && v_whole) || full_polar {
        // Complete sphere, ring-torus and doubly periodic spline charts cover
        // a closed face. Seams and collapsed pole circles are not physical
        // boundaries.
        if full_polar
            || matches!(surface, Surface::Torus(t) if t.minor_radius < t.major_radius)
            || matches!(surface, Surface::Nurbs(n) if n.is_periodic() == (true, true))
        {
            let mut body = Body::new(BodyKind::Sheet);
            body.set_resolution(source.res_size(), source.res_linear())
                .map_err(|_| bad("invalid resolution"))?;
            let shell = body.add_shell(body.exterior());
            let sid = body.add_surface(surface.clone(), Sense::Positive);
            body.add_face(Some(sid), Sense::Positive, shell, shell);
            return finish(body);
        }
        return Err(ModelError::Unsupported(
            "complete doubly periodic support edit",
        ));
    }
    for (range, span) in [(surface.u_range(), u), (surface.v_range(), v)] {
        if range
            .period()
            .is_some_and(|p| span.length() > p * (1. + 32. * f64::EPSILON))
        {
            return Err(bad("trim window exceeds a surface period"));
        }
    }
    let wires = if u_whole {
        let mut wires = Vec::new();
        // A collapsed support end is a point, not a physical rim.
        if v_poles[0] != Some(v.low) {
            wires.push(vec![NurbsCurve::segment(a, b)?]);
        }
        if v_poles[1] != Some(v.high) {
            wires.push(vec![NurbsCurve::segment(c, d)?]);
        }
        wires
    } else if v_whole {
        let mut wires = Vec::new();
        if u_poles[1] != Some(u.high) {
            wires.push(vec![NurbsCurve::segment(b, c)?]);
        }
        if u_poles[0] != Some(u.low) {
            wires.push(vec![NurbsCurve::segment(d, a)?]);
        }
        wires
    } else {
        vec![vec![
            NurbsCurve::segment(a, b)?,
            NurbsCurve::segment(b, c)?,
            NurbsCurve::segment(c, d)?,
            NurbsCurve::segment(d, a)?,
        ]]
    };
    super::trimming::wire_sheet(surface, &wires)
}
pub(super) fn rebound(
    source: &Body,
    surface: &Surface,
    u: Interval,
    v: Interval,
) -> Result<Body, ModelError> {
    inherit(source, rectangle(source, surface, u, v)?)
}
