//! Sufficient continuous local regularity of a normal offset, not injectivity.
use super::jets::{cross, dot, norm, square, Evaluator};
use super::{bad, Body, BodyKind, ModelError, NurbsSurface, Surface, I};
use openkernel_math::Interval;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetOffsetRegularity {
    Certified,
    Unresolved,
}

/// Prove that no principal focal distance is crossed anywhere on each entire
/// supporting chart, from zero to `distance` along its oriented normal.
/// Outward-rounded rational derivative bounds cover whole parameter cells.
/// Trims only restrict the proved set; failure outside a trim can therefore
/// leave a valid trimmed offset unresolved. This is not global injectivity,
/// an offset-fitting accuracy bound, or a proof that face joins remain valid.
/// Non-C2 knot joins, periodic charts, singular parametrizations and exhausted
/// subdivision budgets return `Unresolved`. Invalid inputs return an error.
pub fn certify_sheet_offset(
    sheet: &Body,
    distance: f64,
) -> Result<SheetOffsetRegularity, ModelError> {
    if !distance.is_finite()
        || sheet.kind() != BodyKind::Sheet
        || !openkernel_topo::check(sheet).is_empty()
    {
        return Err(bad("offset proof needs valid sheets and finite distance"));
    }
    if sheet.faces().next().is_none() {
        return Ok(SheetOffsetRegularity::Unresolved);
    }
    for f in sheet.faces() {
        let s = sheet
            .face(f)
            .surface
            .and_then(|id| sheet.surface(id).def.as_basic());
        let sign = sheet
            .face_orientation(f)
            .ok_or(bad("missing face orientation"))?
            .sign();
        let proved = match s {
            Some(Surface::Plane(_)) => true,
            Some(Surface::Nurbs(n)) => regular(n, distance * sign),
            _ => false,
        };
        if !proved {
            return Ok(SheetOffsetRegularity::Unresolved);
        }
    }
    Ok(SheetOffsetRegularity::Certified)
}
fn smooth(s: &NurbsSurface) -> bool {
    if s.is_periodic() != (false, false) {
        return false;
    }
    for (p, k, domain) in [
        (s.u_degree(), s.u_knots().as_slice(), s.u_domain()),
        (s.v_degree(), s.v_knots().as_slice(), s.v_domain()),
    ] {
        for &t in k {
            if t > domain.low
                && t < domain.high
                && (p < 2 || k.iter().filter(|&&x| x == t).count() > p - 2)
            {
                return false;
            }
        }
    }
    true
}
fn regular(s: &NurbsSurface, d: f64) -> bool {
    if !smooth(s) {
        return false;
    }
    let eval = Evaluator::new(s);
    let mut remaining = 32768usize;
    for u in s.u_degree()..s.counts().0 {
        let uk = s.u_knots().as_slice();
        if uk[u] >= uk[u + 1] {
            continue;
        }
        for v in s.v_degree()..s.counts().1 {
            let vk = s.v_knots().as_slice();
            if vk[v] >= vk[v + 1] {
                continue;
            }
            let domains = [
                Interval::new(uk[u], uk[u + 1]),
                Interval::new(vk[v], vk[v + 1]),
            ];
            if !cell(&eval, d, [u, v], domains, 0, &mut remaining) {
                return false;
            }
        }
    }
    true
}
fn cell(
    eval: &Evaluator,
    d: f64,
    spans: [usize; 2],
    domain: [Interval; 2],
    depth: usize,
    budget: &mut usize,
) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    if let Some(j) = eval.evaluate(spans, domain) {
        let c = cross(j.du, j.dv);
        let length = norm(c);
        if length.lo > 0. && length.finite() {
            let n = c.map(|x| x.div_positive(length));
            let dd = I::exact(d);
            let g = |v: super::jets::V| v.into_iter().map(square).fold(I::exact(0.), I::add);
            let a = g(j.du).sub(dd.mul(dot(n, j.duu)));
            let b = dot(j.du, j.dv).sub(dd.mul(dot(n, j.duv)));
            let c = g(j.dv).sub(dd.mul(dot(n, j.dvv)));
            let det = a.mul(c).sub(square(b));
            if [a, b, c, det].iter().all(|i| i.finite()) {
                // G is positive definite because the tangent cross product excludes
                // zero. G-t II lies in the positive-definite cone for the
                // whole segment from t=0 to t=d when both endpoints do.
                if a.lo > 0. && c.lo > 0. && det.lo > 0. {
                    return true;
                }
                if a.hi < 0. || c.hi < 0. || det.hi < 0. {
                    return false;
                }
            }
        }
    }
    if depth == 24 {
        return false;
    }
    let axis = depth % 2;
    let mid = domain[axis].at(0.5);
    if mid <= domain[axis].low || mid >= domain[axis].high {
        return false;
    }
    let mut left = domain;
    let mut right = domain;
    left[axis].high = mid;
    right[axis].low = mid;
    cell(eval, d, spans, left, depth + 1, budget) && cell(eval, d, spans, right, depth + 1, budget)
}
