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
    check(&body).is_empty().then_some(body)
}

// A rectangular rib buried in the floor and both end walls of a
// rectangular pocket. Bridge the last short step at the rim, retaining
// the joint outline to distinguish the top of the rib from the rim.
pub(super) fn rib(stock: &Body, tool: &Body, options: &BooleanOptions) -> Option<Body> {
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
        return imprint(&merged, &bridge).ok();
    }
    None
}
