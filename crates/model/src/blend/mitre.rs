//! Where two rounds, or two chamfers, turn a corner that no third one joins.
//!
//! At the foot of a square boss, or on the rim of an L at its inward corner,
//! two chosen edges meet with an upright edge that bends the other way. Each
//! one's tool would stop square at the corner and leave a notch between the
//! two. They run on instead until they meet, in the plane that holds the
//! upright and the point where their contact lines cross on the face they
//! share.

use super::{outward, solve, BlendError, Rolled, Shape, FLAT};
use crate::boolean::subtract;
use crate::sweep::{extrude, Profile};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, VertexId};

/// The end of a tool that meets another one at a corner.
pub(crate) struct Mitre {
    /// The corner, a point of the plane the two tools meet in.
    corner: Point3,
    /// Square to that plane, away from the tool.
    normal: Vec3,
    /// How far past the corner the tool has to run to reach it.
    pub(crate) past: f64,
    /// How far from the corner the end of the tool can be.
    wide: f64,
}

impl Mitre {
    /// The tool without what lies beyond the plane.
    pub(crate) fn cut(&self, tool: &Body) -> Result<Body, BlendError> {
        let x = (self.normal.any_perpendicular()).expect("a unit vector has a perpendicular");
        let (x, y) = (x * self.wide, self.normal.cross(x) * self.wide);
        let c = self.corner;
        let outline = Profile::polygon(self.normal, &[c - x - y, c + x - y, c + x + y, c - x + y])?;
        let beyond = extrude(&outline, self.normal * self.wide)?;
        Ok(subtract(tool, &beyond)?)
    }
}

/// A chosen edge, and the steps from it to where its round or chamfer
/// touches its two faces, in their order.
pub(crate) struct Reach<'a> {
    pub(crate) held: &'a Rolled,
    pub(crate) steps: [Vec3; 2],
}

/// How the tool of one edge ends at a vertex where it has to meet the tool
/// of another. `None` where there is no such corner: three planes, two
/// chosen edges alike and a third that bends the other way. `None` too where
/// the two do not come to one point of the upright, as they do not if the
/// walls lean differently.
pub(crate) fn mitre<'a>(
    body: &Body,
    vertex: VertexId,
    own: &Reach,
    others: impl Iterator<Item = Reach<'a>>,
) -> Option<Mitre> {
    let around = body.edges_at(vertex);
    if around.len() != 3 {
        return None;
    }
    let mut met = others.filter(|o| o.held.edge != own.held.edge && around.contains(&o.held.edge));
    let (other, None) = (met.next()?, met.next()) else {
        return None;
    };
    let corner = body.position(vertex);
    let leaving = |held: &Rolled| -> Option<Vec3> {
        let Shape::Straight { ends } = held.shape else {
            return None;
        };
        let far = if ends[0] == vertex { ends[1] } else { ends[0] };
        (corner - body.position(far)).normalized()
    };
    let (a, b) = (own.held, other.held);
    if a.convex != b.convex || a.has_round_wall() || b.has_round_wall() {
        return None;
    }
    let ahead = [leaving(a)?, leaving(b)?];
    let shared = a.faces.iter().position(|f| b.faces.contains(f))?;
    let theirs = b.faces.iter().position(|&f| f == a.faces[shared])?;
    let walls = [a.normals[1 - shared], b.normals[1 - theirs]];
    // The other wall faces back along the edge, so that the corner stands
    // out of a fill, or into what is cut away.
    let side = if a.convex { 1.0 } else { -1.0 };
    if walls[1].dot(ahead[0]) * side >= -FLAT || walls[0].dot(ahead[1]) * side >= -FLAT {
        return None;
    }
    let upright = around.iter().find(|&&e| e != a.edge && e != b.edge)?;
    let ends = body.edge_ends(*upright)?;
    let far = body.position(if ends[0] == vertex { ends[1] } else { ends[0] });
    let up = (far - corner).normalized()?;
    // How far along the upright each wall's contact line meets it. The step
    // across a wall is square to the edge.
    let along_upright = |step: Vec3| step.norm_squared() / step.dot(up);
    let heights = [
        along_upright(own.steps[1 - shared]),
        along_upright(other.steps[1 - theirs]),
    ];
    let near = body.res_linear();
    if !heights.iter().all(|h| h.is_finite() && *h > 0.0)
        || (heights[0] - heights[1]).abs() > near
        || heights[0] >= far.distance(corner) - near
    {
        return None;
    }
    // Where the contact lines cross on the face the two edges share.
    let floor = outward(body, a.faces[shared], corner)?;
    let (s, t) = (own.steps[shared], other.steps[theirs]);
    let inner = solve(
        [s.normalized()?, t.normalized()?, floor],
        [s.norm(), t.norm(), 0.0],
    )?;
    let normal = up.cross(inner).normalized()?;
    let normal = normal * normal.dot(ahead[0]).signum();
    let rate = normal.dot(ahead[0]);
    if rate <= FLAT {
        return None;
    }
    let past = (own.steps.iter()).fold(0.0, |most: f64, step| most.max(-step.dot(normal) / rate));
    let size = own.steps.iter().fold(past, |most, s| most.max(s.norm()));
    Some(Mitre {
        corner,
        normal,
        past: past + 0.25 * size,
        wide: 8.0 * size,
    })
}
