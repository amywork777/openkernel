//! Near-coincident opposed walls. Keep the two empirically different
//! transitions local to the operations where they were observed.
use super::*;
use crate::{
    block, imprint,
    ProfileSide::{Arc, Line},
};
use openkernel_math::Frame;

// A straight through slot with two semicircular ends. Reject rotated
// neighbours, blind cuts and slots with altered end trims.
struct Slot {
    center: Vec3,
    x: Vec3,
    z: Vec3,
    half: f64,
    radius: f64,
    height: f64,
}
impl Slot {
    fn read(b: &Body) -> Option<Self> {
        let c = b.census();
        if (c.faces, c.edges, c.vertices) != (6, 12, 8) || !eligible(b) {
            return None;
        }
        let mut caps = vec![];
        for f in b.faces() {
            match b.surface(b.face(f).surface?).def.as_basic()? {
                Surface::Cylinder(c) => caps.push(c),
                Surface::Plane(_) => (),
                _ => return None,
            }
        }
        let [a, b_end] = caps[..] else { return None };
        let z = a.axis;
        let between = b_end.point - a.point;
        let span = between - z * between.dot(z);
        let x = span.normalized()?;
        let half = span.norm() / 2.;
        let radius = a.radius;
        if half < BAND
            || radius < BAND
            || !tol::same_length(radius, b_end.radius)
            || z.cross(b_end.axis).norm() > tol::ANGULAR
        {
            return None;
        }
        let center = b.vertices().fold(Vec3::ZERO, |s, v| s + b.position(v)) / 8.;
        let height = 2. * (b.position(b.vertices().next()?) - center).dot(z).abs();
        let y = z.cross(x);
        let mut arcs = 0;
        for e in b.edges() {
            let [u, v] = b.edge_ends(e)?.map(|i| b.position(i) - center);
            match b.edge_curve(e)?.0 {
                Curve::Line(_)
                    if (u - v).cross(x).norm() <= tol::LINEAR
                        || (u - v).cross(z).norm() <= tol::LINEAR => {}
                Curve::Circle(c)
                    if c.normal.cross(z).norm() <= tol::ANGULAR
                        && tol::same_length(c.radius, radius) =>
                {
                    let mid = c.centre - center;
                    let tip = c.point(b.edge_interval(e)?.at(0.5)) - center;
                    if !tol::same_length(tip.dot(x).abs(), half + radius)
                        || mid.dot(y).abs() > tol::LINEAR
                    {
                        return None;
                    }
                    arcs += 1;
                }
                _ => return None,
            }
            for p in [u, v] {
                if !tol::same_length(p.dot(x).abs(), half)
                    || !tol::same_length(p.dot(y).abs(), radius)
                    || !tol::same_length(p.dot(z).abs(), height / 2.)
                {
                    return None;
                }
            }
        }
        (arcs == 4).then_some(Self {
            center,
            x,
            z,
            half,
            radius,
            height,
        })
    }
}

// The gap disappears but the measured cylindrical side area is
// unchanged. Draw a minor arc with the original arc length between
// the new endpoints. Length decreases monotonically as the centre
// moves back from the chord. Reject impossible or very shallow arcs.
fn inset(radius: f64, half_chord: f64) -> Option<f64> {
    let length = |d: f64| 2. * half_chord.hypot(d) * half_chord.atan2(d);
    let target = std::f64::consts::PI * radius;
    let (mut lo, mut hi) = (0., radius);
    if target < length(hi) || target > length(lo) {
        return None;
    }
    for _ in 0..48 {
        let d = 0.5 * (lo + hi);
        if length(d) > target {
            lo = d
        } else {
            hi = d
        }
    }
    Some(hi)
}

// A row of parallel slots. Retain the rounded ends of every slot,
// meeting halfway across each suppressed web. Refit their radii so
// the shared edges are exact and the outside planes stay fixed.
pub(in crate::boolean) fn slots(
    stock: &Body,
    tools: &[Body],
    options: &BooleanOptions,
) -> Option<Body> {
    if tools.len() < 2 || options.tolerance != tol::LINEAR || !eligible(stock) {
        return None;
    }
    let blank = Block::read(stock)?;
    let mut slots = tools.iter().map(Slot::read).collect::<Option<Vec<_>>>()?;
    let (x, z) = (slots[0].x, slots[0].z);
    let y = z.cross(x);
    let direction = (slots.last()?.center - slots[0].center).dot(y).signum();
    // For unordered input there is no single direction of advance.
    let advance = if slots
        .windows(2)
        .all(|p| (p[1].center - p[0].center).dot(y) * direction > 0.)
    {
        y * direction
    } else {
        Vec3::ZERO
    };
    slots.sort_by(|a, b| a.center.dot(y).total_cmp(&b.center.dot(y)));
    let s = &slots[0];
    let (a, r, h) = (s.half, s.radius, s.height);
    let center = (slots.last()?.center + s.center) * 0.5;
    let span = (center - s.center).dot(y);
    let mut ends = vec![-span - r];
    let pitch = (slots[1].center - s.center).dot(y);
    // Work in physical distances. A wide web or a staggered end
    // invalidates the single connected opening.
    for pair in slots.windows(2) {
        let slot = &pair[1];
        let offset = slot.center - pair[0].center;
        let gap = offset.dot(y) - 2. * r;
        if !tol::same_length(offset.dot(y), pitch)
            || !(tol::LINEAR..7.5e-6).contains(&gap)
            || (slot.center - s.center).cross(y).norm() > tol::LINEAR
            || x.cross(slot.x).norm() > tol::ANGULAR
            || z.cross(slot.z).norm() > tol::ANGULAR
            || !tol::same_length(a, slot.half)
            || !tol::same_length(r, slot.radius)
            || !tol::same_length(h, slot.height)
        {
            return None;
        }
        ends.push(((pair[0].center + slot.center) * 0.5 - center).dot(y));
    }
    ends.push(span + r);
    let offset = center - blank.center;
    for (axis, reach) in [(x, a + r + BAND), (y, span + r), (z, h / 2.)] {
        if !blank
            .normals
            .iter()
            .any(|n| (*n - axis).norm() < tol::ANGULAR)
        {
            return None;
        }
        let margin = blank.extent(stock, axis) - reach;
        let clearance = if axis == z { -margin } else { margin };
        if clearance <= offset.dot(axis).abs() + BAND {
            return None;
        }
    }
    let p = |u: f64, v: f64| center + x * u + y * v - z * (h / 2.);
    let mut sides = vec![];
    for sign in [1., -1.] {
        sides.push(Line {
            to: p(sign * a, ends[0]),
        });
        for pair in ends.windows(2) {
            let shift = inset(r, (pair[1] - pair[0]).abs() / 2.)?;
            if shift >= a - tol::LINEAR {
                return None;
            }
            sides.push(Arc {
                to: p(sign * a, pair[1]),
                centre: p(sign * (a - shift), (pair[0] + pair[1]) / 2.),
                anticlockwise: true,
            });
        }
        ends.reverse();
    }
    let profile = Profile::new(p(-a, ends[0]), z, &sides).ok()?;
    let cutter = extrude(&profile, z * h).ok()?;
    let body = boolean(stock, &cutter, BooleanOp::Subtract, options).ok()?;
    if !check(&body).is_empty() {
        return None;
    }
    Some(restore_ends(body.clone(), &slots, x, y, z, advance).unwrap_or(body))
}

// A rectangular rib buried in the floor and both end walls of a
// rectangular pocket. Bridge the last short step at the rim, retaining
// the joint outline to distinguish the top of the rib from the rim.
pub(super) fn rib(stock: &Body, tool: &Body, options: &BooleanOptions) -> Option<Body> {
    join_rib(stock, tool, options, &[])
}

struct Joint {
    rim: Vec3,
    normal: Vec3,
    gap: f64,
    lift: f64,
    span: Vec3,
}

fn join_rib(stock: &Body, tool: &Body, options: &BooleanOptions, prior: &[Joint]) -> Option<Body> {
    let b = Block::read(tool)?;
    if !stock
        .edges()
        .all(|e| matches!(stock.edge_curve(e), Some((Curve::Line(_), _))))
    {
        return None;
    }
    // Only the exposed portion may be extended. Requiring that the
    // difference is itself a block excludes interrupted spans and tools
    // that stick through the outside of the housing.
    for z in b.normals.iter().copied() {
        let rise = stock
            .vertices()
            .map(|v| (stock.position(v) - b.center).dot(z))
            .fold(f64::NEG_INFINITY, f64::max);
        let gap = rise - b.extent(tool, z);
        if !(tol::LINEAR..BAND).contains(&gap) {
            continue;
        }
        let span = boolean(tool, stock, BooleanOp::Subtract, options).ok()?;
        let free = Block::read(&span)?;
        let depth = 2. * free.extent(&span, z);
        let top = free.center + z * (depth / 2.);
        if (top - b.center).dot(z) < rise - gap - tol::LINEAR
            || depth + BAND >= 2. * b.extent(tool, z)
        {
            continue;
        }
        let y = b.normals.iter().copied().find(|&n| {
            n.dot(z).abs() < tol::ANGULAR
                && free.extent(&span, n) + (free.center - b.center).dot(n).abs() + BAND
                    < b.extent(tool, n)
        })?;
        let x = y.cross(z);
        let half = free.extent(&span, x);
        let length = free.extent(&span, y);
        if !tol::same_length(half, b.extent(tool, x)) {
            continue;
        }
        let mut ends = 0;
        for f in stock.faces() {
            let Surface::Plane(p) = stock.surface(stock.face(f).surface?).def.as_basic()? else {
                return None;
            };
            let n = stock.face_normal(f, 0., 0.)?;
            if n.cross(y).norm() > tol::ANGULAR || !tol::same_length((top - p.point).dot(n), length)
            {
                continue;
            }
            for &boundary in &stock.face(f).loops {
                for &fin in stock.loop_(boundary).fins() {
                    let [u, v] = stock
                        .edge_ends(stock.fin(fin).edge)?
                        .map(|i| stock.position(i) - top);
                    if tol::same_length(u.dot(z), gap)
                        && tol::same_length(v.dot(z), gap)
                        && u.dot(x).min(v.dot(x)) < -half - BAND
                        && u.dot(x).max(v.dot(x)) > half + BAND
                    {
                        ends |= if n.dot(y) > 0. { 1 } else { 2 };
                    }
                }
            }
        }
        if ends != 3 {
            continue;
        }
        let bridge = block(
            &Frame::new(top - z * depth, z, x).ok()?,
            2. * half,
            2. * length,
            depth + gap,
        )
        .ok()?;
        let merged = boolean(stock, &bridge, BooleanOp::Unite, options).ok()?;
        let flush = imprint(&merged, &bridge).ok()?;
        // Split the separation between the rib and the current rim
        // vertex. For a parallel join on the same walls, the closest
        // existing contact supplies that rim height.
        let rim = top + z * gap;
        let existing = prior
            .iter()
            .filter(|j| {
                (j.normal - z).norm() < tol::ANGULAR
                    && (j.span.cross(y)).norm() < tol::LINEAR
                    && tol::same_length(j.span.norm(), length)
                    && (j.rim - rim).cross(x).norm() < tol::LINEAR
                    && tol::same_length(j.gap, gap)
            })
            .min_by(|a, b| a.rim.distance(rim).total_cmp(&b.rim.distance(rim)));
        let lift = existing.map_or(gap, |j| j.lift) * 0.5;
        return Some(lower(flush.clone(), rim, z, gap, lift).unwrap_or(flush));
    }
    None
}

// At the contact the two trims need not be at the same height.
// Retain the original top plane of the rib and two rim-side lines.
fn lower(mut b: Body, center: Vec3, z: Vec3, gap: f64, lift: f64) -> Option<Body> {
    use openkernel_geom::Line;
    let (face, fins) = b.faces().find_map(|f| {
        let [l] = b.face(f).loops[..] else {
            return None;
        };
        let fins = b.loop_(l).fins();
        if fins.len() != 4 || b.face_normal(f, 0., 0.)?.dot(z) < 1. - tol::ANGULAR {
            return None;
        }
        let mut sum = Vec3::ZERO;
        for &fin in fins {
            sum += b.position(b.fin_vertex(fin)?);
        }
        ((sum / 4.).distance(center) < tol::LINEAR).then_some((f, fins.to_vec()))
    })?;
    let old = b.face(face).surface?;
    let Surface::Plane(mut plane) = *b.surface(old).def.as_basic()? else {
        return None;
    };
    plane.point -= z * gap;
    let id = b.add_surface(Surface::Plane(plane), b.surface(old).sense);
    b.set_face_surface(face, Some(id), b.face(face).sense);
    b.discard_if_unused(old);
    let mut ends = 0;
    for &fin in &fins {
        let edge = b.fin(fin).edge;
        let [a, c] = b.edge_ends(edge)?.map(|v| b.position(v));
        let old = b.edge(edge).curve;
        let other = b.edge(edge).fins.iter().copied().find(|&f| f != fin)?;
        let line = Line::through(a - z * gap, c - z * gap)?;
        if b.face_normal(b.fin_face(other), 0., 0.)?.dot(z) > 1. - tol::ANGULAR {
            ends += 1;
            if gap < 0. {
                for i in [fin, other] {
                    let c = b.fin(i).curve?;
                    b.set_fin_curve(i, None);
                    b.discard_if_unused(c);
                }
                b.set_edge_tolerance(edge, None).ok()?;
                let id = b.add_curve(Curve::Line(line), openkernel_topo::Sense::Positive);
                b.set_edge_curve(edge, Some(id));
                continue;
            }
            b.set_edge_curve(edge, None);
            b.set_edge_tolerance(edge, Some(gap + tol::LINEAR)).ok()?;
            for (i, l) in [(fin, line), (other, Line::through(a, c)?)] {
                let id = b.add_curve(Curve::Line(l), b.fin(i).sense);
                b.set_fin_curve(i, Some(id));
            }
        } else {
            let id = b.add_curve(Curve::Line(line), openkernel_topo::Sense::Positive);
            b.set_edge_curve(edge, Some(id));
        }
        b.discard_if_unused(old?);
    }
    for fin in fins {
        let v = b.fin_vertex(fin)?;
        b.set_vertex_tolerance(v, (gap > 0.).then_some(gap + tol::LINEAR))
            .ok()?;
        b.set_point_position(b.vertex(v).point, b.position(v) - z * (gap - lift));
    }
    if ends != 2 || !check(&b).is_empty() {
        return None;
    }
    Some(b)
}

// A second join can encounter a rib seam created by the first.
// Normalize only matched pairs of straight, parallel shelf contacts
// for the Boolean, then reinstate all the previous support heights.
pub(super) fn continue_ribs(stock: &Body, tool: &Body, options: &BooleanOptions) -> Option<Body> {
    if !standard(stock)
        || !stock.edges().any(|e| stock.edge(e).tolerance.is_some())
        || !eligible(tool)
        || Block::read(tool).is_none()
        || !check(stock).is_empty()
    {
        return None;
    }
    let mut flat = stock.clone();
    let mut joints = vec![];
    for f in stock.faces() {
        let [l] = stock.face(f).loops[..] else {
            continue;
        };
        let fins = stock.loop_(l).fins();
        if fins.len() != 4 {
            continue;
        }
        let z = stock.face_normal(f, 0., 0.)?;
        let mut center = Vec3::ZERO;
        let mut contacts = vec![];
        for (j, &fin) in fins.iter().enumerate() {
            let p = stock.position(stock.fin_vertex(fin)?);
            center += p / 4.;
            let edge = stock.edge(stock.fin(fin).edge);
            if let Some(t) = edge.tolerance {
                let other = edge.fins.iter().copied().find(|&k| k != fin)?;
                if (z - stock.face_normal(stock.fin_face(other), 0., 0.)?).norm() > tol::ANGULAR {
                    continue;
                }
                let (Curve::Line(a), _) = stock.fin_curve(fin)? else {
                    return None;
                };
                let (Curve::Line(b), _) = stock.fin_curve(other)? else {
                    return None;
                };
                let d = (b.point - a.point).dot(z);
                let lift = (p - a.point).dot(z);
                if (tol::LINEAR..BAND).contains(&d)
                    && (d + tol::LINEAR - t).abs() < tol::LINEAR * 0.01
                    && a.direction.cross(b.direction).norm() < tol::ANGULAR
                {
                    contacts.push((j, d, lift));
                }
            }
        }
        if let [(i, gap, lift), (j, h, other)] = contacts[..] {
            if j != i + 2 || !tol::same_length(gap, h) {
                return None;
            }
            if !tol::same_length(lift, other) || !(0.0..=gap).contains(&lift) {
                return None;
            }
            // Recover the actual support plane before flattening.
            for &fin in fins {
                let v = flat.fin_vertex(fin)?;
                flat.set_point_position(flat.vertex(v).point, flat.position(v) - z * lift);
            }
            center -= z * lift;
            let [a, b] = stock
                .edge_ends(stock.fin(fins[i]).edge)?
                .map(|v| stock.position(v));
            let span = (a + b) / 2. - (center + z * lift);
            flat = lower(flat, center, z, -gap, 0.)?;
            joints.push(Joint {
                rim: center + z * gap,
                normal: z,
                gap,
                lift,
                span,
            });
        }
    }
    if joints.is_empty() || !eligible(&flat) {
        return None;
    }
    let mut result = join_rib(&flat, tool, options, &joints)?;
    for j in joints {
        result = lower(result, j.rim, j.normal, j.gap, j.lift)?;
    }
    Some(result)
}

// Use the merged cut for connectivity, then restore the original
// circular trims. The two sides of an internal edge run along the
// two different generators of the neighbouring cylinders.
fn restore_ends(
    mut b: Body,
    slots: &[Slot],
    x: Vec3,
    y: Vec3,
    z: Vec3,
    advance: Vec3,
) -> Option<Body> {
    use openkernel_geom::Line;
    use std::collections::BTreeMap;
    let first = &slots[0];
    let mut centers = BTreeMap::new();
    for f in b.faces().collect::<Vec<_>>() {
        let old = b.face(f).surface?;
        let Surface::Cylinder(mut c) = *b.surface(old).def.as_basic()? else {
            continue;
        };
        let side = (c.point - first.center).dot(x).signum();
        let s = slots.iter().min_by(|a, b| {
            (c.point - a.center)
                .dot(y)
                .abs()
                .total_cmp(&(c.point - b.center).dot(y).abs())
        })?;
        let p = s.center + x * (side * s.half);
        c.point = p + z * (c.point - p).dot(z);
        c.radius = s.radius;
        centers.insert(f, p);
        let surface = b.add_surface(Surface::Cylinder(c), b.surface(old).sense);
        b.set_face_surface(f, Some(surface), b.face(f).sense);
        b.discard_if_unused(old);
    }
    if centers.len() != 2 * slots.len() {
        return None;
    }
    for e in b.edges().collect::<Vec<_>>() {
        let old = b.edge(e).curve?;
        let sense = b.curve(old).sense;
        let [a, c] = b.edge(e).fins[..] else {
            return None;
        };
        let ends = b.edge_ends(e)?;
        let [u, v] = ends.map(|id| b.position(id));
        let at = |i| centers.get(&b.fin_face(i)).copied();
        match *b.edge_curve(e)?.0 {
            Curve::Circle(mut arc) => {
                let p = at(a).or_else(|| at(c))?;
                arc.centre = p + z * (arc.centre - p).dot(z);
                arc.radius = first.radius;
                let id = b.add_curve(Curve::Circle(arc), sense);
                b.set_edge_curve(e, Some(id));
            }
            Curve::Line(_) => {
                let (Some(p), Some(q)) = (at(a), at(c)) else {
                    continue;
                };
                let gap = (p - q).dot(y).abs() - 2. * first.radius;
                if !(tol::LINEAR..BAND).contains(&gap) {
                    return None;
                }
                b.set_edge_curve(e, None);
                b.set_edge_tolerance(e, Some(gap + tol::LINEAR)).ok()?;
                for (fin, center) in [(a, p), (c, q)] {
                    let shift = y * ((center - u).dot(y).signum() * gap / 2.);
                    let line = Line::through(u + shift, v + shift)?;
                    let id = b.add_curve(Curve::Line(line), b.fin(fin).sense);
                    b.set_fin_curve(fin, Some(id));
                }
                for vertex in ends {
                    // At entry the joint splits the web. At exit the
                    // next cutter meets the already combined endpoint.
                    let point = b.position(vertex);
                    let exit = (point - (u + v) * 0.5).dot(z) > 0.;
                    let shift = if exit && advance != Vec3::ZERO {
                        gap / 4.
                    } else {
                        0.
                    };
                    b.set_vertex_tolerance(vertex, Some(gap / 2. + shift + tol::LINEAR))
                        .ok()?;
                    b.set_point_position(b.vertex(vertex).point, point + advance * shift);
                }
            }
            _ => return None,
        }
        b.discard_if_unused(old);
    }
    check(&b).is_empty().then_some(b)
}
