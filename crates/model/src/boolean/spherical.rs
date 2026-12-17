//! Region signatures for circular trims on a sphere. Euclidean and spherical
//! distances have the same nearest boundary point. Its directed edge or vertex
//! sector determines the side, without flattening small cuts into UV chords.
use super::arrange::{Arrangement, Use};
use openkernel_geom::{Curve, Sphere, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::Sense;
use std::f64::consts::TAU;

pub(super) struct Classifier<'a> {
    arrangement: &'a Arrangement,
    sphere: &'a Sphere,
    orientation: Sense,
    loops: &'a [Vec<Use>],
}
impl<'a> Classifier<'a> {
    pub fn new(
        arrangement: &'a Arrangement,
        surface: &'a Surface,
        orientation: Sense,
        loops: &'a [Vec<Use>],
    ) -> Option<Self> {
        let Surface::Sphere(sphere) = surface else {
            return None;
        };
        loops
            .iter()
            .flatten()
            .all(|u| matches!(arrangement.pieces[u.piece].curve.as_ref(), Curve::Circle(_)))
            .then_some(Self {
                arrangement,
                sphere,
                orientation,
                loops,
            })
    }

    fn normal(&self, p: Point3) -> Vec3 {
        (p - self.sphere.centre) / self.sphere.radius * self.orientation.sign()
    }

    fn inside(&self, ring: &[Use], point: Point3) -> Option<bool> {
        // Both uses of a seam cancel: it has no distinct left/right region.
        let boundary: Vec<_> = ring
            .iter()
            .filter(|u| !ring.contains(&u.reversed()))
            .collect();
        let (used, t, _) = boundary
            .iter()
            .map(|&&u| {
                let (t, d) = self.arrangement.pieces[u.piece].nearest(point);
                (u, t, d)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        let piece = &self.arrangement.pieces[used.piece];
        let interval = piece.interval();
        let at_vertex = piece
            .ends
            .filter(|_| t <= interval.low || t >= interval.high)
            .map(|ends| ends[usize::from((t - piece.span.1).abs() < (t - piece.span.0).abs())]);
        let Some(vertex) = at_vertex else {
            let q = piece.curve.point(t);
            let (_, along) = piece.start(used.forward);
            let left = self.normal(q).cross(piece.curve.derivative(t) * along);
            return Some((point - q).dot(left) > 0.);
        };
        let q = self.arrangement.vertices[vertex];
        let normal = self.normal(q);
        let mut outgoing = None;
        let mut incoming = None;
        for &&u in &boundary {
            let p = &self.arrangement.pieces[u.piece];
            let Some(mut ends) = p.ends else {
                continue;
            };
            if !u.forward {
                ends.reverse();
            }
            let (start, along) = p.start(u.forward);
            if ends[0] == vertex
                && outgoing
                    .replace(p.curve.derivative(start) * along)
                    .is_some()
            {
                return None;
            }
            if ends[1] == vertex {
                let (end, back) = p.start(!u.forward);
                if incoming.replace(p.curve.derivative(end) * back).is_some() {
                    return None;
                }
            }
        }
        let outgoing = outgoing?.normalized()?;
        let incoming = incoming?.normalized()?;
        let direction = (point - q - normal * (point - q).dot(normal)).normalized()?;
        let angle = |v: Vec3| {
            normal
                .dot(outgoing.cross(v))
                .atan2(outgoing.dot(v))
                .rem_euclid(TAU)
        };
        Some(angle(direction) < angle(incoming))
    }

    pub fn signature(&self, point: Point3) -> Option<Vec<i32>> {
        self.loops
            .iter()
            .map(|ring| self.inside(ring, point).map(i32::from))
            .collect()
    }

    pub fn left_signature(&self, ring: &[Use]) -> Option<Vec<i32>> {
        for &used in ring {
            let piece = &self.arrangement.pieces[used.piece];
            if ring.contains(&used.reversed()) {
                continue;
            }
            for fraction in [0.419821271948366, 0.718346234, 0.211564879] {
                let t = piece.span.0 + (piece.span.1 - piece.span.0) * fraction;
                let q = piece.curve.point(t);
                let (_, along) = piece.start(used.forward);
                let left = self
                    .normal(q)
                    .cross(piece.curve.derivative(t) * along)
                    .normalized()?;
                // A ball clear of every other piece bounds a path that cannot
                // cross another trim. Restrict the step to that ball.
                let Curve::Circle(circle) = piece.curve.as_ref() else {
                    return None;
                };
                let room = self
                    .loops
                    .iter()
                    .flatten()
                    .filter(|u| u.piece != used.piece)
                    .map(|u| self.arrangement.pieces[u.piece].nearest(q).1)
                    .fold(self.sphere.radius.min(circle.radius), f64::min);
                let step = 0.1 * room;
                // This witness only identifies a topological side. A short
                // trim can be smaller than model resolution; resolution still
                // governs the later physical containment sample. Require the
                // side witness to clear floating-point position uncertainty.
                let roundoff =
                    64. * f64::EPSILON * (self.sphere.centre.norm() + self.sphere.radius);
                if step <= roundoff {
                    continue;
                }
                let p = self.sphere.centre
                    + (q - self.sphere.centre + left * step).normalized()? * self.sphere.radius;
                if self.inside(ring, p) == Some(true) {
                    if let Some(signature) = self.signature(p) {
                        return Some(signature);
                    }
                }
            }
        }
        None
    }
}
