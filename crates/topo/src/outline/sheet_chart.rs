//! Use a curve's supplied chart instead of reinverting a multiply covered support.
use crate::{Body, EdgeId};
use openkernel_geom::{Curve, Surface};
use openkernel_math::Vec3;
pub(super) fn uv(
    body: &Body,
    edge: EdgeId,
    surface: &Surface,
    t: f64,
    point: Vec3,
) -> Option<(f64, f64)> {
    // Polyline parameters belong to the accurate edge curve. Per-fin tolerant
    // curves may have independent parameterizations and need another adapter.
    let held = body.edge(edge).curve?;
    let mut curve = body.curve(held).def.as_basic()?;
    while let Curve::Trimmed(trim) = curve {
        curve = trim.basis();
    }
    match curve {
        Curve::Sp(sp)
            if sp.surface() == surface && sp.point(t).distance(point) <= body.res_linear() =>
        {
            Some(sp.uv(t))
        }
        Curve::Nurbs(c) => {
            let Surface::Nurbs(s) = surface else {
                return None;
            };
            let (along, at) = s.boundary_isocurve(c, body.res_linear() * 0.1)?;
            let uv = if along { (t, at) } else { (at, t) };
            (surface.point(uv.0, uv.1).distance(point) <= body.res_linear()).then_some(uv)
        }
        _ => None,
    }
}
