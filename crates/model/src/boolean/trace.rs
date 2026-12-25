//! From directed pieces on a surface to the faces they bound.
//!
//! [`trace_loops`] walks the pieces into loops that keep the face on their
//! left, turning as sharply as it can at every vertex. [`group_loops`]
//! sorts the loops into faces, each with a point strictly inside it.

use super::arrange::{Arrangement, Piece, Use};
use super::BooleanError;
use openkernel_geom::{Curve, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, BodyKind, EdgeId, FaceOutline, LoopId, Sense, VertexId};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// The greatest turn from one chord of an edge polyline to the next.
const OUTLINE_ANGLE: f64 = PI / 24.0;

/// Directions closer in angle than this are compared again further out.
pub(super) const SAME_ANGLE: f64 = 1e-6;

/// The loops of one face, and a point inside it.
pub(crate) struct Group {
    /// Indices into the loops that were grouped.
    pub loops: Vec<usize>,
    pub isolated: Vec<usize>,
    /// A point strictly inside the face and its distance from the boundary.
    pub sample: Option<(Point3, f64)>,
}

/// One use leaving a vertex, real or the reverse of one arriving.
struct Spoke {
    used: Use,
    /// The index of the use among the face's uses, if it is one of them.
    real: Option<usize>,
    angle: f64,
}

/// The direction a use leaves its first vertex in, and that vertex.
fn departure(piece: &Piece, forward: bool, ahead: f64) -> Vec3 {
    let (t, along) = piece.start(forward);
    if ahead == 0.0 {
        return piece.curve.derivs(t).d1 * along;
    }
    // The chord to a point a set distance along the piece.
    let speed = piece.curve.derivs(t).d1.norm().max(f64::MIN_POSITIVE);
    piece.curve.point(t + along * ahead / speed) - piece.curve.point(t)
}

/// The chord from the first vertex of a use to the point a set distance
/// along it, no further than half way along the piece.
pub(super) fn chord(piece: &Piece, forward: bool, ahead: f64) -> Vec3 {
    let (t, along) = piece.start(forward);
    let speed = piece.curve.derivs(t).d1.norm().max(f64::MIN_POSITIVE);
    let half = 0.5 * (piece.span.1 - piece.span.0).abs();
    piece.curve.point(t + along * (ahead / speed).min(half)) - piece.curve.point(t)
}

/// Walks directed pieces on a face into loops with the face on their left.
///
/// `normal` gives the face normal at a point of the surface.
pub(crate) fn trace_loops(
    arrangement: &Arrangement,
    surface: &Surface,
    orientation: Sense,
    uses: &[Use],
) -> Result<Vec<Vec<Use>>, BooleanError> {
    let pieces = &arrangement.pieces;
    let mut loops: Vec<Vec<Use>> = Vec::new();
    let mut spokes: BTreeMap<usize, Vec<Spoke>> = BTreeMap::new();
    let first_vertex = |used: Use| {
        pieces[used.piece]
            .ends
            .map(|ends| ends[if used.forward { 0 } else { 1 }])
    };
    let index: BTreeMap<Use, usize> = uses.iter().enumerate().map(|(i, &u)| (u, i)).collect();
    for (i, &used) in uses.iter().enumerate() {
        let Some(vertex) = first_vertex(used) else {
            // A closed curve with no vertex is a loop by itself.
            loops.push(vec![used]);
            continue;
        };
        spokes.entry(vertex).or_default().push(Spoke {
            used,
            real: Some(i),
            angle: 0.0,
        });
        // The way back along this use leaves its far vertex. It marks
        // where the walk arrives from even when the face does not use it.
        let back = used.reversed();
        if !index.contains_key(&back) {
            let far = first_vertex(back).expect("a piece with one end has two");
            spokes.entry(far).or_default().push(Spoke {
                used: back,
                real: None,
                angle: 0.0,
            });
        }
    }
    for (&vertex, around) in spokes.iter_mut() {
        let at = arrangement.vertices[vertex];
        // At the apex of a cone there is no normal, and the pieces that
        // leave it are told apart by how they lie about the axis, seen
        // from beyond the apex.
        let normal = match (surface.normal_near(at), surface) {
            (Some(normal), _) => normal,
            (None, Surface::Cone(cone)) => -cone.axis,
            // A doubled seam has one departure at its pole; a single cut
            // through a pole has two. In either case the successor is unique,
            // regardless of angular ordering. A singular parametrisation
            // must not prevent walking that already determined connection.
            (None, _) if around.len() <= 2 => continue,
            (None, _) => return Err(BooleanError::Unsupported("a cut through a pole")),
        } * orientation.sign();
        let x = normal
            .any_perpendicular()
            .ok_or(BooleanError::MissingGeometry)?;
        let y = normal.cross(x);
        let angle = |spoke: &Spoke, ahead: f64| {
            let d = departure(&pieces[spoke.used.piece], spoke.used.forward, ahead);
            d.dot(y).atan2(d.dot(x))
        };
        for spoke in around.iter_mut() {
            spoke.angle = angle(spoke, 0.0);
        }
        around.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        // Pieces that leave in the same direction are told apart by where
        // they have got to a short way out.
        let n = around.len();
        let tied = |a: &Spoke, b: &Spoke| {
            let gap = (a.angle - b.angle).abs();
            gap.min(2.0 * PI - gap) < SAME_ANGLE
        };
        if (0..n).any(|i| n > 1 && tied(&around[i], &around[(i + 1) % n])) {
            let reach_of = |spoke: &Spoke| {
                let piece = &pieces[spoke.used.piece];
                piece.curve.point(piece.span.0).distance(piece.midpoint())
            };
            let reach = around.iter().map(reach_of).fold(f64::INFINITY, f64::min);
            let first = around.iter().map(|spoke| spoke.angle).collect::<Vec<_>>();
            for spoke in around.iter_mut() {
                spoke.angle = angle(spoke, 0.01 * reach);
            }
            around.sort_by(|a, b| a.angle.total_cmp(&b.angle));
            if (0..n).any(|i| tied(&around[i], &around[(i + 1) % n])) {
                // A short piece that leaves another way holds the look
                // ahead back to where the pieces that leave together have
                // not yet parted. Each run of pieces that leave together
                // is told apart by itself, as far out as its own pieces
                // reach, and keeps its place among the rest.
                for (spoke, angle) in around.iter_mut().zip(first) {
                    spoke.angle = angle;
                }
                around.sort_by(|a, b| a.angle.total_cmp(&b.angle));
                let starts: Vec<bool> = (0..n)
                    .map(|i| !tied(&around[(i + n - 1) % n], &around[i]))
                    .collect();
                let turn = starts.iter().position(|&start| start).unwrap_or(0);
                around.rotate_left(turn);
                let starts = |i: usize| starts[(i + turn) % n];
                let mut from = 0;
                while from < n {
                    let to = (from + 1..n).find(|&i| starts(i)).unwrap_or(n);
                    let run = &mut around[from..to];
                    from = to;
                    if run.len() < 2 {
                        continue;
                    }
                    let base = run[0].angle;
                    let reach = run.iter().map(reach_of).fold(f64::INFINITY, f64::min);
                    let mut apart = false;
                    for part in [0.01, 0.1, 1.0] {
                        for spoke in run.iter_mut() {
                            let piece = &pieces[spoke.used.piece];
                            let d = chord(piece, spoke.used.forward, part * reach);
                            let turned = d.dot(y).atan2(d.dot(x)) - base;
                            spoke.angle = turned.sin().atan2(turned.cos());
                        }
                        run.sort_by(|a, b| a.angle.total_cmp(&b.angle));
                        apart = run
                            .windows(2)
                            .all(|pair| pair[1].angle - pair[0].angle >= SAME_ANGLE);
                        if apart {
                            break;
                        }
                    }
                    if !apart {
                        return Err(BooleanError::Unsupported(
                            "edges that leave a vertex along the same curve",
                        ));
                    }
                }
            }
        }
    }
    // After arriving along a use, leave by the first real spoke clockwise
    // from the way back.
    let next = |used: Use| -> Result<usize, BooleanError> {
        let back = used.reversed();
        let vertex = first_vertex(back).expect("a walked piece has ends");
        let around = &spokes[&vertex];
        let n = around.len();
        let from = around
            .iter()
            .position(|spoke| spoke.used == back)
            .ok_or(BooleanError::Tangled)?;
        (1..=n)
            .map(|step| &around[(from + n - step) % n])
            .find_map(|spoke| spoke.real)
            .ok_or(BooleanError::Tangled)
    };
    let mut walked = vec![false; uses.len()];
    for start in 0..uses.len() {
        if walked[start] || first_vertex(uses[start]).is_none() {
            continue;
        }
        let mut ring = Vec::new();
        let mut at = start;
        loop {
            if walked[at] {
                return Err(BooleanError::Tangled);
            }
            walked[at] = true;
            ring.push(uses[at]);
            at = next(uses[at])?;
            if at == start {
                break;
            }
        }
        loops.push(ring);
    }
    Ok(loops)
}

/// The distance from a point to the nearest of some pieces, or any
/// distance no more than `enough` once a piece is found that near.
fn clearance(arrangement: &Arrangement, loops: &[&Vec<Use>], p: Point3, enough: f64) -> f64 {
    let mut room = f64::INFINITY;
    for used in loops.iter().flat_map(|ring| ring.iter()) {
        room = room.min(arrangement.pieces[used.piece].nearest(p).1);
        if room <= enough {
            break;
        }
    }
    room
}

/// Whether a point is on the face's side of the piece of its boundary
/// nearest to it: the face is on the left of its loops. Nothing lies
/// between a point and the nearest point of the boundary, so this settles
/// which side of the whole boundary the point is on, where the outline's
/// chords across a curved piece cannot: a point between a chord and its
/// arc is inside one and outside the other. `None` where the nearest point
/// is the end of a piece, or the piece is passed both ways.
fn left_of_nearest(
    arrangement: &Arrangement,
    surface: &Surface,
    orientation: Sense,
    loops: &[&Vec<Use>],
    p: Point3,
) -> Option<bool> {
    let (used, (t, _)) = loops
        .iter()
        .flat_map(|ring| ring.iter())
        .map(|used| (used, arrangement.pieces[used.piece].nearest(p)))
        .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
    let passes = loops
        .iter()
        .flat_map(|ring| ring.iter())
        .filter(|other| other.piece == used.piece)
        .count();
    let piece = &arrangement.pieces[used.piece];
    let interval = piece.interval();
    let margin = 1e-9 * interval.length();
    if passes != 1 || !(t > interval.low + margin && t < interval.high - margin) {
        return None;
    }
    let foot = piece.curve.point(t);
    let along = piece.curve.derivs(t).d1 * piece.start(used.forward).1;
    let normal = surface.normal_near(foot)? * orientation.sign();
    let side = (p - foot).dot(normal.cross(along));
    (side != 0.0).then_some(side > 0.0)
}

/// A face on `surface` in a body of its own, bounded by the given loops.
struct Scratch {
    body: Body,
    outline: FaceOutline,
    loop_ids: Vec<LoopId>,
}

fn scratch(
    arrangement: &Arrangement,
    surface: &Surface,
    orientation: Sense,
    loops: &[Vec<Use>],
) -> Result<Scratch, BooleanError> {
    let mut body = Body::new(BodyKind::Sheet);
    let shell = body.add_shell(body.exterior());
    let surface_id = body.add_surface(surface.clone(), Sense::Positive);
    let face = body.add_face(Some(surface_id), orientation, shell, shell);
    let mut vertices: BTreeMap<usize, VertexId> = BTreeMap::new();
    let mut edges: BTreeMap<usize, EdgeId> = BTreeMap::new();
    let mut loop_ids = Vec::with_capacity(loops.len());
    for ring in loops {
        let mut uses = Vec::with_capacity(ring.len());
        for used in ring {
            let piece = &arrangement.pieces[used.piece];
            let edge = match edges.get(&used.piece) {
                Some(&edge) => edge,
                None => {
                    let ends = piece.ends.map(|ends| {
                        ends.map(|v| {
                            *vertices.entry(v).or_insert_with(|| {
                                let point = body.add_point(arrangement.vertices[v]);
                                body.add_vertex(point)
                            })
                        })
                    });
                    let sense = if piece.span.1 >= piece.span.0 {
                        Sense::Positive
                    } else {
                        Sense::Negative
                    };
                    let curve = body.add_curve(piece.bounded_curve(), sense);
                    let edge = body.add_edge(ends, Some(curve));
                    edges.insert(used.piece, edge);
                    edge
                }
            };
            uses.push((
                edge,
                if used.forward {
                    Sense::Positive
                } else {
                    Sense::Negative
                },
            ));
        }
        loop_ids.push(
            body.add_loop(face, &uses)
                .map_err(|_| BooleanError::Tangled)?,
        );
    }
    let outline = body
        .face_outline(face, f64::INFINITY, OUTLINE_ANGLE)
        .ok_or(BooleanError::MissingGeometry)?;
    Ok(Scratch {
        body,
        outline,
        loop_ids,
    })
}

// On a thin annulus a point between two polygon chords may be inside
// both circles. Sample between the true radii instead. For a disk or
// spherical cap use the axis, where separation from the cutting
// surface is greatest, if the regular sample is ambiguous.
pub(super) fn circular_sample(
    arrangement: &Arrangement,
    surface: &Surface,
    orientation: Sense,
    rings: &[&Vec<Use>],
    tolerance: f64,
) -> Option<(Point3, f64)> {
    let circle = |ring: &[Use]| {
        let [used] = ring else {
            return None;
        };
        let piece = &arrangement.pieces[used.piece];
        match piece.curve.as_ref() {
            Curve::Circle(c) if piece.ends.is_none() => Some((*c, piece.start(used.forward).1)),
            _ => None,
        }
    };
    let point = match (surface, rings) {
        (Surface::Plane(plane), [first, second]) => {
            let (a, b) = (circle(first)?.0, circle(second)?.0);
            if a.centre.distance(b.centre) > tolerance {
                return None;
            }
            let mid = (a.centre + b.centre) * 0.5 + plane.x_axis * (0.5 * (a.radius + b.radius));
            mid - plane.normal * (mid - plane.point).dot(plane.normal)
        }
        (Surface::Plane(plane), [rim]) => {
            let centre = circle(rim)?.0.centre;
            centre - plane.normal * (centre - plane.point).dot(plane.normal)
        }
        (Surface::Sphere(sphere), [rim]) => {
            let (c, sign) = circle(rim)?;
            let axis = c.normal * (sign * orientation.sign());
            sphere.centre + axis * sphere.radius
        }
        _ => return None,
    };
    let room = clearance(arrangement, rings, point, tolerance);
    (room > tolerance).then_some((point, room))
}

/// Keep the sphere poles clear of complete circular boundaries.
/// A rim passing very close to the original pole can turn by nearly
/// half a longitude period in one chord and change the loop winding.
pub(super) fn ring_frame(
    arrangement: &Arrangement,
    surface: &Surface,
    loops: &[Vec<Use>],
) -> Option<Surface> {
    let Surface::Sphere(s) = surface else {
        return None;
    };
    // At grouping time the same cutting ring can appear once
    // for each side of the cut. Count that piece only once.
    let mut pieces = std::collections::BTreeSet::new();
    let mut rims = Vec::new();
    let mut circular = true;
    for ring in loops {
        for used in ring {
            if pieces.insert(used.piece) {
                let piece = &arrangement.pieces[used.piece];
                match piece.curve.as_ref() {
                    Curve::Circle(c) if piece.ends.is_none() => rims.push(c),
                    _ => circular = false,
                }
            }
        }
    }
    if circular {
        return s.frame_for_rims(&rims).map(Surface::Sphere);
    }
    // Noncircular cuts can pass just as close to a chart pole as circles.
    // Use samples only to rank candidate axes, then check clearance against
    // the actual space curves before changing the chart. Geometry is unchanged.
    // Only the trimmed arcs bound the face. Unused portions of supporting
    // circles must not veto a chart with ample boundary clearance.
    let clearance = |axis: Vec3| {
        pieces
            .iter()
            .flat_map(|&i| {
                [-1., 1.].map(|sign| {
                    arrangement.pieces[i]
                        .nearest(s.centre + axis * (sign * s.radius))
                        .1
                })
            })
            .fold(f64::INFINITY, f64::min)
    };
    if clearance(s.axis) >= 0.1 * s.radius {
        return None;
    }
    let points: Vec<_> = pieces
        .iter()
        .flat_map(|&i| {
            let p = &arrangement.pieces[i];
            (0..=64).map(move |j| {
                (p.curve
                    .point(p.span.0 + (p.span.1 - p.span.0) * j as f64 / 64.)
                    - s.centre)
                    / s.radius
            })
        })
        .collect();
    let y = s.axis.cross(s.x_axis);
    let mut axes = Vec::new();
    for i in -1..=1 {
        for j in -1..=1 {
            for k in -1..=1 {
                if let Some(axis) =
                    (s.x_axis * i as f64 + y * j as f64 + s.axis * k as f64).normalized()
                {
                    let score = points
                        .iter()
                        .map(|p| 1. - axis.dot(*p).abs())
                        .fold(f64::INFINITY, f64::min);
                    axes.push((score, axis));
                }
            }
        }
    }
    axes.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, axis) in axes {
        if clearance(axis) > 0.2 * s.radius {
            return openkernel_geom::Sphere::new(
                s.centre,
                s.radius,
                axis,
                axis.any_perpendicular()?,
            )
            .ok()
            .map(Surface::Sphere);
        }
    }
    None
}

/// Sorts loops on a surface into the faces they bound, and finds a point
/// strictly inside each.
pub(crate) fn group_loops(
    arrangement: &Arrangement,
    surface: &Surface,
    orientation: Sense,
    loops: &[Vec<Use>],
    isolated: &[usize],
    tolerance: f64,
) -> Result<Vec<Group>, BooleanError> {
    if loops.is_empty() {
        // The whole of a closed surface.
        let (u, v) = (surface.u_range().interval, surface.v_range().interval);
        if !(u.length().is_finite() && v.length().is_finite()) {
            return Err(BooleanError::Unbounded);
        }
        return Ok(vec![Group {
            loops: Vec::new(),
            isolated: isolated.to_vec(),
            sample: Some((surface.point(u.at(0.37), v.at(0.41)), f64::INFINITY)),
        }]);
    }
    let aligned = ring_frame(arrangement, surface, loops);
    let surface = aligned.as_ref().unwrap_or(surface);
    let exact = super::spherical::Classifier::new(arrangement, surface, orientation, loops);
    let Scratch {
        body: _body,
        outline,
        loop_ids,
    } = scratch(arrangement, surface, orientation, loops)?;
    // Each loop's place in the outline, which leaves out loops that are
    // nothing but a pole.
    let traced: Vec<Option<usize>> = loop_ids
        .iter()
        .map(|id| outline.loops.iter().position(|l| l.loop_id == *id))
        .collect();
    let lefts: Vec<Option<[f64; 2]>> = traced
        .iter()
        .map(|t| t.and_then(|t| outline.loops[t].left_point()))
        .collect();
    let Some(reference) = lefts.iter().flatten().next().copied() else {
        return Ok(vec![Group {
            loops: (0..loops.len()).collect(),
            isolated: isolated.to_vec(),
            sample: None,
        }]);
    };
    let exact_loops: Vec<bool> = loops
        .iter()
        .map(|ring| exact.as_ref().is_some_and(|e| e.supports(ring)))
        .collect();
    let signature_at = |uv: [f64; 2]| {
        let mut signature = outline.crossings_by_loop(reference, uv);
        if let Some(exact) = &exact {
            let (u, v) = outline.surface_uv(uv);
            let point = surface.point(u, v);
            for (i, t) in traced.iter().enumerate() {
                if exact_loops[i] {
                    if let Some(t) = *t {
                        signature[t] = exact.side(&loops[i], point)?;
                    }
                }
            }
        }
        Some(signature)
    };
    // Loops bound the same face when a point just to the left of each is
    // on the same side of every loop.
    //
    // On a surface that closes on itself a path may also go round the
    // other way, and then it crosses each loop once more for every time
    // the loop winds round the surface across it. Counts that differ by
    // whole circuits are counts of one side.
    let circuits: Vec<Vec<i32>> = [0, 1]
        .into_iter()
        .filter(|&axis| outline.periods[axis].is_some())
        .map(|axis| {
            outline
                .loops
                .iter()
                .enumerate()
                .map(|(t, l)| {
                    if traced
                        .iter()
                        .enumerate()
                        .any(|(i, j)| *j == Some(t) && exact_loops[i])
                    {
                        0
                    } else {
                        l.winding[1 - axis]
                    }
                })
                .collect()
        })
        .filter(|round: &Vec<i32>| round.iter().any(|&w| w != 0))
        .collect();
    let same_side = |s: &[i32], t: &[i32]| {
        const TURNS: std::ops::RangeInclusive<i32> = -2..=2;
        let reaches = |turns: &[i32]| {
            (0..s.len()).all(|i| {
                let round: i32 = (circuits.iter().zip(turns)).map(|(c, k)| c[i] * k).sum();
                t[i] - s[i] == round
            })
        };
        match circuits.len() {
            0 => s == t,
            1 => TURNS.into_iter().any(|k| reaches(&[k])),
            _ => TURNS
                .into_iter()
                .any(|k| TURNS.into_iter().any(|m| reaches(&[k, m]))),
        }
    };
    let mut groups: Vec<Group> = Vec::new();
    let mut signatures: Vec<Vec<i32>> = Vec::new();
    for (i, left) in lefts.iter().enumerate() {
        let ring = &loops[i];
        let point = if exact_loops[i] {
            Some(
                exact
                    .as_ref()
                    .unwrap()
                    .left_point(ring)
                    .ok_or(BooleanError::Unclassified)?,
            )
        } else if exact.is_some() && ring.iter().all(|u| ring.contains(&u.reversed())) {
            // A canceling seam has no preferred side. Its position assigns
            // it to a region cut out by the other loops.
            ring.first().map(|u| arrangement.pieces[u.piece].midpoint())
        } else {
            None
        };
        let uv = point
            .map(|p| {
                let (u, v) = surface.parameters_of(p);
                outline.outline_uv(u, v)
            })
            .unwrap_or_else(|| left.unwrap_or(reference));

        let signature = signature_at(uv).ok_or(BooleanError::Unclassified)?;
        match signatures.iter().position(|s| same_side(s, &signature)) {
            Some(g) => groups[g].loops.push(i),
            None => {
                signatures.push(signature);
                groups.push(Group {
                    loops: vec![i],
                    isolated: Vec::new(),
                    sample: None,
                });
            }
        }
    }
    // An isolated vertex goes to the face it is in. At a pole it is
    // looked for a little way in from the pole.
    let bounds = outline.bounds().expect("an outline with loops has bounds");
    for &vertex in isolated {
        // A vertex that the loops now pass through is theirs: a cut
        // through the apex of a cone leaves the apex a corner of the faces.
        let on_a_loop = loops.iter().flatten().any(|used| {
            (arrangement.pieces[used.piece].ends).is_some_and(|ends| ends.contains(&vertex))
        });
        if on_a_loop {
            continue;
        }
        let (u, v) = surface.parameters_of(arrangement.vertices[vertex]);
        let mut uv = outline.outline_uv(u, v);
        let inwards = 1e-6 * (bounds[1][1] - bounds[1][0]);
        if outline.poles[0].is_some_and(|pole| (uv[1] - pole).abs() <= inwards) {
            uv[1] += inwards;
        } else if outline.poles[1].is_some_and(|pole| (uv[1] - pole).abs() <= inwards) {
            uv[1] -= inwards;
        }
        let signature = signature_at(uv).ok_or(BooleanError::Unclassified)?;
        let g = (signatures.iter())
            .position(|s| same_side(s, &signature))
            .unwrap_or(0);
        groups[g].isolated.push(vertex);
    }
    let ranges = [surface.u_range(), surface.v_range()];
    // A point well inside each face: step in from the middles of the
    // longest boundary segments and keep the point with most room.
    for (g, group) in groups.iter_mut().enumerate() {
        let rings: Vec<&Vec<Use>> = group.loops.iter().map(|&i| &loops[i]).collect();
        if rings.len() == 2 {
            if let Some(sample) =
                circular_sample(arrangement, surface, orientation, &rings, tolerance)
            {
                group.sample = Some(sample);
                continue;
            }
        }
        let mut segments: Vec<([f64; 2], [f64; 2], f64)> = Vec::new();
        for &i in &group.loops {
            let Some(t) = traced[i] else { continue };
            let points = &outline.loops[t].points;
            for pair in points.windows(2) {
                let (a, b) = (pair[0].uv, pair[1].uv);
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                if length > 0.0 && !pair[0].pole_run {
                    segments.push((a, b, length));
                }
            }
        }
        segments.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut best: Option<(Point3, f64)> = None;
        'search: for &(a, b, length) in segments.iter().take(6) {
            // Off the middle, so as not to line up with a vertex.
            const ALONG: f64 = 0.419_821_271_948_366;
            let middle = [a[0] + ALONG * (b[0] - a[0]), a[1] + ALONG * (b[1] - a[1])];
            let left = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
            let foot = {
                let (u, v) = outline.surface_uv(middle);
                surface.point(u, v)
            };
            // Halving all the way down finds the middle of a sliver.
            for step in (0..40).map(|halvings| 0.5_f64.powi(halvings)) {
                let uv = [
                    middle[0] + left[0] * step * length,
                    middle[1] + left[1] * step * length,
                ];
                let (u, v) = outline.surface_uv(uv);
                // A step measured along a ring in radians can overshoot
                // a nearby pole in model units. The other half of a cone
                // can appear to have excellent clearance. Keep halving.
                if ranges
                    .iter()
                    .zip([u, v])
                    .any(|(r, t)| !r.periodic && !r.interval.contains(t, 0.))
                {
                    continue;
                }
                let point = surface.point(u, v);
                // Use the same clearance as edge location. An extra
                // margin here would reject a resolvable narrow strip
                // even when its midpoint clears both exact edges.
                let least = best.map_or(tolerance, |(_, held)| held);
                // The point has no more room than its distance from where
                // it was stepped in from, and those to come have less.
                if best.is_some() && point.distance(foot) <= least {
                    break;
                }
                if !signature_at(uv).is_some_and(|s| same_side(&s, &signatures[g])) {
                    continue;
                }
                let room = clearance(arrangement, &rings, point, least);
                // The outline's chords said the point is inside; the true
                // boundary may say otherwise beside a curved piece.
                if room > least
                    && left_of_nearest(arrangement, surface, orientation, &rings, point)
                        != Some(false)
                {
                    best = Some((point, room));
                    // Roomy enough: a good part of a segment from
                    // everything.
                    let ends = [a, b].map(|uv| {
                        let (u, v) = outline.surface_uv(uv);
                        surface.point(u, v)
                    });
                    if room > 0.2 * ends[0].distance(ends[1]) {
                        break 'search;
                    }
                }
            }
        }
        group.sample = best;
    }
    Ok(groups)
}

#[cfg(test)]
mod pole_tests {
    use super::*;
    use openkernel_geom::{Circle, Cone, Line, NurbsCurve, NurbsSurface};
    use openkernel_math::Frame;
    use std::sync::Arc;

    #[test]
    fn singular_spline_seams_and_two_branch_cuts_keep_their_unique_continuation() {
        for scale in [0.001, 1., 10.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -1., 4.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                let foot = frame.point(2. * scale, 0., 0.);
                let apex = frame.point(0., 0., 4. * scale);
                let profile = NurbsCurve::segment(foot, apex).unwrap();
                let spline = Surface::Nurbs(
                    NurbsSurface::revolve(&profile, frame.origin(), frame.z()).unwrap(),
                );
                let analytic = Surface::Cone(
                    Cone::new(
                        frame.origin(),
                        -frame.z(),
                        2. * scale,
                        0.5_f64.atan(),
                        frame.x(),
                    )
                    .unwrap(),
                );
                assert!(spline.normal_near(apex).is_none());
                for seam in [false, true] {
                    let mut arrangement = Arrangement {
                        vertices: vec![foot, apex, frame.point(0., 2. * scale, 0.)],
                        ..Default::default()
                    };
                    let mut add = |curve: Curve, span, ends| {
                        arrangement.pieces.push(Piece {
                            curve: Arc::new(curve),
                            span,
                            ends: Some(ends),
                            cut: false,
                            sources: Default::default(),
                        });
                    };
                    add(
                        Line::through(foot, apex).unwrap().into(),
                        (0., foot.distance(apex)),
                        [0, 1],
                    );
                    let circle =
                        Circle::new(frame.origin(), frame.z(), frame.x(), 2. * scale).unwrap();
                    let uses = if seam {
                        add(circle.into(), (0., 2. * PI), [0, 0]);
                        vec![
                            Use {
                                piece: 1,
                                forward: true,
                            },
                            Use {
                                piece: 0,
                                forward: true,
                            },
                            Use {
                                piece: 0,
                                forward: false,
                            },
                        ]
                    } else {
                        let other = arrangement.vertices[2];
                        add(
                            Line::through(apex, other).unwrap().into(),
                            (0., apex.distance(other)),
                            [1, 2],
                        );
                        add(circle.into(), (PI / 2., 0.), [2, 0]);
                        (0..3)
                            .map(|piece| Use {
                                piece,
                                forward: true,
                            })
                            .collect()
                    };
                    let expected =
                        trace_loops(&arrangement, &analytic, Sense::Positive, &uses).unwrap();
                    let found = trace_loops(&arrangement, &spline, Sense::Positive, &uses).unwrap();
                    assert_eq!(found, expected);
                    assert_eq!(found.len(), 1);
                    assert_eq!(found[0].len(), 3);
                }
            }
        }
    }
}
