//! Reconstruct the rolling-ball centre network when spherical supports split
//! a higher-valence convex corner. All supports remain exact spheres.
use super::{corner, inspect, polyhedral, support, BlendError, Failure};
use crate::primitives::Solid;
use openkernel_geom::{Sphere, Surface};
use openkernel_math::Vec3;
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
    let mut spheres = Vec::new();
    for f in body.faces() {
        let Surface::Sphere(s) = support(body, f).ok()? else {
            return None;
        };
        if !body.face_orientation(f)?.is_positive() {
            return None;
        }
        spheres.push((f, *s));
    }
    // Positive-curvature supports joined by convex edges form a convex closed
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
    Some(build(body, &spheres, radius, first))
}

fn build(
    source: &Body,
    spheres: &[(FaceId, Sphere)],
    radius: f64,
    first: EdgeId,
) -> std::result::Result<Body, BlendError> {
    // Full supporting balls can extend beyond the source body's size box.
    // Give only this temporary construction enough coordinate space, while
    // retaining the caller's linear resolution throughout.
    let work_size = spheres.iter().fold(source.res_size(), |size, (_, s)| {
        size.max(2. * (s.centre.norm() + s.radius))
    });
    let mut core = None;
    for (_, s) in spheres {
        if s.radius <= radius {
            return Err(BlendError::TooLarge(first));
        }
        let r = s.radius - radius;
        let mut ball = Solid::new();
        ball.body
            .set_resolution(work_size, source.res_linear())
            .map_err(|_| BlendError::TooLarge(first))?;
        ball.outward_face(Sphere { radius: r, ..*s });
        let diagonal = Vec3::new(r, r, r);
        let ball = ball
            .finish(&[s.centre - diagonal, s.centre + diagonal])
            .map_err(|_| BlendError::TooLarge(first))?;
        core = Some(match core {
            None => ball,
            Some(previous) => crate::intersect(&previous, &ball)?,
        });
    }
    let mut core = core.ok_or(BlendError::TooLarge(first))?;
    core.set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| BlendError::TooLarge(first))?;
    if core.kind() != BodyKind::Solid
        || core.faces().count() != spheres.len()
        || core.edges().any(|e| core.edge_ends(e).is_none())
        || !openkernel_topo::check(&core).is_empty()
    {
        return Err(BlendError::TooLarge(first));
    }
    let mut face_images = BTreeMap::new();
    let mut source_faces = BTreeMap::new();
    for f in core.faces().collect::<Vec<_>>() {
        let Surface::Sphere(offset) = support(&core, f).map_err(|_| BlendError::TooLarge(first))?
        else {
            return Err(BlendError::TooLarge(first));
        };
        let &(old, original) = spheres
            .iter()
            .find(|(_, s)| {
                s.centre == offset.centre
                    && (s.radius - radius - offset.radius).abs() < source.res_linear() * 0.01
            })
            .ok_or(BlendError::TooLarge(first))?;
        if face_images.insert(old, f).is_some() {
            return Err(BlendError::TooLarge(first));
        }
        source_faces.insert(f, vec![old]);
        let restored = Sphere {
            radius: original.radius,
            ..*offset
        };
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
