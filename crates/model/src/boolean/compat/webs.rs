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
                        || (u - v).cross(z).norm() <= tol::LINEAR =>
                {
                    ()
                }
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

// Three equally spaced slots, two webs. Retain the six end arcs,
// meeting halfway across each suppressed web. Refit their radii so
// the shared edges are exact and the outside planes stay fixed.
pub(in crate::boolean) fn slots(
    stock: &Body,
    tools: &[Body],
    options: &BooleanOptions,
) -> Option<Body> {
    if tools.len() != 3 || options.tolerance != tol::LINEAR || !eligible(stock) {
        return None;
    }
    let blank = Block::read(stock)?;
    let mut slots = tools.iter().map(Slot::read).collect::<Option<Vec<_>>>()?;
    let (x, z) = (slots[0].x, slots[0].z);
    let y = z.cross(x);
    slots.sort_by(|a, b| a.center.dot(y).total_cmp(&b.center.dot(y)));
    let s = &slots[1];
    let (a, r, h) = (s.half, s.radius, s.height);
    let pitch = (slots[2].center - s.center).dot(y);
    let gap = pitch - 2. * r;
    if !(tol::LINEAR..7.5e-6).contains(&gap) {
        return None;
    }
    for (slot, i) in slots.iter().zip([-1., 0., 1.]) {
        if (slot.center - s.center - y * (i * pitch)).norm() > tol::LINEAR
            || x.cross(slot.x).norm() > tol::ANGULAR
            || z.cross(slot.z).norm() > tol::ANGULAR
            || !tol::same_length(a, slot.half)
            || !tol::same_length(r, slot.radius)
            || !tol::same_length(h, slot.height)
        {
            return None;
        }
    }
    let offset = s.center - blank.center;
    for (axis, reach) in [(x, a + r + gap), (y, pitch + r), (z, h / 2.)] {
        if !blank
            .normals
            .iter()
            .any(|n| (*n - axis).norm() < tol::ANGULAR)
        {
            return None;
        }
        let margin = blank.extent(stock, axis) - reach;
        if (if axis == z { -margin } else { margin }) <= offset.dot(axis).abs() + BAND {
            return None;
        }
    }
    let p = |u: f64, v: f64| s.center + x * u + y * v - z * (h / 2.);
    let ends = [-pitch - r, -pitch / 2., pitch / 2., pitch + r];
    let mut sides = vec![];
    for sign in [1., -1.] {
        sides.push(Line {
            to: p(sign * a, sign * ends[0]),
        });
        for pair in ends.windows(2) {
            sides.push(Arc {
                to: p(sign * a, sign * pair[1]),
                centre: p(sign * a, sign * (pair[0] + pair[1]) / 2.),
                anticlockwise: true,
            });
        }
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
