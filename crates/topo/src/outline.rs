//! The boundary of a face drawn in the parameter space of its surface.
//!
//! A [`FaceOutline`] holds each loop of a face as a closed polyline of
//! `(u, v)` points. It answers the two questions the rest of the kernel asks
//! of a trimmed face: is this parameter point inside the face, and do the
//! loops bound one region that lies on their left?
//!
//! Outline coordinates are normalised so that the face is always on the
//! left of its loops: where the face normal opposes the natural normal of
//! the surface, `u` is negated. Periodic parameters are unwrapped, so a loop
//! that runs round a cylinder ends one period away from where it starts.

mod sheet_chart;

use crate::body::Body;
use crate::entity::{EdgeId, FaceId, FinId, LoopId, Sense};
use openkernel_geom::{Curve, Surface};
use openkernel_math::Point3;

/// A polyline that stands in for an edge, from its start to its end.
///
/// A closed or ring edge repeats its first point at the end.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgePolyline {
    /// The curve parameter of each point.
    pub parameters: Vec<f64>,
    pub points: Vec<Point3>,
}

/// One point of a loop polyline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlinePoint {
    /// Outline coordinates: `(±u, v)`, unwrapped. See [`FaceOutline::surface_uv`].
    pub uv: [f64; 2],
    /// The fin the point was sampled along.
    pub fin: FinId,
    /// The edge of that fin.
    pub edge: EdgeId,
    /// The index of the point in the edge's polyline.
    pub index: usize,
    /// True when the segment from this point to the next lies along a pole
    /// of the surface, so is a single point in space.
    pub pole_run: bool,
}

/// One loop of a face as a closed polyline.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineLoop {
    pub loop_id: LoopId,
    /// The points in loop order. The polyline closes from the last point to
    /// the first point shifted by `winding` periods.
    pub points: Vec<OutlinePoint>,
    /// How many periods of `u` and of `v` the loop advances in one circuit.
    pub winding: [i32; 2],
    /// The least and the greatest `u` and `v` of the points.
    extent: [[f64; 2]; 2],
    left: Option<[f64; 2]>,
}

/// The loops of a face in the parameter space of its surface.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceOutline {
    pub face: FaceId,
    pub loops: Vec<OutlineLoop>,
    /// The periods of the outline's `u` and `v`.
    pub periods: [Option<f64>; 2],
    /// Whether outline `u` is the negative of the surface's `u`.
    pub u_negated: bool,
    /// Every boundary edge is used once in each direction on this face.
    /// On a doubly periodic surface these cuts leave the whole surface.
    pub seams_only: bool,
    /// The values of `v` at which the surface closes to a point, at the low
    /// end and the high end of its range.
    pub poles: [Option<f64>; 2],
    /// Which ends of the `u` and `v` ranges, low then high, the surface
    /// carries on beyond: a face that reaches one is unbounded or runs off
    /// its surface.
    open_ends: [[bool; 2]; 2],
    /// A point just to the left of a loop, so inside the face.
    reference: Option<[f64; 2]>,
}

/// Why the loops of a face do not bound it properly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineFault {
    /// Going by this loop, the face lies where another loop says it does not.
    Inconsistent(LoopId),
    /// The region on the left of the loops is not bounded by them: they run
    /// the wrong way round or some are missing.
    Unbounded,
}

/// An end of the `v` range where the surface closes to a point.
#[derive(Clone, Copy, PartialEq)]
enum Pole {
    Low,
    High,
}

struct Sample {
    uv: (f64, f64),
    pole: Option<Pole>,
    fin: FinId,
    edge: EdgeId,
    index: usize,
}

impl Body {
    /// A polyline along an edge whose chords stay within `chord` of the
    /// curve and turn by at most `max_angle` radians from one to the next.
    ///
    /// Returns `None` for an edge with no curve of its own or with an
    /// unbounded interval.
    pub fn edge_polyline(&self, edge: EdgeId, chord: f64, max_angle: f64) -> Option<EdgePolyline> {
        self.edge_polyline_of(edge, chord, max_angle, 1)
    }

    /// A polyline along an edge as by [`Body::edge_polyline`], of at least
    /// `least` segments: for a caller that knows of something the edge
    /// must follow more closely than its own curve asks, such as the bend
    /// of the faces beside it.
    pub fn edge_polyline_of(
        &self,
        edge: EdgeId,
        chord: f64,
        max_angle: f64,
        least: usize,
    ) -> Option<EdgePolyline> {
        let (curve, _) = self.edge_curve(edge)?;
        self.draw_trace(
            edge,
            curve,
            self.edge_interval(edge)?,
            chord,
            max_angle,
            least,
        )
    }

    /// Sample a tolerant edge's own face trace in fin order. Its interval
    /// and parameterization may differ from those of the edge's first fin.
    pub fn fin_polyline(&self, fin: FinId, chord: f64, max_angle: f64) -> Option<EdgePolyline> {
        let (curve, _) = self.fin_curve(fin)?;
        self.draw_trace(
            self.fin(fin).edge,
            curve,
            self.fin_interval(fin)?,
            chord,
            max_angle,
            1,
        )
    }

    fn draw_trace(
        &self,
        edge: EdgeId,
        curve: &Curve,
        interval: crate::EdgeInterval,
        chord: f64,
        max_angle: f64,
        least: usize,
    ) -> Option<EdgePolyline> {
        const PROBES: usize = 33;
        const MOST_SEGMENTS: f64 = 100_000.0;
        let span = (interval.end - interval.start).abs();
        if !span.is_finite() {
            return None;
        }
        // A chord of parameter length h strays about |C″| h² / 8 from the
        // curve, and the tangent turns by about |C′ × C″| / |C′|² · h.
        let mut segments: f64 = 1.0;
        // A straight line needs one segment whatever is asked of it.
        let probes = match curve {
            Curve::Line(_) => 0,
            // The turning rate of a circle in radians is exactly one.
            // Derivative roundoff at an integer segment count can give
            // concentric rings different grids, crossing on thin walls.
            Curve::Circle(c) => {
                for needed in [span / max_angle, span * (c.radius / (8.0 * chord)).sqrt()] {
                    if needed.is_finite() {
                        segments = segments.max(needed.ceil());
                    }
                }
                0
            }
            _ => PROBES,
        };
        for i in 0..probes {
            let d = curve.derivs(interval.at(i as f64 / (PROBES - 1) as f64));
            let for_chord = span * (d.d2.norm() / (8.0 * chord)).sqrt();
            let speed_squared = d.d1.norm_squared();
            let for_angle = if speed_squared > 0.0 {
                span * d.d1.cross(d.d2).norm() / speed_squared / max_angle
            } else {
                0.0
            };
            for needed in [for_chord, for_angle] {
                if needed.is_finite() {
                    segments = segments.max(needed.ceil());
                }
            }
        }
        let closed = self
            .edge(edge)
            .ends
            .map_or(true, |[start, end]| start == end);
        // A shallow arc and its closing chord can otherwise become the
        // same segment. Keep a point off the chord in two-edge loops,
        // even when the whole arc fits the requested angular tolerance.
        let lens = !closed
            && segments == 1.
            && !matches!(curve, Curve::Line(_))
            && self
                .edge(edge)
                .fins
                .iter()
                .any(|&fin| self.loop_(self.fin(fin).loop_id).fins().len() == 2);
        let least = (least as f64).max(if closed {
            3.0
        } else if lens {
            2.0
        } else {
            1.0
        });
        let n = segments.clamp(least.min(MOST_SEGMENTS), MOST_SEGMENTS) as usize;
        let mut parameters: Vec<f64> = (0..=n).map(|i| interval.at(i as f64 / n as f64)).collect();
        let (low, high) = (
            interval.start.min(interval.end),
            interval.start.max(interval.end),
        );
        // Every copy of a parameter of a periodic curve inside the edge.
        let within = |t: f64, period: Option<f64>| {
            let turns = period.map_or(0.0, |period| ((low - t) / period).ceil());
            let first = t + turns * period.unwrap_or(0.0);
            [Some(first), period.map(|period| first + period)]
                .into_iter()
                .flatten()
                .filter(move |&t| t > low && t < high)
        };
        // The curve is smooth only between its breaks, so the polyline
        // stops at each of them: whatever is integrated along a segment
        // is then smooth.
        let (breaks, period) = curve.breaks();
        let mut stops: Vec<f64> = breaks.iter().flat_map(|&t| within(t, period)).collect();
        // It stops as well where the edge goes through a pole of a face
        // beside it, where the parameters of that face's surface jump:
        // the outline of the face needs a point there to turn at.
        for &fin in &self.edge(edge).fins {
            let face = self.loop_(self.fin(fin).loop_id).face;
            let beside = (self.face(face).surface).and_then(|s| self.surface(s).def.as_basic());
            let Some(surface) = beside else { continue };
            for pole in poles(surface).into_iter().flatten() {
                let at = surface.point(0.0, pole);
                let t = curve.parameter_of(at);
                if curve.point(t).distance(at) <= self.res_linear() {
                    stops.extend(within(t, curve.range().period()));
                }
            }
        }
        if !stops.is_empty() {
            stops.extend([low, high]);
            stops.sort_by(f64::total_cmp);
            // Breaks all but on an end, or on each other, are left out: the
            // ends stay exactly where the interval puts them.
            let apart = 1e-6 * (high - low);
            stops.retain(|&t| t == low || t == high || (t - low > apart && high - t > apart));
            stops.dedup_by(|b, a| *b != high && (*b - *a).abs() <= apart);
            stops.dedup();
            // Between breaks, as many steps as the curve needs.
            let mut fine = vec![low];
            for pair in stops.windows(2) {
                let steps = (n as f64 * (pair[1] - pair[0]) / (high - low))
                    .ceil()
                    .max(1.0) as usize;
                fine.extend(
                    (1..=steps).map(|i| pair[0] + (pair[1] - pair[0]) * i as f64 / steps as f64),
                );
            }
            let last = fine.len() - 1;
            fine[last] = high;
            let mut stops = fine;
            if interval.end < interval.start {
                stops.reverse();
            }
            parameters = stops;
        }
        let mut points: Vec<Point3> = parameters.iter().map(|&t| curve.point(t)).collect();
        if closed {
            let last = points.len() - 1;
            points[last] = points[0];
        }
        Some(EdgePolyline { parameters, points })
    }

    /// The outline of a face, with its edges sampled as by
    /// [`Body::edge_polyline`].
    ///
    /// Returns `None` if the face has no surface or one of its edges has no
    /// curve of its own.
    pub fn face_outline(&self, face: FaceId, chord: f64, max_angle: f64) -> Option<FaceOutline> {
        let mut polylines = std::collections::BTreeMap::new();
        for &loop_id in &self.face(face).loops {
            for &fin in self.loop_(loop_id).fins() {
                let edge = self.fin(fin).edge;
                if let std::collections::btree_map::Entry::Vacant(slot) = polylines.entry(edge) {
                    slot.insert(self.edge_polyline(edge, chord, max_angle)?);
                }
            }
        }
        self.face_outline_from(face, |edge| polylines.get(&edge))
    }

    /// A sphere frame adapted to complete circular trims. A caller
    /// using the stored UV coordinates must retain the original frame.
    pub fn ring_sphere(&self, face: FaceId) -> Option<openkernel_geom::Sphere> {
        let face = self.face(face);
        let Surface::Sphere(s) = self.surface(face.surface?).def.as_basic()? else {
            return None;
        };
        let circle = |id| {
            let &[fin] = self.loop_(id).fins() else {
                return None;
            };
            let edge = self.fin(fin).edge;
            match self.edge_curve(edge)? {
                (Curve::Circle(rim), _) if self.edge_ends(edge).is_none() => Some(rim),
                _ => None,
            }
        };
        let rims: Vec<_> = face
            .loops
            .iter()
            .copied()
            .map(circle)
            .collect::<Option<_>>()?;
        s.frame_for_rims(&rims)
    }

    /// Trace a face for measurement or meshing. Keep the parameter
    /// space paired with its surface: the original sphere poles can
    /// lie on a rim, even on a regular spherical band.
    pub fn face_chart_from<'a>(
        &self,
        face: FaceId,
        polyline: impl Fn(EdgeId) -> Option<&'a EdgePolyline>,
    ) -> Option<(std::borrow::Cow<'_, Surface>, FaceOutline)> {
        self.face_chart_from_fins(face, |_, edge| polyline(edge))
    }

    /// Trace a face using a separate boundary polyline for each fin.
    ///
    /// Most edges have one exact curve shared by all of their fins. A tolerant
    /// edge can retain a different curve on each adjacent face, in which case
    /// the fin is the identity of the boundary being traced.
    pub fn face_chart_from_fins<'a>(
        &self,
        face: FaceId,
        polyline: impl Fn(FinId, EdgeId) -> Option<&'a EdgePolyline>,
    ) -> Option<(std::borrow::Cow<'_, Surface>, FaceOutline)> {
        use std::borrow::Cow;
        let stored = self.surface(self.face(face).surface?).def.as_basic()?;
        let surface = match self.ring_sphere(face) {
            Some(s) => Cow::Owned(Surface::Sphere(s)),
            None => match polar_spline_chart(stored) {
                Some(s) => Cow::Owned(s),
                None => Cow::Borrowed(stored),
            },
        };
        let outline = self.outline_in(face, &surface, polyline)?;
        Some((surface, outline))
    }

    /// A boundary chart paired with its support, including periodic spline
    /// caps whose collapsed boundary is a pole. Stored UV coordinates stay fixed.
    pub fn face_chart(
        &self,
        face: FaceId,
        chord: f64,
        max_angle: f64,
    ) -> Option<(std::borrow::Cow<'_, Surface>, FaceOutline)> {
        let mut lines = std::collections::BTreeMap::new();
        for &lp in &self.face(face).loops {
            for &fin in self.loop_(lp).fins() {
                let edge = self.fin(fin).edge;
                if let std::collections::btree_map::Entry::Vacant(slot) = lines.entry(edge) {
                    slot.insert(self.edge_polyline(edge, chord, max_angle)?);
                }
            }
        }
        self.face_chart_from(face, |edge| lines.get(&edge))
    }

    /// The outline of a face from polylines of its edges that the caller
    /// already has, so that neighbouring faces can share them.
    pub fn face_outline_from<'a>(
        &self,
        face: FaceId,
        polyline: impl Fn(EdgeId) -> Option<&'a EdgePolyline>,
    ) -> Option<FaceOutline> {
        self.face_outline_from_fins(face, |_, edge| polyline(edge))
    }

    /// Trace a face from per-fin polylines already computed by the caller.
    pub fn face_outline_from_fins<'a>(
        &self,
        face: FaceId,
        polyline: impl Fn(FinId, EdgeId) -> Option<&'a EdgePolyline>,
    ) -> Option<FaceOutline> {
        let surface = self.surface(self.face(face).surface?).def.as_basic()?;
        self.outline_in(face, surface, polyline)
    }

    fn outline_in<'a>(
        &self,
        face: FaceId,
        surface: &Surface,
        polyline: impl Fn(FinId, EdgeId) -> Option<&'a EdgePolyline>,
    ) -> Option<FaceOutline> {
        let u_negated = self.face_orientation(face)? == Sense::Negative;
        let periods = [surface.u_range().period(), surface.v_range().period()];
        let poles = poles(surface);
        let mut balance = std::collections::BTreeMap::<EdgeId, i32>::new();
        for &l in &self.face(face).loops {
            for &f in self.loop_(l).fins() {
                let fin = self.fin(f);
                *balance.entry(fin.edge).or_default() +=
                    if fin.sense.is_positive() { 1 } else { -1 };
            }
        }
        let mut outline = FaceOutline {
            face,
            loops: Vec::new(),
            periods,
            u_negated,
            seams_only: !balance.is_empty() && balance.values().all(|&n| n == 0),
            poles,
            open_ends: open_ends(surface, poles),
            reference: None,
        };
        // A cut can occur twice on this face, once in each direction.
        // Inverting a spline independently from opposite starting guesses
        // can move the two traces past the left-point nudge. Share their
        // raw parameters and let each loop unwrap them in its own order.
        let mut shared = std::collections::BTreeMap::new();
        // A torus with no hole closes to the same point at both ends of
        // its tube: which end a loop is at there is the end it came by.
        let poles_meet = match poles {
            [Some(low), Some(high)] => {
                surface.point(0.0, low).distance(surface.point(0.0, high)) <= self.res_linear()
            }
            _ => false,
        };
        for &loop_id in &self.face(face).loops {
            let mut samples: Vec<Sample> = Vec::new();
            for &fin_id in self.loop_(loop_id).fins() {
                let fin = self.fin(fin_id);
                let line = polyline(fin_id, fin.edge)?;
                let last = line.points.len() - 1;
                let repeated = matches!(surface, Surface::Nurbs(_))
                    // Opposite uses of an accurate edge share a parameter
                    // sample grid. Tolerant fins can have different curves
                    // and sample counts, so they must choose branches alone.
                    && self.fin(fin_id).curve.is_none()
                    && self
                        .edge(fin.edge)
                        .fins
                        .iter()
                        .any(|&other| {
                            other != fin_id
                                && self.fin_face(other) == face
                                && self.fin(other).curve.is_none()
                        });
                let mut cache = repeated.then(|| {
                    shared
                        .entry(fin.edge)
                        .or_insert_with(|| vec![None; last + 1])
                });
                // Leave out each fin's last point: it is the next fin's first.
                for step in 0..last {
                    let index = if fin.sense.is_positive() {
                        step
                    } else {
                        last - step
                    };
                    let point = line.points[index];
                    // The points before this one on the same edge say
                    // roughly where it is: on the parabola through the
                    // last three, the line through the last two, or at
                    // the last, unless they step over a seam.
                    let before = samples.len() - step.min(3).min(samples.len());
                    let known = &samples[before..];
                    let over_seam = known.windows(2).any(|pair| {
                        let steps = [pair[1].uv.0 - pair[0].uv.0, pair[1].uv.1 - pair[0].uv.1];
                        (steps.iter().zip(&periods))
                            .any(|(step, period)| period.is_some_and(|p| step.abs() > 0.25 * p))
                    });
                    let invert = || match known {
                        [a, b, c] if !over_seam => {
                            let (a, b, c) = (a.uv, b.uv, c.uv);
                            surface.parameters_near(
                                point,
                                (a.0 - 3.0 * b.0 + 3.0 * c.0, a.1 - 3.0 * b.1 + 3.0 * c.1),
                            )
                        }
                        [.., b, c] if !over_seam => surface
                            .parameters_near(point, (2.0 * c.uv.0 - b.uv.0, 2.0 * c.uv.1 - b.uv.1)),
                        [.., c] => surface.parameters_near(point, c.uv),
                        [] => match samples.last() {
                            Some(last) => surface.parameters_near(point, last.uv),
                            None => surface.parameters_of(point),
                        },
                    };
                    let uv = if let Some(uv) =
                        sheet_chart::uv(self, fin.edge, surface, line.parameters[index], point)
                    {
                        uv
                    } else if let Some(entries) = &mut cache {
                        let key = if index == last && self.edge(fin.edge).ends.is_none() {
                            0
                        } else {
                            index
                        };
                        *entries[key].get_or_insert_with(invert)
                    } else {
                        invert()
                    };
                    samples.push(Sample {
                        uv,
                        pole: pole_at(surface, poles, point, self.res_linear()),
                        fin: fin_id,
                        edge: fin.edge,
                        index,
                    });
                }
            }
            if let Some(traced) = outline.trace(loop_id, &samples, poles, poles_meet) {
                outline.loops.push(traced);
            }
        }
        let planar = matches!(surface, Surface::Plane(_)) && outline.loops.len() > 1;
        for i in 0..outline.loops.len() {
            let others = if planar {
                outline.loops.as_slice()
            } else {
                &[]
            };
            outline.loops[i].left = left_of(&outline.loops[i], others);
        }
        outline.reference = outline.loops.first().and_then(OutlineLoop::left_point);
        Some(outline)
    }
}

/// The `v` values at which the surface closes to a point, low end then high.
// Put a collapsed boundary at constant v, reversing u as we transpose so the
// natural surface normal is unchanged: new(u,v) = old(v, low+high-u).
fn polar_spline_chart(surface: &Surface) -> Option<Surface> {
    use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
    let Surface::Nurbs(s) = surface else {
        return None;
    };
    if poles(surface).iter().any(Option::is_some) {
        return None;
    }
    let (nu, nv) = s.counts();
    let k = s.v_knots().as_slice();
    let sum = k[0] + k[k.len() - 1];
    let knots = KnotVector::new(k.iter().rev().map(|&v| sum - v).collect()).ok()?;
    let order = (0..nv)
        .rev()
        .flat_map(|v| (0..nu).map(move |u| u * nv + v))
        .collect::<Vec<_>>();
    let net = NurbsSurface::new(
        NurbsDirection {
            degree: s.v_degree(),
            count: nv,
            knots,
        },
        NurbsDirection {
            degree: s.u_degree(),
            count: nu,
            knots: s.u_knots().clone(),
        },
        order.iter().map(|&i| s.points()[i]).collect(),
        s.weights().map(|w| order.iter().map(|&i| w[i]).collect()),
    )
    .ok()?
    .with_periodic(s.is_periodic().1, s.is_periodic().0)
    .ok()?;
    let result = Surface::Nurbs(net);
    poles(&result).iter().any(Option::is_some).then_some(result)
}

fn poles(surface: &Surface) -> [Option<f64>; 2] {
    let range = surface.v_range();
    let ends = [range.interval.low, range.interval.high].map(|v| v.is_finite().then_some(v));
    match surface {
        Surface::Sphere(_) | Surface::Cone(_) => ends,
        // An apple or lemon torus closes where it meets its own axis.
        Surface::Torus(_) if !range.periodic => ends,
        Surface::Nurbs(s) => {
            let (nu, nv) = s.counts();
            let k = s.v_knots().as_slice();
            let span = s
                .points()
                .iter()
                .map(|p| p.distance(s.points()[0]))
                .fold(0., f64::max);
            // Decimal STEP coordinates can round coincident controls a few
            // ulps apart. Include coordinate magnitude as well as local size.
            let magnitude = s.points().iter().map(|p| p.norm()).fold(span, f64::max);
            let eps = 64. * f64::EPSILON * magnitude;
            [0, nv - 1].map(|v| {
                let clamped = if v == 0 {
                    k[0] == k[s.v_degree()]
                } else {
                    k[nv] == k[k.len() - 1]
                };
                (clamped && (0..nu).all(|u| s.points()[u * nv + v].distance(s.points()[v]) <= eps))
                    .then_some(if v == 0 {
                        range.interval.low
                    } else {
                        range.interval.high
                    })
            })
        }
        _ => [None, None],
    }
}

/// Which ends of each parameter range the surface carries on beyond.
fn open_ends(surface: &Surface, poles: [Option<f64>; 2]) -> [[bool; 2]; 2] {
    let u_open = surface.u_range().period().is_none();
    let v_open = surface.v_range().period().is_none();
    [
        [u_open; 2],
        [v_open && poles[0].is_none(), v_open && poles[1].is_none()],
    ]
}

/// Whether a point of the surface is at one of its poles.
fn pole_at(
    surface: &Surface,
    poles: [Option<f64>; 2],
    point: Point3,
    tolerance: f64,
) -> Option<Pole> {
    if poles == [None, None] {
        return None;
    }
    let (u, _) = surface.parameters_of(point);
    for (pole, at) in [(Pole::Low, poles[0]), (Pole::High, poles[1])] {
        // A pole is one point of space whatever `u` is.
        if at.is_some_and(|at| surface.point(u, at).distance(point) <= tolerance) {
            return Some(pole);
        }
    }
    None
}

// Different chord grids can cross even when the true planar trims
// are disjoint. Prefer a long segment away from other boundaries.
// Ignore the reverse use of the same cut on an imprinted face.
fn left_of(traced: &OutlineLoop, loops: &[OutlineLoop]) -> Option<[f64; 2]> {
    let n = traced.points.len();
    // A seam used twice by the same loop has material on both sides. Its
    // periodic copies can differ by projection roundoff, so a tiny step
    // beside it is not a reliable reference. Prefer a true boundary when
    // one exists, retaining seam-only loops as a fallback.
    let mut uses = std::collections::BTreeMap::new();
    let mut repeated = std::collections::BTreeSet::new();
    for p in &traced.points {
        if uses.insert(p.edge, p.fin).is_some_and(|fin| fin != p.fin) {
            repeated.insert(p.edge);
        }
    }
    let boundary = traced.points.iter().any(|p| !repeated.contains(&p.edge));
    let mut best: Option<([f64; 2], f64)> = None;
    // Bound the number of clearance scans even on very fine meshes.
    // Keep the longest segment in each group as a candidate.
    let stride = if loops.is_empty() {
        1
    } else {
        n.div_ceil(64).max(1)
    };
    for start in (0..n).step_by(stride) {
        let mut i = start;
        let length2 = |j: usize| {
            if boundary && repeated.contains(&traced.points[j].edge) {
                return 0.;
            }
            let a = traced.points[j].uv;
            let b = traced.points[(j + 1) % n].uv;
            (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
        };
        for j in start + 1..(start + stride).min(n) {
            if length2(j) > length2(i) {
                i = j;
            }
        }
        let (a, b) = (traced.points[i].uv, traced.points[(i + 1) % n].uv);
        if boundary && repeated.contains(&traced.points[i].edge) {
            continue;
        }
        // The closing segment is left out: its far end is a period away.
        if i + 1 == n && traced.winding != [0, 0] {
            continue;
        }
        let (du, dv) = (b[0] - a[0], b[1] - a[1]);
        let length = du.hypot(dv);
        if length > best.map_or(0.0, |(_, longest)| longest) {
            // Far less than any feature of a face, far more than rounding.
            const NUDGE: f64 = 1e-10;
            // Not the middle, and not the fraction `validate` goes across
            // the face's box at: a point that is unlikely to line up with
            // a vertex of this loop or another.
            const ALONG: f64 = 0.445_041_867_912_629;
            let middle = [a[0] + ALONG * du, a[1] + ALONG * dv];
            let mut score = length;
            for other in loops {
                let [lo, hi] = other.extent;
                if other.loop_id == traced.loop_id
                    || (0..2).any(|j| middle[j] < lo[j] - score || middle[j] > hi[j] + score)
                {
                    continue;
                }
                let count = other.points.len();
                for (j, p) in other.points.iter().enumerate() {
                    if p.edge == traced.points[i].edge {
                        continue;
                    }
                    let q = other.points[(j + 1) % count].uv;
                    let (x, y) = (q[0] - p.uv[0], q[1] - p.uv[1]);
                    let (u, v) = (middle[0] - p.uv[0], middle[1] - p.uv[1]);
                    let len2 = x * x + y * y;
                    if len2 > 0. {
                        let t = ((u * x + v * y) / len2).clamp(0., 1.);
                        score = score.min((u - t * x).hypot(v - t * y));
                    }
                }
            }
            if best.map_or(true, |(_, held)| score > held) {
                best = Some(([middle[0] - dv * NUDGE, middle[1] + du * NUDGE], score));
            }
        }
    }
    best.map(|(point, _)| point)
}

impl OutlineLoop {
    /// A point just left of a long segment, favoring clearance from other planar trims.
    pub fn left_point(&self) -> Option<[f64; 2]> {
        self.left
    }

    /// The area the loop encloses in outline coordinates: positive for a
    /// loop that runs anticlockwise, so bounds the face from outside, and
    /// negative for a hole. Meaningless for a loop that winds.
    pub fn signed_area(&self) -> f64 {
        let n = self.points.len();
        0.5 * (0..n)
            .map(|i| {
                let (a, b) = (self.points[i].uv, self.points[(i + 1) % n].uv);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
    }
}

impl FaceOutline {
    /// The surface parameters of a point given in outline coordinates.
    pub fn surface_uv(&self, uv: [f64; 2]) -> (f64, f64) {
        (if self.u_negated { -uv[0] } else { uv[0] }, uv[1])
    }

    /// The outline coordinates of a point given in surface parameters.
    pub fn outline_uv(&self, u: f64, v: f64) -> [f64; 2] {
        [if self.u_negated { -u } else { u }, v]
    }

    /// Turns the samples of a loop into an unwrapped polyline.
    fn trace(
        &self,
        loop_id: LoopId,
        samples: &[Sample],
        poles: [Option<f64>; 2],
        poles_meet: bool,
    ) -> Option<OutlineLoop> {
        let n = samples.len();
        let start = samples.iter().position(|s| s.pole.is_none())?;
        let mut points: Vec<OutlinePoint> = Vec::with_capacity(n + 2);
        let mut previous = [0.0, 0.0];
        let mut first = [0.0, 0.0];
        let mut winding = [0, 0];
        // A pole just passed, with the sample that sits on it.
        let mut pending: Option<(Pole, f64, &Sample)> = None;
        for k in 0..=n {
            let sample = &samples[(start + k) % n];
            if let Some(mut pole) = sample.pole {
                if let ([Some(low), Some(high)], true) = (poles, poles_meet) {
                    pole = if (previous[1] - low).abs() <= (previous[1] - high).abs() {
                        Pole::Low
                    } else {
                        Pole::High
                    };
                }
                // At a pole `u` means nothing. Arrive at the `u` already
                // held, and leave at the `u` of the next sample: the pole
                // becomes a segment along the edge of the parameter range.
                let v = poles[pole as usize].expect("a pole has a parameter");
                if pending.is_none() {
                    points.push(OutlinePoint {
                        uv: [previous[0], v],
                        fin: sample.fin,
                        edge: sample.edge,
                        index: sample.index,
                        pole_run: true,
                    });
                }
                previous[1] = v;
                pending = Some((pole, v, sample));
                continue;
            }
            let mut uv = self.outline_uv(sample.uv.0, sample.uv.1);
            if k > 0 {
                for axis in 0..2 {
                    if let Some(period) = self.periods[axis] {
                        uv[axis] += period * ((previous[axis] - uv[axis]) / period).round();
                    }
                }
                if let Some((pole, v, at_pole)) = pending.take() {
                    // The face is on the left, so its corner at a high pole
                    // spans decreasing `u`, and at a low pole increasing `u`.
                    if let Some(period) = self.periods[0] {
                        let step = uv[0] - previous[0];
                        match pole {
                            Pole::High if step > 0.0 => uv[0] -= period,
                            Pole::Low if step < 0.0 => uv[0] += period,
                            _ => {}
                        }
                    }
                    points.push(OutlinePoint {
                        uv: [uv[0], v],
                        fin: at_pole.fin,
                        edge: at_pole.edge,
                        index: at_pole.index,
                        pole_run: false,
                    });
                }
            } else {
                first = uv;
            }
            if k == n {
                for axis in 0..2 {
                    if let Some(period) = self.periods[axis] {
                        winding[axis] = ((uv[axis] - first[axis]) / period).round() as i32;
                    }
                }
            } else {
                points.push(OutlinePoint {
                    uv,
                    fin: sample.fin,
                    edge: sample.edge,
                    index: sample.index,
                    pole_run: false,
                });
            }
            previous = uv;
        }
        let over = |pick: fn(f64, f64) -> f64, from: f64| {
            [0, 1].map(|axis| points.iter().map(|point| point.uv[axis]).fold(from, pick))
        };
        let extent = [
            over(f64::min, f64::INFINITY),
            over(f64::max, f64::NEG_INFINITY),
        ];
        Some(OutlineLoop {
            loop_id,
            points,
            winding,
            extent,
            left: None,
        })
    }

    /// Every segment of every loop, the closing ones included, as its two
    /// ends and the whole periods to add to the second end. Keeping the
    /// periods apart lets a closing segment end at exactly the point the
    /// loop's first segment starts from, one period on.
    fn segments(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2], [i32; 2])> + '_ {
        self.loops.iter().flat_map(Self::segments_of)
    }

    /// The segments of one loop, as [`FaceOutline::segments`] gives them.
    fn segments_of(
        traced: &OutlineLoop,
    ) -> impl Iterator<Item = ([f64; 2], [f64; 2], [i32; 2])> + '_ {
        let n = traced.points.len();
        (0..n).map(move |i| {
            let shift = if i + 1 == n { traced.winding } else { [0, 0] };
            (traced.points[i].uv, traced.points[(i + 1) % n].uv, shift)
        })
    }

    /// The end of a segment with its periods added.
    fn shifted(&self, b: [f64; 2], shift: [i32; 2]) -> [f64; 2] {
        [0, 1].map(|axis| b[axis] + self.periods[axis].unwrap_or(0.0) * shift[axis] as f64)
    }

    /// The net number of times a path from `from` to `to` crosses the loops
    /// from their right to their left. The path runs along `v` and then
    /// along `u`.
    fn crossings(&self, from: [f64; 2], to: [f64; 2]) -> i32 {
        self.loops
            .iter()
            .map(|traced| self.crossings_of(traced, from, to))
            .sum()
    }

    /// For each loop in turn, the net number of times a path from `from`
    /// to `to` crosses it from its right to its left. Two points with the
    /// same counts from a common start are on the same side of every loop.
    pub fn crossings_by_loop(&self, from: [f64; 2], to: [f64; 2]) -> Vec<i32> {
        self.loops
            .iter()
            .map(|traced| self.crossings_of(traced, from, to))
            .collect()
    }

    fn crossings_of(&self, traced: &OutlineLoop, from: [f64; 2], to: [f64; 2]) -> i32 {
        // Where the surface does not close, a leg can only cross a loop
        // that reaches as far as the leg is, which most loops of a face
        // with many holes do not.
        let [low, high] = traced.extent;
        let reaches = |axis: usize, at: f64| {
            self.periods[axis].is_some() || (low[axis] <= at && at <= high[axis])
        };
        let legs = [reaches(0, from[0]), reaches(1, to[1])];
        if legs == [false, false] {
            return 0;
        }
        if self.periods == [None, None] {
            return Self::segments_of(traced)
                .map(|(a, b, _)| Self::crossing(a, b, from, to, legs))
                .sum();
        }
        // Where the surface closes, a loop is there again a period on, as
        // often as the path reaches: each segment is counted wherever it
        // lies between the path's ends, and counted there as it is on a
        // surface that does not close.
        let span = [0, 1].map(|axis| (from[axis].min(to[axis]), from[axis].max(to[axis])));
        let mut net = 0;
        let periods = self.periods.map(|period| period.unwrap_or(0.0));
        for (a, base, shift) in Self::segments_of(traced) {
            let b = self.shifted(base, shift);
            let turns = [0, 1].map(|axis| match self.periods[axis] {
                None => (0, 0),
                Some(period) => {
                    let (low, high) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
                    (
                        ((span[axis].0 - high) / period).ceil() as i64,
                        ((span[axis].1 - low) / period).floor() as i64,
                    )
                }
            });
            for i in turns[0].0..=turns[0].1 {
                for j in turns[1].0..=turns[1].1 {
                    // Each end with all its periods added at once, so that
                    // a closing segment ends at exactly the point the
                    // loop's first segment starts from a period on.
                    let on = |p: [f64; 2], shift: [i32; 2]| {
                        let turns = [i + i64::from(shift[0]), j + i64::from(shift[1])];
                        [0, 1].map(|axis| p[axis] + periods[axis] * turns[axis] as f64)
                    };
                    net += Self::crossing(on(a, [0, 0]), on(base, shift), from, to, legs);
                }
            }
        }
        net
    }

    /// The net crossings of one segment, from `a` to `b`, by the legs of
    /// the path that reach its loop.
    ///
    /// The corner of the path is on one side of the segment's line, and
    /// both legs go by one finding of which: were each leg to work it out
    /// for itself, a corner that is all but on a segment could be on one
    /// side for the leg that arrives and on the other for the leg that
    /// leaves, and the crossing be counted twice or not at all. Left
    /// points of loops that mirror each other put the corner just there,
    /// and so does a point on the line of a side of the face beyond the
    /// side's end, whose first leg runs along the side. A corner exactly
    /// on a line counts as a hair beyond it in `u`, and along a line of
    /// constant `v` as a hair above it.
    fn crossing(a: [f64; 2], b: [f64; 2], from: [f64; 2], to: [f64; 2], legs: [bool; 2]) -> i32 {
        let corner = [from[0], to[1]];
        let within = |x: f64, a: f64, b: f64| a.min(b) <= x && x < a.max(b);
        let mut net = 0;
        let side = (b[0] - a[0]) * (corner[1] - a[1]) - (b[1] - a[1]) * (corner[0] - a[0]);
        // The leg along v, at u = from[0].
        if legs[0] && within(corner[0], a[0], b[0]) {
            let v = a[1] + (corner[0] - a[0]) / (b[0] - a[0]) * (b[1] - a[1]);
            let from_above = from[1] >= v;
            let corner_above = if side != 0.0 {
                (side > 0.0) == (b[0] > a[0])
            } else {
                b[1] == a[1] || (b[0] > a[0]) != (b[1] > a[1])
            };
            if from_above != corner_above {
                let towards = if b[0] > a[0] { 1 } else { -1 };
                net += if corner_above { towards } else { -towards };
            }
        }
        // The leg along u, at v = to[1].
        if legs[1] && within(corner[1], a[1], b[1]) {
            let u = a[0] + (corner[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            let to_right = to[0] >= u;
            let corner_right = side == 0.0 || (side < 0.0) == (b[1] > a[1]);
            if to_right != corner_right {
                let towards = if b[1] > a[1] { 1 } else { -1 };
                net -= if to_right { towards } else { -towards };
            }
        }
        net
    }

    /// How many times over the point is inside the face: 1 inside and 0
    /// outside when the loops are sound.
    fn depth(&self, uv: [f64; 2]) -> i32 {
        match self.reference {
            Some(reference) => 1 - self.crossings(uv, reference),
            // No loops: the face is its whole surface.
            None => 1,
        }
    }

    /// Whether a point, in outline coordinates, is inside the face.
    pub fn contains(&self, uv: [f64; 2]) -> bool {
        self.depth(uv) > 0
    }

    /// Whether a point of the surface, given by its parameters, is inside the face.
    pub fn contains_surface_point(&self, u: f64, v: f64) -> bool {
        self.contains(self.outline_uv(u, v))
    }

    /// The smallest box of outline coordinates that holds every loop.
    pub fn bounds(&self) -> Option<[[f64; 2]; 2]> {
        let mut bounds: Option<[[f64; 2]; 2]> = None;
        for (a, base, shift) in self.segments() {
            for p in [a, self.shifted(base, shift)] {
                let held = bounds.get_or_insert([[p[0], p[0]], [p[1], p[1]]]);
                for axis in 0..2 {
                    held[axis][0] = held[axis][0].min(p[axis]);
                    held[axis][1] = held[axis][1].max(p[axis]);
                }
            }
        }
        bounds
    }

    /// The smallest box of outline coordinates that holds the face: the box
    /// of its loops, taken on to a pole of the surface and all the way
    /// round it where the face covers that pole. A cap of a sphere, or the
    /// pointed end of a cone, has one loop and lies wholly to one side of it.
    pub fn reach(&self) -> Option<[[f64; 2]; 2]> {
        let loops = self.bounds()?;
        let mut held = loops;
        if self.seams_only && self.periods.iter().all(Option::is_some) {
            for (axis, span) in held.iter_mut().enumerate() {
                span[1] = span[1].max(span[0] + self.periods[axis].unwrap());
            }
            return Some(held);
        }
        let across = 0.5 * (loops[0][0] + loops[0][1]);
        for (end, pole) in self.poles.iter().enumerate() {
            let Some(pole) = *pole else { continue };
            let edge = loops[1][end];
            // No loop comes between the last of them and the pole, so the
            // face has all of what lies there or none of it.
            if pole != edge && self.contains([across, 0.5 * (pole + edge)]) {
                held[1][end] = pole;
                if let Some(period) = self.periods[0] {
                    held[0][1] = held[0][1].max(held[0][0] + period);
                }
            }
        }
        Some(held)
    }

    /// Checks that the loops bound one region on their left: each loop has
    /// the face where the others have it, and the face does not run off to
    /// an open end of its surface.
    pub fn validate(&self) -> Result<(), OutlineFault> {
        for traced in self.loops.iter().skip(1) {
            if let Some(inside) = traced.left_point() {
                if self.depth(inside) != 1 {
                    return Err(OutlineFault::Inconsistent(traced.loop_id));
                }
            }
        }
        // A surface closed both ways has no end to run off to, but a loop
        // that goes round it bounds nothing by itself: the loops must turn
        // back as often as they go round.
        if self.periods.iter().all(Option::is_some) {
            let net = |axis: usize| self.loops.iter().map(|l| l.winding[axis]).sum::<i32>();
            if net(0) != 0 || net(1) != 0 {
                return Err(OutlineFault::Unbounded);
            }
        }
        let Some(bounds) = self.bounds() else {
            return Ok(());
        };
        // Somewhere across the box that is unlikely to line up with a vertex.
        const ACROSS: f64 = 0.381_966_011_250_105;
        let middle =
            [0, 1].map(|axis| bounds[axis][0] + ACROSS * (bounds[axis][1] - bounds[axis][0]));
        for axis in 0..2 {
            for (end, beyond) in [(0, bounds[axis][0] - 1.0), (1, bounds[axis][1] + 1.0)] {
                if self.open_ends[axis][end] {
                    let mut far = middle;
                    far[axis] = beyond;
                    if self.depth(far) != 0 {
                        return Err(OutlineFault::Unbounded);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Body, BodyKind, Sense};
    use openkernel_geom::{Curve, Line, Plane, Surface};
    use openkernel_math::{Point3, Vec3};

    #[test]
    fn a_path_that_turns_on_a_segment_crosses_it_once() {
        // A square standing on a corner, so that every side is at half a
        // right angle to the legs of a path.
        let mut body = Body::new(BodyKind::Sheet);
        let shell = body.add_shell(body.exterior());
        let plane = Plane::new(Point3::ZERO, Vec3::Z, Vec3::X).unwrap();
        let surface = body.add_surface(Surface::Plane(plane), Sense::Positive);
        let face = body.add_face(Some(surface), Sense::Positive, shell, shell);
        let corners = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y];
        let vertices = corners.map(|p| {
            let point = body.add_point(p);
            body.add_vertex(point)
        });
        let uses: Vec<_> = (0..4)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                let line = Line::new(a, (b - a).normalized().unwrap()).unwrap();
                let curve = body.add_curve(Curve::Line(line), Sense::Positive);
                let edge = body.add_edge(Some([vertices[i], vertices[(i + 1) % 4]]), Some(curve));
                (edge, Sense::Positive)
            })
            .collect();
        body.add_loop(face, &uses).unwrap();
        let outline = body.face_outline(face, f64::INFINITY, 0.5).unwrap();
        let inside = |p: [f64; 2]| (p[0].abs() + p[1].abs() < 1.0) as i32;
        // Paths whose corner is exactly on a side, from either side of it
        // to either side of it.
        for (su, sv) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let corner = [0.75 * su, 0.25 * sv];
            for dv in [0.375, -0.375] {
                for du in [0.375, -0.375] {
                    let (from, to) = ([corner[0], corner[1] + dv], [corner[0] + du, corner[1]]);
                    let crossed = outline.crossings_by_loop(from, to);
                    assert_eq!(crossed, [inside(to) - inside(from)], "{from:?} {to:?}");
                    assert_eq!(outline.contains(from), inside(from) == 1);
                    assert_eq!(outline.contains(to), inside(to) == 1);
                }
            }
        }
    }

    #[test]
    fn a_point_on_the_line_of_a_side_beyond_its_end_is_outside() {
        use openkernel_geom::{Circle, Cylinder};
        // A quarter of a cylinder along x, from x = 28.079 back to
        // x = 2.57..., as the round of a top edge is before it is joined
        // to the ball of a corner. One corner is a rounding off the line
        // through the next, as a Boolean left it, so that the side between
        // them has ends one step of rounding apart about the axis.
        let (near, far) = (2.5725465335933926, 28.079);
        let axis = Point3::new(29.917483074573685, 2.4, 10.443);
        let cylinder = Cylinder::new(axis, -Vec3::X, 2.4000000000000004, Vec3::Z).unwrap();
        let surface = Surface::Cylinder(cylinder);
        let on_line = |x: f64| Point3::new(x, 0.0, 10.443);
        let off_line = |x: f64| Point3::new(x, -4.440892098500626e-16, 10.443000000000001);
        let line = |a: Point3, b: Point3| {
            Curve::Line(Line::new(a, (b - a).normalized().unwrap()).unwrap())
        };
        let arc = |x: f64, normal: Vec3, from: Vec3| {
            Curve::Circle(Circle::new(Point3::new(x, 2.4, 10.443), normal, from, 2.4).unwrap())
        };
        // Either end may be the one that is off, and the face is the same
        // seen from either side of the cylinder, with its loop taken round
        // the other way.
        let senses = [Sense::Positive, Sense::Negative];
        for (far_is_off, sense) in [false, true]
            .into_iter()
            .flat_map(|off| senses.map(|s| (off, s)))
        {
            let case = format!("far end off {far_is_off}, {sense:?}");
            let corners = [
                if far_is_off {
                    off_line(far)
                } else {
                    on_line(far)
                },
                if far_is_off {
                    on_line(near)
                } else {
                    off_line(near)
                },
                Point3::new(near, 2.4, 12.843),
                Point3::new(far, 2.4, 12.843),
            ];
            let ends = [corners[0], corners[1]].map(|p| surface.parameters_of(p).0);
            assert_ne!(ends[0], ends[1], "{case}");
            assert!((ends[0] - ends[1]).abs() < 1e-15, "{case}");
            let curves = [
                line(corners[0], corners[1]),
                arc(near, -Vec3::X, -Vec3::Y),
                line(corners[2], corners[3]),
                arc(far, Vec3::X, Vec3::Z),
            ];
            let mut body = Body::new(BodyKind::Sheet);
            let shell = body.add_shell(body.exterior());
            let held = body.add_surface(surface.clone(), Sense::Positive);
            let face = body.add_face(Some(held), sense, shell, shell);
            let vertices = corners.map(|p| {
                let point = body.add_point(p);
                body.add_vertex(point)
            });
            let mut uses: Vec<_> = (curves.into_iter().enumerate())
                .map(|(i, curve)| {
                    let curve = body.add_curve(curve, Sense::Positive);
                    let ends = [vertices[i], vertices[(i + 1) % 4]];
                    (body.add_edge(Some(ends), Some(curve)), Sense::Negative)
                })
                .collect();
            if sense == Sense::Positive {
                uses.reverse();
            } else {
                uses.iter_mut().for_each(|used| used.1 = Sense::Positive);
            }
            body.add_loop(face, &uses).unwrap();
            let outline = body.face_outline(face, f64::INFINITY, 0.5).unwrap();
            let contains = |p: Point3, du: f64| {
                let (u, v) = surface.parameters_of(p);
                outline.contains_surface_point(u + du, v)
            };
            let inside = Point3::new(15.0, 2.4 - 2.4 * 0.6, 10.443 + 2.4 * 0.8);
            assert!(contains(inside, 0.0), "{case}");
            // On the line of the first side beyond either of its ends, and
            // a little to either hand of it.
            for x in [0.5 * near, far + 1.0] {
                for du in [-1e-9, -1e-12, 0.0, 1e-12, 1e-9] {
                    assert!(!contains(on_line(x), du), "{case}: {x} {du}");
                }
            }
            // The same along the side itself is on the edge of the face,
            // and a little way in from it is inside.
            for x in [3.0, 10.0, 15.0, 20.0, 27.0] {
                assert!(contains(on_line(x), 1e-9), "{case}: {x}");
                assert!(!contains(on_line(x), -1e-9), "{case}: {x}");
            }
        }
    }
}
