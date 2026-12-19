use super::{
    integer, invalid, list, part21, scalar, units, Document, Error, Record, Result, Value,
};
use openkernel_math::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Geometry from an AP242 tessellation. Points are in metres and triangle
/// indices are zero-based. The triangles retain the source winding.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TessellatedMesh {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

/// Read triangle geometry from AP242 tessellated shape representations.
/// Structured solids and shells, direct triangle sets, strips and fans are
/// supported. Assembly placement and tessellated PMI are outside this API.
pub fn read_tessellated(text: &str) -> Result<Vec<TessellatedMesh>> {
    let document = part21::parse(text)?;
    let (scale, _, _) = units(&document)?;
    let mut meshes = Vec::new();
    let mut seen = BTreeSet::new();
    for (&id, parts) in &document.data {
        // A complex presentation entity can inherit the tessellated shape
        // representation type. It does not own product geometry here.
        let [representation] = parts.as_slice() else {
            continue;
        };
        if representation.name != "TESSELLATED_SHAPE_REPRESENTATION" {
            continue;
        }
        for item in representation.links(id, 1)? {
            if !seen.insert(item) {
                continue;
            }
            let record = record(&document, item)?;
            let mut mesh = TessellatedMesh::default();
            let mut coordinates = BTreeMap::new();
            if matches!(
                record.name.as_str(),
                "TESSELLATED_SOLID" | "TESSELLATED_SHELL"
            ) {
                let faces = record.links(item, 1)?;
                let mut seen_faces = BTreeSet::new();
                for face in faces {
                    if !seen_faces.insert(face) {
                        return Err(invalid(item));
                    }
                    let data = self::record(&document, face)?;
                    match data.name.as_str() {
                        "TESSELLATED_EDGE"
                        | "TESSELLATED_VERTEX"
                        | "TESSELLATED_CONNECTING_EDGE" => {}
                        "TRIANGULATED_FACE" | "COMPLEX_TRIANGULATED_FACE" => {
                            append(&document, face, data, scale, &mut mesh, &mut coordinates)?;
                        }
                        _ => return Err(Error::Unsupported(data.name.clone())),
                    }
                }
            } else {
                append(&document, item, record, scale, &mut mesh, &mut coordinates)?;
            }
            if mesh.triangles.is_empty() {
                return Err(Error::Invalid(item, "empty tessellation"));
            }
            meshes.push(mesh);
        }
    }
    if meshes.is_empty() {
        return Err(Error::Unsupported(
            "no tessellated shape representation".into(),
        ));
    }
    Ok(meshes)
}

fn record(document: &Document, id: u32) -> Result<&Record> {
    match document.data.get(&id).map(Vec::as_slice) {
        Some([record]) => Ok(record),
        Some(_) => Err(Error::Unsupported(format!(
            "complex tessellated item #{id}"
        ))),
        None => Err(invalid(id)),
    }
}

fn append(
    document: &Document,
    id: u32,
    data: &Record,
    scale: f64,
    mesh: &mut TessellatedMesh,
    coordinates: &mut BTreeMap<u32, (u32, usize)>,
) -> Result<()> {
    let (index_field, complex) = match data.name.as_str() {
        "TRIANGULATED_SURFACE_SET" => (4, false),
        "COMPLEX_TRIANGULATED_SURFACE_SET" => (4, true),
        "TRIANGULATED_FACE" => (5, false),
        "COMPLEX_TRIANGULATED_FACE" => (5, true),
        _ => return Err(Error::Unsupported(data.name.clone())),
    };
    let coord_id = data.link(id, 1)?;
    let coord = record(document, coord_id)?;
    if coord.name != "COORDINATES_LIST" {
        return Err(invalid(coord_id));
    }
    let (offset, count) = match coordinates.get(&coord_id) {
        Some(&range) => range,
        None => {
            let offset = u32::try_from(mesh.points.len()).map_err(|_| invalid(coord_id))?;
            let points = list(coord_id, coord.value(coord_id, 2)?)?;
            let count = integer(coord_id, coord.value(coord_id, 1)?)?;
            if count != points.len() || u32::try_from(mesh.points.len() + count).is_err() {
                return Err(invalid(coord_id));
            }
            for value in points {
                let [x, y, z] = list(coord_id, value)? else {
                    return Err(invalid(coord_id));
                };
                let point = Vec3::new(
                    scalar(coord_id, x)?,
                    scalar(coord_id, y)?,
                    scalar(coord_id, z)?,
                ) * scale;
                if !point.is_finite() {
                    return Err(invalid(coord_id));
                }
                mesh.points.push(point);
            }
            coordinates.insert(coord_id, (offset, count));
            (offset, count)
        }
    };
    let pnmax = integer(id, data.value(id, 2)?)?;
    let pnindex = list(id, data.value(id, index_field)?)?;
    if (pnindex.is_empty() && pnmax != count) || (!pnindex.is_empty() && pnindex.len() != pnmax) {
        return Err(invalid(id));
    }
    let index = |value: &Value| {
        let i = integer(id, value)? - 1;
        if i < count {
            Ok(offset + i as u32)
        } else {
            Err(invalid(id))
        }
    };
    let mapping = pnindex.iter().map(index).collect::<Result<Vec<_>>>()?;
    let start = mesh.triangles.len();
    let mut emit = |triangle: [u32; 3]| {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        // A strip may contain zero-area joins. Preserve all nonzero
        // triangles without a proximity weld or a geometric threshold.
        if (b - a).cross(c - a) != Vec3::ZERO {
            mesh.triangles.push(triangle);
        }
    };
    let indices = |row| {
        list(id, row)?
            .iter()
            .map(|value| {
                let i = integer(id, value)? - 1;
                if mapping.is_empty() {
                    (i < count)
                        .then(|| offset + i as u32)
                        .ok_or_else(|| invalid(id))
                } else {
                    mapping.get(i).copied().ok_or_else(|| invalid(id))
                }
            })
            .collect::<Result<Vec<_>>>()
    };
    for row in list(id, data.value(id, index_field + 1)?)? {
        let points = indices(row)?;
        if complex && points.len() >= 3 {
            for (i, window) in points.windows(3).enumerate() {
                let [a, b, c] = [window[0], window[1], window[2]];
                emit(if i % 2 == 0 { [a, c, b] } else { [a, b, c] });
            }
        } else if let [a, b, c] = points.as_slice() {
            emit([*a, *b, *c]);
        } else {
            return Err(invalid(id));
        }
    }
    if complex {
        for row in list(id, data.value(id, index_field + 2)?)? {
            let points = indices(row)?;
            if points.len() < 3 {
                return Err(invalid(id));
            }
            for pair in points[1..].windows(2) {
                emit([points[0], pair[1], pair[0]]);
            }
        }
    }
    if mesh.triangles.len() == start {
        return Err(Error::Invalid(id, "no nondegenerate triangles"));
    }
    Ok(())
}

impl TessellatedMesh {
    /// Construct a faceted solid from a single closed, consistently wound
    /// triangle shell. This preserves the triangles, not an unavailable
    /// underlying analytic surface. No proximity welding or hole filling is
    /// performed. As with the native body checker, global self-intersection
    /// certification is outside this conversion's contract.
    pub fn to_faceted_solid(&self) -> Result<openkernel_topo::Body> {
        use openkernel_geom::{Line, Plane};
        use openkernel_topo::{Body, BodyKind, Sense};
        let bad = || Error::Unsupported("expected one closed manifold triangle shell".into());
        if self.triangles.len() < 4 || self.points.iter().any(|p| !p.is_finite()) {
            return Err(bad());
        }
        let mut edges = BTreeMap::<(u32, u32), Vec<(usize, bool)>>::new();
        let mut used = BTreeSet::new();
        let mut distinct = BTreeSet::new();
        let mut volume = 0.;
        let first = *self.triangles.first().ok_or_else(bad)?;
        let origin = *self.points.get(first[0] as usize).ok_or_else(bad)?;
        for (face, &[a, b, c]) in self.triangles.iter().enumerate() {
            let p = [a, b, c].map(|i| self.points.get(i as usize).copied());
            let [Some(pa), Some(pb), Some(pc)] = p else {
                return Err(bad());
            };
            if (pb - pa).cross(pc - pa).norm() == 0. {
                return Err(bad());
            }
            let mut key = [a, b, c];
            key.sort_unstable();
            if !distinct.insert(key) {
                return Err(bad());
            }
            volume += (pa - origin).dot((pb - origin).cross(pc - origin));
            for (x, y) in [(a, b), (b, c), (c, a)] {
                used.insert(x);
                edges
                    .entry((x.min(y), x.max(y)))
                    .or_default()
                    .push((face, x < y));
            }
        }
        if !volume.is_finite()
            || volume == 0.
            || edges.values().any(|u| u.len() != 2 || u[0].1 == u[1].1)
        {
            return Err(bad());
        }
        // Edge-connectedness rejects disconnected or nested shells rather
        // than guessing their material/void relationship.
        let mut adjacent = vec![Vec::new(); self.triangles.len()];
        for uses in edges.values() {
            adjacent[uses[0].0].push(uses[1].0);
            adjacent[uses[1].0].push(uses[0].0);
        }
        let mut seen = BTreeSet::new();
        let mut pending = vec![0];
        while let Some(face) = pending.pop() {
            if seen.insert(face) {
                pending.extend(&adjacent[face]);
            }
        }
        if seen.len() != self.triangles.len() {
            return Err(bad());
        }
        // Every vertex link must be one cycle. Balanced edges alone also
        // admit pinched vertices, which do not bound a manifold solid.
        for &vertex in &used {
            let incident: BTreeSet<_> = self
                .triangles
                .iter()
                .enumerate()
                .filter(|(_, tri)| tri.contains(&vertex))
                .map(|(i, _)| i)
                .collect();
            let mut reached = BTreeSet::new();
            let mut pending = vec![*incident.first().ok_or_else(bad)?];
            while let Some(face) = pending.pop() {
                if reached.insert(face) {
                    for &(a, b) in edges.keys().filter(|(a, b)| *a == vertex || *b == vertex) {
                        let uses = &edges[&(a, b)];
                        if uses[0].0 == face {
                            pending.push(uses[1].0);
                        }
                        if uses[1].0 == face {
                            pending.push(uses[0].0);
                        }
                    }
                }
            }
            if reached != incident {
                return Err(bad());
            }
        }
        let mut body = Body::new(BodyKind::Solid);
        let size = self
            .points
            .iter()
            .map(|p| p.x.abs().max(p.y.abs()).max(p.z.abs()))
            .fold(body.res_size(), f64::max);
        body.set_resolution(size * 2., body.res_linear())
            .map_err(|_| bad())?;
        let front = body.add_shell(body.exterior());
        let region = body.add_region(true);
        let back = body.add_shell(region);
        let mut vertices = BTreeMap::new();
        for &i in &used {
            let point = body.add_point(self.points[i as usize]);
            vertices.insert(i, body.add_vertex(point));
        }
        let mut native_edges = BTreeMap::new();
        for &(a, b) in edges.keys() {
            let line =
                Line::through(self.points[a as usize], self.points[b as usize]).ok_or_else(bad)?;
            let curve = body.add_curve(line, Sense::Positive);
            let edge = body.add_edge(Some([vertices[&a], vertices[&b]]), Some(curve));
            native_edges.insert((a, b), edge);
        }
        for &source in &self.triangles {
            let [a, b, c] = if volume > 0. {
                source
            } else {
                [source[0], source[2], source[1]]
            };
            let [pa, pb, pc] = [a, b, c].map(|i| self.points[i as usize]);
            let normal = (pb - pa).cross(pc - pa).normalized().ok_or_else(bad)?;
            let x = (pb - pa).normalized().ok_or_else(bad)?;
            let plane = Plane::new(pa, normal, x).map_err(|_| bad())?;
            let surface = body.add_surface(plane, Sense::Positive);
            let face = body.add_face(Some(surface), Sense::Positive, front, back);
            let uses = [(a, b), (b, c), (c, a)].map(|(x, y)| {
                (
                    native_edges[&(x.min(y), x.max(y))],
                    if x < y {
                        Sense::Positive
                    } else {
                        Sense::Negative
                    },
                )
            });
            body.add_loop(face, &uses).map_err(|_| bad())?;
        }
        crate::check(&body)?;
        Ok(body)
    }
}
