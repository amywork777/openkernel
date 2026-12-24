//! Rounding a convex polyhedron via its inward parallel core.
//! A non-simple vertex can split into several core vertices and new edges.
//! Sweep balls over that core skeleton while retaining the original supports.
use super::super::{Bend, Sewing};
use super::{annotate, round, solve, support, BlendError, Failure, Radii};
use crate::primitives::Solid;
use openkernel_geom::{Cylinder, Line, Plane, Sphere, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{check, Body, BodyKind, EdgeId, EntityRef, FaceId, Sense};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn try_round(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Option<Result<Body, BlendError>> {
    if !body.vertices().any(|v| body.edges_at(v).len() > 3) {
        return None;
    }
    convex(body, chosen, radius)
}

/// Every edge of a convex solid with flat faces rounded, whatever meets at
/// its corners: every ball of the radius that fits inside the solid, which
/// is its inward parallel core grown again. A face the core does not reach
/// is rounded away altogether.
pub(super) fn convex(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Option<Result<Body, BlendError>> {
    if body.kind() != BodyKind::Solid
        || body.edges().count() != chosen.len()
        || body.regions().count() != 2
        || body.shells().count() != 2
    {
        return None;
    }
    let first = *chosen.first()?;
    let mut planes = Vec::<(Plane, Vec<FaceId>)>::new();
    let tol = 0.01 * body.res_linear();
    for f in body.faces() {
        let Surface::Plane(p) = support(body, f).ok()? else {
            return None;
        };
        let n = p.normal * body.face_orientation(f)?.sign();
        if body
            .vertices()
            .any(|v| n.dot(body.position(v) - p.point) > tol)
        {
            return None;
        }
        if let Some((_, fs)) = planes.iter_mut().find(|(q, _)| {
            q.normal.distance(n) < 1e-12 && q.normal.dot(p.point - q.point).abs() < tol
        }) {
            fs.push(f);
        } else {
            planes.push((Plane::new(p.point, n, p.x_axis).ok()?, vec![f]));
        }
    }
    if body.edges().any(|e| body.edge(e).tolerance.is_some())
        || body.vertices().any(|v| body.vertex(v).tolerance.is_some())
    {
        return None;
    }
    Some(build(body, &planes, radius).map_err(|e| match e {
        Failure::Overflow => BlendError::TooLarge(first),
        Failure::Unsupported(s) => BlendError::Unsupported(first, s),
    }))
}
fn build(source: &Body, planes: &[(Plane, Vec<FaceId>)], radius: f64) -> super::Result<Body> {
    let tol = 0.01 * source.res_linear();
    let moved: Vec<_> = planes
        .iter()
        .map(|(p, _)| Plane {
            point: p.point - p.normal * radius,
            ..*p
        })
        .collect();
    let mut points = Vec::<Vec3>::new();
    for a in 0..moved.len() {
        for b in a + 1..moved.len() {
            for c in b + 1..moved.len() {
                // Solve relative to a nearby origin to avoid large world offsets.
                let origin = moved[a].point;
                let ps = [moved[a], moved[b], moved[c]];
                let Some(delta) = solve(
                    ps.map(|p| p.normal),
                    ps.map(|p| p.normal.dot(p.point - origin)),
                ) else {
                    continue;
                };
                let p = origin + delta;
                if p.is_finite()
                    && moved.iter().all(|s| s.normal.dot(p - s.point) <= tol)
                    && points.iter().all(|q| q.distance(p) > tol)
                {
                    points.push(p);
                }
            }
        }
    }
    if let Some(flat) = flat_core(source, planes, &moved, &points, radius) {
        return flat;
    }
    if points.len() < 4 {
        return Err(Failure::Overflow);
    }
    let mut solid = Solid::new();
    solid
        .body
        .set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| Failure::Overflow)?;
    let vertices: Vec<_> = points
        .iter()
        .map(|&p| {
            let id = solid.body.add_point(p);
            solid.body.add_vertex(id)
        })
        .collect();
    let mut links = BTreeMap::new();
    let mut face_images = BTreeMap::new();
    let mut source_faces = BTreeMap::new();
    let mut originals = BTreeMap::new();
    for (i, p) in moved.iter().enumerate() {
        let mut ids: Vec<_> = (0..points.len())
            .filter(|&j| p.normal.dot(points[j] - p.point).abs() <= tol)
            .collect();
        // A face the core meets in a corner or along an edge at most is
        // rounded away: the balls there touch it at a point or along a
        // line and leave none of it.
        if ids.len() < 3 {
            continue;
        }
        let centre = ids.iter().fold(Vec3::ZERO, |sum, &j| sum + points[j]) / ids.len() as f64;
        let x = p.x_axis;
        let y = p.normal.cross(x);
        ids.sort_by(|&a, &b| {
            let a = points[a] - centre;
            let b = points[b] - centre;
            a.dot(y)
                .atan2(a.dot(x))
                .total_cmp(&b.dot(y).atan2(b.dot(x)))
        });
        let face = solid.outward_face(*p);
        originals.insert(face, planes[i].0);
        source_faces.insert(face, planes[i].1.clone());
        for &old in &planes[i].1 {
            face_images.insert(old, face);
        }
        let mut ring = Vec::new();
        for j in 0..ids.len() {
            let a = ids[j];
            let b = ids[(j + 1) % ids.len()];
            let key = (a.min(b), a.max(b));
            let e = if let Some(&e) = links.get(&key) {
                e
            } else {
                let c = solid.body.add_curve(
                    Line::through(points[key.0], points[key.1]).ok_or(Failure::Overflow)?,
                    Sense::Positive,
                );
                let e = solid
                    .body
                    .add_edge(Some([vertices[key.0], vertices[key.1]]), Some(c));
                links.insert(key, e);
                e
            };
            ring.push((
                e,
                if a < b {
                    Sense::Positive
                } else {
                    Sense::Negative
                },
            ));
        }
        solid.add_loop(face, &ring).map_err(|_| Failure::Overflow)?;
    }
    let mut core = solid.finish(&points).map_err(|_| Failure::Overflow)?;
    if !check(&core).is_empty() {
        return Err(Failure::Overflow);
    }
    // Restore supports only after checking the inward core. This internal
    // carrier is not returned: round() constructs and checks its boundary.
    for (f, p) in originals {
        let old = core.face(f).surface.unwrap();
        let s = core.add_surface(p, Sense::Positive);
        core.set_face_surface(f, Some(s), Sense::Positive);
        core.discard_if_unused(old);
    }
    round_core(source, core, &face_images, &source_faces, radius)
}

// Both planar and curved parallel cores can split an original vertex. Carry
// the original ownership/split policies through that intermediate skeleton.
pub(super) fn round_core(
    source: &Body,
    mut core: Body,
    face_images: &BTreeMap<FaceId, FaceId>,
    source_faces: &BTreeMap<FaceId, Vec<FaceId>>,
    radius: f64,
) -> super::Result<Body> {
    let mut images = BTreeMap::<EntityRef, Vec<EntityRef>>::new();
    for (&old, &new) in face_images {
        images.insert(old.into(), vec![new.into()]);
        images.insert(
            source.face(old).surface.unwrap().into(),
            vec![core.face(new).surface.unwrap().into()],
        );
        if source.face(old).loops.len() == 1 && core.face(new).loops.len() == 1 {
            images.insert(
                source.face(old).loops[0].into(),
                vec![core.face(new).loops[0].into()],
            );
        }
    }
    for old in source.regions() {
        let new = core
            .regions()
            .find(|&r| core.region(r).solid == source.region(old).solid)
            .ok_or(Failure::Overflow)?;
        images.insert(old.into(), vec![new.into()]);
    }
    for old in source.shells() {
        let solid = source.region(source.shell(old).region).solid;
        let new = core
            .shells()
            .find(|&s| core.region(core.shell(s).region).solid == solid)
            .ok_or(Failure::Overflow)?;
        images.insert(old.into(), vec![new.into()]);
    }
    for v in core.vertices() {
        let adjacent: BTreeSet<_> = core
            .edges_at(v)
            .iter()
            .flat_map(|&e| core.faces_of_edge(e))
            .collect();
        let old = source
            .vertices()
            .filter(|&old| {
                let fs: BTreeSet<_> = source
                    .edges_at(old)
                    .iter()
                    .flat_map(|&e| source.faces_of_edge(e))
                    .collect();
                adjacent
                    .iter()
                    .all(|f| source_faces[f].iter().any(|old| fs.contains(old)))
            })
            .min_by(|&a, &b| {
                source
                    .position(a)
                    .distance(core.position(v))
                    .total_cmp(&source.position(b).distance(core.position(v)))
            });
        // Where a face was rounded away the faces round it meet in a
        // corner the solid did not have, which is no vertex's image.
        let Some(old) = old else { continue };
        images.entry(old.into()).or_default().push(v.into());
        images
            .entry(source.vertex(old).point.into())
            .or_default()
            .push(core.vertex(v).point.into());
    }
    for old in source.edges() {
        let beside = source.faces_of_edge(old);
        let fs: BTreeSet<_> = (beside.iter())
            .filter_map(|f| face_images.get(f).copied())
            .collect();
        // An edge of a face that was rounded away has no image.
        if fs.len() != beside.len() {
            continue;
        }
        for e in core.edges() {
            if core.faces_of_edge(e).into_iter().collect::<BTreeSet<_>>() != fs {
                continue;
            }
            images.entry(old.into()).or_default().push(e.into());
            if let Some(c) = source.edge(old).curve {
                images
                    .entry(c.into())
                    .or_default()
                    .push(core.edge(e).curve.unwrap().into());
            }
            for &fin in &source.edge(old).fins {
                let f = face_images[&source.fin_face(fin)];
                if let Some(&new) = core.edge(e).fins.iter().find(|&&h| core.fin_face(h) == f) {
                    images.entry(fin.into()).or_default().push(new.into());
                }
            }
        }
    }
    annotate(source, &mut core, &images);
    let selected = core.edges().collect();
    let radii = Radii::constant(&core, &selected, radius);
    round(&core, &radii)
}

/// The solid rounded to half its thickness between two parallel faces: its
/// inward parallel core is flat, a polygon midway between them, and no
/// other face is left. Grown again that is the two faces, each the size of
/// the polygon, half a cylinder along each of its sides and part of a ball
/// at each of its corners. Nothing unless the core is such a polygon.
fn flat_core(
    source: &Body,
    planes: &[(Plane, Vec<FaceId>)],
    moved: &[Plane],
    points: &[Vec3],
    radius: f64,
) -> Option<super::Result<Body>> {
    let tol = 0.01 * source.res_linear();
    if points.len() < 3 {
        return None;
    }
    // The planes that hold the whole core: the two faces it lies between.
    let holds = |p: &Plane| (points.iter()).all(|&q| p.normal.dot(q - p.point).abs() <= tol);
    let on: Vec<usize> = (0..moved.len()).filter(|&i| holds(&moved[i])).collect();
    let &[top, bottom] = &on[..] else {
        return None;
    };
    let up = moved[top].normal;
    if up.dot(moved[bottom].normal) > -1.0 + 1e-12 {
        return None;
    }
    Some(grow_flat(source, planes, [top, bottom], points, radius))
}

fn grow_flat(
    source: &Body,
    planes: &[(Plane, Vec<FaceId>)],
    [top, bottom]: [usize; 2],
    points: &[Vec3],
    radius: f64,
) -> super::Result<Body> {
    let up = planes[top].0.normal;
    // The corners of the polygon, anticlockwise seen from above.
    let count = points.len();
    let centre = points.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / count as f64;
    let x = up.any_perpendicular().ok_or(Failure::Overflow)?;
    let y = up.cross(x);
    let mut corners = points.to_vec();
    corners.sort_by(|&a, &b| {
        let (a, b) = (a - centre, b - centre);
        (a.dot(y).atan2(a.dot(x))).total_cmp(&b.dot(y).atan2(b.dot(x)))
    });
    // Along each side, and out of the polygon across it.
    let mut along = Vec::with_capacity(count);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let side = (corners[(i + 1) % count] - corners[i])
            .normalized()
            .ok_or(Failure::Overflow)?;
        along.push(side);
        out.push(side.cross(up));
    }
    // Points 0..count over the corners, and count.. under them.
    let mut ends: Vec<Vec3> = corners.iter().map(|&p| p + up * radius).collect();
    ends.extend(corners.iter().map(|&p| p - up * radius));
    let mut extremes = ends.clone();
    let mut sewing = Sewing::new(ends);
    (sewing.solid.body)
        .set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| Failure::Overflow)?;
    let flat = |sewing: &mut Sewing, which: usize, way: Vec3, shift: usize| {
        let ring: Vec<(usize, Option<Bend>)> = (0..count).map(|i| (shift + i, None)).collect();
        sewing.face_round(planes[which].0.into(), way, &ring, None)
    };
    let above = flat(&mut sewing, top, up, 0).map_err(|_| Failure::Overflow)?;
    let below = flat(&mut sewing, bottom, -up, count).map_err(|_| Failure::Overflow)?;
    // The half circle down from over corner `i` to under it, in the plane
    // square to side `side` there: the first is where the side before the
    // corner arrives, the second where the side after it leaves.
    let down = |i: usize, side: usize, leaves: bool| Bend {
        centre: corners[i],
        about: Some(along[side]),
        mark: 2 * i + 1 + usize::from(leaves),
    };
    let back = |bend: Bend| Bend {
        about: bend.about.map(|about| -about),
        ..bend
    };
    for i in 0..count {
        let j = (i + 1) % count;
        // Half a cylinder along side i, its seam on the far side.
        let middle = (corners[i] + corners[j]) / 2.0 + out[i] * radius;
        let cylinder =
            Cylinder::new(corners[i], along[i], radius, -out[i]).map_err(|_| Failure::Overflow)?;
        sewing
            .face_round(
                cylinder.into(),
                out[i],
                &[
                    (i, None),
                    (j, Some(down(j, i, false))),
                    (count + j, None),
                    (count + i, Some(back(down(i, i, true)))),
                ],
                Some(middle),
            )
            .map_err(|_| Failure::Overflow)?;
        extremes.push(corners[i] + out[i] * radius);
        extremes.push(corners[j] + out[i] * radius);
        // The part of a ball at corner i, between the side that arrives
        // and the side that leaves, its poles and seam kept away from it.
        let before = (i + count - 1) % count;
        let middle = (out[before] + out[i])
            .normalized()
            .ok_or(Failure::Overflow)?;
        let pole = up.cross(middle).normalized().ok_or(Failure::Overflow)?;
        let ball = Sphere::new(corners[i], radius, pole, -middle).map_err(|_| Failure::Overflow)?;
        sewing
            .face_round(
                ball.into(),
                middle,
                &[
                    (i, Some(down(i, before, false))),
                    (count + i, Some(back(down(i, i, true)))),
                ],
                Some(corners[i] + middle * radius),
            )
            .map_err(|_| Failure::Overflow)?;
        extremes.push(corners[i] + middle * radius);
    }
    let mut whole = sewing
        .solid
        .finish(&extremes)
        .map_err(|_| Failure::Overflow)?;
    if !check(&whole).is_empty() {
        return Err(Failure::Overflow);
    }
    let mut images = BTreeMap::<EntityRef, Vec<EntityRef>>::new();
    for (which, new) in [(top, above), (bottom, below)] {
        for &old in &planes[which].1 {
            images.insert(old.into(), vec![new.into()]);
        }
    }
    annotate(source, &mut whole, &images);
    Ok(whole)
}
