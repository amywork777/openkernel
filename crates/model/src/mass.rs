//! Mass properties: volume, surface area, centre of gravity and inertia.
//!
//! Volume integrals are turned into integrals over the faces by the
//! divergence theorem, and each face integral into a line integral round
//! its loops by Green's theorem in the parameter space of its surface:
//!
//! ```text
//! ∫∫ g(u, v) du dv  =  ∮ H(u, v) dv,   H(u, v) = ∫ g(s, v) ds from a fixed u to u
//! ```
//!
//! Both integrals are done by Gauss–Legendre quadrature on the exact curves
//! and surfaces, so no facets are involved and the result is as accurate as
//! the quadrature, which for analytic geometry is close to rounding error.

use openkernel_geom::{Curve, NurbsSurface, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{
    Body, EdgeId, EdgeInterval, EntityRef, FaceId, FieldValue, FinId, Owner, RegionId, VertexId,
};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_4, PI};
use std::fmt;

// A stored parameter curve identifies the branch even when the supporting
// surface crosses itself. Re-inverting its 3D point can select another branch.
pub(crate) fn parameter_trace<'a>(
    curve: &'a Curve,
    surface: &Surface,
    tolerance: f64,
) -> Option<std::borrow::Cow<'a, openkernel_geom::SpCurve>> {
    match curve {
        Curve::Trimmed(t) => parameter_trace(t.basis(), surface, tolerance),
        Curve::Sp(c) if c.surface() == surface => Some(std::borrow::Cow::Borrowed(c)),
        Curve::Nurbs(c) => {
            let Surface::Nurbs(s) = surface else {
                return None;
            };
            let (along, at) = s.boundary_isocurve(c, tolerance * 0.1)?;
            let point = |t| {
                if along {
                    Vec3::new(t, at, 0.)
                } else {
                    Vec3::new(at, t, 0.)
                }
            };
            let domain = c.domain();
            let uv = openkernel_geom::NurbsCurve::segment(point(domain.low), point(domain.high))
                .ok()?
                .over(domain.low, domain.high)
                .ok()?;
            Some(std::borrow::Cow::Owned(
                openkernel_geom::SpCurve::new(surface.clone(), uv).ok()?,
            ))
        }
        _ => None,
    }
}

// Differentiate the actual parameter projection. A trim can lie off its
// support within tolerance, so resolving velocity in the tangent metric alone
// gives the wrong angular speed. Cone v is the axial projection by definition.
fn projection_velocity(
    surface: &Surface,
    point: Point3,
    velocity: Vec3,
    u: f64,
    v: f64,
) -> (f64, f64) {
    let frame = match surface {
        Surface::Cylinder(s) => Some((s.point, s.axis, None)),
        Surface::Cone(s) => Some((s.point, s.axis, None)),
        Surface::Sphere(s) => Some((s.centre, s.axis, Some(0.))),
        Surface::Torus(s) => Some((s.centre, s.axis, Some(s.major_radius))),
        _ => None,
    };
    if let Some((origin, axis, major)) = frame {
        let delta = point - origin;
        let z = delta.dot(axis);
        let radial = delta - axis * z;
        let rho2 = radial.dot(radial);
        let ur = if rho2 > 0. {
            axis.dot(radial.cross(velocity)) / rho2
        } else {
            0.
        };
        let zr = velocity.dot(axis);
        let vr = if let Some(major) = major {
            let rho = rho2.sqrt();
            let rr = if rho > 0. {
                radial.dot(velocity) / rho
            } else {
                0.
            };
            let r = rho - major;
            let den = r * r + z * z;
            if den > 0. {
                (r * zr - z * rr) / den
            } else {
                0.
            }
        } else {
            zr
        };
        return (ur, vr);
    }
    let d = surface.derivs(u, v);
    let (mut uu, mut uv, mut vv) = (d.du.dot(d.du), d.du.dot(d.dv), d.dv.dot(d.dv));
    if let Surface::Nurbs(n) = surface {
        let second = n.derivs2(u, v);
        let residual = d.point - point;
        uu += residual.dot(second.duu);
        uv += residual.dot(second.duv);
        vv += residual.dot(second.dvv);
    }
    let (cu, cv) = (velocity.dot(d.du), velocity.dot(d.dv));
    if let Surface::Nurbs(n) = surface {
        // The inverse of a bounded spline is a constrained closest-point
        // problem. At an active boundary that parameter stays fixed; solving
        // the unconstrained two-dimensional Hessian invents transverse speed.
        let held = |t: f64, range: openkernel_math::Interval, periodic: bool| {
            let eps =
                32. * f64::EPSILON * range.low.abs().max(range.high.abs()).max(range.length());
            !periodic && ((t - range.low).abs() <= eps || (t - range.high).abs() <= eps)
        };
        let fixed_u = held(u, n.u_domain(), n.is_periodic().0);
        let fixed_v = held(v, n.v_domain(), n.is_periodic().1);
        if fixed_u || fixed_v {
            return (
                if fixed_u || uu <= 0. { 0. } else { cu / uu },
                if fixed_v || vv <= 0. { 0. } else { cv / vv },
            );
        }
    }
    let det = uu * vv - uv * uv;
    if det > 1e-20 * (uu * vv).max(f64::MIN_POSITIVE) {
        ((vv * cu - uv * cv) / det, (uu * cv - uv * cu) / det)
    } else {
        (
            if uu > 0. { cu / uu } else { 0. },
            if vv > 0. { cv / vv } else { 0. },
        )
    }
}

/// Signed volume contributions in a common local frame, in face iteration order.
pub(crate) fn face_volumes(body: &Body) -> Result<Vec<f64>, MassError> {
    let origin = anchor(body);
    body.faces()
        .map(|f| face_terms(body, f, origin, false).map(|t| t[1]))
        .collect()
}

/// The mass properties of a body of unit density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassProperties {
    /// The volume of an outward-oriented solid or general volume boundary;
    /// zero for sheets, wires and mixed-dimensional bodies.
    pub volume: f64,
    /// The total area of the faces.
    pub area: f64,
    /// The centre of gravity: of the volume for a volume boundary, and of
    /// the faces otherwise.
    pub centre: Point3,
    /// The inertia tensor of a volume boundary about axes through its centre of
    /// gravity parallel to the world axes: `inertia[i][j]`, with the
    /// moments on the diagonal and the negated products of inertia off it.
    /// Zero for any other kind of body.
    pub inertia: [[f64; 3]; 3],
}

/// Why mass properties could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MassError {
    /// The face has no surface, or one of its edges has no curve.
    MissingGeometry(FaceId),
    /// The face is bounded in a way the integration does not handle yet.
    Unsupported(FaceId, &'static str),
    /// An edge that has a density has no curve.
    MissingCurve(EdgeId),
    /// A density or a point mass is negative or not a number.
    BadDensity,
}

impl fmt::Display for MassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MassError::MissingGeometry(face) => {
                write!(f, "{face:?} or one of its edges has no geometry")
            }
            MassError::Unsupported(face, why) => {
                write!(f, "{face:?} cannot be integrated yet: {why}")
            }
            MassError::MissingCurve(edge) => write!(f, "{edge:?} has a density and no curve"),
            MassError::BadDensity => write!(f, "a density is negative or not a number"),
        }
    }
}

impl std::error::Error for MassError {}

/// Eight-point Gauss–Legendre abscissae and weights on [-1, 1], exact for
/// polynomials up to degree 15.
pub(crate) const GAUSS: [(f64, f64); 8] = [
    (-0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
    (-0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (-0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (-0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
];

/// The integrals gathered over the faces: area, volume, the three first
/// moments of volume, six second moments of volume (xx, yy, zz, xy, yz,
/// zx), the three first moments of area and six second moments of area.
const TERMS: usize = 20;
type Terms = [f64; TERMS];

fn add(total: &mut Terms, part: &Terms, weight: f64) {
    for (sum, value) in total.iter_mut().zip(part) {
        *sum += value * weight;
    }
}

/// How a parameter range is cut into panels for quadrature.
enum Panels {
    /// The integrand is a low-degree polynomial: one panel is exact.
    Whole,
    /// Panels no wider than this.
    Width(f64),
    /// Panels that end at these values, where the integrand is not smooth,
    /// and at the same values every period on either side when the
    /// parameter has one.
    Breaks(Vec<f64>, Option<f64>),
}

/// Integrates `f` from `from` to `to` with the fixed rule.
#[cfg(test)]
fn integrate(from: f64, to: f64, panels: &Panels, f: impl FnMut(f64) -> Terms) -> Terms {
    integrate_with(from, to, panels, false, f)
}

/// One panel, including the positive surface-area density in term zero.
fn panel(from: f64, to: f64, f: &mut impl FnMut(f64) -> Terms) -> Terms {
    let (half, middle) = (0.5 * (to - from), 0.5 * (from + to));
    let mut sum = [0.0; TERMS];
    for (x, w) in GAUSS {
        let value = f(middle + half * x);
        add(&mut sum, &value, w * half);
    }
    sum
}

fn refined_panel(
    from: f64,
    to: f64,
    coarse: Terms,
    depth: usize,
    f: &mut impl FnMut(f64) -> Terms,
) -> Terms {
    let middle = 0.5 * (from + to);
    let left = panel(from, middle, f);
    let right = panel(middle, to, f);
    let fine = std::array::from_fn(|i| left[i] + right[i]);
    // Area has no sign cancellation. Polynomial moment terms can be
    // identically zero but pick up roundoff from surface derivatives;
    // testing those tiny residuals would refine indefinitely. The existing
    // knot/weight panels still resolve rational moment variation.
    let settled = (fine[0] - coarse[0]).abs() <= 2e-11 * fine[0].abs();
    if settled || depth == 12 || middle == from || middle == to {
        return fine;
    }
    let mut result = refined_panel(from, middle, left, depth + 1, f);
    add(
        &mut result,
        &refined_panel(middle, to, right, depth + 1, f),
        1.0,
    );
    result
}

// A trim can cross surface knot spans between its own curve knots. Adapt the
// outer Green integral too. A geometric absolute floor avoids refining noise
// indefinitely on an isoparametric edge whose exact contribution is zero.
fn boundary_integral(
    from: f64,
    to: f64,
    depth: usize,
    scales: &Terms,
    f: &mut impl FnMut(f64) -> Terms,
) -> Terms {
    let coarse = panel(from, to, f);
    refined_boundary(from, to, coarse, depth, scales, f)
}

fn refined_boundary(
    from: f64,
    to: f64,
    coarse: Terms,
    depth: usize,
    scales: &Terms,
    f: &mut impl FnMut(f64) -> Terms,
) -> Terms {
    let mid = (from + to) * 0.5;
    let left = panel(from, mid, f);
    let right = panel(mid, to, f);
    let fine = std::array::from_fn(|i| left[i] + right[i]);
    let settled = (0..TERMS).all(|i| {
        (fine[i] - coarse[i]).abs() <= 2e-11 * (scales[i] * (to - from).abs() + fine[i].abs())
    });
    if settled || depth == 8 || mid == from || mid == to {
        return fine;
    }
    let mut out = refined_boundary(from, mid, left, depth + 1, scales, f);
    add(
        &mut out,
        &refined_boundary(mid, to, right, depth + 1, scales, f),
        1.,
    );
    out
}

fn integrate_with(
    from: f64,
    to: f64,
    panels: &Panels,
    adaptive: bool,
    mut f: impl FnMut(f64) -> Terms,
) -> Terms {
    let mut total = [0.0; TERMS];
    if from == to {
        return total;
    }
    let (low, high) = (from.min(to), from.max(to));
    let mut cuts = vec![low];
    match panels {
        Panels::Whole => {}
        Panels::Width(width) => {
            let n = ((high - low) / width).ceil().max(1.0) as usize;
            cuts.extend((1..n).map(|i| low + (high - low) * i as f64 / n as f64));
        }
        Panels::Breaks(breaks, None) => {
            cuts.extend(breaks.iter().copied().filter(|&b| b > low && b < high))
        }
        Panels::Breaks(breaks, Some(period)) => {
            for &b in breaks {
                let first = ((low - b) / period).floor() as i64;
                let last = ((high - b) / period).ceil() as i64;
                cuts.extend(
                    (first..=last)
                        .map(|turns| b + turns as f64 * period)
                        .filter(|&b| b > low && b < high),
                );
            }
            cuts.sort_by(f64::total_cmp);
        }
    }
    cuts.push(high);
    let direction = if to >= from { 1.0 } else { -1.0 };
    for pair in cuts.windows(2) {
        if adaptive {
            let coarse = panel(pair[0], pair[1], &mut f);
            let value = refined_panel(pair[0], pair[1], coarse, 0, &mut f);
            add(&mut total, &value, direction);
        } else {
            let (half, middle) = (0.5 * (pair[1] - pair[0]), 0.5 * (pair[0] + pair[1]));
            for (x, w) in GAUSS {
                add(&mut total, &f(middle + half * x), w * half * direction);
            }
        }
    }
    total
}

/// The panels for each parameter of a surface, in outline coordinates.
fn panels(surface: &Surface, u_negated: bool) -> [Panels; 2] {
    let turn = || Panels::Width(FRAC_PI_4);
    match surface {
        Surface::Plane(_) => [Panels::Whole, Panels::Whole],
        Surface::Cylinder(_) | Surface::Cone(_) => [turn(), Panels::Whole],
        Surface::Sphere(_) | Surface::Torus(_) => [turn(), turn()],
        Surface::Nurbs(s) => {
            let sign = if u_negated { -1.0 } else { 1.0 };
            let mut u: Vec<f64> = s.u_knots().distinct().0.iter().map(|k| k * sign).collect();
            u.sort_by(f64::total_cmp);
            let mut v = s.v_knots().distinct().0;
            // Rational moments need more quadrature nodes than their
            // polynomial counterparts. Split spans only in directions
            // with varying weights, keeping linear rulings cheap.
            if let Some(w) = s.weights() {
                let (_, cols) = s.counts();
                // A large weight ratio compresses much of the physical
                // span near an endpoint. Grade panels towards both ends
                // while retaining two panels for ordinary conic arcs.
                let refine = |breaks: &mut Vec<f64>, stride: usize| {
                    let mut ratio = 1.0_f64;
                    for i in stride..w.len() {
                        if stride == 1 && i % cols == 0 {
                            continue;
                        }
                        let (a, b) = (w[i - stride], w[i]);
                        ratio = ratio.max(a.max(b) / a.min(b));
                    }
                    if ratio == 1. {
                        return;
                    }
                    let depth = if ratio <= 1.5 {
                        1
                    } else {
                        (ratio.log2().ceil() as i32).min(12) + 3
                    };
                    let mut refined = Vec::new();
                    for pair in breaks.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        refined.push(a);
                        for k in (1..=depth).rev() {
                            refined.push(a + (b - a) * 2.0_f64.powi(-k));
                        }
                        for k in 2..=depth {
                            refined.push(b - (b - a) * 2.0_f64.powi(-k));
                        }
                    }
                    refined.push(breaks[breaks.len() - 1]);
                    refined.dedup();
                    *breaks = refined;
                };
                refine(&mut u, cols);
                refine(&mut v, 1);
            }
            let (u_periodic, v_periodic) = s.is_periodic();
            let u_period = u_periodic.then(|| s.u_domain().length());
            let v_period = v_periodic.then(|| s.v_domain().length());
            [Panels::Breaks(u, u_period), Panels::Breaks(v, v_period)]
        }
        _ => [Panels::Width(PI / 16.0), Panels::Width(PI / 16.0)],
    }
}

/// A point near the middle of the body, to measure from so that large
/// coordinates do not cost accuracy.
fn anchor(body: &Body) -> Point3 {
    // Surface origins need not be near the trimmed body (a plane's origin
    // is arbitrary). Keep the moment origin within the boundary's extents.
    let mut center = Vec3::ZERO;
    let mut samples = 0;
    for edge in body.edges() {
        if let Some(((curve, _), interval)) = body.edge_curve(edge).zip(body.edge_interval(edge)) {
            for fraction in [0.0, 0.25, 0.5, 0.75] {
                samples += 1;
                center += (curve.point(interval.at(fraction)) - center) / samples as f64;
            }
        }
    }
    if samples > 0 {
        return center;
    }
    let mut sum = Vec3::ZERO;
    let mut count = 0.0;
    for surface in body.surfaces() {
        let at = match body.surface(surface).def.as_basic() {
            Some(Surface::Plane(s)) => s.point,
            Some(Surface::Cylinder(s)) => s.point,
            Some(Surface::Cone(s)) => s.point,
            Some(Surface::Sphere(s)) => s.centre,
            Some(Surface::Torus(s)) => s.centre,
            Some(Surface::Nurbs(s)) => s.points()[0],
            _ => continue,
        };
        sum += at;
        count += 1.0;
    }
    if count > 0.0 {
        sum / count
    } else {
        Vec3::ZERO
    }
}

// For a tolerant solid the two traces of a joint may bound
// slightly different regions. Measure from the middle of the vertex
// extents in a body frame, so a rigid motion carries the origin with it.
// On solids bounded only by rings, use the mean of the circle centres.
fn joint_origin(body: &Body) -> Option<Vec3> {
    if !body.is_volume_boundary() {
        return None;
    }
    let tolerant_corner = body.vertices().any(|v| body.vertex(v).tolerance.is_some());
    let tolerant_ring = body
        .edges()
        .any(|e| body.edge(e).tolerance.is_some() && body.edge_ends(e).is_none());
    if !(tolerant_ring
        || tolerant_corner
            && (body.edges().any(|e| body.edge(e).tolerance.is_some())
                || body
                    .edges()
                    .all(|e| matches!(body.edge_curve(e), Some((Curve::Line(_), _))))))
    {
        return None;
    }
    let mut basis = None;
    for f in body.faces() {
        match body.surface(body.face(f).surface?).def.as_basic()? {
            Surface::Plane(p) => {
                basis.get_or_insert([p.normal, p.x_axis, p.y_axis()]);
            }
            Surface::Cylinder(_) => (),
            _ => return None,
        }
    }
    if body.vertices().next().is_none() {
        let mut centre = Vec3::ZERO;
        let mut n = 0;
        for e in body.edges() {
            let (Curve::Circle(c), _) = body.edge_curve(e)? else {
                return None;
            };
            n += 1;
            centre += (c.centre - centre) / (n as f64);
        }
        return (n != 0).then_some(centre);
    }
    let start = body.position(body.vertices().next()?);
    let mut center = start;
    for axis in basis? {
        let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
        for v in body.vertices() {
            let t = (body.position(v) - start).dot(axis);
            lo = lo.min(t);
            hi = hi.max(t);
        }
        center += axis * ((lo + hi) / 2.);
    }
    Some(center)
}

/// The mass properties of a body of unit density.
pub fn mass_properties(body: &Body) -> Result<MassProperties, MassError> {
    let poly = joint_origin(body);
    let origin = poly.unwrap_or_else(|| anchor(body));
    let mut total = [0.0; TERMS];
    for face in body.faces() {
        add(
            &mut total,
            &face_terms(body, face, origin, poly.is_some())?,
            1.0,
        );
    }
    let [area, volume, mx, my, mz, xx, yy, zz, xy, yz, zx, ax, ay, az, ..] = total;
    if !body.is_volume_boundary() || volume == 0.0 {
        let centre = if area > 0.0 {
            origin + Vec3::new(ax, ay, az) / area
        } else {
            origin
        };
        return Ok(MassProperties {
            volume: 0.0,
            area,
            centre,
            inertia: [[0.0; 3]; 3],
        });
    }
    let c = Vec3::new(mx, my, mz) / volume;
    // Second moments about the centre of gravity.
    let (xx, yy, zz) = (
        xx - volume * c.x * c.x,
        yy - volume * c.y * c.y,
        zz - volume * c.z * c.z,
    );
    let (xy, yz, zx) = (
        xy - volume * c.x * c.y,
        yz - volume * c.y * c.z,
        zx - volume * c.z * c.x,
    );
    Ok(MassProperties {
        volume,
        area,
        centre: origin + c,
        inertia: [
            [yy + zz, -xy, -zx],
            [-xy, zz + xx, -yz],
            [-zx, -yz, xx + yy],
        ],
    })
}

/// What the parts of a body weigh.
///
/// A solid region has the density given for it, or else the density of
/// the body, or else one. A face, an edge or a vertex listed here adds
/// mass of its own to that of the regions: so much to each unit of area
/// of a face, so much to each unit of length of an edge, and a point mass
/// at a vertex. A sheet or wire body, which has no solid region, has only
/// such mass.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Densities {
    /// Mass to a unit of volume, for every solid region with no density
    /// of its own. One when not given.
    pub body: Option<f64>,
    /// Mass to a unit of volume of single regions.
    pub regions: BTreeMap<RegionId, f64>,
    /// Mass to a unit of area of faces.
    pub faces: BTreeMap<FaceId, f64>,
    /// Mass to a unit of length of edges.
    pub edges: BTreeMap<EdgeId, f64>,
    /// Point masses at vertices.
    pub vertices: BTreeMap<VertexId, f64>,
}

/// The names of the attributes that hold densities in XT files: of a
/// body, a region, a face, an edge and a vertex. Each has a real field
/// first, which is the density, and a text field naming its units.
const DENSITY_ATTRIBUTES: [&str; 5] = [
    "SDL/TYSA_DENSITY",
    "SDL/TYSA_REGION_DENSITY",
    "SDL/TYSA_FACE_DENSITY",
    "SDL/TYSA_EDGE_DENSITY",
    "SDL/TYSA_VERTEX_DENSITY",
];

impl Densities {
    /// The densities a body carries as attributes of the names XT files
    /// use for them. The numbers are taken as they stand, in the units of
    /// the model, and the unit names beside them are not read.
    pub fn of(body: &Body) -> Densities {
        let mut found = Densities::default();
        for name in DENSITY_ATTRIBUTES {
            let Some(def) = body.find_attribute_def(name) else {
                continue;
            };
            for id in body.attributes_with(def) {
                let held = body.attribute(id);
                let Some(&value) = held.fields.iter().find_map(|field| match field {
                    FieldValue::Reals(reals) => reals.first(),
                    _ => None,
                }) else {
                    continue;
                };
                match held.owner {
                    Owner::Body => found.body = Some(value),
                    Owner::Entity(EntityRef::Region(region)) => {
                        found.regions.insert(region, value);
                    }
                    Owner::Entity(EntityRef::Face(face)) => {
                        found.faces.insert(face, value);
                    }
                    Owner::Entity(EntityRef::Edge(edge)) => {
                        found.edges.insert(edge, value);
                    }
                    Owner::Entity(EntityRef::Vertex(vertex)) => {
                        found.vertices.insert(vertex, value);
                    }
                    _ => {}
                }
            }
        }
        found
    }
}

/// The mass of a body whose parts have densities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightedMass {
    pub mass: f64,
    /// The centre of gravity.
    pub centre: Point3,
    /// The inertia tensor about axes through the centre of gravity
    /// parallel to the world axes, laid out as in [`MassProperties`].
    pub inertia: [[f64; 3]; 3],
}

/// The mass, centre of gravity and inertia of a body whose solid regions,
/// faces, edges and vertices weigh what `densities` says.
///
/// The volume of a region is found from the faces of its shells, each
/// counted out of the region it has behind it and into the one in front,
/// so a face between two solid regions serves both.
pub fn weighted_mass(body: &Body, densities: &Densities) -> Result<WeightedMass, MassError> {
    let given = (densities.body.iter())
        .chain(densities.regions.values())
        .chain(densities.faces.values())
        .chain(densities.edges.values())
        .chain(densities.vertices.values());
    if given
        .into_iter()
        .any(|&d| d.is_nan() || d < 0.0 || d.is_infinite())
    {
        return Err(MassError::BadDensity);
    }
    let poly = joint_origin(body);
    let origin = poly.unwrap_or_else(|| anchor(body));
    // Mass, its first moments and its second moments (xx, yy, zz, xy, yz, zx).
    let mut sums = [0.0; 10];
    let region_density = |region: RegionId| {
        if !body.region(region).solid {
            return 0.0;
        }
        (densities.regions.get(&region).copied())
            .or(densities.body)
            .unwrap_or(1.0)
    };
    for face in body.faces() {
        let held = body.face(face);
        let behind = region_density(body.shell(held.back_shell).region);
        let ahead = region_density(body.shell(held.front_shell).region);
        let skin = densities.faces.get(&face).copied().unwrap_or(0.0);
        if behind == ahead && skin == 0.0 {
            continue;
        }
        let terms = face_terms(body, face, origin, poly.is_some())?;
        for (sum, of_volume) in sums.iter_mut().zip(&terms[1..11]) {
            *sum += (behind - ahead) * of_volume;
        }
        sums[0] += skin * terms[0];
        for (sum, of_area) in sums[1..].iter_mut().zip(&terms[11..20]) {
            *sum += skin * of_area;
        }
    }
    for (&edge, &density) in &densities.edges {
        let missing = MassError::MissingCurve(edge);
        let (curve, _) = body.edge_curve(edge).ok_or(missing)?;
        let line = (body.edge_polyline(edge, f64::INFINITY, PI / 8.0)).ok_or(missing)?;
        for pair in line.parameters.windows(2) {
            for (x, w) in GAUSS {
                let (point, velocity) =
                    curve.point_and_derivative(pair[0] + 0.5 * (x + 1.0) * (pair[1] - pair[0]));
                let weight = density * w * 0.5 * (pair[1] - pair[0]).abs() * velocity.norm();
                add_point(&mut sums, point - origin, weight);
            }
        }
    }
    for (&vertex, &mass) in &densities.vertices {
        add_point(&mut sums, body.position(vertex) - origin, mass);
    }
    let [mass, mx, my, mz, xx, yy, zz, xy, yz, zx] = sums;
    if mass.is_nan() || mass <= 0.0 {
        return Ok(WeightedMass {
            mass: 0.0,
            centre: origin,
            inertia: [[0.0; 3]; 3],
        });
    }
    let c = Vec3::new(mx, my, mz) / mass;
    let (xx, yy, zz) = (
        xx - mass * c.x * c.x,
        yy - mass * c.y * c.y,
        zz - mass * c.z * c.z,
    );
    let (xy, yz, zx) = (
        xy - mass * c.x * c.y,
        yz - mass * c.y * c.z,
        zx - mass * c.z * c.x,
    );
    Ok(WeightedMass {
        mass,
        centre: origin + c,
        inertia: [
            [yy + zz, -xy, -zx],
            [-xy, zz + xx, -yz],
            [-zx, -yz, xx + yy],
        ],
    })
}

/// Adds a mass at a point to the sums of mass, first and second moments.
fn add_point(sums: &mut [f64; 10], p: Vec3, mass: f64) {
    let parts = [
        1.0,
        p.x,
        p.y,
        p.z,
        p.x * p.x,
        p.y * p.y,
        p.z * p.z,
        p.x * p.y,
        p.y * p.z,
        p.z * p.x,
    ];
    for (sum, part) in sums.iter_mut().zip(parts) {
        *sum += mass * part;
    }
}

// Recognize a full patch only when its four isoparametric sides
// actually follow the four edges. Matching just the corners
// would also accept a trim that cuts across a curved boundary.
fn full_patch(body: &Body, face: FaceId, s: &NurbsSurface) -> bool {
    let [rim] = body.face(face).loops.as_slice() else {
        return false;
    };
    let fins = body.loop_(*rim).fins();
    if fins.len() != 4 || s.is_periodic() != (false, false) {
        return false;
    }
    let (u, v) = (s.u_domain(), s.v_domain());
    let mut used = [false; 4];
    for (along, at) in [
        (true, v.low),
        (true, v.high),
        (false, u.low),
        (false, u.high),
    ] {
        let Ok(iso) = s.iso_curve(along, at) else {
            return false;
        };
        let a = iso.point(iso.domain().low);
        let b = iso.point(iso.domain().high);
        let Some(dir) = (b - a).normalized() else {
            return false;
        };
        let eps = (128. * f64::EPSILON * a.norm().max(b.norm()).max(a.distance(b)))
            .min(body.res_linear());
        let straight = iso
            .points()
            .iter()
            .all(|&p| (p - a).cross(dir).norm() <= eps)
            && iso
                .points()
                .windows(2)
                .all(|p| (p[1] - p[0]).dot(dir) >= 0.);
        // Equal control nets and knots prove equality on the entire side,
        // including excursions between samples. A shared weight scale does
        // not change a rational curve; exporters may normalize that scale.
        let same_spline = |curve: &openkernel_geom::NurbsCurve| {
            let same = |other: &openkernel_geom::NurbsCurve| {
                if iso.degree() != other.degree()
                    || iso.knots() != other.knots()
                    || iso.points().len() != other.points().len()
                {
                    return false;
                }
                let weight = |curve: &openkernel_geom::NurbsCurve, i: usize| {
                    curve.weights().map_or(1., |w| w[i] / w[0])
                };
                iso.points()
                    .iter()
                    .zip(other.points())
                    .enumerate()
                    .all(|(i, (p, q))| {
                        let (x, y) = (weight(&iso, i), weight(other, i));
                        p.distance(*q) <= eps && (x - y).abs() <= 64. * f64::EPSILON * x.max(y)
                    })
            };
            same(curve) || same(&curve.reversed())
        };
        let Some(i) = fins.iter().enumerate().position(|(i, &fin)| {
            let edge = body.fin(fin).edge;
            if used[i] {
                return false;
            }
            let matching = match body.edge_curve(edge) {
                Some((Curve::Line(_), _)) => straight,
                Some((Curve::Nurbs(curve), _)) => same_spline(curve),
                _ => false,
            };
            if !matching {
                return false;
            }
            let Some([x, y]) = body.edge_ends(edge) else {
                return false;
            };
            let (x, y) = (body.position(x), body.position(y));
            (x.distance(a) <= eps && y.distance(b) <= eps)
                || (x.distance(b) <= eps && y.distance(a) <= eps)
        }) else {
            return false;
        };
        used[i] = true;
    }
    true
}

/// Meet adjacent fin lines in a single supporting plane.
fn planar_rings(body: &Body, face: FaceId) -> Option<Vec<Vec<Vec3>>> {
    let line = |fin| {
        let (Curve::Line(l), _) = body
            .fin_curve(fin)
            .or_else(|| body.edge_curve(body.fin(fin).edge))?
        else {
            return None;
        };
        Some(*l)
    };
    let mut rings = vec![];
    for &id in &body.face(face).loops {
        let fins = body.loop_(id).fins();
        let mut ring = vec![];
        for (&a, &b) in fins.iter().zip(fins.iter().cycle().skip(1)) {
            let v = body.fin_vertex(a)?;
            let p = body.position(v);
            let (l, r) = (line(a)?, line(b)?);
            let cross = l.direction.cross(r.direction);
            let q = if cross.norm() > 1e-8 {
                l.point((r.point - l.point).cross(r.direction).dot(cross) / cross.norm_squared())
            } else {
                l.point(l.parameter_of(p))
            };
            if p.distance(q) > body.vertex_tolerance(v) + body.res_linear() {
                return None;
            }
            ring.push(q);
        }
        rings.push(ring);
    }
    Some(rings)
}

/// Whether a fin's curve and its edge's canonical curve trace the same 3D
/// boundary. Coincident p-curves can have unrelated parameter directions on
/// differently oriented supports; use the shared edge trace for those, and
/// keep the per-fin trace when the curves actually separate.
fn fin_trace_matches_edge(body: &Body, fin: FinId) -> bool {
    const SAMPLES: usize = 32;
    let edge = body.fin(fin).edge;
    let Some((edge_curve, _)) = body.edge_curve(edge) else {
        return false;
    };
    let Some((fin_curve, _)) = body.fin_curve(fin) else {
        return false;
    };
    if std::ptr::eq(edge_curve, fin_curve) {
        return true;
    }
    let (Some(edge_interval), Some(fin_interval)) =
        (body.edge_interval(edge), body.fin_interval(fin))
    else {
        return false;
    };
    let samples = |curve: &Curve, interval: EdgeInterval| {
        (0..=SAMPLES)
            .map(|i| curve.point(interval.at(i as f64 / SAMPLES as f64)))
            .collect::<Vec<_>>()
    };
    let (edge_points, fin_points) = (
        samples(edge_curve, edge_interval),
        samples(fin_curve, fin_interval),
    );
    let scale = edge_points
        .iter()
        .chain(&fin_points)
        .map(|p| p.norm())
        .fold(1.0, f64::max);
    let tolerance = 256.0 * f64::EPSILON * scale;
    edge_points
        .iter()
        .all(|p| fin_curve.point(fin_curve.parameter_of(*p)).distance(*p) <= tolerance)
        && fin_points
            .iter()
            .all(|p| edge_curve.point(edge_curve.parameter_of(*p)).distance(*p) <= tolerance)
}

fn face_terms(body: &Body, face: FaceId, origin: Point3, radial: bool) -> Result<Terms, MassError> {
    let missing = MassError::MissingGeometry(face);
    let unsupported = |why| MassError::Unsupported(face, why);
    let surface = body
        .face(face)
        .surface
        .and_then(|s| body.surface(s).def.as_basic())
        .ok_or(missing)?;
    let mut lines = BTreeMap::<FinId, _>::new();
    let mut curves = BTreeMap::<FinId, Curve>::new();
    for &loop_id in &body.face(face).loops {
        for &fin in body.loop_(loop_id).fins() {
            let edge = body.fin(fin).edge;
            if let std::collections::btree_map::Entry::Vacant(slot) = lines.entry(fin) {
                let uses_fin_trace =
                    body.fin_curve(fin).is_some() && !fin_trace_matches_edge(body, fin);
                let curve = if uses_fin_trace {
                    body.fin_curve(fin)
                } else {
                    body.edge_curve(edge)
                }
                .ok_or(missing)?;
                // An oblique ring can turn rapidly in longitude near
                // a sphere pole. Its higher moments need shorter panels
                // than the same circle in a latitude-aligned frame.
                let angle = match (surface, Some(curve)) {
                    (Surface::Sphere(s), Some((Curve::Circle(c), _)))
                        if body.edge_ends(edge).is_none()
                            && s.axis.cross(c.normal).norm() > 1e-10 =>
                    {
                        PI / 16.0
                    }
                    _ => PI / 8.0,
                };
                let line = if uses_fin_trace {
                    let mut line = body
                        .fin_polyline(fin, f64::INFINITY, angle)
                        .ok_or(missing)?;
                    // The outline stores a polyline in edge direction and
                    // applies the fin sense itself. `fin_polyline` is in fin
                    // direction, so reverse negative fins back to edge order.
                    if !body.fin(fin).sense.is_positive() {
                        line.parameters.reverse();
                        line.points.reverse();
                    }
                    line
                } else {
                    body.edge_polyline(edge, f64::INFINITY, angle)
                        .ok_or(missing)?
                };
                curves.insert(fin, curve.0.clone());
                slot.insert(line);
            }
        }
    }
    let (mut basis, mut outline) = body
        .face_chart_from_fins(face, |fin, _| lines.get(&fin))
        .ok_or(missing)?;
    // At a single collapsed u boundary, anchor the Green primitive there.
    // Its value is exactly zero along the entire pole, so the arbitrary v
    // jump contributes nothing. Keeping the original chart avoids integrating
    // a poorly conditioned transverse derivative near a tolerant pole trim.
    let pole_base = match (&basis, surface, outline.poles) {
        (
            std::borrow::Cow::Owned(Surface::Nurbs(_)),
            Surface::Nurbs(s),
            [Some(pole), None] | [None, Some(pole)],
        ) if s.is_periodic() == (false, false) => Some(pole),
        _ => None,
    };
    if pole_base.is_some() {
        basis = std::borrow::Cow::Borrowed(surface);
        outline = body
            .face_outline_from_fins(face, |fin, _| lines.get(&fin))
            .ok_or(missing)?;
    }
    // On a closed support, a loop made entirely of opposite uses of the
    // same cuts is not a physical outer boundary. Its pole/period branches
    // may enclose chart area even though the spatial integrals cancel.
    // Remove these artificial loops before choosing the whole-support term;
    // real holes must subtract from the same region in every chart or pose.
    if outline.periods[0].is_some()
        && (outline.periods[1].is_some() || outline.poles.iter().all(Option::is_some))
    {
        outline.loops.retain(|traced| {
            let mut balance = BTreeMap::<EdgeId, i32>::new();
            for &fin in body.loop_(traced.loop_id).fins() {
                let fin = body.fin(fin);
                *balance.entry(fin.edge).or_default() +=
                    if fin.sense.is_positive() { 1 } else { -1 };
            }
            balance.values().any(|&uses| uses != 0)
        });
    }
    let surface = basis.as_ref();
    let side = if outline.u_negated { -1.0 } else { 1.0 };
    let [u_panels, v_panels] = panels(surface, outline.u_negated);

    // What is integrated over the parameter space of the face, at a point
    // given in outline coordinates.
    let terms = |d: openkernel_geom::SurfaceDerivs| -> Terms {
        // The face normal times the area of a unit of parameter space.
        let n = d.du.cross(d.dv) * side;
        let size = n.norm();
        let p = d.point - origin;
        let mut terms = [
            size,
            p.dot(n) / 3.0,
            p.x * p.x * n.x / 2.0,
            p.y * p.y * n.y / 2.0,
            p.z * p.z * n.z / 2.0,
            p.x * p.x * p.x * n.x / 3.0,
            p.y * p.y * p.y * n.y / 3.0,
            p.z * p.z * p.z * n.z / 3.0,
            p.x * p.x * p.y * n.x / 2.0,
            p.y * p.y * p.z * n.y / 2.0,
            p.z * p.z * p.x * n.z / 2.0,
            p.x * size,
            p.y * size,
            p.z * size,
            p.x * p.x * size,
            p.y * p.y * size,
            p.z * p.z * size,
            p.x * p.y * size,
            p.y * p.z * size,
            p.z * p.x * size,
        ];
        // For homogeneous m of degree k, div(p m) = (3+k)m.
        // Treat all axes alike, including imported trims whose projected
        // boundaries can retain a small seam within their declared tolerance.
        {
            let first = p.dot(n) / 4.;
            let second = p.dot(n) / 5.;
            terms[2..11].copy_from_slice(&[
                first * p.x,
                first * p.y,
                first * p.z,
                second * p.x * p.x,
                second * p.y * p.y,
                second * p.z * p.z,
                second * p.x * p.y,
                second * p.y * p.z,
                second * p.z * p.x,
            ]);
        }
        terms
    };
    let g = |uv: [f64; 2]| {
        let (u, v) = outline.surface_uv(uv);
        terms(surface.derivs(u, v))
    };
    let strip = |along_u: bool, held: f64, from: f64, to: f64, panels: &Panels| {
        if let Surface::Nurbs(net) = surface {
            let evaluate = net.iso_derivatives(along_u, if along_u { held } else { side * held });
            integrate_with(from, to, panels, true, |t| {
                terms(evaluate(if along_u { side * t } else { t }))
            })
        } else {
            integrate_with(from, to, panels, false, |t| {
                g(if along_u { [t, held] } else { [held, t] })
            })
        }
    };
    // A single straight trim can span many knots. The boundary rule
    // below splits its inner integral at knots but samples the whole
    // edge with one Gauss rule. On a full patch integrate span by span
    // in both directions, independent of the starting edge or anchor.
    if let Surface::Nurbs(s) = surface {
        if full_patch(body, face, s) {
            let (u, v) = (s.u_domain(), s.v_domain());
            let (a, b) = (side * u.low, side * u.high);
            // Even a linear ruling has a non-polynomial area density:
            // the length of the normal cross product can vary sharply
            // through a twist. Check quadrature error in both directions.
            return Ok(integrate_with(v.low, v.high, &v_panels, true, |t| {
                strip(true, t, a.min(b), a.max(b), &u_panels)
            }));
        }
    }
    let base = outline.outline_uv(
        surface.u_range().interval.low,
        surface.v_range().interval.low,
    );
    let u_from = pole_base.map(|u| side * u).unwrap_or_else(|| {
        outline
            .loops
            .first()
            .map_or(if base[0].is_finite() { base[0] } else { 0.0 }, |traced| {
                traced.points[0].uv[0]
            })
    });
    let adaptive = matches!(surface, Surface::Nurbs(_));
    let h = |uv: [f64; 2]| strip(true, uv[1], u_from, uv[0], &u_panels);

    // The same integral can be taken the other way, summing along `v`
    // from a fixed `v` and then going round the loops in `u`:
    //
    //   ∫∫ g du dv = −∮ G(u, v) du,   G(u, v) = ∫ g(u, t) dt from a fixed v to v
    //
    // Where the surface does not close along `v` and the loops bound the
    // whole face, a face round a surface that closes along `u` needs no
    // seam this way, and a rim that keeps to one `v` costs a short sum
    // at each of its points and not a sum all the way round. It is used
    // where it is the shorter of the two.
    let wound: i32 = (outline.loops.iter()).map(|traced| traced.winding[0]).sum();
    let bounded = outline
        .loops
        .iter()
        .any(|traced| traced.winding[0] != 0 || traced.signed_area() > 0.0);
    let simple = pole_base.is_none()
        && outline.poles == [None, None]
        && outline.periods[1].is_none()
        && wound == 0
        && bounded
        && (outline.loops.iter()).all(|traced| {
            traced.winding[1] == 0
                && traced.winding[0].abs() <= 1
                && traced.points.iter().all(|point| !point.pole_run)
        });
    let panel_count = |panels: &Panels, span: f64| match panels {
        Panels::Whole => 1.0,
        Panels::Width(width) => (span / width).ceil(),
        Panels::Breaks(breaks, _) => breaks.len() as f64,
    };
    let across = simple
        && panel_count(&v_panels, surface.v_range().interval.length())
            < panel_count(&u_panels, surface.u_range().interval.length());
    let v_from = (outline.loops.first()).map_or(0.0, |traced| traced.points[0].uv[1]);
    let along_v = |uv: [f64; 2]| strip(false, uv[0], v_from, uv[1], &v_panels);

    // Non-polynomial trims also need adaptive boundary quadrature on an
    // analytic support: a planar cap bounded by an implicit intersection
    // is not a polynomial in that curve's chart parameter.
    let complex_curve = |c: &Curve| {
        let c = match c {
            Curve::Trimmed(t) => t.basis(),
            _ => c,
        };
        matches!(c, Curve::Nurbs(_) | Curve::Sp(_) | Curve::Intersection(_))
    };
    // Use the trace selected above: a tolerant fin can be rational even
    // when the edge's canonical curve is an analytic line.
    let needs_boundary = matches!(surface, Surface::Nurbs(_))
        || outline
            .loops
            .iter()
            .flat_map(|l| &l.points)
            .any(|p| curves.get(&p.fin).is_some_and(complex_curve));
    let boundary_scales = if needs_boundary {
        let points: Vec<_> = match surface {
            Surface::Nurbs(net) => net.points().to_vec(),
            _ => outline
                .loops
                .iter()
                .flat_map(|l| &l.points)
                .map(|p| {
                    let (u, v) = outline.surface_uv(p.uv);
                    surface.point(u, v)
                })
                .collect(),
        };
        let bounds = openkernel_math::Aabb::from_points(points.iter().copied()).ok_or(missing)?;
        let area = bounds.min.distance(bounds.max).powi(2);
        let reach = points
            .iter()
            .map(|p| p.distance(origin))
            .fold(f64::MIN_POSITIVE, f64::max);
        let powers = [0, 1, 2, 2, 2, 3, 3, 3, 3, 3, 3, 1, 1, 1, 2, 2, 2, 2, 2, 2];
        // Share the absolute error floor across the face boundary. Giving
        // every short trim segment the whole-face budget accumulates error
        // on finely segmented thin shells and can make it pose dependent.
        let segments = outline
            .loops
            .iter()
            .map(|l| l.points.len())
            .sum::<usize>()
            .max(1);
        Some(powers.map(|p| area * reach.powi(p) / segments as f64))
    } else {
        None
    };

    let mut total = [0.0; TERMS];
    // The two uses of a tolerant trim can be on different lines.
    // Intersect consecutive supports in this plane within the vertex
    // tolerance. Collinear segments can share a projected endpoint.
    if radial && matches!(surface, Surface::Plane(_)) {
        if let Some(rings) = planar_rings(body, face) {
            for ring in rings {
                for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    let chart = |p| {
                        let (u, v) = surface.parameters_of(p);
                        outline.outline_uv(u, v)
                    };
                    let (a, b) = (chart(*a), chart(*b));
                    for (x, w) in GAUSS {
                        let t = (x + 1.) / 2.;
                        add(
                            &mut total,
                            &h([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]),
                            w * (b[1] - a[1]) / 2.,
                        );
                    }
                }
            }
            return Ok(total);
        }
    }
    for traced in &outline.loops {
        let n = traced.points.len();
        for (i, start) in traced.points.iter().enumerate() {
            if start.pole_run {
                continue;
            }
            let mut end = traced.points[(i + 1) % n].uv;
            if i + 1 == n {
                for (axis, coordinate) in end.iter_mut().enumerate() {
                    *coordinate +=
                        outline.periods[axis].unwrap_or(0.0) * traced.winding[axis] as f64;
                }
            }
            let line = &lines[&start.fin];
            let next = if body.fin(start.fin).sense.is_positive() {
                start.index + 1
            } else {
                start.index - 1
            };
            let (t0, t1) = (line.parameters[start.index], line.parameters[next]);
            let curve = &curves[&start.fin];
            // On a full circular seam the planar and cylindrical
            // traces can have different radii. Use this face's analytic
            // circle when it has the same angular parametrization.
            let curve = match (curve, body.fin_curve(start.fin)) {
                (Curve::Circle(c), Some((other @ Curve::Circle(d), _)))
                    if body.edge_ends(start.edge).is_none()
                        && c.normal == d.normal
                        && c.x_axis == d.x_axis =>
                {
                    other
                }
                _ => curve,
            };
            let parameter_curve = parameter_trace(curve, surface, body.res_linear());
            let parameters = |t| {
                if let Some(uv) = parameter_curve.as_ref() {
                    uv.uv(t)
                } else {
                    // Inverting each point from scratch can jump to another
                    // return branch on a self-crossing support. The outline
                    // already selected this boundary branch; continue near
                    // its interpolated chart position before falling back to
                    // an unseeded projection.
                    let fraction = if t1 == t0 { 0.5 } else { (t - t0) / (t1 - t0) };
                    let expected = [
                        start.uv[0] + fraction * (end[0] - start.uv[0]),
                        start.uv[1] + fraction * (end[1] - start.uv[1]),
                    ];
                    let (u, v) = outline.surface_uv(expected);
                    surface.parameters_near(curve.point(t), (u, v))
                }
            };
            // Tolerant vertices can join trims whose surface projections do
            // not meet. Close that chart gap as well: an open Green integral
            // otherwise depends on the arbitrary primitive's origin. Use the
            // same integration direction and periodic branch as the boundary.
            let following = &traced.points[(i + 1) % n];
            if start.fin != following.fin {
                let (su, sv) = parameters(t1);
                let mut a = outline.outline_uv(su, sv);
                for axis in 0..2 {
                    if let Some(period) = outline.periods[axis] {
                        a[axis] += period * ((end[axis] - a[axis]) / period).round();
                    }
                }
                let delta = [end[0] - a[0], end[1] - a[1]];
                for (x, w) in GAUSS {
                    let t = (x + 1.) / 2.;
                    let uv = [a[0] + t * delta[0], a[1] + t * delta[1]];
                    if across {
                        add(&mut total, &along_v(uv), -w * delta[0] * side / 2.);
                    } else {
                        add(&mut total, &h(uv), w * delta[1] / 2.);
                    }
                }
            }
            let boundary = |s: f64| -> Terms {
                let (point, velocity) = curve.point_and_derivative(t0 + s * (t1 - t0));
                let (su, sv) = parameters(t0 + s * (t1 - t0));
                let mut uv = outline.outline_uv(su, sv);
                for axis in 0..2 {
                    if let Some(period) = outline.periods[axis] {
                        let expected = start.uv[axis] + s * (end[axis] - start.uv[axis]);
                        uv[axis] += period * ((expected - uv[axis]) / period).round();
                    }
                }
                let (u_rate, v_rate) = if let Some(uv) = parameter_curve.as_ref() {
                    let d = uv.uv_derivs(t0 + s * (t1 - t0)).d1;
                    (d.x, d.y)
                } else {
                    projection_velocity(surface, point, velocity, su, sv)
                };
                if across {
                    return along_v(uv).map(|v| v * (-(t1 - t0) * u_rate * side));
                }
                h(uv).map(|v| v * (t1 - t0) * v_rate)
            };
            let terms = if let Some(scales) = boundary_scales
                .as_ref()
                .filter(|_| matches!(surface, Surface::Nurbs(_)) || complex_curve(curve))
            {
                // Surface knots and chart joins can lie between facet
                // vertices. Split the Green integral there so two agreeing
                // quadrature rules cannot both miss a narrow knot span.
                let mut cuts = vec![0., 1.];
                cuts.extend(
                    curve
                        .breaks_within(t0.min(t1), t0.max(t1))
                        .into_iter()
                        .map(|t| (t - t0) / (t1 - t0)),
                );
                cuts.sort_by(f64::total_cmp);
                cuts.dedup();
                if let Surface::Nurbs(_) = surface {
                    let uv_at = |t: f64| {
                        let (u, v) = parameters(t0 + t * (t1 - t0));
                        let mut uv = outline.outline_uv(u, v);
                        for axis in 0..2 {
                            if let Some(period) = outline.periods[axis] {
                                let expected = start.uv[axis] + t * (end[axis] - start.uv[axis]);
                                uv[axis] += period * ((expected - uv[axis]) / period).round();
                            }
                        }
                        uv
                    };
                    let probes: Vec<_> = cuts
                        .windows(2)
                        .flat_map(|p| [p[0], (p[0] + p[1]) / 2.])
                        .chain([1.])
                        .map(|t| (t, uv_at(t)))
                        .collect();
                    for pair in probes.windows(2) {
                        for (axis, panels) in [&u_panels, &v_panels].iter().enumerate() {
                            let Panels::Breaks(knots, period) = panels else {
                                continue;
                            };
                            let (a, b) = (pair[0].1[axis], pair[1].1[axis]);
                            for &knot in knots {
                                let knot = if let Some(period) = period {
                                    knot + ((a.min(b) - knot) / period).ceil() * period
                                } else {
                                    knot
                                };
                                if !(a.min(b) < knot && knot < a.max(b)) {
                                    continue;
                                }
                                let (mut lo, mut hi) = (pair[0].0, pair[1].0);
                                for _ in 0..44 {
                                    let mid = (lo + hi) / 2.;
                                    if (uv_at(mid)[axis] < knot) == (a < knot) {
                                        lo = mid;
                                    } else {
                                        hi = mid;
                                    }
                                }
                                cuts.push((lo + hi) / 2.);
                            }
                        }
                    }
                    cuts.sort_by(f64::total_cmp);
                    cuts.dedup();
                }
                let mut sum = [0.; TERMS];
                let mut boundary = boundary;
                for pair in cuts.windows(2) {
                    add(
                        &mut sum,
                        &boundary_integral(pair[0], pair[1], 0, scales, &mut boundary),
                        1.,
                    );
                }
                sum
            } else {
                panel(0., 1., &mut { boundary })
            };
            add(&mut total, &terms, 1.);
        }
    }

    if across {
        return Ok(total);
    }

    // With only v periodic, the u-based Green primitive is itself periodic
    // around v. Paired v-winding rims therefore already bound the band;
    // unlike u-winders they need no extra whole-turn seam contribution.
    if outline.periods[0].is_none()
        && outline.periods[1].is_some()
        && outline.loops.iter().any(|traced| traced.winding[1] != 0)
        && outline
            .loops
            .iter()
            .all(|traced| traced.winding[0] == 0 && traced.winding[1].abs() <= 1)
    {
        if outline
            .loops
            .iter()
            .map(|traced| traced.winding[1])
            .sum::<i32>()
            != 0
        {
            return Err(unsupported("loops round the surface that do not pair up"));
        }
        return Ok(total);
    }

    // Loops that wind round the surface, and faces with no outer loop, are
    // closed off by seams and poles, whose share is an integral over whole
    // turns of `u`.
    let whole_turns = |from: f64, to: f64| -> Result<Terms, MassError> {
        let period = outline.periods[0]
            .ok_or(unsupported("no outer loop on a surface that is not closed"))?;
        Ok(integrate_with(from, to, &v_panels, adaptive, |v| {
            strip(true, v, u_from, u_from + period, &u_panels)
        }))
    };
    // Two opposite uses of each cut are seams, not a zero-width band.
    // A doubly periodic face with only such cuts still covers one full
    // parameter period in each direction.
    if outline.seams_only && outline.periods.iter().all(Option::is_some) {
        return whole_turns(base[1], base[1] + outline.periods[1].unwrap());
    }
    if (outline.loops.iter()).any(|traced| traced.winding[1] != 0 || traced.winding[0].abs() > 1) {
        // Loops that go round `v`, or more than once round `u`, are found
        // only where the surface closes both ways. Cut open along one
        // period of each of its loops, the face is a patch whose two other
        // sides are one path and the same path a period on. Those two
        // sides differ by whole turns of `u`, as many as their loops make,
        // over the `v` between where the loops were started. What is then
        // still unknown is which copies of the loops were followed, and
        // each choice differs from the next by the whole surface.
        let Some(v_period) = outline.periods[1].filter(|_| outline.periods[0].is_some()) else {
            return Err(unsupported(
                "a loop that winds round a surface that does not close that way",
            ));
        };
        let winders = || {
            outline
                .loops
                .iter()
                .filter(|traced| traced.winding != [0, 0])
        };
        let net = winders().fold([0, 0], |sum, traced| {
            [sum[0] + traced.winding[0], sum[1] + traced.winding[1]]
        });
        if net != [0, 0] {
            return Err(unsupported("loops round the surface that do not pair up"));
        }
        let from = winders()
            .next()
            .map_or(base[1], |traced| traced.points[0].uv[1]);
        for traced in winders().filter(|traced| traced.winding[0] != 0) {
            let turns = whole_turns(from, traced.points[0].uv[1])?;
            add(&mut total, &turns, -traced.winding[0] as f64);
        }
        // The face has some area, and less than the whole surface has.
        let whole = whole_turns(base[1], base[1] + v_period)?;
        let copies = -(total[0] / whole[0]).floor();
        add(&mut total, &whole, copies);
        return Ok(total);
    }
    let mut winders = Vec::new();
    for traced in &outline.loops {
        match traced.winding {
            [w, 0] if w != 0 => winders.push((w, traced.points[0].uv[1])),
            _ => {}
        }
    }
    if winders.is_empty() {
        let has_outer = outline
            .loops
            .iter()
            .any(|traced| traced.signed_area() > 0.0);
        if !has_outer {
            let (low, high) = match (outline.periods[1], outline.poles) {
                (Some(period), _) => (base[1], base[1] + period),
                (None, [Some(low), Some(high)]) => (low, high),
                _ => return Err(unsupported("no outer loop on a surface that is not closed")),
            };
            add(&mut total, &whole_turns(low, high)?, 1.0);
        }
    } else {
        let net: i32 = winders.iter().map(|&(w, _)| w).sum();
        let from = match net {
            0 => winders[0].1,
            1 => outline.poles[1].ok_or(unsupported(
                "one loop round a surface that does not close beyond it",
            ))?,
            -1 => outline.poles[0].ok_or(unsupported(
                "one loop round a surface that does not close beyond it",
            ))?,
            _ => return Err(unsupported("loops round the surface that do not pair up")),
        };
        // Where the surface closes in `v` as well, two loops round it
        // bound two bands, one each way round. The face is on the left of
        // its loops, so it is the band that climbs in `v` from the loop
        // that runs with `u` to the loop that runs against it.
        let climbing = match (net, outline.periods[1]) {
            (0, Some(period)) => (winders.iter())
                .find(|&&(w, _)| w == 1)
                .map(|&(_, v)| (v, period)),
            _ => None,
        };
        for (w, v) in winders {
            let (from, to) = match climbing {
                Some((start, period)) => {
                    let turns = ((start - v) / period).ceil();
                    (start, v + turns * period)
                }
                None => (from, v),
            };
            add(&mut total, &whole_turns(from, to)?, -w as f64);
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauss_rule_is_exact_to_degree_fifteen() {
        let rule = |f: &dyn Fn(f64) -> f64| GAUSS.iter().map(|&(x, w)| w * f(x)).sum::<f64>();
        assert!((rule(&|_| 1.0) - 2.0).abs() < 1e-15);
        assert!((rule(&|x| x.powi(14)) - 2.0 / 15.0).abs() < 1e-15);
        assert!(rule(&|x| x.powi(15)).abs() < 1e-15);
        // And not beyond.
        assert!((rule(&|x| x.powi(16)) - 2.0 / 17.0).abs() > 1e-9);
    }

    #[test]
    fn integrate_runs_either_way_and_respects_panels() {
        let cube = |x: f64| {
            let mut terms = [0.0; TERMS];
            terms[0] = x * x * x;
            terms
        };
        for panels in [
            Panels::Whole,
            Panels::Width(0.3),
            Panels::Breaks(vec![-5.0, 0.5, 1.5, 9.0], None),
        ] {
            assert!((integrate(0.0, 2.0, &panels, cube)[0] - 4.0).abs() < 1e-14);
            assert!((integrate(2.0, 0.0, &panels, cube)[0] + 4.0).abs() < 1e-14);
        }
        let wave = |x: f64| {
            let mut terms = [0.0; TERMS];
            terms[0] = x.sin();
            terms
        };
        assert!((integrate(0.0, PI, &Panels::Width(FRAC_PI_4), wave)[0] - 2.0).abs() < 1e-14);

        // Breaks that come round every period are kept wherever the
        // range lies: the square of the part of `x` past a whole number.
        let saw = |x: f64| {
            let mut terms = [0.0; TERMS];
            terms[0] = (x - x.floor()).powi(2);
            terms
        };
        let every = Panels::Breaks(vec![7.0], Some(1.0));
        let expected = (1.0 - 0.125) / 3.0 + 5.0 / 3.0 + 0.25_f64.powi(3) / 3.0;
        assert!((integrate(-2.5, 3.25, &every, saw)[0] - expected).abs() < 1e-14);
        assert!((integrate(3.25, -2.5, &every, saw)[0] + expected).abs() < 1e-14);
    }
}
