//! Solids swept from a flat profile: pushed along a vector, or turned
//! about an axis.
//!
//! A [`Profile`] is a closed outline of straight sides, circular arcs and
//! splines in a plane. [`extrude`] gives every side a face: a plane for a
//! straight side, a cylinder for an arc and a ruled spline surface for a
//! spline. [`revolve`] gives every side a face of revolution: a plane,
//! cylinder or cone for a straight side, a sphere or torus for an arc and
//! a rational spline surface for a spline. The faces are exact surfaces,
//! never approximations. [`revolve_through`] turns a profile through part of a
//! turn, and closes the two ends with flat faces.

mod corners;

use crate::mass::GAUSS;
use crate::primitives::{ModelError, Solid};
use openkernel_geom::{
    Circle, Cone, Cylinder, Line, NurbsCurve, NurbsSurface, Plane, Sphere, Surface, Torus,
};
use openkernel_math::{Point3, Transform, Vec3};
use openkernel_topo::{Body, EdgeId, Sense, VertexId};
use std::f64::consts::TAU;

/// How close two points of a profile are when they are one point, and how
/// far off its plane a point of it may be.
const NEAR: f64 = 1e-9;

/// One side of a profile, from the corner before it to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProfileSide {
    /// Straight to `to`.
    Line { to: Point3 },
    /// Round `centre` to `to`: anticlockwise about the normal the profile
    /// was given, or clockwise.
    Arc {
        to: Point3,
        centre: Point3,
        anticlockwise: bool,
    },
}

/// One side of a profile that may have spline sides.
#[derive(Clone, Debug, PartialEq)]
pub enum ProfileCurve {
    /// A straight side or an arc.
    Side(ProfileSide),
    /// Along a spline in the profile's plane to its other end, from
    /// whichever of its ends is at the corner before. A closed spline is a
    /// whole outline by itself.
    Spline(NurbsCurve),
}

impl From<ProfileSide> for ProfileCurve {
    fn from(side: ProfileSide) -> ProfileCurve {
        ProfileCurve::Side(side)
    }
}

impl From<NurbsCurve> for ProfileCurve {
    fn from(curve: NurbsCurve) -> ProfileCurve {
        ProfileCurve::Spline(curve)
    }
}

/// A side as a profile holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Line {
        to: Point3,
    },
    /// Anticlockwise about the profile's own normal, or clockwise.
    Arc {
        to: Point3,
        centre: Point3,
        anticlockwise: bool,
    },
    /// Along the profile's spline of this index, from its start to its end.
    Spline {
        to: Point3,
        index: usize,
    },
}

impl Side {
    fn to(&self) -> Point3 {
        match *self {
            Side::Line { to } | Side::Arc { to, .. } | Side::Spline { to, .. } => to,
        }
    }
}

/// A closed outline in a plane that does not cross itself, made of
/// straight sides, circular arcs and splines.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// The normal the outline runs anticlockwise about.
    normal: Vec3,
    /// Each side with the corner it starts from.
    sides: Vec<(Point3, Side)>,
    /// The splines of the spline sides, each running the way the outline
    /// does. A closed one is marked periodic.
    splines: Vec<NurbsCurve>,
}

impl Profile {
    /// The outline that starts at `start` and follows `sides` back to it,
    /// in the plane through `start` with the given normal.
    ///
    /// Fails if the outline does not close, leaves the plane, has a side
    /// of no length, or an arc whose ends are not equally far from its
    /// centre. Whether the outline crosses itself is not checked.
    pub fn new(start: Point3, normal: Vec3, sides: &[ProfileSide]) -> Result<Profile, ModelError> {
        let curves: Vec<ProfileCurve> = sides.iter().map(|&side| side.into()).collect();
        Profile::with_curves(start, normal, &curves)
    }

    /// As [`Profile::new`], for an outline that may have spline sides.
    ///
    /// A spline must lie in the plane and have one end at the corner
    /// before it, and is followed to its other end. A closed spline with
    /// no corner where its ends join is a whole outline by itself, and
    /// starts at `start`.
    pub fn with_curves(
        start: Point3,
        normal: Vec3,
        curves: &[ProfileCurve],
    ) -> Result<Profile, ModelError> {
        let bad = ModelError::BadProfile;
        let normal = normal.normalized().ok_or(bad("the normal has no length"))?;
        let in_plane = |p: Point3| (p - start).dot(normal).abs() <= NEAR;
        let mut held = Vec::with_capacity(curves.len());
        let mut splines = Vec::new();
        let mut from = start;
        for curve in curves {
            let side = match curve {
                ProfileCurve::Side(ProfileSide::Line { to }) => Side::Line { to: *to },
                &ProfileCurve::Side(ProfileSide::Arc {
                    to,
                    centre,
                    anticlockwise,
                }) => {
                    let (a, b) = (from.distance(centre), to.distance(centre));
                    if !in_plane(centre) || (a - b).abs() > NEAR || a <= NEAR {
                        return Err(bad("an arc's ends are not equally far from its centre"));
                    }
                    Side::Arc {
                        to,
                        centre,
                        anticlockwise,
                    }
                }
                ProfileCurve::Spline(spline) => {
                    if !spline.points().iter().all(|&p| in_plane(p)) {
                        return Err(bad("a spline is off the plane"));
                    }
                    let domain = spline.domain();
                    let (first, last) = (spline.point(domain.low), spline.point(domain.high));
                    let (spline, to) = if first.distance(from) <= NEAR {
                        (spline.clone(), last)
                    } else if last.distance(from) <= NEAR {
                        (spline.reversed(), first)
                    } else {
                        return Err(bad("a spline has no end at the corner before it"));
                    };
                    let spline = if first.distance(last) <= NEAR {
                        // A ring: it must be the whole outline, and smooth
                        // where its ends join.
                        let leaving = spline.derivs(domain.low).d1.normalized();
                        let arriving = spline.derivs(domain.high).d1.normalized();
                        let smooth = match (leaving, arriving) {
                            (Some(a), Some(b)) => a.distance(b) <= 1e-9,
                            _ => false,
                        };
                        if curves.len() != 1 || !smooth {
                            return Err(bad(
                                "a closed spline is not a whole smooth outline by itself",
                            ));
                        }
                        spline.with_periodic(true)?
                    } else {
                        spline
                    };
                    splines.push(spline);
                    Side::Spline {
                        to,
                        index: splines.len() - 1,
                    }
                }
            };
            let to = side.to();
            if !in_plane(to) {
                return Err(bad("a corner is off the plane"));
            }
            if from.distance(to) <= NEAR && !matches!(side, Side::Spline { .. }) {
                return Err(bad("a side has no length"));
            }
            held.push((from, side));
            from = to;
        }
        if held.is_empty() || from.distance(start) > NEAR {
            return Err(bad("the outline does not close"));
        }
        let curved = (held.iter()).any(|(_, side)| !matches!(side, Side::Line { .. }));
        let enough = match held.len() {
            1 => matches!(held[0].1, Side::Spline { .. }),
            2 => curved,
            _ => true,
        };
        if !enough {
            return Err(bad("too few sides to enclose anything"));
        }
        let mut profile = Profile {
            normal,
            sides: held,
            splines,
        };
        let area = profile.signed_area();
        if area.abs() <= NEAR * NEAR {
            return Err(bad("the outline encloses nothing"));
        }
        if area < 0.0 {
            // The same outline is anticlockwise about the opposite normal.
            profile.normal = -normal;
            for (_, side) in &mut profile.sides {
                if let Side::Arc { anticlockwise, .. } = side {
                    *anticlockwise = !*anticlockwise;
                }
            }
        }
        Ok(profile)
    }

    /// The outline through `corners` in order, with straight sides.
    pub fn polygon(normal: Vec3, corners: &[Point3]) -> Result<Profile, ModelError> {
        let (&start, rest) = corners
            .split_first()
            .ok_or(ModelError::BadProfile("no corners"))?;
        let sides: Vec<ProfileSide> = rest
            .iter()
            .chain([&start])
            .map(|&to| ProfileSide::Line { to })
            .collect();
        Profile::new(start, normal, &sides)
    }

    /// The normal the outline runs anticlockwise about.
    pub fn normal(&self) -> Vec3 {
        self.normal
    }

    /// The spline that is the whole outline, if one is.
    fn ring(&self) -> Option<&NurbsCurve> {
        match self.sides[..] {
            [(_, Side::Spline { index, .. })] => Some(&self.splines[index]),
            _ => None,
        }
    }

    /// The control points of every spline side, which hold the splines
    /// between them.
    fn spline_points(&self) -> impl Iterator<Item = Point3> + '_ {
        self.splines
            .iter()
            .flat_map(|spline| spline.points().iter().copied())
    }

    /// The area inside the outline, positive when it runs anticlockwise
    /// about the normal.
    fn signed_area(&self) -> f64 {
        let origin = self.sides[0].0;
        let mut twice = 0.0;
        for &(from, side) in &self.sides {
            if let Side::Spline { index, .. } = side {
                // What the line from the origin sweeps as it follows the
                // spline, span by span.
                let spline = &self.splines[index];
                let (knots, _) = spline.knots().distinct();
                for span in knots.windows(2) {
                    let (half, middle) = (0.5 * (span[1] - span[0]), 0.5 * (span[0] + span[1]));
                    for (x, w) in GAUSS {
                        let at = spline.derivs(middle + half * x);
                        twice += (at.point - origin).cross(at.d1).dot(self.normal) * w * half;
                    }
                }
                continue;
            }
            let to = side.to();
            twice += (from - origin).cross(to - origin).dot(self.normal);
            if let Side::Arc {
                centre,
                anticlockwise,
                ..
            } = side
            {
                // The segment between the chord and the arc.
                let radius = from.distance(centre);
                let angle = self.arc_angle(from, side);
                let segment = radius * radius * (angle - angle.sin());
                twice += if anticlockwise { segment } else { -segment };
            }
        }
        0.5 * twice
    }

    /// The angle an arc turns through, between zero and a whole turn.
    fn arc_angle(&self, from: Point3, side: Side) -> f64 {
        let Side::Arc {
            to,
            centre,
            anticlockwise,
        } = side
        else {
            return 0.0;
        };
        let (a, b) = (from - centre, to - centre);
        let angle = a.cross(b).dot(self.normal).atan2(a.dot(b));
        let angle = if anticlockwise { angle } else { -angle };
        angle.rem_euclid(std::f64::consts::TAU)
    }

    /// The direction of travel along a side, part of the way along it.
    fn tangent(&self, from: Point3, side: Side, fraction: f64) -> Vec3 {
        match side {
            Side::Spline { index, .. } => {
                let (spline, domain) = (&self.splines[index], self.splines[index].domain());
                let at = spline.derivs(domain.low + domain.length() * fraction);
                at.d1.normalized().unwrap_or(Vec3::ZERO)
            }
            Side::Line { to } => (to - from).normalized().unwrap_or(Vec3::ZERO),
            Side::Arc {
                centre,
                anticlockwise,
                ..
            } => {
                let radial = self.point_on(from, side, fraction) - centre;
                let way = self.normal.cross(radial).normalized().unwrap_or(Vec3::ZERO);
                if anticlockwise {
                    way
                } else {
                    -way
                }
            }
        }
    }

    /// A point part of the way along a side.
    fn point_on(&self, from: Point3, side: Side, fraction: f64) -> Point3 {
        match side {
            Side::Spline { index, .. } => {
                let (spline, domain) = (&self.splines[index], self.splines[index].domain());
                spline.point(domain.low + domain.length() * fraction)
            }
            Side::Line { to } => from.lerp(to, fraction),
            Side::Arc {
                centre,
                anticlockwise,
                ..
            } => {
                let angle = fraction * self.arc_angle(from, side);
                let angle = if anticlockwise { angle } else { -angle };
                let radial = from - centre;
                centre + radial * angle.cos() + self.normal.cross(radial) * angle.sin()
            }
        }
    }
}

/// Which way a face looks: with its surface's natural normal when that
/// points out of the material at `point`, where the way out is `outward`.
fn facing(surface: &Surface, point: Point3, outward: Vec3) -> Sense {
    match surface.normal_near(point) {
        Some(normal) if normal.dot(outward) < 0.0 => Sense::Negative,
        _ => Sense::Positive,
    }
}

/// The solid swept by pushing a profile along a vector.
///
/// The vector must leave the profile's plane. Arcs need it square to the
/// plane, since a slanted push would make their faces elliptical. A spline
/// side makes a ruled spline face, whichever way it is pushed, and a
/// profile that is one closed spline makes one such face between two ring
/// edges, with no vertices.
pub fn extrude(profile: &Profile, along: Vec3) -> Result<Body, ModelError> {
    let rise = along.dot(profile.normal);
    let length = along.norm();
    if !(length.is_finite() && rise.abs() > NEAR) {
        return Err(ModelError::BadDimension("extrusion vector"));
    }
    let square = along.cross(profile.normal).norm() <= 1e-12 * length;
    let has_arc = (profile.sides.iter()).any(|(_, s)| matches!(s, Side::Arc { .. }));
    if has_arc && !square {
        return Err(ModelError::Unsupported("an arc pushed aslant to its plane"));
    }
    // The profile is the bottom, and the push goes up from it.
    let (base, up) = if rise > 0.0 {
        (Vec3::ZERO, along)
    } else {
        (along, -along)
    };
    let n = profile.normal;
    let direction = up / length;
    let count = profile.sides.len();
    let mut solid = Solid::new();
    let mut extremes: Vec<Point3> = (profile.spline_points())
        .flat_map(|p| [p + base, p + base + up])
        .collect();
    // The surface a spline sweeps: along the spline in `u`, which is the
    // way the profile runs, and along the push in `v`.
    let ruled = |spline: &NurbsCurve| {
        let low = spline.transformed(&Transform::translation(base));
        let high = spline.transformed(&Transform::translation(base + up));
        NurbsSurface::skin(&[low, high], None, 1)
    };
    let x_axis = n
        .any_perpendicular()
        .ok_or(ModelError::BadProfile("the normal has no length"))?;
    if let Some(ring) = profile.ring() {
        // One closed spline: a ring below, a ring above and no corners.
        let start = profile.sides[0].0 + base;
        let mut rim = |lift: Vec3| {
            let curve = ring.transformed(&Transform::translation(lift));
            let curve = solid.body.add_curve(curve, Sense::Positive);
            solid.body.add_edge(None, Some(curve))
        };
        let (low, high) = (rim(base), rim(base + up));
        let bottom = solid.outward_face(Plane::new(start, -n, x_axis)?);
        solid.add_loop(bottom, &[(low, Sense::Negative)])?;
        let top = solid.outward_face(Plane::new(start + up, n, x_axis)?);
        solid.add_loop(top, &[(high, Sense::Positive)])?;
        let side = solid.outward_face(ruled(ring)?);
        solid.add_loop(side, &[(low, Sense::Positive)])?;
        solid.add_loop(side, &[(high, Sense::Negative)])?;
        return solid.finish(&extremes);
    }

    let mut vertex = |solid: &mut Solid, p: Point3| -> VertexId {
        extremes.push(p);
        let point = solid.body.add_point(p);
        solid.body.add_vertex(point)
    };
    let mut low = Vec::with_capacity(count);
    let mut high = Vec::with_capacity(count);
    for &(from, _) in &profile.sides {
        low.push(vertex(&mut solid, from + base));
        high.push(vertex(&mut solid, from + base + up));
    }
    // The edges along the profile at the bottom and the top, each running
    // the way the profile does, and the uprights.
    let rim = |solid: &mut Solid, i: usize, lift: Vec3, ends: [VertexId; 2]| {
        let (from, side) = profile.sides[i];
        let curve = match side {
            Side::Line { to } => {
                let line = Line::new(from + lift, (to - from) / from.distance(to))?;
                solid.body.add_curve(line, Sense::Positive)
            }
            Side::Arc {
                centre,
                anticlockwise,
                ..
            } => {
                // A circle runs anticlockwise about its own normal.
                let about = if anticlockwise { n } else { -n };
                let radius = from.distance(centre);
                let circle = Circle::new(centre + lift, about, (from - centre) / radius, radius)?;
                solid.body.add_curve(circle, Sense::Positive)
            }
            Side::Spline { index, .. } => {
                let spline = profile.splines[index].transformed(&Transform::translation(lift));
                solid.body.add_curve(spline, Sense::Positive)
            }
        };
        Ok::<EdgeId, ModelError>(solid.body.add_edge(Some(ends), Some(curve)))
    };
    let mut bottoms = Vec::with_capacity(count);
    let mut tops = Vec::with_capacity(count);
    let mut uprights = Vec::with_capacity(count);
    for i in 0..count {
        let next = (i + 1) % count;
        bottoms.push(rim(&mut solid, i, base, [low[i], low[next]])?);
        tops.push(rim(&mut solid, i, base + up, [high[i], high[next]])?);
        let line = Line::new(profile.sides[i].0 + base, direction)?;
        let curve = solid.body.add_curve(line, Sense::Positive);
        uprights.push(solid.body.add_edge(Some([low[i], high[i]]), Some(curve)));
    }

    // The ends.
    let start = profile.sides[0].0 + base;
    let bottom = solid.outward_face(Plane::new(start, -n, x_axis)?);
    let uses: Vec<(EdgeId, Sense)> = (bottoms.iter().rev())
        .map(|&edge| (edge, Sense::Negative))
        .collect();
    solid.add_loop(bottom, &uses)?;
    let top = solid.outward_face(Plane::new(start + up, n, x_axis)?);
    let uses: Vec<(EdgeId, Sense)> = tops.iter().map(|&edge| (edge, Sense::Positive)).collect();
    solid.add_loop(top, &uses)?;

    // The sides. The material is on the left of the profile, so the way
    // out of a side is to the right of travel.
    for i in 0..count {
        let next = (i + 1) % count;
        let (from, side) = profile.sides[i];
        let middle = profile.point_on(from, side, 0.5) + base;
        let surface: Surface = match side {
            Side::Spline { index, .. } => ruled(&profile.splines[index])?.into(),
            Side::Line { to } => {
                let travel = to - from;
                let outward = travel
                    .cross(up)
                    .normalized()
                    .ok_or(ModelError::BadDimension("extrusion vector"))?;
                Plane::new(from + base, outward, travel.normalized().unwrap_or(x_axis))?.into()
            }
            Side::Arc { centre, .. } => {
                let radius = from.distance(centre);
                Cylinder::new(centre + base, n, radius, (from - centre) / radius)?.into()
            }
        };
        let travel = profile.tangent(from, side, 0.5);
        let outward = travel.cross(up);
        let sense = facing(&surface, middle, outward);
        let face = solid.face(surface, sense);
        solid.add_loop(
            face,
            &[
                (bottoms[i], Sense::Positive),
                (uprights[next], Sense::Positive),
                (tops[i], Sense::Negative),
                (uprights[i], Sense::Negative),
            ],
        )?;
    }
    solid.finish(&extremes)
}

/// The solid between a profile and a copy of it drawn toward a point or
/// away from it: a piece of the cone over the profile from `apex`.
///
/// Each point of the copy is `share` of the way from the apex to its point
/// of the profile. A share of a half is a frustum that ends half way to
/// the apex, a share of two one that ends as far beyond the profile as
/// the apex is before it, and a share of nought the whole cone, which
/// comes to a point at the apex. The apex must be off the profile's plane
/// and the share not one.
///
/// A straight side makes a flat face, a triangle where the solid comes to
/// a point, and a spline side a ruled spline face, part of the cone over
/// the spline. Arcs and outlines that are one closed spline are not
/// drawn.
pub fn taper(profile: &Profile, apex: Point3, share: f64) -> Result<Body, ModelError> {
    const ARC: ModelError = ModelError::Unsupported("an arc drawn toward a point");
    const SIZE: ModelError = ModelError::BadDimension("taper");
    let n = profile.normal;
    let start = profile.sides[0].0;
    let height = (apex - start).dot(n);
    if !(share.is_finite() && share >= 0.0 && (share - 1.0).abs() > NEAR && height.abs() > NEAR) {
        return Err(SIZE);
    }
    if profile.ring().is_some() {
        return Err(ModelError::Unsupported(
            "a closed spline drawn toward a point",
        ));
    }
    // The end that is lower along the normal is the bottom. From the
    // profile to its copy each point goes 1 − share of the way to the apex.
    let factors = if height * (1.0 - share) > 0.0 {
        [1.0, share]
    } else {
        [share, 1.0]
    };
    let place = |p: Point3, factor: f64| apex + (p - apex) * factor;
    let drawn = |spline: &NurbsCurve, factor: f64| -> Result<NurbsCurve, ModelError> {
        if factor == 1.0 {
            return Ok(spline.clone());
        }
        Ok(match Transform::scaling(apex, factor) {
            Some(scale) => spline.transformed(&scale),
            // All of it is at the apex.
            None => NurbsCurve::new(
                spline.degree(),
                spline.knots().clone(),
                vec![apex; spline.points().len()],
                spline.weights().map(<[f64]>::to_vec),
            )?,
        })
    };
    let count = profile.sides.len();
    let mut solid = Solid::new();
    let mut extremes: Vec<Point3> = (profile.spline_points())
        .flat_map(|p| factors.map(|factor| place(p, factor)))
        .collect();
    let x_axis = n
        .any_perpendicular()
        .ok_or(ModelError::BadProfile("the normal has no length"))?;
    // The corners of each end, which are one corner where it is the apex.
    let mut corners = |solid: &mut Solid, factor: f64| -> Vec<VertexId> {
        let mut vertex = |p: Point3| {
            extremes.push(p);
            let point = solid.body.add_point(p);
            solid.body.add_vertex(point)
        };
        if factor == 0.0 {
            return vec![vertex(apex); count];
        }
        (profile.sides.iter())
            .map(|&(from, _)| vertex(place(from, factor)))
            .collect()
    };
    let low = corners(&mut solid, factors[0]);
    let high = corners(&mut solid, factors[1]);
    // The edges along the profile at each end, each running the way the
    // profile does, and none where the end is the apex.
    let rim = |solid: &mut Solid, i: usize, factor: f64, ends: [VertexId; 2]| {
        if factor == 0.0 {
            return Ok::<Option<EdgeId>, ModelError>(None);
        }
        let (from, side) = profile.sides[i];
        let curve = match side {
            Side::Line { to } => {
                let line = Line::new(place(from, factor), (to - from) / from.distance(to))?;
                solid.body.add_curve(line, Sense::Positive)
            }
            Side::Spline { index, .. } => {
                let spline = drawn(&profile.splines[index], factor)?;
                solid.body.add_curve(spline, Sense::Positive)
            }
            Side::Arc { .. } => return Err(ARC),
        };
        Ok(Some(solid.body.add_edge(Some(ends), Some(curve))))
    };
    let mut bottoms = Vec::with_capacity(count);
    let mut tops = Vec::with_capacity(count);
    let mut uprights = Vec::with_capacity(count);
    for i in 0..count {
        let next = (i + 1) % count;
        bottoms.push(rim(&mut solid, i, factors[0], [low[i], low[next]])?);
        tops.push(rim(&mut solid, i, factors[1], [high[i], high[next]])?);
        let from = profile.sides[i].0;
        let (foot, head) = (place(from, factors[0]), place(from, factors[1]));
        let line = Line::new(foot, (head - foot).normalized().ok_or(SIZE)?)?;
        let curve = solid.body.add_curve(line, Sense::Positive);
        uprights.push(solid.body.add_edge(Some([low[i], high[i]]), Some(curve)));
    }

    // The ends. An end at the apex has no face.
    let whole = |edges: &[Option<EdgeId>]| edges.iter().copied().collect::<Option<Vec<EdgeId>>>();
    if let Some(edges) = whole(&bottoms) {
        let bottom = solid.outward_face(Plane::new(place(start, factors[0]), -n, x_axis)?);
        let uses: Vec<(EdgeId, Sense)> = (edges.iter().rev())
            .map(|&edge| (edge, Sense::Negative))
            .collect();
        solid.add_loop(bottom, &uses)?;
    }
    if let Some(edges) = whole(&tops) {
        let top = solid.outward_face(Plane::new(place(start, factors[1]), n, x_axis)?);
        let uses: Vec<(EdgeId, Sense)> =
            edges.iter().map(|&edge| (edge, Sense::Positive)).collect();
        solid.add_loop(top, &uses)?;
    }

    // The sides, as an extrusion's: the way out is to the right of travel.
    for i in 0..count {
        let next = (i + 1) % count;
        let (from, side) = profile.sides[i];
        let middle = profile.point_on(from, side, 0.5);
        let (foot, head) = (place(middle, factors[0]), place(middle, factors[1]));
        let up = head - foot;
        let surface: Surface = match side {
            Side::Spline { index, .. } => {
                let spline = &profile.splines[index];
                let ends = [drawn(spline, factors[0])?, drawn(spline, factors[1])?];
                NurbsSurface::skin(&ends, None, 1)?.into()
            }
            Side::Line { to } => {
                let travel = to - from;
                let outward = travel.cross(up).normalized().ok_or(SIZE)?;
                // The side's own corner is on its face, whichever end is
                // the profile's.
                Plane::new(from, outward, travel.normalized().unwrap_or(x_axis))?.into()
            }
            Side::Arc { .. } => return Err(ARC),
        };
        let outward = profile.tangent(from, side, 0.5).cross(up);
        let sense = facing(&surface, foot.lerp(head, 0.5), outward);
        let face = solid.face(surface, sense);
        let mut uses = Vec::with_capacity(4);
        uses.extend(bottoms[i].map(|edge| (edge, Sense::Positive)));
        uses.push((uprights[next], Sense::Positive));
        uses.extend(tops[i].map(|edge| (edge, Sense::Negative)));
        uses.push((uprights[i], Sense::Negative));
        solid.add_loop(face, &uses)?;
    }
    solid.finish(&extremes)
}

/// The axis a profile is turned about, and what is measured from it.
struct Turning {
    origin: Point3,
    axis: Vec3,
    /// The direction away from the axis on the profile's side of it.
    out: Vec3,
}

impl Turning {
    /// Fails unless the profile's plane contains the axis and the profile
    /// lies to one side of it.
    fn of(profile: &Profile, origin: Point3, axis: Vec3) -> Result<Turning, ModelError> {
        let bad = ModelError::BadProfile;
        let axis = axis.normalized().ok_or(bad("the axis has no length"))?;
        let n = profile.normal;
        if axis.dot(n).abs() > 1e-9 || (profile.sides[0].0 - origin).dot(n).abs() > NEAR {
            return Err(bad("the axis is not in the profile's plane"));
        }
        let mut turning = Turning {
            origin,
            axis,
            out: Vec3::ZERO,
        };
        for &(from, side) in &profile.sides {
            // A spline may wander: it is looked at all the way along.
            let looks = match side {
                Side::Spline { .. } => 32,
                _ => 2,
            };
            for look in 0..looks {
                let p = profile.point_on(from, side, look as f64 / looks as f64);
                let radial = p - turning.foot(p);
                if radial.norm() > NEAR {
                    if turning.out == Vec3::ZERO {
                        turning.out = radial / radial.norm();
                    } else if radial.dot(turning.out) < 0.0 {
                        return Err(bad("the profile crosses the axis"));
                    }
                }
            }
        }
        if turning.out == Vec3::ZERO {
            return Err(bad("the profile lies on the axis"));
        }
        Ok(turning)
    }

    fn height(&self, p: Point3) -> f64 {
        (p - self.origin).dot(self.axis)
    }

    fn foot(&self, p: Point3) -> Point3 {
        self.origin + self.axis * self.height(p)
    }

    fn radius(&self, p: Point3) -> f64 {
        p.distance(self.foot(p))
    }

    fn on_axis(&self, p: Point3) -> bool {
        self.radius(p) <= NEAR
    }

    /// The way round the axis on the profile's side of it.
    fn round(&self) -> Vec3 {
        self.axis.cross(self.out)
    }

    /// The corners of a square about the circle a point goes round.
    fn reach(&self, p: Point3) -> [Point3; 4] {
        let (foot, r) = (self.foot(p), self.radius(p));
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
            .map(|(a, b)| foot + self.out * (r * a) + self.round() * (r * b))
    }

    /// The surface a side sweeps, and the point where it closes on the
    /// axis if it is a cone that reaches its apex.
    fn surface(
        &self,
        profile: &Profile,
        from: Point3,
        side: Side,
    ) -> Result<(Surface, Option<Point3>), ModelError> {
        let (axis, out) = (self.axis, self.out);
        let mut apex = None;
        let surface: Surface = match side {
            Side::Spline { index, .. } => {
                // The angle round the axis in `u`, from where the profile
                // is, and the spline's own parameter in `v`.
                let reaches = (0..=32)
                    .any(|look| self.on_axis(profile.point_on(from, side, look as f64 / 32.0)));
                if reaches {
                    return Err(ModelError::Unsupported(
                        "a spline turned about an axis that it reaches",
                    ));
                }
                NurbsSurface::revolve(&profile.splines[index], self.origin, axis)?.into()
            }
            Side::Line { to } => {
                let dr = self.radius(to) - self.radius(from);
                let dh = self.height(to) - self.height(from);
                if dh.abs() <= NEAR {
                    Plane::new(self.foot(from), axis, out)?.into()
                } else if dr.abs() <= NEAR {
                    Cylinder::new(self.origin, axis, self.radius(from), out)?.into()
                } else {
                    // The cone's own axis points from its apex to its wide
                    // end, and its radius is measured where it is placed.
                    let (wide, narrow) = if dr > 0.0 { (to, from) } else { (from, to) };
                    let own = if self.height(narrow) > self.height(wide) {
                        -axis
                    } else {
                        axis
                    };
                    if self.on_axis(narrow) {
                        apex = Some(narrow);
                    }
                    let slope = dr.abs().atan2(dh.abs());
                    Cone::new(self.foot(wide), own, self.radius(wide), slope, out)?.into()
                }
            }
            Side::Arc { centre, .. } => {
                let minor = from.distance(centre);
                if self.on_axis(centre) {
                    Sphere::new(centre, minor, axis, out)?.into()
                } else if (centre - self.foot(centre)).dot(out) > NEAR {
                    // A trimmed arc can stay clear of the axis even when
                    // its supporting circle crosses it. Check the radial
                    // minimum over the actual arc, including its extremum.
                    let radial = from - centre;
                    let direction = if let Side::Arc {
                        anticlockwise: true,
                        ..
                    } = side
                    {
                        1.0
                    } else {
                        -1.0
                    };
                    let a = radial.dot(out);
                    let b = profile.normal.cross(radial).dot(out) * direction;
                    let angle = profile.arc_angle(from, side);
                    let minimum_at =
                        (b.atan2(a) + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU);
                    let mut low = a.min(a * angle.cos() + b * angle.sin());
                    if minimum_at <= angle {
                        low = low.min(-a.hypot(b));
                    }
                    if self.radius(centre) + low <= NEAR {
                        return Err(ModelError::Unsupported(
                            "a toroidal arc that reaches the axis",
                        ));
                    }
                    Torus::new(self.foot(centre), axis, self.radius(centre), minor, out)?.into()
                } else {
                    return Err(ModelError::Unsupported(
                        "an arc turned about an axis that passes through its circle",
                    ));
                }
            }
        };
        Ok((surface, apex))
    }
}

/// The solid swept by turning a profile once about an axis.
///
/// The profile's plane must contain the axis, and the profile must lie to
/// one side of it. A corner may be on the axis, and so may a straight
/// side, which then makes no face. A spline side must keep off the axis.
/// A profile that is one closed spline makes one face with no edges, as a
/// torus has.
pub fn revolve(profile: &Profile, origin: Point3, axis: Vec3) -> Result<Body, ModelError> {
    let turning = Turning::of(profile, origin, axis)?;
    let n = profile.normal;
    let count = profile.sides.len();
    let mut solid = Solid::new();
    let mut extremes: Vec<Point3> = (profile.spline_points())
        .flat_map(|p| turning.reach(p))
        .collect();
    if profile.ring().is_some() {
        let (from, side) = profile.sides[0];
        let (surface, _) = turning.surface(profile, from, side)?;
        let travel = profile.tangent(from, side, 0.0);
        let sense = facing(&surface, from, travel.cross(n));
        solid.face(surface, sense);
        return solid.finish(&extremes);
    }

    // A ring where each corner goes round, anticlockwise about the axis.
    let mut rings: Vec<Option<EdgeId>> = Vec::with_capacity(count);
    for &(corner, _) in &profile.sides {
        extremes.extend(turning.reach(corner));
        rings.push(if turning.on_axis(corner) {
            None
        } else {
            let (foot, r) = (turning.foot(corner), turning.radius(corner));
            let circle = Circle::new(foot, turning.axis, turning.out, r)?;
            let curve = solid.body.add_curve(circle, Sense::Positive);
            Some(solid.body.add_edge(None, Some(curve)))
        });
    }
    let round = turning.round();
    for i in 0..count {
        let next = (i + 1) % count;
        let (from, side) = profile.sides[i];
        let to = side.to();
        if turning.on_axis(from) && turning.on_axis(to) {
            match side {
                // A side along the axis sweeps nothing.
                Side::Line { .. } => continue,
                Side::Arc { .. } | Side::Spline { .. } => {}
            }
        }
        let (surface, apex) = turning.surface(profile, from, side)?;
        let middle = profile.point_on(from, side, 0.5);
        let travel = profile.tangent(from, side, 0.5);
        let sense = facing(&surface, middle, travel.cross(n));
        let face = solid.face(surface, sense);
        // Each ring keeps the face on its left, seen from outside.
        for (ring, corner, at_end) in [(rings[i], from, false), (rings[next], to, true)] {
            let Some(ring) = ring else {
                if apex.is_some_and(|p| p.distance(corner) <= NEAR) {
                    let point = solid.body.add_point(corner);
                    let vertex = solid.body.add_vertex(point);
                    solid.body.add_vertex_loop(face, vertex);
                }
                continue;
            };
            let along = profile.tangent(from, side, if at_end { 1.0 } else { 0.0 });
            let outward = along.cross(n);
            let into_face = if at_end { -along } else { along };
            let sense = if outward.cross(round).dot(into_face) > 0.0 {
                Sense::Positive
            } else {
                Sense::Negative
            };
            solid.add_loop(face, &[(ring, sense)])?;
        }
    }
    solid.finish(&extremes)
}

/// The solid swept by turning a profile through part of a turn about an
/// axis: anticlockwise about the axis for a positive angle, clockwise for
/// a negative one.
///
/// The profile is as for [`revolve`]. Every side off the axis sweeps one
/// face, between the side where it starts, the side where it stops and the
/// arcs its two corners go along; a corner on the axis is one vertex. The
/// two ends are flat faces of the profile's shape. A profile that is one
/// closed spline sweeps one face between two ring edges. A whole turn,
/// either way, gives what [`revolve`] gives.
pub fn revolve_through(
    profile: &Profile,
    origin: Point3,
    axis: Vec3,
    angle: f64,
) -> Result<Body, ModelError> {
    /// The least angle to turn through, and how near a whole turn counts
    /// as one.
    const LEAST: f64 = 1e-9;
    let size = angle.abs();
    if !(LEAST..=TAU + LEAST).contains(&size) {
        return Err(ModelError::BadDimension("angle of revolution"));
    }
    if size >= TAU - LEAST {
        return revolve(profile, origin, axis);
    }
    use Sense::{Negative, Positive};
    let turning = Turning::of(profile, origin, axis)?;
    let n = profile.normal;
    let count = profile.sides.len();
    // The profile where the sweep starts and where it stops, going
    // anticlockwise about the axis.
    let ends = [angle.min(0.0), angle.max(0.0)].map(|at| {
        Transform::rotation(origin, turning.axis, at).expect("the axis is a unit vector")
    });
    // Whether the profile runs anticlockwise about the way it is swept.
    let with = n.dot(turning.round()) > 0.0;
    let mut solid = Solid::new();
    let mut extremes: Vec<Point3> = (profile.spline_points())
        .flat_map(|p| turning.reach(p))
        .collect();
    // The flat face at the start or the end, which looks back along the
    // sweep at the start and on along it at the end.
    let cap = |solid: &mut Solid, end: usize, edges: &[EdgeId]| -> Result<(), ModelError> {
        let last = end == 1;
        let onward = ends[end].vector(turning.round());
        let out = if last { onward } else { -onward };
        let cap = solid.outward_face(Plane::new(origin, out, turning.axis)?);
        let uses: Vec<(EdgeId, Sense)> = if with == last {
            edges.iter().map(|&edge| (edge, Positive)).collect()
        } else {
            (edges.iter().rev()).map(|&edge| (edge, Negative)).collect()
        };
        solid.add_loop(cap, &uses)
    };
    if let Some(ring) = profile.ring() {
        // One closed spline: a ring at the start, a ring at the end and
        // no corners.
        let (from, side) = profile.sides[0];
        let (surface, _) = turning.surface(profile, from, side)?;
        let travel = profile.tangent(from, side, 0.0);
        let sense = facing(&surface, from, travel.cross(n));
        let face = solid.face(surface, sense);
        for (end, placed) in ends.iter().enumerate() {
            let curve = (solid.body).add_curve(ring.transformed(placed), Positive);
            let rim = solid.body.add_edge(None, Some(curve));
            // The face is on the left of the ring at the start when the
            // profile runs anticlockwise about the sweep.
            let on_face = if with == (end == 0) {
                Positive
            } else {
                Negative
            };
            solid.add_loop(face, &[(rim, on_face)])?;
            cap(&mut solid, end, &[rim])?;
        }
        return solid.finish(&extremes);
    }

    // Each corner at the start and at the end, and the arc between.
    let mut corners: Vec<[VertexId; 2]> = Vec::with_capacity(count);
    let mut arcs: Vec<Option<EdgeId>> = Vec::with_capacity(count);
    for &(corner, _) in &profile.sides {
        extremes.extend(turning.reach(corner));
        let mut vertex = |p: Point3| {
            let point = solid.body.add_point(p);
            solid.body.add_vertex(point)
        };
        if turning.on_axis(corner) {
            let only = vertex(corner);
            corners.push([only, only]);
            arcs.push(None);
        } else {
            let start = ends[0].point(corner);
            let pair = [vertex(start), vertex(ends[1].point(corner))];
            let (foot, r) = (turning.foot(corner), turning.radius(corner));
            let circle = Circle::new(foot, turning.axis, (start - foot) / r, r)?;
            let curve = solid.body.add_curve(circle, Positive);
            corners.push(pair);
            arcs.push(Some(solid.body.add_edge(Some(pair), Some(curve))));
        }
    }
    // Each side at the start and at the end, running as the profile does.
    // A straight side along the axis is one edge, which both ends share.
    let mut copies: Vec<[EdgeId; 2]> = Vec::with_capacity(count);
    for i in 0..count {
        let next = (i + 1) % count;
        let (from, side) = profile.sides[i];
        let mut copy = |end: usize| -> Result<EdgeId, ModelError> {
            let curve = match side {
                Side::Spline { index, .. } => {
                    let spline = profile.splines[index].transformed(&ends[end]);
                    solid.body.add_curve(spline, Positive)
                }
                Side::Line { to } => {
                    let line = Line::new(from, (to - from) / from.distance(to))?;
                    solid.body.add_curve(line.transformed(&ends[end]), Positive)
                }
                Side::Arc {
                    centre,
                    anticlockwise,
                    ..
                } => {
                    let about = if anticlockwise { n } else { -n };
                    let radius = from.distance(centre);
                    let circle = Circle::new(centre, about, (from - centre) / radius, radius)?;
                    (solid.body).add_curve(circle.transformed(&ends[end]), Positive)
                }
            };
            let between = [corners[i][end], corners[next][end]];
            Ok(solid.body.add_edge(Some(between), Some(curve)))
        };
        let along_axis = matches!(side, Side::Line { .. })
            && turning.on_axis(from)
            && turning.on_axis(side.to());
        let first = copy(0)?;
        copies.push([first, if along_axis { first } else { copy(1)? }]);
    }

    // What each side sweeps. Seen from outside with the profile running
    // anticlockwise about the sweep, the face is on the left of its side
    // at the start, of the arc at the side's far corner, of the side at
    // the end taken backwards and of the arc at its near corner taken
    // backwards. With the profile the other way, all of that is reversed.
    for i in 0..count {
        let next = (i + 1) % count;
        let (from, side) = profile.sides[i];
        if copies[i][0] == copies[i][1] {
            continue;
        }
        let (surface, _) = turning.surface(profile, from, side)?;
        let middle = profile.point_on(from, side, 0.5);
        let travel = profile.tangent(from, side, 0.5);
        let sense = facing(&surface, middle, travel.cross(n));
        let face = solid.face(surface, sense);
        let mut uses = vec![(copies[i][0], Positive)];
        uses.extend(arcs[next].map(|arc| (arc, Positive)));
        uses.push((copies[i][1], Negative));
        uses.extend(arcs[i].map(|arc| (arc, Negative)));
        if !with {
            uses.reverse();
            for (_, sense) in &mut uses {
                *sense = sense.flipped();
            }
        }
        solid.add_loop(face, &uses)?;
    }

    for end in 0..2 {
        let edges: Vec<EdgeId> = copies.iter().map(|copy| copy[end]).collect();
        cap(&mut solid, end, &edges)?;
    }
    solid.finish(&extremes)
}
