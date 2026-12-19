//! Surface sheets. Rectangular trims retain their supporting surface, so a
//! spline sheet can be untrimmed without reconstructing lost geometry.
use crate::{copy_under, extrude, ModelError, Profile};
use openkernel_geom::{Curve, Line, NurbsCurve, NurbsSurface, Plane, Surface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_topo::{check, Body, BodyKind, Sense};

fn bad(why: &'static str) -> ModelError {
    ModelError::BadProfile(why)
}
fn finish(body: Body) -> Result<Body, ModelError> {
    if check(&body).is_empty() {
        Ok(body)
    } else {
        Err(bad("sheet topology or geometry is invalid"))
    }
}
// Construction can move vertices beyond the inherited/default coordinate
// box. Expand that box before validation without changing linear tolerance.
fn fit_size_box(body: &mut Body) -> Result<(), ModelError> {
    let size = body.vertices().fold(body.res_size(), |size, vertex| {
        let p = body.position(vertex);
        size.max(2. * p.x.abs())
            .max(2. * p.y.abs())
            .max(2. * p.z.abs())
    });
    body.set_resolution(size, body.res_linear())
        .map_err(|_| bad("invalid constructed sheet size box"))
}

fn interval(r: Interval) -> bool {
    r.low.is_finite() && r.high.is_finite() && r.high > r.low
}

/// A rectangular, positively oriented patch of a plane or nonperiodic NURBS
/// surface. Bounds are in the surface's parameter coordinates. Spline trims
/// must lie in its domain. Periodic seams and collapsed sides are refused.
pub fn surface_sheet(surface: &Surface, u: Interval, v: Interval) -> Result<Body, ModelError> {
    oriented_sheet(surface, u, v, Sense::Positive)
}

fn oriented_sheet(
    surface: &Surface,
    u: Interval,
    v: Interval,
    sense: Sense,
) -> Result<Body, ModelError> {
    surface.validate()?;
    if !interval(u) || !interval(v) {
        return Err(bad("parameter bounds must be finite and increasing"));
    }
    match surface {
        Surface::Plane(_) => (),
        Surface::Nurbs(s) => {
            if s.u_range().period().is_some()
                || s.v_range().period().is_some()
                || u.low < s.u_domain().low
                || u.high > s.u_domain().high
                || v.low < s.v_domain().low
                || v.high > s.v_domain().high
            {
                return Err(bad("trim is outside a nonperiodic spline domain"));
            }
        }
        _ => {
            return Err(ModelError::Unsupported(
                "sheet support must be a plane or NURBS",
            ))
        }
    }
    let uv = [
        (u.low, v.low),
        (u.high, v.low),
        (u.high, v.high),
        (u.low, v.high),
    ];
    let points = uv.map(|(u, v)| surface.point(u, v));
    let mut body = Body::new(BodyKind::Sheet);
    // The support hull bounds every positive-weight rational patch. Expand
    // only the coordinate box, preserving the requested geometric resolution.
    let hull = match surface {
        Surface::Nurbs(s) => s.points(),
        _ => &points,
    };
    let size = hull.iter().fold(body.res_size(), |size, p| {
        size.max(2. * p.x.abs())
            .max(2. * p.y.abs())
            .max(2. * p.z.abs())
    });
    body.set_resolution(size, body.res_linear())
        .map_err(|_| bad("invalid sheet size box"))?;
    let shell = body.add_shell(body.exterior());
    let support = body.add_surface(surface.clone(), Sense::Positive);
    let face = body.add_face(Some(support), sense, shell, shell);
    let vertices = points.map(|p| {
        let p = body.add_point(p);
        body.add_vertex(p)
    });
    let mut uses = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        if points[i].distance(points[j]) <= body.res_linear() {
            return Err(bad("collapsed patch boundary"));
        }
        let (curve, sense): (Curve, Sense) = match surface {
            Surface::Plane(_) => (
                Line::new(
                    points[i],
                    (points[j] - points[i])
                        .normalized()
                        .ok_or(bad("nonfinite patch boundary"))?,
                )?
                .into(),
                Sense::Positive,
            ),
            Surface::Nurbs(s) => {
                let c = s.iso_curve(i % 2 == 0, if i % 2 == 0 { uv[i].1 } else { uv[i].0 })?;
                let curve = if u == s.u_domain() && v == s.v_domain() {
                    c.into()
                } else {
                    let mut a = Vec3::new(uv[i].0, uv[i].1, 0.);
                    let mut b = Vec3::new(uv[j].0, uv[j].1, 0.);
                    if i >= 2 {
                        std::mem::swap(&mut a, &mut b);
                    }
                    let uv = NurbsCurve::segment(a, b)?;
                    openkernel_geom::SpCurve::new(surface.clone(), uv)?.into()
                };
                (
                    curve,
                    if i < 2 {
                        Sense::Positive
                    } else {
                        Sense::Negative
                    },
                )
            }
            _ => unreachable!(),
        };
        let c = body.add_curve(curve, Sense::Positive);
        let ends = if sense == Sense::Positive {
            [vertices[i], vertices[j]]
        } else {
            [vertices[j], vertices[i]]
        };
        let edge = body.add_edge(Some(ends), Some(c));
        uses.push((edge, sense));
    }
    if sense == Sense::Negative {
        uses.reverse();
        for (_, s) in &mut uses {
            *s = s.flipped();
        }
    }
    body.add_loop(face, &uses)
        .map_err(|_| bad("patch boundary does not close"))?;
    finish(body)
}

fn support(sheet: &Body) -> Result<&Surface, ModelError> {
    if !check(sheet).is_empty() {
        return Err(bad("invalid input sheet"));
    }
    if sheet.kind() != BodyKind::Sheet || sheet.faces().count() != 1 {
        return Err(bad("expected a single-face sheet"));
    }
    let face = sheet.face(sheet.faces().next().unwrap());
    if face.sense != Sense::Positive {
        return Err(ModelError::Unsupported("reversed sheet support"));
    }
    let entity = face
        .surface
        .map(|s| sheet.surface(s))
        .ok_or(bad("missing surface"))?;
    if entity.sense != Sense::Positive {
        return Err(ModelError::Unsupported("reversed surface"));
    }
    entity
        .def
        .as_basic()
        .ok_or(ModelError::Unsupported("surface representation"))
}

/// Replace a single sheet's trims by a rectangle in its supporting surface.
/// This is a replacement trim, not an intersection with the old boundary.
pub fn trim_sheet(sheet: &Body, u: Interval, v: Interval) -> Result<Body, ModelError> {
    editing::rebound(sheet, editing::support(sheet)?, u, v)
}

/// Restore the complete finite domain of a spline support, including a
/// loopless closed face for doubly periodic or fully polar supports.
/// An unbounded plane needs explicit bounds through [`trim_sheet`].
pub fn untrim_sheet(sheet: &Body) -> Result<Body, ModelError> {
    let s = editing::support(sheet)?;
    match s {
        Surface::Nurbs(n) => editing::rebound(sheet, s, n.u_domain(), n.v_domain()),
        _ => Err(ModelError::Unsupported("untrim requires a finite spline support; supply explicit trim bounds for analytic supports")),
    }
}

/// Replace trims by a requested support window, continuing a spline only where
/// the window exceeds its native domain. Unused original support is retained.
/// Analytic supports are evaluated on the supplied window. Imported face
/// orientation, resolution, and body/face attributes are preserved.
pub fn extend_sheet(sheet: &Body, u: Interval, v: Interval) -> Result<Body, ModelError> {
    let s = editing::support(sheet)?;
    match s {
        Surface::Nurbs(n) => {
            let hull =
                |a: Interval, b: Interval| Interval::new(a.low.min(b.low), a.high.max(b.high));
            let grown = n.extended(hull(n.u_domain(), u), hull(n.v_domain(), v))?;
            editing::rebound(sheet, &grown.into(), u, v)
        }
        _ => editing::rebound(sheet, s, u, v),
    }
}

/// Exact ruled patch between consistently open or periodic NURBS rails.
/// Degrees and knots are aligned without fitting. Normalized parameters pair
/// in the supplied directions, retaining the first rail's domain. Rulings
/// interpolate positive homogeneous controls; their Cartesian parameter is
/// linear when the aligned weights match. No automatic seam alignment.
pub fn ruled_sheet(first: &NurbsCurve, second: &NurbsCurve) -> Result<Body, ModelError> {
    let rails = compatible_curves(&[first.clone(), second.clone()])?;
    let s = NurbsSurface::skin(&rails, None, 1)?;
    patches::sheet(s)
}

/// Signed normal offset of a single planar, cylindrical, conical, spherical, toroidal
/// or NURBS sheet, preserving its parameter-space trims.
/// Positive distances follow the oriented face normal, including reversed imports.
/// NURBS offsets are fitted within a quarter of the body linear resolution.
pub fn offset_sheet(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if !distance.is_finite() {
        return Err(bad("offset must be finite"));
    }
    if let Some((canonical, sign)) = editing::canonical(sheet)? {
        let mut result = offset_sheet(&canonical, distance * sign)?;
        if sign < 0. {
            result.reverse_orientation();
        }
        return finish(result);
    }
    let Surface::Plane(plane) = support(sheet)? else {
        return editing::inherit(sheet, curved::offset(sheet, distance)?);
    };
    finish(copy_under(
        sheet,
        &Transform::translation(plane.normal * distance),
    ))
}

// Straight spline trims retain their spline representation through exchange.
// Recognize their geometry before building a polygonal extrusion profile.
fn straight_edge(sheet: &Body, edge: openkernel_topo::EdgeId) -> bool {
    let Some((mut curve, _)) = sheet.edge_curve(edge) else {
        return false;
    };
    while let Curve::Trimmed(trim) = curve {
        curve = trim.basis();
    }
    match curve {
        Curve::Line(_) => true,
        Curve::Nurbs(n) => {
            let Some([a, b]) = sheet.edge(edge).ends else {
                return false;
            };
            let origin = sheet.position(a);
            let Some(direction) = (sheet.position(b) - origin).normalized() else {
                return false;
            };
            if n.points()
                .iter()
                .any(|p| (*p - origin).cross(direction).norm() > sheet.res_linear())
            {
                return false;
            }
            let distances: Vec<_> = n
                .points()
                .iter()
                .map(|p| (*p - origin).dot(direction))
                .collect();
            distances.windows(2).all(|p| p[1] >= p[0]) || distances.windows(2).all(|p| p[1] <= p[0])
        }
        _ => false,
    }
}

fn polygon(sheet: &Body) -> Result<(Plane, Vec<Vec3>), ModelError> {
    let Surface::Plane(plane) = support(sheet)? else {
        return Err(ModelError::Unsupported(
            "operation requires a planar polygon",
        ));
    };
    let face = sheet.face(sheet.faces().next().unwrap());
    if face.loops.len() != 1 {
        return Err(ModelError::Unsupported("polygon with holes"));
    }
    let mut points = Vec::new();
    for &fin in sheet.loop_(face.loops[0]).fins() {
        let edge = sheet.fin(fin).edge;
        if !straight_edge(sheet, edge) {
            return Err(ModelError::Unsupported("nonlinear polygon boundary"));
        }
        points.push(sheet.position(sheet.fin_start_vertex(fin).ok_or(bad("missing corner"))?));
    }
    if points.len() < 3 {
        return Err(bad("polygon needs three corners"));
    }
    Ok((*plane, points))
}

/// Thicken a regular trimmed sheet, retaining holes and periodic boundaries.
/// Same-support partitions are coalesced; regular different-support junctions
/// use miter joins. Global intersections between distant walls are not certified.
/// Regular layers have a cap at the original sheet and one at `distance`.
/// Accurate outward spherical caps and closed sphere/ring-torus skins instead
/// regularize radial collapse: vanished inner cavities are removed, and torus
/// hole closure keeps only the outer envelope. A horn pinch is rejected.
pub fn thicken_sheet(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if !distance.is_finite() || distance == 0. {
        return Err(bad("thickness must be finite and nonzero"));
    }
    if sheet.kind() == BodyKind::Sheet && sheet.faces().count() == 1 {
        if let Some((canonical, sign)) = editing::canonical(sheet)? {
            return thicken_sheet(&canonical, distance * sign);
        }
    }
    if let Some(body) = radial::thicken(sheet, distance)? {
        return Ok(body);
    }
    if sheet.kind() == BodyKind::Sheet && sheet.faces().count() > 1 {
        if !check(sheet).is_empty() {
            return Err(bad("invalid input sheet"));
        }
        let mut joined = sheet.clone();
        loop {
            let candidate = joined.edges().find(|&e| {
                let faces = joined.faces_of_edge(e);
                if faces.len() != 2 {
                    return false;
                }
                let (a, b) = (joined.face(faces[0]), joined.face(faces[1]));
                a.sense == b.sense
                    && a.surface.zip(b.surface).is_some_and(|(a, b)| {
                        let (a, b) = (joined.surface(a), joined.surface(b));
                        a.sense == b.sense && a.def == b.def
                    })
            });
            let Some(edge) = candidate else {
                break;
            };
            joined
                .kill_edge_face(edge)
                .map_err(|_| ModelError::Unsupported("coalescing sheet partition"))?;
        }
        if joined.faces().count() != 1 {
            return joins::thicken(&joined, distance);
        }
        return thicken_sheet(&joined, distance);
    }
    if !matches!(support(sheet)?, Surface::Plane(_)) {
        return curved::thicken(sheet, distance).or_else(|original| {
            polyhedral::cylindrical_closure(sheet, distance).map_err(|_| original)
        });
    }
    let Ok((plane, points)) = polygon(sheet) else {
        return thickening::thicken(sheet, distance);
    };
    extrude(
        &Profile::polygon(plane.normal, &points)?,
        plane.normal * distance,
    )
}

pub use sewing::sew_sheets;
mod sewing;

/// Copy selected faces into a sheet, preserving shared edges, support geometry,
/// trims and geometric tolerances. Node identities and attributes are not
/// copied. Closed skins are allowed and carry no material volume until sewn
/// or thickened. The input is unchanged; duplicate or absent face IDs are rejected.
pub fn extract_sheet(source: &Body, faces: &[openkernel_topo::FaceId]) -> Result<Body, ModelError> {
    use std::collections::HashMap;
    if faces.is_empty() || faces.iter().any(|&f| !source.contains(f)) {
        return Err(bad("expected existing faces"));
    }
    let unique: std::collections::HashSet<_> = faces.iter().collect();
    if unique.len() != faces.len() {
        return Err(bad("duplicate sheet face"));
    }
    if !check(source).is_empty() {
        return Err(bad("invalid source body"));
    }
    let mut body = Body::new(BodyKind::Sheet);
    body.set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| bad("invalid resolution"))?;
    let shell = body.add_shell(body.exterior());
    let mut vertices = HashMap::new();
    let mut edges = HashMap::new();
    let mut curves = HashMap::new();
    let mut surfaces = HashMap::new();
    for &id in faces {
        let face = source.face(id);
        let surface = face.surface.map(|id| {
            *surfaces.entry(id).or_insert_with(|| {
                let s = source.surface(id);
                body.add_surface(s.def.clone(), s.sense)
            })
        });
        let new_face = body.add_face(surface, face.sense, shell, shell);
        for &lp in &face.loops {
            let lp = source.loop_(lp);
            if let Some(vertex) = lp.isolated_vertex() {
                let v = *vertices
                    .entry(vertex)
                    .or_insert_with(|| copy_vertex(source, &mut body, vertex));
                body.add_vertex_loop(new_face, v);
                continue;
            }
            let mut uses = Vec::new();
            for &fin in lp.fins() {
                let fin = source.fin(fin);
                let edge = *edges.entry(fin.edge).or_insert_with(|| {
                    let edge = source.edge(fin.edge);
                    let ends = edge.ends.map(|ends| {
                        ends.map(|v| {
                            *vertices
                                .entry(v)
                                .or_insert_with(|| copy_vertex(source, &mut body, v))
                        })
                    });
                    let curve = edge.curve.map(|id| {
                        *curves.entry(id).or_insert_with(|| {
                            let c = source.curve(id);
                            body.add_curve(c.def.clone(), c.sense)
                        })
                    });
                    let new = body.add_edge(ends, curve);
                    body.set_edge_tolerance(new, edge.tolerance)
                        .expect("source tolerance");
                    new
                });
                uses.push((edge, fin.sense));
            }
            let new_loop = body
                .add_loop(new_face, &uses)
                .map_err(|_| bad("invalid source loop"))?;
            let new_fins = body.loop_(new_loop).fins().to_vec();
            for (&old, new) in lp.fins().iter().zip(new_fins) {
                if let Some(id) = source.fin(old).curve {
                    let curve = *curves.entry(id).or_insert_with(|| {
                        let c = source.curve(id);
                        body.add_curve(c.def.clone(), c.sense)
                    });
                    body.set_fin_curve(new, Some(curve));
                }
            }
        }
    }
    finish(body)
}

fn copy_vertex(
    source: &Body,
    body: &mut Body,
    vertex: openkernel_topo::VertexId,
) -> openkernel_topo::VertexId {
    let p = body.add_point(source.position(vertex));
    let v = body.add_vertex(p);
    body.set_vertex_tolerance(v, source.vertex(vertex).tolerance)
        .expect("source tolerance");
    v
}

mod conical;
mod curved;
mod trimming;
pub use trimming::trim_sheet_wires;

mod patches;
pub use patches::{blend_sheet, boundary_sheet, network_sheet, SheetJet};

mod filling;
pub use filling::fill_sheet;

mod compatibility;
use compatibility::compatible_curves;

mod thickening;

mod splitting;

mod rational;
pub use rational::{rational_fill_sheet, RationalSheetJet};

mod revolution;

/// An exact rational sheet of revolution. Open profiles have an end ring at
/// each noncollapsed endpoint; poles are not physical boundary edges. Periodic
/// meridians produce a closed, loopless sheet. Closed meridians must lie in a
/// plane containing the axis, with their positive-weight control hull strictly
/// to one side of it. Regularity probes are not a continuous or global
/// self-intersection certificate. Unmarked closed profiles are refused. No
/// caps or solid regions are introduced.
pub fn revolved_sheet(profile: &NurbsCurve, origin: Vec3, axis: Vec3) -> Result<Body, ModelError> {
    if profile.is_closed() && !profile.is_periodic() {
        return Err(bad("closed revolution profile must be marked periodic"));
    }
    if profile.is_periodic() {
        let s = NurbsSurface::revolve(profile, origin, axis)?;
        return revolution::closed(profile, s, origin, axis);
    }
    // Control columns represent the physical endpoint only after restricting
    // storage to the valid domain. Preserve parameters and rational geometry.
    let s = NurbsSurface::revolve(&profile.clamped()?, origin, axis)?;
    revolution::open(s)
}

mod joins;

mod extensions;
pub use extensions::extend_sheet_g2;
mod deformations;
pub use deformations::{draft_sheet, variable_offset_sheet};

mod tolerance;
pub use tolerance::tolerant_sheet;

mod arc_prismatic;
mod polyhedral;
mod prismatic;

mod interference;
pub use interference::{
    sheet_self_intersections, thicken_sheet_checked, SurfaceIntersection, SurfaceIntersectionReport,
};

mod bridges;
pub use bridges::{blend_sheet_edges, fill_sheet_edges, fillet_sheet_edge, fillet_sheets};

mod certificate;
pub use certificate::{certify_sheet_injective, certify_sheets_injective, SheetInjectivity};

pub use certificate::{certify_sheet_offset, SheetOffsetRegularity};

mod chart_vertices;
pub use chart_vertices::canonicalize_sheet_charts;

mod radial;

mod arrangements;
pub use arrangements::{arrange_sheets, imprint_sheet};

mod crossings;
mod self_atlas;
pub use crossings::arrange_sheet_self_intersections;

mod lofting;
pub use lofting::{loft_sheet, SheetGuide, SheetLoftOptions};
mod sweeping;
pub use sweeping::{sweep_sheet, SheetSweepOptions};

mod editing;
