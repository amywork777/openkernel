//! Rounds the corners of a profile with arcs tangent to the sides there.
//!
//! The centre of a round is as far from one side as from the other, on the
//! side the outline turns towards. It is followed from the corner as the
//! radius grows from nothing, so of the several circles that can touch two
//! curves it is the one the corner itself opens into.

use super::{Profile, Side, NEAR};
use crate::primitives::ModelError;
use openkernel_math::{Point3, Vec3};

/// Sides whose directions differ by less than this, in radians, carry on
/// smoothly into each other: there is no corner to round.
const SMOOTH: f64 = 1e-9;

/// How close to turning straight back a corner may be.
const CUSP: f64 = 1e-6;

/// One side near a corner, with how it moves and bends.
struct Walk<'a> {
    profile: &'a Profile,
    from: Point3,
    side: Side,
    /// The parameters of the side's start and end.
    ends: [f64; 2],
}

/// Where a walk is at a parameter.
struct Step {
    point: Point3,
    d1: Vec3,
    /// To the left of travel, in the profile's plane.
    left: Vec3,
    /// How fast the direction turns to the left, per length.
    bend: f64,
}

impl<'a> Walk<'a> {
    fn new(profile: &'a Profile, index: usize) -> Walk<'a> {
        let (from, side) = profile.sides[index];
        let ends = match side {
            Side::Line { to } => [0.0, from.distance(to)],
            Side::Arc { .. } => [0.0, profile.arc_angle(from, side)],
            Side::Spline { index, .. } => {
                let domain = profile.splines[index].domain();
                [domain.low, domain.high]
            }
        };
        Walk {
            profile,
            from,
            side,
            ends,
        }
    }

    fn at(&self, t: f64) -> Option<Step> {
        let n = self.profile.normal;
        Some(match self.side {
            Side::Line { to } => {
                let d1 = (to - self.from).normalized()?;
                Step {
                    point: self.from + d1 * t,
                    d1,
                    left: n.cross(d1),
                    bend: 0.0,
                }
            }
            Side::Arc {
                centre,
                anticlockwise,
                ..
            } => {
                let way = if anticlockwise { 1.0 } else { -1.0 };
                let (sin, cos) = (t * way).sin_cos();
                let start = self.from - centre;
                let radial = start * cos + n.cross(start) * sin;
                let d1 = n.cross(radial) * way;
                Step {
                    point: centre + radial,
                    d1,
                    left: n.cross(d1.normalized()?),
                    bend: way / radial.norm(),
                }
            }
            Side::Spline { index, .. } => {
                // A contact may touch the very end; never read beyond it.
                let at = self.profile.splines[index].derivs(t.clamp(self.ends[0], self.ends[1]));
                let speed = at.d1.norm();
                let left = n.cross(at.d1.normalized()?);
                Step {
                    point: at.point + at.d1 * (t - t.clamp(self.ends[0], self.ends[1])),
                    d1: at.d1,
                    left,
                    bend: at.d2.dot(left) / (speed * speed),
                }
            }
        })
    }

    /// The length one unit of parameter covers at an end.
    fn speed(&self, end: usize) -> f64 {
        self.at(self.ends[end]).map_or(0.0, |s| s.d1.norm())
    }

    /// How far, in length, a parameter is beyond an end of the side.
    fn beyond(&self, t: f64, end: usize) -> f64 {
        let past = t - self.ends[end];
        (if end == 0 { -past } else { past }) * self.speed(end)
    }
}

/// A round: its centre, and the parameters where it leaves the side before
/// the corner and joins the side after it.
struct Round {
    centre: Point3,
    leaves: f64,
    joins: f64,
    anticlockwise: bool,
}

impl Profile {
    /// How many sides the outline has. Side `i` runs from corner `i`, in
    /// the order the outline was given.
    pub fn len(&self) -> usize {
        self.sides.len()
    }

    /// An outline always has a side.
    pub fn is_empty(&self) -> bool {
        self.sides.is_empty()
    }

    /// The point side `index` starts from.
    pub fn corner(&self, index: usize) -> Option<Point3> {
        self.sides.get(index).map(|&(from, _)| from)
    }

    /// The angle in radians the outline turns through, to the left if
    /// positive, where side `index` starts: zero where the sides join
    /// smoothly.
    pub fn turn(&self, index: usize) -> Option<f64> {
        if index >= self.sides.len() || self.ring().is_some() {
            return None;
        }
        let before = Walk::new(self, (index + self.sides.len() - 1) % self.sides.len());
        let after = Walk::new(self, index);
        let a = before.at(before.ends[1])?.d1.normalized()?;
        let b = after.at(after.ends[0])?.d1.normalized()?;
        let turn = a.cross(b).dot(self.normal).atan2(a.dot(b));
        Some(if turn.abs() <= SMOOTH { 0.0 } else { turn })
    }

    /// The outline with an arc of the given radius in place of each chosen
    /// corner, tangent to the sides that meet there and trimming them.
    ///
    /// Corner `i` is where side `i` starts. The sides may be straight, arcs
    /// or splines, and the corner may point outwards or inwards. A side
    /// that two rounds use up exactly is left out, and they join smoothly.
    /// Fails if a side is too short or bends too tightly for the radius, or
    /// if the sides already join smoothly. Whether a round crosses some
    /// other part of the outline is not checked, as for the outline itself.
    pub fn round_corners(&self, corners: &[usize], radius: f64) -> Result<Profile, ModelError> {
        if !(radius.is_finite() && radius > 0.0) {
            return Err(ModelError::BadDimension("a corner's radius"));
        }
        let count = self.sides.len();
        let mut rounds: Vec<Option<Round>> = (0..count).map(|_| None).collect();
        for &corner in corners {
            match self.turn(corner) {
                None => return Err(ModelError::BadProfile("the outline has no such corner")),
                Some(0.0) => {
                    return Err(ModelError::BadProfile("the sides already join smoothly"));
                }
                Some(turn) => {
                    if rounds[corner].is_none() {
                        rounds[corner] = Some(self.round_at(corner, turn, radius)?);
                    }
                }
            }
        }
        self.with_rounds(&rounds, radius)
    }

    /// Follow the centre of the round at a corner from radius zero.
    fn round_at(&self, corner: usize, turn: f64, radius: f64) -> Result<Round, ModelError> {
        let large = ModelError::BadProfile("a corner's radius is too large for its sides");
        if turn.abs() >= std::f64::consts::PI - CUSP {
            return Err(ModelError::BadProfile("a corner turns straight back"));
        }
        let count = self.sides.len();
        let before = Walk::new(self, (corner + count - 1) % count);
        let after = Walk::new(self, corner);
        // The centre is to the left of both sides at a left turn.
        let side = turn.signum();
        let (mut s, mut t, mut r) = (before.ends[1], after.ends[0], 0.0);
        let mut step = radius / 8.0;
        let least = radius * 1e-6;
        while r < radius {
            let next = if r + step >= radius * (1.0 - 1e-12) {
                radius
            } else {
                r + step
            };
            match settle(&before, &after, side, [s, t], [r, next]) {
                // Contacts only ever move away from the corner.
                Some([a, b]) if a <= s && b >= t => {
                    (s, t, r) = (a, b, next);
                    if before.beyond(s, 0) > NEAR || after.beyond(t, 1) > NEAR {
                        return Err(large);
                    }
                    step *= 2.0;
                }
                _ => {
                    step *= 0.25;
                    if step < least {
                        return Err(large);
                    }
                }
            }
        }
        let leaving = before.at(s).ok_or(large.clone())?;
        Ok(Round {
            centre: leaving.point + leaving.left * (side * radius),
            leaves: s,
            joins: t,
            anticlockwise: side > 0.0,
        })
    }

    /// Put the rounds in, trimming the sides between them.
    fn with_rounds(&self, rounds: &[Option<Round>], radius: f64) -> Result<Profile, ModelError> {
        let large = ModelError::BadProfile("a side is too short for the rounds at its ends");
        let count = self.sides.len();
        let mut profile = Profile {
            normal: self.normal,
            sides: Vec::with_capacity(2 * count),
            splines: Vec::new(),
        };
        // Each side as it is left: its two ends, and nothing if used up.
        let mut kept = Vec::with_capacity(count);
        for index in 0..count {
            let walk = Walk::new(self, index);
            let next = (index + 1) % count;
            let low = rounds[index].as_ref().map_or(walk.ends[0], |r| r.joins);
            let high = rounds[next].as_ref().map_or(walk.ends[1], |r| r.leaves);
            let speed = walk
                .speed(0)
                .max(walk.speed(1))
                .max(walk.at(0.5 * (low + high)).map_or(0.0, |s| s.d1.norm()));
            let length = (high - low) * speed;
            if length < -NEAR {
                return Err(large);
            }
            let ends = match (walk.at(low), walk.at(high)) {
                // An untouched end keeps the corner's own coordinates.
                (Some(a), Some(b)) => [
                    if rounds[index].is_some() {
                        a.point
                    } else {
                        walk.from
                    },
                    if rounds[next].is_some() {
                        b.point
                    } else {
                        self.sides[next].0
                    },
                ],
                _ => return Err(large),
            };
            let trimmed = rounds[index].is_some() || rounds[next].is_some();
            let whole = !trimmed || length > NEAR;
            kept.push((ends, whole.then_some([low, high]), trimmed));
        }
        for index in 0..count {
            let (ends, span, trimmed) = kept[index];
            let before = kept[(index + count - 1) % count];
            if let Some(round) = &rounds[index] {
                // Where the side before is used up the round starts where
                // the round before it stopped.
                let from = if before.1.is_some() {
                    before.0[1]
                } else {
                    before.0[0]
                };
                debug_assert!((from.distance(round.centre) - radius).abs() <= 2.0 * NEAR);
                profile.sides.push((
                    from,
                    Side::Arc {
                        to: ends[0],
                        centre: round.centre,
                        anticlockwise: round.anticlockwise,
                    },
                ));
            }
            let Some([low, high]) = span else { continue };
            let side = match self.sides[index].1 {
                Side::Line { .. } => Side::Line { to: ends[1] },
                Side::Arc {
                    centre,
                    anticlockwise,
                    ..
                } => Side::Arc {
                    to: ends[1],
                    centre,
                    anticlockwise,
                },
                Side::Spline { index: spline, .. } => {
                    let whole = &self.splines[spline];
                    let domain = whole.domain();
                    profile.splines.push(if trimmed {
                        whole.restricted(low.max(domain.low), high.min(domain.high))?
                    } else {
                        whole.clone()
                    });
                    Side::Spline {
                        to: ends[1],
                        index: profile.splines.len() - 1,
                    }
                }
            };
            profile.sides.push((ends[0], side));
        }
        // A side nobody rounded cannot be used up, so a loop of rounds
        // alone still closes: a square rounded by half its side is a disc.
        if profile.signed_area() <= NEAR * NEAR {
            return Err(ModelError::BadProfile(
                "the rounds use up the whole outline",
            ));
        }
        Ok(profile)
    }
}

/// From contacts that are right for the first radius to those right for the
/// second, by Newton's method: the two points moved in by the radius along
/// their sides' normals must be one centre.
fn settle(
    before: &Walk,
    after: &Walk,
    side: f64,
    contacts: [f64; 2],
    radii: [f64; 2],
) -> Option<[f64; 2]> {
    let normal = before.profile.normal;
    let [mut s, mut t] = contacts;
    let r = radii[1];
    let mut last = f64::INFINITY;
    for _ in 0..24 {
        let (a, b) = (before.at(s)?, after.at(t)?);
        // A side that bends round the centre tighter than the radius
        // cannot be touched by the round from there.
        let (shrink_a, shrink_b) = (1.0 - side * r * a.bend, 1.0 - side * r * b.bend);
        if shrink_a <= 0.0 || shrink_b <= 0.0 {
            return None;
        }
        let gap = (b.point + b.left * (side * r)) - (a.point + a.left * (side * r));
        let (u, v) = (a.d1 * shrink_a, b.d1 * shrink_b);
        let det = u.cross(v).dot(normal);
        if det.abs() <= 1e-12 * u.norm() * v.norm() {
            return None;
        }
        // u ds - v dt = gap
        let ds = gap.cross(v).dot(normal) / det;
        let dt = gap.cross(u).dot(normal) / det;
        let size = (ds * a.d1.norm()).abs().max((dt * b.d1.norm()).abs());
        if !size.is_finite() {
            return None;
        }
        s += ds;
        t += dt;
        let scale = r + a.point.norm() + b.point.norm();
        if size <= 4.0 * f64::EPSILON * scale {
            return Some([s, t]);
        }
        // At the limit of rounding the steps stop shrinking.
        if size >= last && size <= 1e-3 * NEAR {
            return Some([s, t]);
        }
        last = size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::{extrude, ProfileCurve, ProfileSide};
    use super::*;
    use crate::mass_properties;
    use openkernel_geom::NurbsCurve;
    use std::f64::consts::PI;

    fn v(x: f64, y: f64) -> Vec3 {
        Vec3::new(x, y, 0.0)
    }

    fn line(x: f64, y: f64) -> ProfileCurve {
        ProfileSide::Line { to: v(x, y) }.into()
    }

    fn area(profile: &Profile) -> f64 {
        profile.signed_area()
    }

    #[test]
    fn a_square_loses_the_corners_outside_its_rounds() {
        for normal in [Vec3::Z, -Vec3::Z] {
            let corners = [v(0., 0.), v(10., 0.), v(10., 10.), v(0., 10.)];
            let square = Profile::polygon(normal, &corners).unwrap();
            let round = square.round_corners(&[0, 1, 2, 3], 2.0).unwrap();
            assert_eq!(round.len(), 8);
            assert!((area(&round) - (100.0 - 4.0 * (4.0 - PI))).abs() < 1e-12);
            let solid = extrude(&round, Vec3::Z * 3.0).unwrap();
            let mass = mass_properties(&solid).unwrap();
            assert!((mass.volume - 3.0 * area(&round)).abs() < 1e-9);
        }
    }

    #[test]
    fn rounds_that_use_up_every_side_leave_a_disc() {
        let corners = [v(0., 0.), v(10., 0.), v(10., 10.), v(0., 10.)];
        let square = Profile::polygon(Vec3::Z, &corners).unwrap();
        let disc = square.round_corners(&[0, 1, 2, 3], 5.0).unwrap();
        assert_eq!(disc.len(), 4);
        assert!((area(&disc) - 25.0 * PI).abs() < 1e-12);
        assert!(square.round_corners(&[0, 1, 2, 3], 5.0001).is_err());
        assert!(square.round_corners(&[0], 10.0).is_ok());
        assert!(square.round_corners(&[0], 10.1).is_err());
    }

    #[test]
    fn an_inward_corner_gains_what_an_outward_one_loses() {
        let l = [
            v(0., 0.),
            v(8., 0.),
            v(8., 3.),
            v(3., 3.),
            v(3., 9.),
            v(0., 9.),
        ];
        let profile = Profile::polygon(Vec3::Z, &l).unwrap();
        assert!(profile.turn(3).unwrap() < 0.0);
        let sharp = area(&profile);
        let inner = profile.round_corners(&[3], 2.0).unwrap();
        let outer = profile.round_corners(&[1], 2.0).unwrap();
        assert!((area(&inner) - sharp - (4.0 - PI)).abs() < 1e-12);
        assert!((sharp - area(&outer) - (4.0 - PI)).abs() < 1e-12);
    }

    #[test]
    fn an_oblique_corner_follows_the_tangent_length() {
        for degrees in [12.0_f64, 60.0, 135.0, 170.0] {
            // The outline turns by `degrees` at the origin.
            let t = degrees.to_radians();
            let far = v(t.cos(), t.sin()) * 40.0;
            let corners = [v(-40., 0.), v(0., 0.), far];
            let profile = Profile::polygon(Vec3::Z, &corners).unwrap();
            let r = 0.5;
            let round = profile.round_corners(&[1], r).unwrap();
            let gone = r * r * ((t / 2.0).tan() - t / 2.0);
            assert!((area(&profile) - area(&round) - gone).abs() < 1e-11);
        }
    }

    #[test]
    fn a_round_between_curves_touches_both() {
        // A quarter disc: two straight sides and an arc, rounded where the
        // arc meets a side. The centre is `r` inside both.
        let quarter = Profile::new(
            v(0., 0.),
            Vec3::Z,
            &[
                ProfileSide::Line { to: v(10., 0.) },
                ProfileSide::Arc {
                    to: v(0., 10.),
                    centre: v(0., 0.),
                    anticlockwise: true,
                },
                ProfileSide::Line { to: v(0., 0.) },
            ],
        )
        .unwrap();
        for r in [0.1, 1.0, 3.0, 4.0] {
            let round = quarter.round_corners(&[1], r).unwrap();
            let Side::Arc { centre, .. } = round.sides[1].1 else {
                panic!("no arc");
            };
            assert!((centre.y - r).abs() < 1e-12);
            assert!((centre.norm() - (10.0 - r)).abs() < 1e-12);
        }
        // The same arc as a spline gives the same rounds.
        let circle = openkernel_geom::Circle::new(v(0., 0.), Vec3::Z, Vec3::X, 10.).unwrap();
        let arc = NurbsCurve::arc(&circle, 0., PI / 2.).unwrap();
        let spline = Profile::with_curves(
            v(0., 0.),
            Vec3::Z,
            &[line(10., 0.), arc.into(), line(0., 0.)],
        )
        .unwrap();
        for corners in [vec![1], vec![1, 2], vec![0, 1, 2]] {
            let a = quarter.round_corners(&corners, 2.5).unwrap();
            let b = spline.round_corners(&corners, 2.5).unwrap();
            assert!((area(&a) - area(&b)).abs() < 1e-10);
        }
        assert!(quarter.round_corners(&[1, 2], 4.9).is_err());
    }

    #[test]
    fn smooth_joins_cusps_and_missing_corners_are_refused() {
        let corners = [v(0., 0.), v(5., 0.), v(10., 0.), v(10., 10.)];
        let profile = Profile::polygon(Vec3::Z, &corners).unwrap();
        assert_eq!(profile.turn(1), Some(0.0));
        assert!(profile.round_corners(&[1], 1.0).is_err());
        assert!(profile.round_corners(&[4], 1.0).is_err());
        assert!(profile.round_corners(&[2], 0.0).is_err());
        assert!(profile.round_corners(&[2], f64::NAN).is_err());
        assert!(profile.round_corners(&[], 1.0).unwrap() == profile);
    }
}
