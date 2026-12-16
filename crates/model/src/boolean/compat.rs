//! Opt-in approximations from native synthetic comparisons. The measured
//! feature threshold is separate from the kernel's linear resolution.
mod measure;
mod mesh_measure;
pub use measure::Measurements;
pub use mesh_measure::{MeasurementError, MeshMeasurementModel};
mod pad;
mod rims;
mod webs;
use super::{boolean, BooleanError, BooleanOp, BooleanOptions};
use crate::{copy_under, extrude, Body, Profile};
use openkernel_geom::{Curve, Surface};
use openkernel_math::{tol, Transform, Vec3};
use openkernel_topo::{check, BodyKind, FaceId};
pub(super) use webs::slots;

/// Boolean policy. Existing boolean entry points keep exact mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BooleanMode {
    /// Use the supplied modeling tolerance without feature adjustments.
    #[default]
    Exact,
    /// Approximate selected native Onshape Boolean decisions. May remove
    /// a thin floor, split material or change a boundary. See REFEREE.md.
    ParasolidCompat,
}

// Observed transition for almost coincident *planar* cuts in metres.
// Do not promote this to a point, angular or tangency tolerance.
const BAND: f64 = 1e-5;

impl BooleanMode {
    /// Combine two solids. Unsupported configurations retain exact behavior.
    pub fn apply(
        self,
        a: &Body,
        b: &Body,
        op: BooleanOp,
        options: &BooleanOptions,
    ) -> Result<Body, BooleanError> {
        if self == Self::ParasolidCompat
            && options.tolerance == tol::LINEAR
            && eligible(a)
            && eligible(b)
        {
            let adjusted = match op {
                BooleanOp::Intersect | BooleanOp::Unite => corners(a, b, op, options)
                    .or_else(|| corners(b, a, op, options))
                    .or_else(|| {
                        if op == BooleanOp::Unite {
                            webs::rib(a, b, options).or_else(|| webs::rib(b, a, options))
                        } else {
                            None
                        }
                    }),
                BooleanOp::Subtract => through(a, b)
                    .and_then(|tool| boolean(a, &tool, op, options).ok())
                    .or_else(|| rims::cut(a, b, options)),
            };
            if let Some(body) = adjusted {
                if check(&body).is_empty() {
                    return Ok(body);
                }
            }
        }
        if self == Self::ParasolidCompat
            && op == BooleanOp::Unite
            && options.tolerance == tol::LINEAR
        {
            if let Some(body) =
                webs::continue_ribs(a, b, options).or_else(|| webs::continue_ribs(b, a, options))
            {
                return Ok(body);
            }
        }
        boolean(a, b, op, options)
    }
}

fn standard(b: &Body) -> bool {
    b.kind() == BodyKind::Solid
        && b.res_linear() == tol::LINEAR
        && b.res_size() == tol::SIZE_BOX
        && b.attributes().next().is_none()
}

fn eligible(b: &Body) -> bool {
    standard(b)
        && b.edges().all(|e| b.edge(e).tolerance.is_none())
        && b.vertices().all(|v| b.vertex(v).tolerance.is_none())
        && check(b).is_empty()
}

struct Block {
    center: Vec3,
    normals: Vec<Vec3>,
}

impl Block {
    fn read(b: &Body) -> Option<Self> {
        let c = b.census();
        if (c.faces, c.vertices, c.edges) != (6, 8, 12)
            || !b
                .edges()
                .all(|e| matches!(b.edge_curve(e), Some((Curve::Line(_), _))))
        {
            return None;
        }
        let mut normals = vec![];
        for f in b.faces() {
            let Surface::Plane(_) = b.surface(b.face(f).surface?).def.as_basic()? else {
                return None;
            };
            normals.push(b.face_normal(f, 0., 0.)?);
        }
        for &axis in &normals {
            if normals
                .iter()
                .filter(|&&n| (axis + n).norm() < tol::ANGULAR)
                .count()
                != 1
                || normals
                    .iter()
                    .filter(|&&n| axis.dot(n).abs() < tol::ANGULAR)
                    .count()
                    != 4
            {
                return None;
            }
        }
        let center = b.vertices().fold(Vec3::ZERO, |sum, v| sum + b.position(v)) / 8.;
        Some(Self { center, normals })
    }

    fn extent(&self, b: &Body, n: Vec3) -> f64 {
        b.vertices()
            .map(|v| (b.position(v) - self.center).dot(n))
            .fold(0., f64::max)
    }
}

// Two nested rectangular footprints would share a corner before a
// small relative rotation. Only coalesce the two matching side pairs.
// The opposite sides of the intersection retain the tool's rotation.
fn corners(a: &Body, b: &Body, op: BooleanOp, options: &BooleanOptions) -> Option<Body> {
    let (stock, tool) = (Block::read(a)?, Block::read(b)?);
    let parallel = |v: Vec3| tool.normals.iter().any(|&u| (v - u).norm() <= tol::ANGULAR);
    let z = *stock.normals.iter().find(|&&n| parallel(n))?;
    let x = *stock
        .normals
        .iter()
        .find(|&&n| n.dot(z).abs() < tol::ANGULAR)?;
    let y = z.cross(x);
    let u = *tool.normals.iter().find(|&&n| n.dot(x) > 0.999999)?;
    let v = z.cross(u);
    let delta = tool.center - stock.center;
    let matched = |n: Vec3, m: Vec3| {
        let gap = stock.extent(a, n) - tool.extent(b, m);
        gap > BAND && (gap - delta.dot(n).abs()).abs() <= tol::LINEAR
    };
    if !matched(x, u) || !matched(y, v) {
        return None;
    }
    let (p, q) = (tool.extent(b, u), tool.extent(b, v));
    let (s, c) = (u.dot(y), u.dot(x));
    let travel = p.max(q) * s.abs() + p.min(q) * (1. - c);
    if !(tol::LINEAR..BAND).contains(&travel) || p.min(q) < 10. * BAND {
        return None;
    }
    let (h, k) = (stock.extent(a, z), tool.extent(b, z));
    let dz = delta.dot(z);
    let (low, high) = ((-k).max(-h - dz), k.min(h - dz));
    if high - low <= BAND || dz.abs() <= (h - k).abs() + BAND {
        return None;
    }
    if op == BooleanOp::Unite {
        // A single regular solid cannot keep two inconsistent sides
        // on the same plane. Align the protruding block about its centre.
        let undo = Transform::rotation(tool.center, z, -s.atan2(c))?;
        let merged = boolean(a, &copy_under(b, &undo), op, options).ok()?;
        // The native boundary keeps the two sides of the raised pad
        // separate from the stock even where their supports coincide.
        let base = super::imprint(&merged, a).ok()?;
        let up = z * dz.signum();
        return Some(
            pad::rotate(base.clone(), stock.center + up * h, up, undo.inverse()).unwrap_or(base),
        );
    }
    let (i, j) = (delta.dot(x).signum(), delta.dot(y).signum());
    let origin = tool.center + z * low;
    // Intersect the two stock planes and the two remaining tool planes.
    let pts = [
        origin + (i * p) * x + (j * q) * y,
        origin + ((-i * p - j * q * s) / c) * x + (j * q) * y,
        origin - (i * p) * u - (j * q) * v,
        origin + (i * p) * x + ((-j * q + i * p * s) / c) * y,
    ];
    let mut result = extrude(&Profile::polygon(z, &pts).ok()?, z * (high - low)).ok()?;
    // Keep the supporting lines fixed. On the cap from the tool
    // average the shared corners, and on the cap from the stock
    // average the contacts on each of its two sides.
    let (tool_end, stock_end) = if dz < 0. { (high, low) } else { (low, high) };
    for (index, end, offset) in [
        (0, tool_end, (i * p) * u + (j * q) * v),
        (1, stock_end, (-i * p) * u + (j * q) * v),
        (3, stock_end, (i * p) * u - (j * q) * v),
    ] {
        let corner = pts[index] + z * (end - low);
        let vertex = result
            .vertices()
            .find(|&v| result.position(v).distance(corner) < tol::LINEAR)?;
        let middle = corner.lerp(tool.center + z * end + offset, 0.5);
        result
            .set_vertex_tolerance(vertex, Some(corner.distance(middle) + tol::LINEAR))
            .ok()?;
        result.set_point_position(result.vertex(vertex).point, middle);
    }
    Some(result)
}

// Extend a flat cutter end to an almost coincident exit face. Require
// a prismatic cutter crossing the opposite side of a rectangular stock.
fn through(stock: &Body, tool: &Body) -> Option<Body> {
    let block = Block::read(stock)?;
    for f in tool.faces() {
        let Surface::Plane(p) = tool.surface(tool.face(f).surface?).def.as_basic()? else {
            continue;
        };
        let n = tool.face_normal(f, 0., 0.)?;
        if !block
            .normals
            .iter()
            .any(|&axis| (n - axis).norm() < tol::ANGULAR)
        {
            continue;
        }
        let half = block.extent(stock, n);
        let gap = half - (p.point - block.center).dot(n);
        if !(tol::LINEAR..=BAND).contains(&gap) {
            continue;
        }
        if let Some(extension) = extend_flat(tool, f, n, gap, block.center, half) {
            return crate::unite(tool, &extension).ok();
        }
    }
    None
}

fn extend_flat(tool: &Body, f: FaceId, n: Vec3, gap: f64, center: Vec3, half: f64) -> Option<Body> {
    let [boundary] = tool.face(f).loops.as_slice() else {
        return None;
    };
    let fins = tool.loop_(*boundary).fins();
    if fins.len() != 4
        || !tool
            .edges()
            .all(|e| matches!(tool.edge_curve(e), Some((Curve::Line(_), _))))
    {
        return None;
    }
    let mut points = Vec::new();
    for &fin in fins {
        points.push(tool.position(tool.fin_start_vertex(fin)?));
    }
    if !tool
        .vertices()
        .any(|v| (tool.position(v) - center).dot(n) < -half - tol::LINEAR)
        || tool
            .vertices()
            .any(|v| (tool.position(v) - center).dot(n) > half - gap + tol::LINEAR)
    {
        return None;
    }
    for face in tool.faces() {
        let Surface::Plane(p) = tool.surface(tool.face(face).surface?).def.as_basic()? else {
            return None;
        };
        if p.normal.dot(n).abs() > tol::ANGULAR && p.normal.cross(n).norm() > tol::ANGULAR {
            return None;
        }
    }
    extrude(&Profile::polygon(n, &points).ok()?, n * (gap + BAND)).ok()
}

// A cutter made only of complete circular sections. Keep track of
// every axial step so an exit adjustment cannot move a different
// shoulder inside the stock.
struct RoundTool {
    planes: Vec<f64>,
    axis: Vec3,
    origin: Vec3,
    radius: f64,
}

impl RoundTool {
    fn read(tool: &Body) -> Option<Self> {
        let mut rings = Vec::new();
        for edge in tool.edges() {
            let (Curve::Circle(c), _) = tool.edge_curve(edge)? else {
                return None;
            };
            if tool.edge_ends(edge).is_some() {
                return None;
            }
            rings.push(c);
        }
        let first = rings.first()?;
        let axis = first.normal;
        let mut planes = Vec::new();
        for f in tool.faces() {
            match tool.surface(tool.face(f).surface?).def.as_basic()? {
                Surface::Plane(p) if p.normal.cross(axis).norm() < tol::ANGULAR => {
                    planes.push(p.point.dot(axis))
                }
                Surface::Cylinder(c) if c.axis.cross(axis).norm() < tol::ANGULAR => (),
                _ => return None,
            }
        }
        Some(Self {
            planes,
            axis,
            origin: first.centre,
            radius: first.radius,
        })
    }
}

// Move a recessed annular floor through a planar end. Only the
// qualifying shoulder may lie inside the axial interval.
fn round_exit(stock: &Body, tool: &Body) -> Option<Body> {
    let cutter = RoundTool::read(tool)?;
    let n = cutter.axis;
    let (lo, hi) = if let Some(block) = Block::read(stock) {
        if !block.normals.iter().any(|&m| (m - n).norm() < tol::ANGULAR) {
            return None;
        }
        let h = block.extent(stock, n);
        (block.center.dot(n) - h, block.center.dot(n) + h)
    } else {
        let blank = RoundTool::read(stock)?;
        if blank.axis.cross(n).norm() > tol::ANGULAR
            || blank.planes.len() != 2
            || stock.faces().count() != 3
        {
            return None;
        }
        let a = blank.planes[0] * blank.axis.dot(n);
        let b = blank.planes[1] * blank.axis.dot(n);
        (a.min(b), a.max(b))
    };
    if hi - lo < 10. * BAND {
        return None;
    }
    // On an annular shoulder the two nested rims compete. Besides the
    // measured 9 to 9.9 micron exit transition, bound the step
    // relative to the tighter rim.
    // Cached split transitions bracket this ratio between 0.00046
    // and 0.00061. This guard only applies to concentric annuli.
    let mut band = BAND;
    if cutter.planes.len() == 2 && tool.faces().count() == 4 {
        let mut radii = tool
            .edges()
            .map(|e| match tool.edge_curve(e)?.0 {
                Curve::Circle(c) if (c.centre - cutter.origin).cross(n).norm() < tol::LINEAR => {
                    Some(c.radius)
                }
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        radii.sort_by(f64::total_cmp);
        if let [a, b, c, d] = radii[..] {
            if tol::same_length(a, b) && tol::same_length(c, d) && c - a > BAND {
                band = 9.5e-6_f64.min(5e-4 * a);
            }
        }
    }
    for sign in [-1., 1.] {
        let end = if sign < 0. { -lo } else { hi };
        let far = if sign < 0. { -hi } else { lo };
        let heights = || cutter.planes.iter().map(|p| sign * p);
        let close = |z| (tol::LINEAR..band).contains(&(end - z));
        if heights().any(close)
            && heights().any(|z| z < far - tol::LINEAR)
            && heights().all(|z| close(z) || z < far - tol::LINEAR || z > end + 2. * BAND)
        {
            // Keep the other end of the cutter beyond the stock even
            // when the original overrun there is smaller than the gap.
            let shift = Transform::translation((sign * 2. * BAND) * n);
            return crate::unite(tool, &copy_under(tool, &shift)).ok();
        }
    }
    None
}

// A through drill can consume an almost equal raised cylindrical post.
// Preserve the drill radius below the shoulder. A tangent or offset
// drill has no such relationship, even with a much smaller gap.
fn drilled_post(stock: &Body, tool: &Body) -> Option<Body> {
    let bit = RoundTool::read(tool)?;
    let c = stock.census();
    if tool.faces().count() != 3
        || bit.planes.len() != 2
        || (c.faces, c.edges, c.vertices) != (8, 14, 8)
    {
        return None;
    }
    let mut walls = 0;
    for f in stock.faces() {
        match stock.surface(stock.face(f).surface?).def.as_basic()? {
            Surface::Cylinder(c) if c.axis.cross(bit.axis).norm() < tol::ANGULAR => walls += 1,
            Surface::Plane(_) => (),
            _ => return None,
        }
    }
    if walls != 1 {
        return None;
    }
    let mut rings = vec![];
    for edge in stock.edges() {
        if let (Curve::Circle(rim), _) = stock.edge_curve(edge)? {
            if stock.edge_ends(edge).is_some()
                || rim.normal.cross(bit.axis).norm() > tol::ANGULAR
                || (rim.centre - bit.origin).cross(bit.axis).norm() > tol::LINEAR
                // A radial annulus survived 9 µm in the cached sweep.
                || !(tol::LINEAR..8.5e-6).contains(&(rim.radius - bit.radius))
            {
                return None;
            }
            let cap = stock.faces_of_edge(edge).into_iter().find(|&f| {
                stock.face(f).loops.len() == 1
                    && stock.face(f).surface.is_some_and(|sid| {
                        matches!(stock.surface(sid).def.as_basic(), Some(Surface::Plane(_)))
                    })
            });
            rings.push((rim, cap));
        }
    }
    if rings.len() != 2 {
        return None;
    }
    let (top, face) = *rings.iter().find(|(_, f)| f.is_some())?;
    let (bottom, _) = *rings.iter().find(|(_, f)| f.is_none())?;
    if (top.radius - bottom.radius).abs() > tol::LINEAR {
        return None;
    }
    let axis = stock.face_normal(face?, 0., 0.)?;
    let height = (top.centre - bottom.centre).dot(axis);
    let (a, b) = (
        bit.planes[0] * axis.dot(bit.axis),
        bit.planes[1] * axis.dot(bit.axis),
    );
    if height <= BAND
        || a.max(b) <= top.centre.dot(axis) + BAND
        || stock.vertices().any(|v| {
            stock.position(v).dot(axis) <= a.min(b) + BAND
                || (stock.position(v) - bottom.centre).dot(axis) > tol::LINEAR
        })
    {
        return None;
    }
    let frame = openkernel_math::Frame::from_z(bottom.centre, axis)?;
    crate::cylinder(&frame, top.radius, height + BAND).ok()
}
