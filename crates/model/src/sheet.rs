//! Open sheets. Rectangular trims retain their supporting surface, so a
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
fn interval(r: Interval) -> bool {
    r.low.is_finite() && r.high.is_finite() && r.high > r.low
}

/// A rectangular, positively oriented patch of a plane or nonperiodic NURBS
/// surface. Bounds are in the surface's parameter coordinates. Spline trims
/// must lie in its domain. Periodic seams and collapsed sides are refused.
pub fn surface_sheet(surface: &Surface, u: Interval, v: Interval) -> Result<Body, ModelError> {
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
    let shell = body.add_shell(body.exterior());
    let support = body.add_surface(surface.clone(), Sense::Positive);
    let face = body.add_face(Some(support), Sense::Positive, shell, shell);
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
                (
                    c.into(),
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
    surface_sheet(support(sheet)?, u, v)
}

/// Restore the complete finite domain of a nonperiodic spline support.
/// An unbounded plane needs explicit bounds through [`trim_sheet`].
pub fn untrim_sheet(sheet: &Body) -> Result<Body, ModelError> {
    let s = support(sheet)?;
    match s {
        Surface::Nurbs(n) => surface_sheet(s, n.u_domain(), n.v_domain()),
        _ => Err(ModelError::Unsupported(
            "untrim requires a finite spline support",
        )),
    }
}

/// Extend the supporting spline by polynomial continuation and replace its
/// boundary, or bound a plane at the supplied parameters. For splines the
/// requested rectangle must contain the entire existing support domain.
pub fn extend_sheet(sheet: &Body, u: Interval, v: Interval) -> Result<Body, ModelError> {
    let s = support(sheet)?;
    match s {
        Surface::Plane(_) => surface_sheet(s, u, v),
        Surface::Nurbs(n) => surface_sheet(&n.extended(u, v)?.into(), u, v),
        _ => Err(ModelError::Unsupported("surface extension")),
    }
}

/// Exact ruled patch between compatible nonperiodic NURBS rails. Rails must
/// have the same degree, knots and control-point count; their directions pair.
pub fn ruled_sheet(first: &NurbsCurve, second: &NurbsCurve) -> Result<Body, ModelError> {
    let s = NurbsSurface::skin(&[first.clone(), second.clone()], None, 1)?;
    let (u, v) = (s.u_domain(), s.v_domain());
    surface_sheet(&s.into(), u, v)
}

/// Exact signed normal offset of a single planar sheet, preserving its trims.
/// General curved offsets require fitting and are explicitly unsupported.
pub fn offset_sheet(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if !distance.is_finite() {
        return Err(bad("offset must be finite"));
    }
    let Surface::Plane(plane) = support(sheet)? else {
        return Err(ModelError::Unsupported("curved sheet offset"));
    };
    finish(copy_under(
        sheet,
        &Transform::translation(plane.normal * distance),
    ))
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
        if !matches!(sheet.edge_curve(edge), Some((Curve::Line(_), _))) {
            return Err(ModelError::Unsupported("nonlinear polygon boundary"));
        }
        points.push(sheet.position(sheet.fin_start_vertex(fin).ok_or(bad("missing corner"))?));
    }
    if points.len() < 3 {
        return Err(bad("polygon needs three corners"));
    }
    Ok((*plane, points))
}

/// Thicken a single planar polygon in its positive or negative normal direction.
/// The returned solid has a cap at the original sheet and one at `distance`.
pub fn thicken_sheet(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if !distance.is_finite() || distance == 0. {
        return Err(bad("thickness must be finite and nonzero"));
    }
    let (plane, points) = polygon(sheet)?;
    extrude(
        &Profile::polygon(plane.normal, &points)?,
        plane.normal * distance,
    )
}

/// Sew consistently oriented single-face planar polygon sheets. Coincident
/// straight edges are shared within the body's linear resolution. A closed
/// manifold becomes a solid; an open manifold remains a sheet. Disconnected,
/// nonmanifold, inward-oriented closed and mismatched inputs are refused.
/// Curved boundaries and automatic orientation repair are not yet supported.
pub fn sew_sheets(sheets: &[&Body]) -> Result<Body, ModelError> {
    sew_impl(sheets, false)
}

fn sew_impl(sheets: &[&Body], solid: bool) -> Result<Body, ModelError> {
    if sheets.is_empty() {
        return Err(bad("no sheets to sew"));
    }
    let polygons = sheets
        .iter()
        .map(|s| polygon(s))
        .collect::<Result<Vec<_>, _>>()?;
    let mut body = Body::new(BodyKind::Sheet);
    let front = body.add_shell(body.exterior());
    let back = if solid {
        body.set_kind(BodyKind::Solid);
        let region = body.add_region(true);
        body.add_shell(region)
    } else {
        front
    };
    let mut vertices = Vec::new();
    let mut edges = Vec::new();
    for (plane, points) in polygons {
        let surface = body.add_surface(plane, Sense::Positive);
        let face = body.add_face(Some(surface), Sense::Positive, front, back);
        let mut corners = Vec::new();
        for p in points {
            let vertex = vertices
                .iter()
                .copied()
                .find(|&id| body.position(id).distance(p) <= body.res_linear());
            let vertex = vertex.unwrap_or_else(|| {
                let point = body.add_point(p);
                let id = body.add_vertex(point);
                vertices.push(id);
                id
            });
            corners.push(vertex);
        }
        let mut uses = Vec::new();
        for i in 0..corners.len() {
            let a = corners[i];
            let b = corners[(i + 1) % corners.len()];
            if a == b {
                return Err(bad("sewing collapsed an edge"));
            }
            let existing = edges.iter().copied().find(|&id| {
                let ends = body.edge(id).ends.unwrap();
                ends == [a, b] || ends == [b, a]
            });
            let (edge, sense) = if let Some(edge) = existing {
                let sense = if body.edge(edge).ends == Some([a, b]) {
                    Sense::Positive
                } else {
                    Sense::Negative
                };
                (edge, sense)
            } else {
                let start = body.position(a);
                let direction = (body.position(b) - start)
                    .normalized()
                    .ok_or(bad("collapsed edge"))?;
                let curve = body.add_curve(Line::new(start, direction)?, Sense::Positive);
                let edge = body.add_edge(Some([a, b]), Some(curve));
                edges.push(edge);
                (edge, Sense::Positive)
            };
            uses.push((edge, sense));
        }
        body.add_loop(face, &uses)
            .map_err(|_| bad("sewn loop does not close"))?;
    }
    // A shell must be edge-connected; coincident vertices alone do not sew
    // two components into a manifold surface.
    let mut reached = std::collections::HashSet::new();
    let mut pending = vec![body.faces().next().unwrap()];
    while let Some(face) = pending.pop() {
        if !reached.insert(face) {
            continue;
        }
        for &lp in &body.face(face).loops {
            for &fin in body.loop_(lp).fins() {
                for &adjacent in &body.edge(body.fin(fin).edge).fins {
                    pending.push(body.fin_face(adjacent));
                }
            }
        }
    }
    if reached.len() != body.faces().count() {
        return Err(bad("sewn sheets are disconnected"));
    }
    if !solid {
        if body.edges().all(|e| body.edge(e).fins.len() == 2) {
            return sew_impl(sheets, true);
        }
        return finish(body);
    }
    let body = finish(body)?;
    if crate::mass_properties(&body)
        .map_err(|_| bad("sewn volume could not be measured"))?
        .volume
        <= 0.
    {
        return Err(bad("closed sheets must be oriented outward"));
    }
    Ok(body)
}

/// Copy selected faces into a sheet, preserving shared edges, support geometry,
/// trims and geometric tolerances. Node identities and attributes are not
/// copied. The input is unchanged; duplicate or absent face IDs and selections
/// without an open boundary are rejected.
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
    if !body.edges().any(|e| body.edge(e).fins.len() == 1) {
        return Err(ModelError::Unsupported(
            "face selection has no open boundary",
        ));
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
