//! Radius laws measured on the original rail between the cap stations.
use super::{round, BlendError, Failure};
use openkernel_geom::Curve;
use openkernel_topo::{Body, BodyKind, EdgeId, VertexId};
use std::collections::{BTreeMap, BTreeSet};

/// Round a complete compatible network with a radius at each edge endpoint.
/// Endpoint order is `Body::edge_ends`; all edges at a vertex must agree on
/// its radius. Between caps the radius follows a quintic smoothstep in original
/// rail arc length, with zero first and second derivatives at both caps.
/// Supports may be planar or curved. Selected rails must have the same
/// convexity at each vertex and admit a common tangent ball. Two selected
/// rails may also continue across one unselected G1 support seam. Uniform
/// constant radii additionally support mixed trivalent corners and splitting
/// convex polyhedral vertices, as in [`super::super::blend_edges`].
/// The input is unchanged on failure.
pub fn blend_variable_network(
    body: &Body,
    rounds: &[(EdgeId, [f64; 2])],
) -> Result<Body, BlendError> {
    let mut radii = Radii {
        vertices: BTreeMap::new(),
        edges: BTreeMap::new(),
    };
    for &(edge, mut values) in rounds {
        let ends = validate(body, edge)?;
        for (i, v) in ends.into_iter().enumerate() {
            valid_radius(values[i])?;
            let held = *radii.vertices.entry(v).or_insert(values[i]);
            if (held - values[i]).abs() > 32. * f64::EPSILON * held.max(values[i]) {
                return Err(BlendError::Unsupported(
                    edge,
                    "incident endpoint radii disagree",
                ));
            }
            values[i] = held;
        }
        if radii.edges.insert(edge, Law::ends(values)).is_some() {
            return Err(BlendError::Unsupported(edge, "duplicate network edge"));
        }
    }
    apply(body, radii)
}

/// Round a complete compatible network with per-edge nominal radii and shared
/// spherical caps. Each cap uses the largest incident radius. A quintic radius
/// transition reaches the nominal edge radius over `setback` units of original
/// rail arc length from the cap station; the central portion is constant.
/// Overlapping transitions or singular ball envelopes reject the transaction.
/// This is a variable-radius setback construction, not an unequal-radius
/// constant-strip corner patch. Same support/topology rules as
/// [`blend_variable_network`]. The input is unchanged on failure.
pub fn blend_setback_network(
    body: &Body,
    rounds: &[(EdgeId, f64)],
    setback: f64,
) -> Result<Body, BlendError> {
    if !setback.is_finite() || setback <= 0. {
        return Err(BlendError::BadSetback);
    }
    let mut radii = Radii {
        vertices: BTreeMap::new(),
        edges: BTreeMap::new(),
    };
    for &(e, r) in rounds {
        let ends = validate(body, e)?;
        valid_radius(r)?;
        if radii.edges.insert(e, Law::Constant(r)).is_some() {
            return Err(BlendError::Unsupported(e, "duplicate network edge"));
        }
        for v in ends {
            radii
                .vertices
                .entry(v)
                .and_modify(|old| *old = old.max(r))
                .or_insert(r);
        }
    }
    for (&e, law) in &mut radii.edges {
        let Law::Constant(middle) = *law else {
            unreachable!()
        };
        let ends = body.edge_ends(e).unwrap().map(|v| radii.vertices[&v]);
        if ends != [middle; 2] {
            *law = Law::Setback {
                ends,
                middle,
                distance: setback,
            };
        }
    }
    apply(body, radii)
}
fn valid_radius(r: f64) -> Result<(), BlendError> {
    if !r.is_finite() || r <= 0. {
        Err(BlendError::BadRadius)
    } else {
        Ok(())
    }
}
fn validate(body: &Body, e: EdgeId) -> Result<[VertexId; 2], BlendError> {
    if !body.contains(e) {
        return Err(BlendError::NotAnEdge(e));
    }
    let edge = body.edge(e);
    if body.kind() != BodyKind::Solid
        || edge.tolerance.is_some()
        || edge.fins.len() != 2
        || edge.curve.is_none()
    {
        return Err(BlendError::Unsupported(
            e,
            "accurate solid network required",
        ));
    }
    edge.ends
        .filter(|ends| {
            ends[0] != ends[1] && ends.iter().all(|&v| body.vertex(v).tolerance.is_none())
        })
        .ok_or(BlendError::Unsupported(e, "accurate open rail required"))
}
fn apply(body: &Body, radii: Radii) -> Result<Body, BlendError> {
    let Some(&edge) = radii.edges.keys().next() else {
        return Ok(body.clone());
    };
    if let Some(radius) = radii.edges.values().next().and_then(|law| {
        if let Law::Constant(r) = law {
            Some(*r)
        } else {
            None
        }
    }) {
        if radii
            .edges
            .values()
            .all(|law| matches!(law,Law::Constant(r) if *r==radius))
        {
            if let Some(result) =
                super::try_round(body, &radii.edges.keys().copied().collect(), radius)
            {
                return result;
            }
        }
    }
    round(body, &radii).map_err(|e| match e {
        Failure::Overflow => BlendError::TooLarge(edge),
        Failure::Unsupported(why) => BlendError::Unsupported(edge, why),
    })
}
pub(super) struct Radii {
    pub vertices: BTreeMap<VertexId, f64>,
    pub edges: BTreeMap<EdgeId, Law>,
}
impl Radii {
    pub fn constant(body: &Body, edges: &BTreeSet<EdgeId>, r: f64) -> Self {
        Self {
            vertices: edges
                .iter()
                .flat_map(|&e| body.edge_ends(e).unwrap())
                .map(|v| (v, r))
                .collect(),
            edges: edges.iter().map(|&e| (e, Law::Constant(r))).collect(),
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum Law {
    Constant(f64),
    Ends([f64; 2]),
    Setback {
        ends: [f64; 2],
        middle: f64,
        distance: f64,
    },
}
fn smooth(a: f64, b: f64, s: f64, length: f64) -> (f64, f64) {
    let x = (s / length).clamp(0., 1.);
    let q = x.powi(3) * (10. + x * (-15. + 6. * x));
    (
        a + (b - a) * q,
        (b - a) * 30. * x.powi(2) * (1. - x).powi(2) / length,
    )
}
impl Law {
    fn ends(ends: [f64; 2]) -> Self {
        if ends[0] == ends[1] {
            Self::Constant(ends[0])
        } else {
            Self::Ends(ends)
        }
    }
    pub fn at(self, s: f64, total: f64) -> (f64, f64) {
        match self {
            Self::Constant(r) => (r, 0.),
            Self::Ends([a, b]) => smooth(a, b, s, total),
            Self::Setback {
                ends: [a, b],
                middle,
                distance,
            } => {
                if a != middle && s < distance {
                    smooth(a, middle, s, distance)
                } else if b != middle && s > total - distance {
                    smooth(middle, b, s - (total - distance), distance)
                } else {
                    (middle, 0.)
                }
            }
        }
    }
    pub fn breaks(self, total: f64) -> Vec<f64> {
        let mut out = Vec::new();
        if let Self::Setback {
            ends,
            middle,
            distance,
        } = self
        {
            if ends[0] != middle {
                out.push(distance);
            }
            if ends[1] != middle {
                out.push(total - distance);
            }
        }
        out
    }
    pub fn check(self, total: f64) -> Result<(), Failure> {
        if !total.is_finite() || total <= 0. {
            return Err(Failure::Overflow);
        }
        if let Self::Setback {
            ends,
            middle,
            distance,
        } = self
        {
            let count = ends.iter().filter(|&&r| r != middle).count() as f64;
            if distance * count >= total {
                return Err(Failure::Overflow);
            }
        }
        Ok(())
    }
}
/// Integrate separately within each rail chart, never across a speed jump.
pub(super) struct Measure<'a> {
    curve: &'a Curve,
    cuts: Vec<f64>,
    lengths: Vec<f64>,
    reverse: bool,
    pub total: f64,
}
impl<'a> Measure<'a> {
    pub fn new(curve: &'a Curve, ends: [f64; 2], cuts: &[f64]) -> Self {
        let mut cuts = cuts.to_vec();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let mut lengths = vec![0.];
        for span in cuts.windows(2) {
            lengths.push(
                lengths.last().unwrap()
                    + super::super::variable::arc_length(
                        |t| curve.derivative(span[0] + t).norm(),
                        span[1] - span[0],
                    ),
            );
        }
        let total = *lengths.last().unwrap();
        Self {
            curve,
            cuts,
            lengths,
            total,
            reverse: ends[1] < ends[0],
        }
    }
    pub fn at(&self, t: f64) -> f64 {
        let i = self
            .cuts
            .partition_point(|&c| c <= t)
            .saturating_sub(1)
            .min(self.cuts.len() - 2);
        let length = self.lengths[i]
            + super::super::variable::arc_length(
                |s| self.curve.derivative(self.cuts[i] + s).norm(),
                t - self.cuts[i],
            );
        if self.reverse {
            self.total - length
        } else {
            length
        }
    }
}
