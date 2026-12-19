//! The envelope of balls of varying radius.
mod arc;
pub(super) mod chain;
pub use chain::blend_variable_chain;
mod ellipse;
pub(super) use ellipse::length as arc_length;
mod spline;
use super::{analyse, surface_of, BlendError, Rolled, Sewing, Shape};
use crate::{subtract, unite, ModelError};
use openkernel_geom::{intersect_surfaces, Cone, Curve, Plane, Surface, SurfaceMeeting};
use openkernel_math::{Interval, Vec3};
use openkernel_topo::{Body, EdgeId, Sense, VertexId};

pub(super) struct End {
    pub(super) plane: Plane,
    pub(super) neighbours: [EdgeId; 2],
}

pub(super) fn stop(body: &Body, held: &Rolled, vertex: VertexId) -> Option<End> {
    stop_on(body, held.edge, held.faces, vertex)
}

fn stop_on(
    body: &Body,
    edge: EdgeId,
    faces: [openkernel_topo::FaceId; 2],
    vertex: VertexId,
) -> Option<End> {
    let support = boundary(body, edge, faces, vertex)?;
    let Surface::Plane(plane) = support.surface else {
        return None;
    };
    Some(End {
        plane: *plane,
        neighbours: support.neighbours,
    })
}

#[derive(Clone, Copy)]
struct Boundary<'a> {
    face: openkernel_topo::FaceId,
    surface: &'a Surface,
    orientation: Sense,
    neighbours: [EdgeId; 2],
}

fn boundary(
    body: &Body,
    edge: EdgeId,
    faces: [openkernel_topo::FaceId; 2],
    vertex: VertexId,
) -> Option<Boundary<'_>> {
    let adjacent = body.edges_at(vertex);
    if adjacent.len() != 3 {
        return None;
    }
    let side = |face| {
        adjacent
            .iter()
            .copied()
            .find(|&e| e != edge && body.faces_of_edge(e).contains(&face))
    };
    let neighbours = [side(faces[0])?, side(faces[1])?];
    let cap = body
        .faces_of_edge(neighbours[0])
        .into_iter()
        .find(|f| !faces.contains(f))?;
    let surface = surface_of(body, cap)?;
    if !body.faces_of_edge(neighbours[1]).contains(&cap) {
        return None;
    }
    Some(Boundary {
        face: cap,
        surface,
        orientation: body.face_orientation(cap)?,
        neighbours,
    })
}

// The ordered stopping faces between the two walls at a manifold end.
// Each intermediate edge will meet the fitted strip in its own new vertex.
fn boundary_fan<'a>(
    body: &'a Body,
    edge: EdgeId,
    faces: [openkernel_topo::FaceId; 2],
    vertex: VertexId,
) -> Option<Vec<Boundary<'a>>> {
    if let Some(single) = boundary(body, edge, faces, vertex) {
        return Some(vec![single]);
    }
    let adjacent = body.edges_at(vertex);
    let mut previous = *adjacent
        .iter()
        .find(|&&e| e != edge && body.faces_of_edge(e).contains(&faces[0]))?;
    let mut from = faces[0];
    let mut result = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    loop {
        let pair = body.faces_of_edge(previous);
        if pair.len() != 2 {
            return None;
        }
        let cap = *pair.iter().find(|&&f| f != from)?;
        if cap == faces[1] {
            break;
        }
        if cap == faces[0] || !seen.insert(cap) {
            return None;
        }
        let next: Vec<_> = adjacent
            .iter()
            .copied()
            .filter(|&e| e != previous && body.faces_of_edge(e).contains(&cap))
            .collect();
        let [next] = next.as_slice() else {
            return None;
        };
        result.push(Boundary {
            face: cap,
            surface: surface_of(body, cap)?,
            orientation: body.face_orientation(cap)?,
            neighbours: [previous, *next],
        });
        from = cap;
        previous = *next;
    }
    (!result.is_empty() && result.len() + 2 == adjacent.len()).then_some(result)
}

// Only validated rolling constructors issue these transient certificates.
pub(super) struct RollOutcome {
    pub(super) body: Body,
    pub(super) face_images:
        std::collections::BTreeMap<openkernel_topo::FaceId, openkernel_topo::FaceId>,
    pub(super) issued: std::collections::BTreeSet<openkernel_topo::FaceId>,
}
impl RollOutcome {
    pub(super) fn remap_generated(
        &self,
        previous: &std::collections::BTreeSet<openkernel_topo::FaceId>,
    ) -> std::collections::BTreeSet<openkernel_topo::FaceId> {
        previous
            .iter()
            .filter_map(|f| self.face_images.get(f).copied())
            .chain(self.issued.iter().copied())
            .collect()
    }
    fn uncertified(body: Body) -> Self {
        Self {
            body,
            face_images: Default::default(),
            issued: Default::default(),
        }
    }
    fn validated(
        body: Body,
        face_images: std::collections::BTreeMap<openkernel_topo::FaceId, openkernel_topo::FaceId>,
        face: openkernel_topo::FaceId,
    ) -> Self {
        Self {
            body,
            face_images,
            issued: [face].into_iter().collect(),
        }
    }
}

pub(super) fn fitted_edge(
    body: &Body,
    edge: EdgeId,
    radii: [f64; 2],
) -> Option<Result<Body, BlendError>> {
    fitted_edge_with_lineage(body, edge, radii).map(|result| result.map(|out| out.body))
}

pub(super) fn fitted_edge_with_lineage(
    body: &Body,
    edge: EdgeId,
    radii: [f64; 2],
) -> Option<Result<RollOutcome, BlendError>> {
    if radii[0] != radii[1] && free_form_ring(body, edge) {
        return Some(spline::roll_with_lineage(
            body,
            edge,
            body.edge_curve(edge)?.0,
            radii,
        ));
    }
    let [a, b] = body.edge_ends(edge)?;
    body.edge(edge).curve?;
    let (curve, _) = body.edge_curve(edge)?;
    let &[left, right] = body.edge(edge).fins.as_slice() else {
        return None;
    };
    // A single vertex may mark a closed curve without stopping the
    // roll. Euler removal fails if any other edge needs that vertex.
    if a == b && spline::is_spline(curve) {
        let mut ring = body.clone();
        ring.join_edges(a).ok()?;
        return Some(blend_variable(&ring, edge, radii).map(RollOutcome::uncertified));
    }
    let faces = [left, right].map(|h| body.fin_face(h));
    let curved = |v| {
        boundary_fan(body, edge, faces, v)
            .is_some_and(|stops| stops.len() > 1 || !matches!(stops[0].surface, Surface::Plane(_)))
    };
    let free_wall = faces.iter().any(|&f| {
        matches!(
            surface_of(body, f),
            Some(Surface::Sphere(_) | Surface::Cone(_) | Surface::Torus(_) | Surface::Nurbs(_))
        )
    });
    (a != b
        && (spline::is_spline(curve)
            || curved(a)
            || curved(b)
            || free_wall && analyse(body, edge).is_err()))
    .then(|| spline::roll_with_lineage(body, edge, curve, radii))
}

pub(super) fn free_form_ring(body: &Body, edge: EdgeId) -> bool {
    crate::rolled::is_ring(body, edge)
        && body.faces_of_edge(edge).iter().any(|&f| {
            matches!(
                surface_of(body, f),
                Some(Surface::Nurbs(_) | Surface::Sphere(_) | Surface::Torus(_))
            )
        })
}

/// Blend an edge with rolling-ball radii at its two stored ends.
/// On open edges radius varies linearly with distance. On a closed
/// spline ring the two values apply at the curve seam and half a lap away.
/// A cosine of arc length joins them with zero slope at both stations.
/// Circular arcs between coaxial planes, cylinders and cones have a
/// fitted surface trimmed to the two end planes. Elliptical arcs on a
/// cylinder cut by an oblique plane use the ellipse arc length. Straight edges must
/// lie between planes. Oblique stops must cut bounded cone sections.
/// Regular open spline rails use the intersection of the two offset
/// supports in the plane normal to the rail. Curved stops on an
/// otherwise regular edge use the same fit. The two stops must cut
/// the strip at trivalent ends. The cut may approach tangency at
/// a wall contact or at an isolated interior point where the trace
/// still passes from the inside to the outside of the stop. Other
/// equal-radius requests use the constant-radius operation.
pub fn blend_variable(body: &Body, edge: EdgeId, radii: [f64; 2]) -> Result<Body, BlendError> {
    if !radii.iter().all(|r| r.is_finite() && *r > 0.) {
        return Err(BlendError::BadRadius);
    }
    if !body.contains(edge) {
        return Err(BlendError::NotAnEdge(edge));
    }
    if let Some(result) = fitted_edge(body, edge, radii) {
        return result;
    }
    if matches!(body.edge_curve(edge), Some((Curve::Ellipse(_), _)))
        && body.edge(edge).curve.is_some()
    {
        return ellipse::roll(body, edge, radii);
    }
    if radii[0] == radii[1] {
        return super::blend_edges(body, &[edge], radii[0]);
    }
    if crate::rolled::is_ring(body, edge) {
        if let Some((curve, _)) = body.edge_curve(edge) {
            if spline::is_spline(curve) {
                return spline::roll(body, edge, curve, radii);
            }
        }
    }
    let held = analyse(body, edge)?;
    let unsupported = |what| BlendError::Unsupported(edge, what);
    if matches!(held.shape, Shape::Arc { .. }) {
        return arc::roll(body, &held, radii);
    }
    let Shape::Straight { ends } = held.shape else {
        return Err(unsupported("different end radii on a closed ring"));
    };
    if held.has_round_wall() {
        return Err(unsupported("variable radius beside a curved wall"));
    }
    let [start, end] = ends.map(|v| body.position(v));
    let length = start.distance(end);
    let along = (end - start)
        .normalized()
        .ok_or(BlendError::TooLarge(edge))?;
    let rate = (radii[1] - radii[0]) / length;
    let [Some(a), Some(b)] = ends.map(|v| stop(body, &held, v)) else {
        return Err(unsupported("a straight edge without two planar stops"));
    };
    let stops = [a, b];
    let sign = if held.convex { 1. } else { -1. };
    let c = held.to_centre(1.);
    let mut points = Vec::with_capacity(6);
    for (i, stop) in stops.iter().enumerate() {
        let p = body.position(ends[i]);
        points.push(p);
        for (j, &neighbour) in stop.neighbours.iter().enumerate() {
            let n = stop.plane.normal;
            // On this wall the line of contact is
            // p + s*along + (radius + s*rate)*(c + normal).
            let offset = c + held.normals[j] * sign;
            let slope = n.dot(along + offset * rate);
            if slope * n.dot(along) <= super::FLAT {
                return Err(BlendError::TooLarge(edge));
            }
            let shift = -radii[i] * n.dot(offset) / slope;
            let r = radii[i] + rate * shift;
            let delta = along * shift + offset * r;
            let [a, b] = body
                .edge_ends(neighbour)
                .ok_or(unsupported("a closed edge at a stop"))?;
            let span = body.position(if a == ends[i] { b } else { a }) - p;
            if r <= body.res_linear()
                || delta.dot(span) <= 0.
                || span.norm() <= delta.norm() + body.res_linear()
            {
                return Err(BlendError::TooLarge(edge));
            }
            points.push(p + delta);
        }
    }
    for i in 1..=2 {
        if (points[i + 3] - points[i]).dot(along) <= body.res_linear() {
            return Err(BlendError::TooLarge(edge));
        }
    }
    let tool = tool(&held, along, radii[0], rate, points, stops)?;
    Ok(if held.convex {
        subtract(body, &tool)?
    } else {
        unite(body, &tool)?
    })
}

fn tool(
    held: &Rolled,
    along: Vec3,
    radius: f64,
    rate: f64,
    points: Vec<Vec3>,
    stops: [End; 2],
) -> Result<Body, ModelError> {
    let start = points[0];
    let bad = ModelError::BadProfile("degenerate variable blend");
    let sign = if held.convex { 1. } else { -1. };
    let c = held.to_centre(1.);
    let bisector = c.normalized().ok_or(bad)?;
    let normals = held.normals.map(|n| n * sign);
    // The centres travel on a line at speed |along + rate*c|. The
    // ratio of radius change to that speed is the sine of the cone angle.
    let velocity = along + c * rate;
    let axis = velocity.normalized().ok_or(bad)? * rate.signum();
    let angle = (rate.abs() / velocity.norm()).asin();
    let x = (bisector - axis * axis.dot(bisector))
        .normalized()
        .ok_or(bad)?;
    let cone = Cone::new(start + c * radius, axis, radius / angle.cos(), angle, x)?;
    let mut sew = Sewing::new(points);
    for (i, stop) in stops.iter().enumerate() {
        let j = 3 * i;
        let [a, b] = [j + 1, j + 2];
        let cap = stop.plane;
        let n = cap.normal;
        if n.dot(axis).abs() <= cone.sin_half_angle + super::FLAT {
            return Err(ModelError::BadProfile("unbounded section at a blend stop"));
        }
        // Bounded plane/cone sections have an exact closed form. The
        // short arc between the tangencies is the part facing the edge.
        let SurfaceMeeting::Curves(mut curves) = intersect_surfaces(
            &Surface::Plane(cap),
            &Surface::Cone(cone),
            [Interval::new(-1., 1.); 2],
            1e-12,
        )
        .map_err(|_| bad)?
        else {
            return Err(bad);
        };
        let section = curves.pop().ok_or(bad)?;
        if !matches!(section, Curve::Circle(_) | Curve::Ellipse(_)) {
            return Err(bad);
        }
        let delta = section.parameter_of(sew.points[b]) - section.parameter_of(sew.points[a]);
        let sense = if delta.sin() > 0. {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let curve = sew.solid.body.add_curve(section, sense);
        let id = sew
            .solid
            .body
            .add_edge(Some([sew.vertices[a], sew.vertices[b]]), Some(curve));
        sew.edges.insert((a, b), (id, a));
        let outward = n * n.dot(along).signum();
        sew.face(
            cap.into(),
            if i == 0 { -outward } else { outward },
            &[(j, None), (a, None), (b, None)],
        )?;
    }
    for (i, n) in normals.into_iter().enumerate() {
        let j = i + 1;
        sew.face(
            Plane::new(start, n, along)?.into(),
            n,
            &[(0, None), (3, None), (j + 3, None), (j, None)],
        )?;
    }
    sew.face(
        cone.into(),
        bisector,
        &[(1, None), (2, None), (5, None), (4, None)],
    )?;
    sew.solid.finish(&sew.points)
}

#[cfg(test)]
mod lineage_tests {
    use super::*;
    use openkernel_topo::check;
    use std::collections::{BTreeMap, BTreeSet};

    fn fixture() -> (Body, Vec<openkernel_topo::FaceId>) {
        let body = crate::block(&openkernel_math::Frame::world(), 4., 6., 5.).unwrap();
        let faces = body.faces().collect();
        (body, faces)
    }

    #[test]
    fn lineage_remaps_only_explicit_images_and_adds_exact_issued_face() {
        let (body, faces) = fixture();
        let previous = BTreeSet::from([faces[0], faces[1]]);
        let outcome =
            RollOutcome::validated(body, BTreeMap::from([(faces[0], faces[3])]), faces[4]);
        assert_eq!(
            outcome.remap_generated(&previous),
            BTreeSet::from([faces[3], faces[4]])
        );
    }

    #[test]
    fn uncertified_constructor_clears_even_identity_face_ids() {
        let (body, faces) = fixture();
        let outcome = RollOutcome::uncertified(body);
        assert!(outcome
            .remap_generated(&faces.into_iter().collect())
            .is_empty());
    }

    #[test]
    fn validated_identity_map_does_not_certify_unissued_input_faces() {
        let (body, faces) = fixture();
        let images = faces.iter().map(|&f| (f, f)).collect();
        let outcome = RollOutcome::validated(body, images, faces[5]);
        assert_eq!(
            outcome.remap_generated(&BTreeSet::new()),
            BTreeSet::from([faces[5]])
        );
    }

    #[test]
    fn sequential_remapping_discards_missing_ancestry() {
        let (body, faces) = fixture();
        let first = RollOutcome::validated(
            body.clone(),
            BTreeMap::from([(faces[0], faces[1])]),
            faces[2],
        );
        let second = RollOutcome::validated(body, BTreeMap::from([(faces[2], faces[4])]), faces[5]);
        let first_set = first.remap_generated(&BTreeSet::from([faces[0]]));
        assert_eq!(
            second.remap_generated(&first_set),
            BTreeSet::from([faces[4], faces[5]])
        );
    }
    fn spatial_rail() -> (Body, EdgeId) {
        spatial_rail_dimensions(6., 4., 2., 1.)
    }

    fn spatial_rail_dimensions(w: f64, d: f64, h: f64, bend: f64) -> (Body, EdgeId) {
        spatial_rail_variant(w, d, h, bend, false, false)
    }

    fn spatial_rail_variant(
        w: f64,
        d: f64,
        h: f64,
        bend: f64,
        cubic: bool,
        rational: bool,
    ) -> (Body, EdgeId) {
        use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
        use openkernel_topo::Sense;
        let mut b = crate::block(&openkernel_math::Frame::world(), w, d, h).unwrap();
        let top = b
            .faces()
            .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
            .unwrap();
        let front = b
            .faces()
            .find(|&f| b.face_normal(f, 0., 0.) == Some(-Vec3::Y))
            .unwrap();
        let e = b
            .edges()
            .find(|&e| [top, front].iter().all(|f| b.faces_of_edge(e).contains(f)))
            .unwrap();
        let u = NurbsDirection {
            degree: if cubic { 3 } else { 5 },
            knots: if cubic {
                KnotVector::from_distinct(&[0., 0.2, 0.5, 0.8, 1.], &[4, 1, 1, 1, 4]).unwrap()
            } else {
                KnotVector::from_distinct(&[0., 0.4, 1.], &[6, 1, 6]).unwrap()
            },
            count: 7,
        };
        let v = NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        };
        for face in [top, front] {
            let mut points = vec![];
            for i in 0..7 {
                let x = (i as f64 / 6. - 0.5) * w;
                let p = Vec3::new(
                    x,
                    -d / 2. + bend * d * [0., 0., 0.2, 0.0625, -0.15, 0., 0.][i],
                    h + bend * h * [0., 0., 0.225, 0.3, 0.375, 0., 0.][i],
                );
                if face == top {
                    points.extend([p, Vec3::new(x, d / 2., h)]);
                } else {
                    points.extend([Vec3::new(x, -d / 2., 0.), p]);
                }
            }
            let weights = rational.then(|| {
                (0..7)
                    .flat_map(|i| [[0.4, 1.8, 0.7, 2.2, 0.6, 1.3, 0.8][i]; 2])
                    .collect()
            });
            let net = NurbsSurface::new(u.clone(), v.clone(), points, weights).unwrap();
            if face == top {
                let rail = net.iso_curve(true, 0.).unwrap();
                let sense = if b.position(b.edge_ends(e).unwrap()[0]).x < 0. {
                    Sense::Positive
                } else {
                    Sense::Negative
                };
                let id = b.add_curve(Curve::Nurbs(rail), sense);
                b.set_edge_curve(e, Some(id));
            }
            let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
            b.set_face_surface(face, Some(id), Sense::Positive);
        }
        assert_eq!(check(&b), []);
        (b, e)
    }

    fn network(n: usize, scale: f64, rotated: bool) -> Body {
        let frame = if rotated {
            openkernel_math::Frame::from_z(Vec3::new(12., -4., 8.) * scale, Vec3::new(1., 2., 3.))
                .unwrap()
        } else {
            openkernel_math::Frame::world()
        };
        let walls: Vec<_> = (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                let normal = frame.vector(a.cos(), a.sin(), 0.);
                let d = 3. * (1. + 0.15 * (i as f64 * 1.7 + 0.4).sin()) * scale;
                let radius = (64. * scale * scale + d * d).sqrt();
                let centre = frame.origin() + normal * d;
                if i < 2 {
                    crate::sphere(&openkernel_math::Frame::at(centre), radius).unwrap()
                } else {
                    let axis = frame.z().cross(normal);
                    crate::cylinder(
                        &openkernel_math::Frame::from_z(centre - axis * (30. * scale), axis)
                            .unwrap(),
                        radius,
                        60. * scale,
                    )
                    .unwrap()
                }
            })
            .collect();
        walls[2..]
            .iter()
            .fold(crate::unite(&walls[0], &walls[1]).unwrap(), |body, wall| {
                crate::intersect(&body, wall).unwrap()
            })
    }

    fn assert_produced(source: &Body, outcome: &RollOutcome) {
        assert!(openkernel_topo::check(&outcome.body).is_empty());
        assert_eq!(outcome.issued.len(), 1);
        assert_eq!(outcome.face_images.len(), source.faces().count());
        let output: BTreeSet<_> = outcome.body.faces().collect();
        let mapped: BTreeSet<_> = outcome.face_images.values().copied().collect();
        assert_eq!(mapped.len(), source.faces().count());
        assert!(mapped.is_subset(&output));
        assert!(outcome.issued.is_disjoint(&mapped));
        assert_eq!(
            output.difference(&mapped).copied().collect::<BTreeSet<_>>(),
            outcome.issued
        );
        for (&old, &new) in &outcome.face_images {
            assert_eq!(surface_of(source, old), surface_of(&outcome.body, new));
            assert_eq!(
                source.face_orientation(old),
                outcome.body.face_orientation(new)
            );
        }
        assert_eq!(outcome.remap_generated(&BTreeSet::new()), outcome.issued);
    }

    #[test]
    fn actual_arc_producer_certifies_only_new_strip_not_input_nurbs() {
        let (body, edge) = spatial_rail();
        let saved = body.clone();
        assert_eq!(
            body.faces()
                .filter(|&f| matches!(surface_of(&body, f), Some(Surface::Nurbs(_))))
                .count(),
            2
        );
        for radii in [[0.15, 0.32], [0.28, 0.14]] {
            let outcome = fitted_edge_with_lineage(&body, edge, radii)
                .unwrap()
                .unwrap();
            assert_produced(&body, &outcome);
            assert!(outcome.face_images.iter().all(|(a, b)| a == b));
            assert!(outcome
                .issued
                .iter()
                .all(|&f| matches!(surface_of(&outcome.body, f), Some(Surface::Nurbs(_)))));
            openkernel_topo::compare(&body, &saved).unwrap();
        }
        assert!(fitted_edge_with_lineage(&body, edge, [0.1, 3.])
            .unwrap()
            .is_err());
        openkernel_topo::compare(&body, &saved).unwrap();
    }

    #[test]
    fn actual_fan_producer_certifies_exact_rebuilt_face_images() {
        let body = network(4, 1., false);
        let saved = body.clone();
        let edge = body
            .edges()
            .find(|&e| {
                let ends = body.edge_ends(e).unwrap();
                let faces = body.faces_of_edge(e);
                ends.iter().all(|&v| {
                    boundary_fan(&body, e, [faces[0], faces[1]], v).is_some_and(|s| s.len() > 1)
                })
            })
            .unwrap();
        let outcome = fitted_edge_with_lineage(&body, edge, [0.2; 2])
            .unwrap()
            .unwrap();
        assert_produced(&body, &outcome);
        openkernel_topo::compare(&body, &saved).unwrap();
    }
}
