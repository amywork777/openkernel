//! Reconstruct the rolling-ball centre network when convex quadric supports
//! split a higher-valence corner. Original supports remain exact.
use super::{corner, inspect, polyhedral, support, BlendError, Failure};
use crate::primitives::Solid;
use openkernel_geom::{Circle, Plane, Surface};
use openkernel_topo::{Body, BodyKind, EdgeId, FaceId, Sense};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn try_round(
    body: &Body,
    chosen: &BTreeSet<EdgeId>,
    radius: f64,
) -> Option<std::result::Result<Body, BlendError>> {
    if body.kind() != BodyKind::Solid
        || chosen.len() != body.edges().count()
        || body.regions().count() != 2
        || body.shells().count() != 2
        || !body.vertices().any(|v| body.edges_at(v).len() > 3)
    {
        return None;
    }
    let first = *chosen.first()?;
    let mut supports = Vec::new();
    for f in body.faces() {
        let s = support(body, f).ok()?;
        if !matches!(s, Surface::Sphere(_) | Surface::Cylinder(_)) {
            return None;
        }
        if !body.face_orientation(f)?.is_positive() {
            return None;
        }
        supports.push((f, s.clone()));
    }
    // Nonnegative-curvature supports joined by convex edges form a convex closed
    // boundary. Reentrant fans and tolerant or open boundaries keep their
    // existing dispatch; reconstructing their intersection would change them.
    for e in body.edges() {
        if body.edge(e).tolerance.is_some() || inspect(body, e).ok()?.side >= 0. {
            return None;
        }
    }
    if body.vertices().any(|v| body.vertex(v).tolerance.is_some()) {
        return None;
    }
    let needs_split = body
        .vertices()
        .filter(|&v| body.edges_at(v).len() > 3)
        .any(|v| {
            let faces = body
                .edges_at(v)
                .iter()
                .flat_map(|&e| body.faces_of_edge(e))
                .collect();
            corner(body, v, &faces, -1., radius).is_err()
        });
    if !needs_split {
        return None;
    }
    Some(build(body, &supports, radius, first))
}

fn build(
    source: &Body,
    supports: &[(FaceId, Surface)],
    radius: f64,
    first: EdgeId,
) -> std::result::Result<Body, BlendError> {
    // Full supporting balls can extend beyond the source body's size box.
    // Give only this temporary construction enough coordinate space, while
    // retaining the caller's linear resolution throughout.
    let work_size = supports.iter().fold(source.res_size(), |size, (_, s)| {
        let extent = match s {
            Surface::Sphere(s) => s.centre.norm() + s.radius,
            Surface::Cylinder(c) => c.point.norm() + c.radius + 2. * source.res_size(),
            _ => unreachable!(),
        };
        size.max(2. * extent)
    });
    let mut offsets = Vec::new();
    let mut core = None;
    for (face, s) in supports {
        let mut offset = s.clone();
        let r = match &mut offset {
            Surface::Sphere(s) => &mut s.radius,
            Surface::Cylinder(c) => &mut c.radius,
            _ => unreachable!(),
        };
        if *r <= radius {
            return Err(BlendError::TooLarge(first));
        }
        *r -= radius;
        let mut solid = Solid::new();
        solid
            .body
            .set_resolution(work_size, source.res_linear())
            .map_err(|_| BlendError::TooLarge(first))?;
        let wall = solid.outward_face(offset.clone());
        if let Surface::Cylinder(c) = &offset {
            // Artificial axial caps lie outside the source size box. If an
            // intersection retains either cap, support matching below rejects
            // that core instead of rounding a truncated replacement body.
            let centre = c.point - c.axis * c.point.dot(c.axis);
            for (end, sign) in [(-1., Sense::Negative), (1., Sense::Positive)] {
                let p = centre + c.axis * (end * 2. * source.res_size());
                let curve = solid.body.add_curve(
                    Circle::new(p, c.axis, c.x_axis, c.radius)
                        .map_err(|_| BlendError::TooLarge(first))?,
                    Sense::Positive,
                );
                let edge = solid.body.add_edge(None, Some(curve));
                let cap = solid.outward_face(
                    Plane::new(p, c.axis * end, c.x_axis)
                        .map_err(|_| BlendError::TooLarge(first))?,
                );
                solid.add_loop(cap, &[(edge, sign)])?;
                solid.add_loop(wall, &[(edge, sign.flipped())])?;
            }
        }
        let tool = solid.finish(&[])?;
        offsets.push((*face, offset));
        core = Some(match core {
            None => tool,
            Some(previous) => crate::intersect(&previous, &tool)?,
        });
    }
    let mut core = core.ok_or(BlendError::TooLarge(first))?;
    core.set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| BlendError::TooLarge(first))?;
    if core.kind() != BodyKind::Solid
        || core.faces().count() != supports.len()
        || core.edges().any(|e| core.edge_ends(e).is_none())
        || !openkernel_topo::check(&core).is_empty()
    {
        return Err(BlendError::TooLarge(first));
    }
    let mut face_images = BTreeMap::new();
    let mut source_faces = BTreeMap::new();
    for f in core.faces().collect::<Vec<_>>() {
        let offset = support(&core, f).map_err(|_| BlendError::TooLarge(first))?;
        // Boolean reconstruction may choose another angular frame or axial
        // origin for the same support. Match the geometry, then keep that
        // frame when restoring the radius so the core's trims stay aligned.
        let precision = source.res_linear() * 0.01;
        let mut matches = offsets.iter().filter(|(_, s)| match (s, offset) {
            (Surface::Sphere(a), Surface::Sphere(b)) => {
                a.centre == b.centre && (a.radius - b.radius).abs() < precision
            }
            (Surface::Cylinder(a), Surface::Cylinder(b)) => {
                a.axis.cross(b.axis).norm() < 1e-12
                    && (a.point - b.point).cross(a.axis).norm() < precision
                    && (a.radius - b.radius).abs() < precision
            }
            _ => false,
        });
        let &(old, _) = matches.next().ok_or(BlendError::TooLarge(first))?;
        if matches.next().is_some() || face_images.insert(old, f).is_some() {
            return Err(BlendError::TooLarge(first));
        }
        source_faces.insert(f, vec![old]);
        let original = support(source, old).map_err(|_| BlendError::TooLarge(first))?;
        let mut restored = offset.clone();
        match (&mut restored, original) {
            (Surface::Sphere(a), Surface::Sphere(b)) => a.radius = b.radius,
            (Surface::Cylinder(a), Surface::Cylinder(b)) => a.radius = b.radius,
            _ => return Err(BlendError::TooLarge(first)),
        }
        let previous = core.face(f).surface.unwrap();
        let surface = core.add_surface(restored, Sense::Positive);
        core.set_face_surface(f, Some(surface), Sense::Positive);
        core.discard_if_unused(previous);
    }
    // The carrier's curves describe the offset skeleton; round_core replaces
    // them with support contacts, rolling strips and shared spherical caps.
    polyhedral::round_core(source, core, &face_images, &source_faces, radius).map_err(|e| match e {
        Failure::Overflow => BlendError::TooLarge(first),
        Failure::Unsupported(s) => BlendError::Unsupported(first, s),
    })
}
