//! Surface bridges from oriented source faces and their boundary rails.
use super::{bad, finish, Body, BodyKind, Curve, ModelError, NurbsCurve, NurbsSurface, Surface};
use openkernel_geom::{Cylinder, KnotVector};
use openkernel_math::{Interval, Vec3};
use openkernel_topo::{EdgeId, FaceId};

/// Exact rolling-cylinder fillet between two convex planar sheets. `side` is
/// -1 for the back of both oriented sheets, +1 for their front. Both contact
/// rails are clipped to the supplied straight-sided convex trims. Returns the
/// fillet sheet alone; source sheets are not trimmed or changed.
pub fn fillet_sheets(
    first: &Body,
    second: &Body,
    radius: f64,
    side: i8,
) -> Result<Body, ModelError> {
    if !radius.is_finite() || radius <= 0. || ![-1, 1].contains(&side) {
        return Err(bad("invalid fillet radius or side"));
    }
    let planar = |b: &Body| -> Result<_, ModelError> {
        if b.kind() != BodyKind::Sheet
            || b.faces().count() != 1
            || !openkernel_topo::check(b).is_empty()
        {
            return Err(bad("fillet needs valid single-face sheets"));
        }
        let face = b.faces().next().unwrap();
        let surface = b
            .face(face)
            .surface
            .and_then(|s| b.surface(s).def.as_basic())
            .ok_or(bad("missing fillet support"))?;
        let Surface::Plane(p) = surface else {
            return Err(ModelError::Unsupported(
                "rolling sheet fillet requires two planes",
            ));
        };
        let f = b.faces().next().unwrap();
        if b.face(f).loops.len() != 1 {
            return Err(bad("fillet needs convex single-loop trims"));
        }
        Ok((*p, p.normal * b.face_orientation(f).unwrap().sign(), f))
    };
    let (a, na, fa) = planar(first)?;
    let (b, nb, fb) = planar(second)?;
    let dot = na.dot(nb).clamp(-1., 1.);
    let det = 1. - dot * dot;
    if det < 1e-12 {
        return Err(bad("parallel sheet supports have no rolling fillet"));
    }
    let axis = na.cross(nb).normalized().unwrap();
    let origin = (a.point + b.point) * 0.5;
    let da = (a.point - origin).dot(na) + side as f64 * radius;
    let db = (b.point - origin).dot(nb) + side as f64 * radius;
    let centre = origin + na * ((da - dot * db) / det) + nb * ((db - dot * da) / det);
    let mut range = Interval::new(f64::NEG_INFINITY, f64::INFINITY);
    for (body, face, n) in [(first, fa, na), (second, fb, nb)] {
        let contact = centre - n * (side as f64 * radius);
        let fins = body.loop_(body.face(face).loops[0]).fins();
        let mut points = Vec::new();
        for &fin in fins {
            if !super::straight_edge(body, body.fin(fin).edge) {
                return Err(ModelError::Unsupported(
                    "rolling fillet needs straight convex trims",
                ));
            }
            points.push(
                body.position(
                    body.fin_start_vertex(fin)
                        .ok_or(bad("unbounded fillet trim"))?,
                ),
            );
        }
        for i in 0..points.len() {
            let p = points[i];
            let q = points[(i + 1) % points.len()];
            let out = (q - p)
                .cross(n)
                .normalized()
                .ok_or(bad("collapsed fillet boundary"))?;
            if points.iter().any(|q| (*q - p).dot(out) > body.res_linear()) {
                return Err(bad("fillet trim is not convex"));
            }
            let slope = axis.dot(out);
            let limit = (p - contact).dot(out);
            if slope.abs() < 1e-12 {
                if limit < -body.res_linear() {
                    return Err(bad("fillet contact leaves a source trim"));
                }
            } else if slope > 0. {
                range.high = range.high.min(limit / slope);
            } else {
                range.low = range.low.max(limit / slope);
            }
        }
    }
    if !super::interval(range) || range.length() <= first.res_linear().max(second.res_linear()) {
        return Err(bad("fillet has no common contact span"));
    }
    let surface: Surface = Cylinder::new(centre, axis, radius, na * (-side as f64))?.into();
    let angle = dot.acos();
    let corners = [
        Vec3::new(0., range.low, 0.),
        Vec3::new(angle, range.low, 0.),
        Vec3::new(angle, range.high, 0.),
        Vec3::new(0., range.high, 0.),
    ];
    let wire = (0..4)
        .map(|i| NurbsCurve::segment(corners[i], corners[(i + 1) % 4]))
        .collect::<Result<Vec<_>, _>>()?;
    let mut result = super::trimming::wire_sheet(&surface, &[wire])?;
    if side > 0 {
        result.reverse_orientation();
    }
    finish(result)
}

struct Rail<'a> {
    body: &'a Body,
    face: FaceId,
    surface: &'a Surface,
    curve: &'a Curve,
    span: Interval,
    reverse: bool,
}
impl<'a> Rail<'a> {
    fn new(body: &'a Body, edge: EdgeId) -> Result<Self, ModelError> {
        if body.kind() != BodyKind::Sheet
            || !body.contains(edge)
            || !openkernel_topo::check(body).is_empty()
            || body.edge(edge).fins.len() != 1
        {
            return Err(bad("blend rail must be a valid sheet boundary edge"));
        }
        let fin = body.edge(edge).fins[0];
        let face = body.fin_face(fin);
        let surface = body
            .face(face)
            .surface
            .and_then(|s| body.surface(s).def.as_basic())
            .ok_or(bad("missing blend support"))?;
        let (curve, span) = if let Some((curve, _)) = body.fin_curve(fin) {
            (curve, body.fin_interval(fin))
        } else {
            (
                body.edge_curve(edge).ok_or(bad("missing blend curve"))?.0,
                body.edge_interval(edge),
            )
        };
        let span = span.ok_or(bad("unbounded blend rail"))?;
        let (mut a, mut b) = (span.start, span.end);
        if body.fin(fin).curve.is_none() && body.fin(fin).sense == super::Sense::Negative {
            std::mem::swap(&mut a, &mut b);
        }
        Ok(Self {
            body,
            face,
            surface,
            curve,
            span: Interval::new(a, b),
            reverse: false,
        })
    }
    fn parameter(&self, u: f64) -> f64 {
        self.span.low + (self.span.high - self.span.low) * if self.reverse { 1. - u } else { u }
    }
    fn point(&self, u: f64) -> Vec3 {
        self.curve.point(self.parameter(u))
    }
    fn jet(&self, u: f64, into: bool, length: f64, order: usize) -> Option<[Vec3; 3]> {
        let t = self.parameter(u);
        let p = self.curve.point(t);
        let (a, b) = self.surface.parameters_of(p);
        let n = self.body.face_normal(self.face, a, b)?;
        let along = self.curve.derivative(t) * (self.span.high - self.span.low);
        let mut d = along.cross(n).normalized()? * length;
        if into {
            d = -d;
        }
        let second = if order == 1 {
            Vec3::ZERO
        } else {
            match self.surface {
                Surface::Plane(_) => Vec3::ZERO,
                Surface::Nurbs(s) => {
                    let jet = s.derivs2(a, b);
                    let (x, y) = (jet.first.du, jet.first.dv);
                    let (aa, ab, bb) = (x.dot(x), x.dot(y), y.dot(y));
                    let det = aa * bb - ab * ab;
                    if det <= f64::MIN_POSITIVE {
                        return None;
                    }
                    let alpha = (d.dot(x) * bb - d.dot(y) * ab) / det;
                    let beta = (d.dot(y) * aa - d.dot(x) * ab) / det;
                    jet.duu * (alpha * alpha)
                        + jet.duv * (2. * alpha * beta)
                        + jet.dvv * (beta * beta)
                }
                _ => return None,
            }
        };
        Some([p, d, second])
    }
}
/// Fit a Hermite bridge between two boundary edges, deriving transverse jets
/// from their incident supports. Positive `length` is the endpoint handle
/// length in model units. `order` is 1 (G1) or 2 (G2). G2 currently requires
/// planes/NURBS. Rail direction is aligned by endpoint distance. Position and
/// derivative residuals are independently checked at quarter knot spans; this
/// is an approximate bridge, not a global continuity/injectivity certificate.
pub fn blend_sheet_edges(
    first: &Body,
    first_edge: EdgeId,
    second: &Body,
    second_edge: EdgeId,
    length: f64,
    order: usize,
) -> Result<Body, ModelError> {
    if !length.is_finite() || length <= 0. || ![1, 2].contains(&order) {
        return Err(bad("invalid blend handle length or continuity order"));
    }
    let mut a = Rail::new(first, first_edge)?;
    // Run u against the first face's boundary direction. Then outward dv
    // gives the bridge the source's front normal without reversing its face,
    // so downstream offset/thickening operations can use the support directly.
    a.reverse = true;
    let mut b = Rail::new(second, second_edge)?;
    b.reverse = a.point(0.).distance(b.point(1.)) + a.point(1.).distance(b.point(0.))
        < a.point(0.).distance(b.point(0.)) + a.point(1.).distance(b.point(1.));
    let degree = if order == 1 { 3 } else { 5 };
    let target = |u: f64, v: f64| -> Option<(Vec3, f64)> {
        let [p, d, k] = a.jet(u, false, length, order)?;
        let [q, e, l] = b.jet(u, true, length, order)?;
        let mut controls = if degree == 3 {
            vec![p, p + d / 3., q - e / 3., q]
        } else {
            vec![
                p,
                p + d / 5.,
                p + d * 0.4 + k / 20.,
                q - e * 0.4 + l / 20.,
                q - e / 5.,
                q,
            ]
        };
        for count in (1..controls.len()).rev() {
            for i in 0..count {
                controls[i] = controls[i] * (1. - v) + controls[i + 1] * v;
            }
        }
        Some((controls[0], 1.))
    };
    let eps = first.res_linear().min(second.res_linear());
    let fit = NurbsSurface::approximating(
        (5, rail_knots(&a, &b)?),
        (degree, KnotVector::bezier(degree, 0., 1.)?),
        (false, false),
        (true, false),
        eps * 0.01,
        &mut |u, v| target(u, v),
    )?;
    let (knots, _) = fit.u_knots().distinct();
    for span in knots.windows(2) {
        for i in 0..=4 {
            let u = span[0] + (span[1] - span[0]) * i as f64 / 4.;
            for (v, rail, into) in [(0., &a, false), (1., &b, true)] {
                let [p, d, k] = rail
                    .jet(u, into, length, order)
                    .ok_or(bad("singular blend jet"))?;
                let actual = fit.derivs2(u, v);
                if actual.first.point.distance(p) > eps
                    || actual.first.dv.distance(d) > eps * 16.
                    || (order == 2 && actual.dvv.distance(k) > eps * 256.)
                    || fit.normal(u, v).is_none()
                {
                    return Err(bad("blend boundary jet exceeds fitting tolerance"));
                }
            }
        }
    }
    let mut result =
        super::surface_sheet(&fit.into(), Interval::new(0., 1.), Interval::new(0., 1.))?;
    let f = result.faces().next().unwrap();
    let source = a.surface.parameters_of(a.point(0.5));
    if result
        .face_normal(f, 0.5, 0.)
        .unwrap()
        .dot(first.face_normal(a.face, source.0, source.1).unwrap())
        < 0.
    {
        result.reverse_orientation();
    }
    finish(result)
}

/// Round a shared closed ring between curved sheet faces, trimming both source
/// faces and inserting a rolling-ball band. Reuses the kernel's checked ring
/// construction; no material region is created. The input is unchanged.
pub fn fillet_sheet_edge(sheet: &Body, edge: EdgeId, radius: f64) -> Result<Body, ModelError> {
    if sheet.kind() != BodyKind::Sheet
        || !sheet.contains(edge)
        || !radius.is_finite()
        || radius <= 0.
        || !openkernel_topo::check(sheet).is_empty()
    {
        return Err(bad("invalid sheet ring fillet"));
    }
    if !crate::rolled::is_ring(sheet, edge) {
        return Err(ModelError::Unsupported(
            "sheet edge fillet needs an accurate shared closed ring",
        ));
    }
    let result = crate::rolled::roll_ring(sheet, edge, radius)
        .map_err(|_| bad("sheet ring fillet cannot fit its supports and trims"))?;
    finish(result)
}

// Seed every rail knot so narrow spans cannot hide between fitter probes.
fn rail_knots(a: &Rail<'_>, b: &Rail<'_>) -> Result<KnotVector, ModelError> {
    let mut values = vec![0., 1.];
    for rail in [a, b] {
        let mut c = rail.curve;
        while let Curve::Trimmed(t) = c {
            c = t.basis();
        }
        let knots = match c {
            Curve::Nurbs(n) => n.knots().distinct().0,
            Curve::Sp(sp) => sp.uv_curve().knots().distinct().0,
            _ => c.breaks_within(
                rail.span.low.min(rail.span.high),
                rail.span.low.max(rail.span.high),
            ),
        };
        for t in knots {
            let mut u = (t - rail.span.low) / (rail.span.high - rail.span.low);
            if rail.reverse {
                u = 1. - u;
            }
            if u > 0. && u < 1. {
                values.push(u);
            }
        }
    }
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() < 1e-13);
    let last = values.len() - 1;
    Ok(KnotVector::from_distinct(
        &values,
        &(0..values.len())
            .map(|i| if i == 0 || i == last { 6 } else { 5 })
            .collect::<Vec<_>>(),
    )?)
}
