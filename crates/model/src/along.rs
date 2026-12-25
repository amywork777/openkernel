//! Sweeps of a closed section along a path.
//!
//! The section is carried along the path without turning about it more
//! than the path makes it, and a wall is skinned through copies of it.
//! The wall follows the true sweep to within a tolerance that is checked.

use crate::loft::{loft, LoftOptions, Section, Shape};
use crate::primitives::{ModelError, Solid};
use openkernel_geom::{Curve, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Point3, Transform, Vec3};
use openkernel_topo::Body;

/// How closely a sweep along a path is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweepOptions {
    /// The greatest distance between the wall and the section carried
    /// exactly along the path.
    pub tolerance: f64,
}

impl Default for SweepOptions {
    /// A millionth of a unit.
    fn default() -> SweepOptions {
        SweepOptions { tolerance: 1e-6 }
    }
}

/// How many steps the path is followed in. The frame that carries the
/// section is worked out from step to step, and copies of the section are
/// set at every so many steps.
const STEPS: usize = 2048;

/// The fewest stretches between copies of the section.
const FEWEST: usize = 4;

/// The path at one step: where it is, and the frame carried to there.
struct Station {
    at: Point3,
    /// Along the path the way it is followed, and two directions square
    /// to it and to each other.
    frame: [Vec3; 3],
    /// How far along the path this is, by the chords between steps.
    travelled: f64,
}

/// A solid swept by `section` as it is carried along `path` from the
/// parameter `from` to the parameter `to`.
///
/// The section is a whole circle, a whole ellipse or a closed flat smooth
/// spline, as for [`loft`], placed where the sweep starts. It keeps its
/// place relative to the path: it moves with the point of the path and
/// turns with its direction, and about that direction it turns no more
/// than the path makes it (a rotation-minimising frame). It need not be
/// centred on the path or square to it, but must not be edge on to it.
///
/// The path must be smooth and must not come back through the solid, and
/// it must not bend more tightly than the section reaches towards the
/// inside of the bend.
///
/// Along a path that does not close, the result has the faces of a loft:
/// one wall on a spline surface through copies of the section, of degree
/// three along the path, or five where three does not come within the
/// tolerance, and two flat ends on the section and its last copy. Copies are added until the wall is within
/// [`SweepOptions::tolerance`] of the section carried exactly, as
/// measured half way between every two copies.
///
/// Where the path comes back to its start with the direction it left in,
/// the result is a ring: one face with no edges, on a spline surface that
/// closes both ways. The frame that turns no more than the path makes it
/// does not in general come back as it left, so what it is out by after
/// the whole circuit is taken out evenly along the path. Round the
/// section the surface is the section itself, and along the path it is
/// of degree five, fitted to the section carried exactly on knots halved
/// until it is within the tolerance half way between them.
pub fn sweep_along(
    section: &Curve,
    path: &Curve,
    from: f64,
    to: f64,
    options: &SweepOptions,
) -> Result<Body, ModelError> {
    if !(options.tolerance > 0.0 && options.tolerance.is_finite()) {
        return Err(ModelError::BadDimension("sweep tolerance"));
    }
    if !(from.is_finite() && to.is_finite() && from != to) {
        return Err(ModelError::BadDimension("length of the path of a sweep"));
    }
    path.validate()?;
    let (stations, closed) = follow(path, from, to)?;
    if closed {
        return ring(section, path, from, to, &stations, options);
    }
    let first = &stations[0];
    // The motion that takes the section from the start to a station.
    let carried = |station: &Station| {
        let rows = [0, 1, 2].map(|axis| {
            let part = |v: Vec3| [v.x, v.y, v.z][axis];
            first.frame[0] * part(station.frame[0])
                + first.frame[1] * part(station.frame[1])
                + first.frame[2] * part(station.frame[2])
        });
        let turned = |p: Vec3| Vec3::new(rows[0].dot(p), rows[1].dot(p), rows[2].dot(p));
        Transform::from_parts(rows, 1.0, station.at - turned(first.at)).ok_or(
            ModelError::BadProfile("the path of a sweep turns too sharply"),
        )
    };
    // Of degree three where that is enough. A long path that keeps turning,
    // as a thread's does, would take more copies than there are steps, and
    // gets there with far fewer at degree five.
    let mut failed = ModelError::Unsupported("sweeps that do not come within their tolerance");
    for degree in [3, DEGREE] {
        let mut stretches = FEWEST;
        while stretches <= STEPS / 2 {
            let stride = STEPS / stretches;
            let mut copies = Vec::with_capacity(stretches + 1);
            let mut parameters = Vec::with_capacity(stretches + 1);
            for station in stations.iter().step_by(stride) {
                copies.push(section.transformed(&carried(station)?));
                parameters.push(station.travelled);
            }
            let through = LoftOptions {
                align: false,
                degree,
                parameters: Some(parameters),
            };
            // A wall through too few copies may fold where one through more
            // does not, so a refusal is final only at the last try.
            match loft(&copies, &through) {
                Ok(body) => {
                    let wall = wall_of(&body)?;
                    let mut worst: f64 = 0.0;
                    for station in stations.iter().skip(stride / 2).step_by(stride) {
                        worst = worst.max(strays(wall, first, station, &carried(station)?));
                    }
                    if worst <= options.tolerance {
                        return Ok(body);
                    }
                    failed =
                        ModelError::Unsupported("sweeps that do not come within their tolerance");
                }
                Err(e @ (ModelError::BadProfile(_) | ModelError::Geometry(_))) => failed = e,
                Err(e) => return Err(e),
            }
            stretches *= 2;
        }
    }
    Err(failed)
}

/// The path in [`STEPS`] steps, with a frame carried along it by double
/// reflection (Wang, Jüttler, Zheng and Liu, 2008): the frame at one step
/// is mirrored in the plane half way to the next, and again in the plane
/// that brings its first direction onto the path's direction there.
/// Also whether the path comes back to its start going the way it left.
fn follow(path: &Curve, from: f64, to: f64) -> Result<(Vec<Station>, bool), ModelError> {
    let stalls = ModelError::BadProfile("the path of a sweep stops or turns back on itself");
    let way = (to - from).signum();
    let at_step = |i: usize| {
        let d = path.derivs(from + (to - from) * i as f64 / STEPS as f64);
        (d.d1 * way).normalized().map(|along| (d.point, along))
    };
    let (start, along) = at_step(0).ok_or(stalls)?;
    let aside = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .min_by(|a, b| a.dot(along).abs().total_cmp(&b.dot(along).abs()))
        .and_then(|least| (least - along * least.dot(along)).normalized())
        .ok_or(stalls)?;
    let mut stations = Vec::with_capacity(STEPS + 1);
    stations.push(Station {
        at: start,
        frame: [along, aside, along.cross(aside)],
        travelled: 0.0,
    });
    for i in 1..=STEPS {
        let last = &stations[i - 1];
        let (at, along) = at_step(i).ok_or(stalls)?;
        let moved = at - last.at;
        let length = moved.norm_squared();
        if length <= 0.0 || length.is_nan() {
            return Err(stalls);
        }
        // A smooth path turns little in one step of two thousand.
        if along.dot(last.frame[0]) < 0.9 {
            return Err(ModelError::Unsupported("sweeps along paths with corners"));
        }
        let aside = reflected(last, at, along).ok_or(stalls)?;
        stations.push(Station {
            at,
            frame: [along, aside, along.cross(aside)],
            travelled: last.travelled + length.sqrt(),
        });
    }
    let reach = stations[STEPS].travelled;
    let closed = stations[STEPS].at.distance(start) <= 1e-9 * reach;
    if closed && stations[STEPS].frame[0].dot(along) < 1.0 - 1e-12 {
        return Err(ModelError::Unsupported("sweeps along paths with corners"));
    }
    Ok((stations, closed))
}

/// The second direction of the frame at a point further along the path,
/// by double reflection from the frame at `last`.
fn reflected(last: &Station, at: Point3, along: Vec3) -> Option<Vec3> {
    let moved = at - last.at;
    let length = moved.norm_squared();
    if length <= 0.0 {
        return Some(last.frame[1]);
    }
    let mirrored = |v: Vec3| v - moved * (2.0 * moved.dot(v) / length);
    let (was_along, was_aside) = (mirrored(last.frame[0]), mirrored(last.frame[1]));
    let onto = along - was_along;
    let turn = onto.norm_squared();
    let aside = if turn > 0.0 {
        was_aside - onto * (2.0 * onto.dot(was_aside) / turn)
    } else {
        was_aside
    };
    // Kept square to the path and of unit length against drift.
    (aside - along * aside.dot(along)).normalized()
}

/// The degree of a ring along its path, and of a long sweep.
const DEGREE: usize = 5;

/// A point of the path and the frame carried to it.
type Placed = (Point3, [Vec3; 3]);

/// The solid ring swept by a section carried once round a closed path.
fn ring(
    section: &Curve,
    path: &Curve,
    from: f64,
    to: f64,
    stations: &[Station],
    options: &SweepOptions,
) -> Result<Body, ModelError> {
    let stalls = ModelError::BadProfile("the path of a sweep stops or turns back on itself");
    let geometry = |e| ModelError::Geometry(e);
    let (first, last) = (&stations[0], &stations[STEPS]);
    let held = Section::of(section)?;
    let facing = held.normal.dot(first.frame[0]);
    if facing.abs() <= 1e-6 {
        return Err(ModelError::BadProfile(
            "the section of a sweep is edge on to its path",
        ));
    }
    // The section as a spline that goes anticlockwise seen from behind,
    // so that the wall it sweeps faces outwards.
    let outline = match &held.shape {
        Shape::Conic { a, b } => NurbsCurve::conic(held.centre, *a, *b),
        Shape::Spline(spline) => spline.clamped(),
    }
    .map_err(geometry)?;
    let outline = if facing > 0.0 {
        outline
    } else {
        outline.reversed()
    };
    // What the carried frame is out by when it comes back: an angle about
    // the path's direction, taken out in proportion to the parameter.
    let [along, aside, _] = first.frame;
    let twist = (aside.cross(last.frame[1]).dot(along)).atan2(aside.dot(last.frame[1]));
    let (span, way) = ((to - from).abs(), (to - from).signum());
    let frame_at = |v: f64| -> Option<Placed> {
        let fraction = (v / span).clamp(0.0, 1.0);
        let d = path.derivs(from + way * span * fraction);
        let along = (d.d1 * way).normalized()?;
        let before = &stations[((fraction * STEPS as f64) as usize).min(STEPS - 1)];
        let aside = reflected(before, d.point, along)?;
        let (sin, cos) = (-twist * fraction).sin_cos();
        let aside = aside * cos + along.cross(aside) * sin;
        Some((d.point, [along, aside, along.cross(aside)]))
    };
    let mut held_at: Option<(f64, Option<Placed>)> = None;
    let mut carried = |u: f64, v: f64| -> Option<(Point3, f64)> {
        if held_at.as_ref().map(|held| held.0) != Some(v) {
            held_at = Some((v, frame_at(v)));
        }
        let (at, frame) = held_at.as_ref()?.1?;
        let from_start = outline.point(u) - first.at;
        let turned = (0..3).fold(Vec3::ZERO, |sum, k| {
            sum + frame[k] * first.frame[k].dot(from_start)
        });
        Some((at + turned, outline.weight(u)))
    };

    // Knots along the path: where its curve changes, with one slope
    // across each, and enough others to start from.
    let (low, high) = (from.min(to), from.max(to));
    let mut knots: Vec<(f64, usize)> = vec![(0.0, DEGREE + 1), (span, DEGREE + 1)];
    for t in path.breaks_within(low, high) {
        knots.push(((t - from).abs(), DEGREE - 1));
    }
    for k in 1..8 {
        let v = span * k as f64 / 8.0;
        if (knots.iter()).all(|&(held, _)| (held - v).abs() > 1e-3 * span) {
            knots.push((v, 1));
        }
    }
    knots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (values, repeats): (Vec<f64>, Vec<usize>) = knots.into_iter().unzip();
    let round = KnotVector::from_distinct(&values, &repeats).map_err(geometry)?;
    let wall = NurbsSurface::approximating(
        (outline.degree(), outline.knots().clone()),
        (DEGREE, round),
        (true, true),
        (false, true),
        options.tolerance,
        &mut carried,
    )
    .map_err(|_| ModelError::Unsupported("sweeps that do not come within their tolerance"))?;

    // Every point of the section has to go forwards all the way round.
    let (round, across) = (wall.u_domain(), wall.v_domain());
    for i in 0..64 {
        let v = across.at(i as f64 / 64.0);
        let (_, frame) = frame_at(v).ok_or(stalls)?;
        for j in 0..32 {
            let u = round.at(j as f64 / 32.0);
            if wall.derivs(u, v).dv.dot(frame[0]) <= 0.0 {
                return Err(ModelError::BadProfile(
                    "the path of a sweep bends more tightly than its section reaches",
                ));
            }
        }
    }
    let extremes = wall.points().to_vec();
    let mut solid = Solid::new();
    solid.outward_face(wall);
    solid.finish(&extremes)
}

/// The spline wall of a loft.
fn wall_of(body: &Body) -> Result<&NurbsSurface, ModelError> {
    body.faces()
        .find_map(
            |face| match body.surface(body.face(face).surface?).def.as_basic()? {
                Surface::Nurbs(wall) => Some(wall),
                _ => None,
            },
        )
        .ok_or(ModelError::Unsupported(
            "sweeps whose wall is not a spline surface",
        ))
}

/// How far the wall is, at a station between two copies of the section,
/// from the section carried there exactly.
fn strays(wall: &NurbsSurface, first: &Station, station: &Station, carried: &Transform) -> f64 {
    const PER_SPAN: usize = 4;
    let (knots, _) = wall.u_knots().distinct();
    let mut worst: f64 = 0.0;
    for pair in knots.windows(2) {
        for step in 0..PER_SPAN {
            let u = pair[0] + (pair[1] - pair[0]) * step as f64 / PER_SPAN as f64;
            let exact = carried.point(wall.point(u, first.travelled));
            worst = worst.max(wall.point(u, station.travelled).distance(exact));
        }
    }
    worst
}

/// Deterministic samples of the existing rotation-minimizing transport.
/// Extra queries reflect from the preceding stored station, independent of
/// order.
pub(crate) struct SheetFrame<'a> {
    path: &'a Curve,
    from: f64,
    to: f64,
    stations: Vec<Station>,
    /// The x direction in the two carried directions square to the path.
    x: [f64; 2],
    /// Whether the path comes back to its start going the way it left.
    pub(crate) closed: bool,
}
/// The frame of a sheet sweep along a path, open or closed. The supplied x
/// direction is projected into the starting normal plane.
pub(crate) fn sheet_frame(
    path: &Curve,
    from: f64,
    to: f64,
    x_axis: Vec3,
) -> Result<SheetFrame<'_>, ModelError> {
    if !(from.is_finite() && to.is_finite() && from != to) {
        return Err(ModelError::BadDimension("sheet sweep path interval"));
    }
    path.validate()?;
    let range = path.range();
    if !range.periodic
        && [from, to]
            .iter()
            .any(|t| *t < range.interval.low || *t > range.interval.high)
    {
        return Err(ModelError::BadDimension("sheet sweep outside path domain"));
    }
    let (stations, closed) = follow(path, from, to)?;
    let first = &stations[0];
    let x = (x_axis - first.frame[0] * x_axis.dot(first.frame[0]))
        .normalized()
        .ok_or(ModelError::BadProfile(
            "sweep x axis is parallel to the starting tangent",
        ))?;
    let x = [x.dot(first.frame[1]), x.dot(first.frame[2])];
    Ok(SheetFrame {
        path,
        from,
        to,
        stations,
        x,
        closed,
    })
}
impl SheetFrame<'_> {
    /// The point of the path at a fraction of its parameter, with the x and
    /// y directions carried there.
    pub(crate) fn at(&self, fraction: f64) -> Option<(Point3, Vec3, Vec3)> {
        if !(0. ..=1.).contains(&fraction) {
            return None;
        }
        let d = self
            .path
            .derivs(self.from + (self.to - self.from) * fraction);
        let tangent = (d.d1 * (self.to - self.from).signum()).normalized()?;
        let previous = &self.stations[((fraction * STEPS as f64).floor() as usize).min(STEPS)];
        let side = reflected(previous, d.point, tangent)?;
        let x = side * self.x[0] + tangent.cross(side) * self.x[1];
        Some((d.point, x, tangent.cross(x)))
    }
}

/// How far apart, in radians, the tangents of a path may be where two of its
/// spans meet. A closed path is held to the same at its start.
const CORNER: f64 = 1e-6;
/// The change of curvature, over the length of the path, that splits a sheet.
const JUMP: f64 = 1e-6;
/// The most steps a closed path is followed in.
const MOST_STEPS: usize = 1 << 19;

/// A closed path followed once round, and the frame carried along it with
/// what it is out by at the end taken out in proportion to the parameter.
pub(crate) struct SheetRound<'a> {
    open: SheetFrame<'a>,
    /// The fraction of the parameter at every station.
    fractions: Vec<f64>,
    /// How far the carried frame has turned about the path on its return.
    pub(crate) closing: f64,
    /// Fractions between which the curvature is continuous, both ends
    /// included. Just the two ends where it is continuous all round.
    pub(crate) smooth: Vec<f64>,
    /// Whether the curvature is also continuous across the start.
    pub(crate) smooth_start: bool,
}
impl<'a> SheetFrame<'a> {
    fn way(&self) -> f64 {
        (self.to - self.from).signum()
    }
    /// Unit tangent and curvature vector at a fraction inside a span.
    fn bend(&self, fraction: f64) -> Option<(Vec3, Vec3)> {
        let d = (self.path).derivs(self.from + (self.to - self.from) * fraction);
        let speed = d.d1.norm();
        let along = (d.d1 * self.way()).normalized()?;
        let bend = (d.d2 - along * d.d2.dot(along)) / (speed * speed);
        (bend.norm().is_finite()).then_some((along, bend))
    }
    /// The tangent and curvature at an end of the span from `at` to `other`,
    /// from inside it: neither depends on which side of a break the curve
    /// itself evaluates. Extrapolated from three points close to the end.
    fn bend_at_end(&self, at: f64, other: f64) -> Option<(Vec3, Vec3)> {
        let near = |k: f64| self.bend(at + (other - at) * k * 1e-4);
        let (a, b, c) = (near(1.)?, near(2.)?, near(3.)?);
        let end = |a: Vec3, b: Vec3, c: Vec3| (a - b) * 3. + c;
        Some((end(a.0, b.0, c.0).normalized()?, end(a.1, b.1, c.1)))
    }

    /// Follow a closed path span by span, so that no step crosses a break,
    /// in steps halved until the frame is carried to within `angle`.
    pub(crate) fn round(self, angle: f64) -> Result<SheetRound<'a>, ModelError> {
        let stalls = ModelError::BadProfile("the path of a sweep stops or turns back on itself");
        let corner = ModelError::Unsupported("sweeps along paths with corners");
        let (from, to) = (self.from, self.to);
        if (self.path.range().period()).is_some_and(|p| (to - from).abs() > p * (1. + 1e-9)) {
            return Err(ModelError::Unsupported(
                "sheet sweeps more than once round a path",
            ));
        }
        let mut breaks = vec![0.];
        for t in (self.path).breaks_within(from.min(to), from.max(to)) {
            breaks.push((t - from) / (to - from));
        }
        breaks.push(1.);
        breaks.sort_by(f64::total_cmp);
        // A break a rounding away from an end or another break is that one.
        breaks.dedup_by(|b, a| *b - *a <= 1e-12);
        if breaks.last() != Some(&1.) {
            *breaks.last_mut().expect("two ends") = 1.;
        }
        let length = self.stations[STEPS].travelled;
        let mut ends = Vec::with_capacity(breaks.len() - 1);
        for span in breaks.windows(2) {
            let ends_of = |a, b| self.bend_at_end(a, b).ok_or(stalls);
            ends.push([ends_of(span[0], span[1])?, ends_of(span[1], span[0])?]);
        }
        let joined = |before: &[(Vec3, Vec3); 2], after: &[(Vec3, Vec3); 2]| {
            let ((t0, k0), (t1, k1)) = (before[1], after[0]);
            if t0.distance(t1) > CORNER {
                return Err(corner);
            }
            Ok(k0.distance(k1) * length <= JUMP)
        };
        let mut smooth = vec![0.];
        for (i, pair) in ends.windows(2).enumerate() {
            if !joined(&pair[0], &pair[1])? {
                smooth.push(breaks[i + 1]);
            }
        }
        smooth.push(1.);
        let smooth_start = joined(&ends[ends.len() - 1], &ends[0])?;

        let first = self.stations[0].at;
        let start = self.stations[0].frame;
        let carry = |steps: usize| -> Result<(Vec<f64>, Vec<Station>), ModelError> {
            let mut fractions = vec![0.];
            let mut stations = vec![Station {
                at: first,
                frame: start,
                travelled: 0.,
            }];
            for span in breaks.windows(2) {
                for i in 1..=steps {
                    let t = if i == steps {
                        span[1]
                    } else {
                        span[0] + (span[1] - span[0]) * i as f64 / steps as f64
                    };
                    let last = stations.last().expect("a first station");
                    let d = self.path.derivs(from + (to - from) * t);
                    let along = (d.d1 * self.way()).normalized().ok_or(stalls)?;
                    let aside = reflected(last, d.point, along).ok_or(stalls)?;
                    let travelled = last.travelled + d.point.distance(last.at);
                    fractions.push(t);
                    stations.push(Station {
                        at: d.point,
                        frame: [along, aside, along.cross(aside)],
                        travelled,
                    });
                }
            }
            Ok((fractions, stations))
        };
        let spans = breaks.len() - 1;
        let mut steps = (STEPS / spans).max(8);
        let mut coarse = carry(steps)?;
        let (fractions, stations) = loop {
            steps *= 2;
            if steps * spans > MOST_STEPS {
                return Err(ModelError::Unsupported(
                    "sheet sweeps whose frame does not settle round the path",
                ));
            }
            let fine = carry(steps)?;
            let out = (coarse.1.iter().zip(fine.1.iter().step_by(2)))
                .map(|(a, b)| a.frame[1].distance(b.frame[1]))
                .fold(0., f64::max);
            if out <= angle {
                break fine;
            }
            coarse = fine;
        };
        let back = &stations[stations.len() - 1].frame;
        let closing = start[1]
            .cross(back[1])
            .dot(start[0])
            .atan2(start[1].dot(back[1]));
        Ok(SheetRound {
            open: SheetFrame { stations, ..self },
            fractions,
            closing,
            smooth,
            smooth_start,
        })
    }
}
impl SheetRound<'_> {
    /// The point of the path and the x and y directions there, still
    /// turning no more than the path makes them.
    pub(crate) fn carried(&self, fraction: f64) -> Option<(Point3, Vec3, Vec3)> {
        if !(0. ..=1.).contains(&fraction) {
            return None;
        }
        let open = &self.open;
        let d = (open.path).derivs(open.from + (open.to - open.from) * fraction);
        let tangent = (d.d1 * open.way()).normalized()?;
        let after = self.fractions.partition_point(|&t| t <= fraction);
        let side = reflected(&open.stations[after.max(1) - 1], d.point, tangent)?;
        let x = side * open.x[0] + tangent.cross(side) * open.x[1];
        Some((d.point, x, tangent.cross(x)))
    }
    /// Fractions at which a property of the path is tried, each with the
    /// curvature there: every step, and both sides of every break.
    pub(crate) fn bends(&self) -> impl Iterator<Item = Option<(f64, Vec3)>> + '_ {
        (self.fractions.windows(2)).flat_map(move |step| {
            [0., 0.5, 1.].map(|k| {
                let inside = step[0] + (step[1] - step[0]) * (1e-6 + k * (1. - 2e-6));
                Some((inside, self.open.bend(inside)?.1))
            })
        })
    }
}
