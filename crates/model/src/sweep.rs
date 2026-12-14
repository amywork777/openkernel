//! Solids swept from a flat profile: pushed along a vector, or turned
//! about an axis.
//!
//! A [`Profile`] is a closed outline of straight sides and circular arcs
//! in a plane. [`extrude`] gives every side a face: a plane for a straight
//! side and a cylinder for an arc. [`revolve`] gives every side a face of
//! revolution: a plane, cylinder or cone for a straight side, a sphere or
//! torus for an arc. The faces are exact analytic surfaces, never
//! approximations.

use crate::primitives::{ModelError, Solid};
use openkernel_geom::{Circle, Cone, Cylinder, Line, Plane, Sphere, Surface, Torus};
use openkernel_math::{Point3, Vec3};
use openkernel_topo::{Body, EdgeId, Sense, VertexId};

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

impl ProfileSide {
    fn to(&self) -> Point3 {
        match *self {
            ProfileSide::Line { to } | ProfileSide::Arc { to, .. } => to,
        }
    }
}

/// A closed outline in a plane that does not cross itself, made of
/// straight sides and circular arcs.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// The normal the outline runs anticlockwise about.
    normal: Vec3,
    /// Each side with the corner it starts from. An arc's flag has been
    /// turned to mean anticlockwise about `normal`.
    sides: Vec<(Point3, ProfileSide)>,
}

impl Profile {
    /// The outline that starts at `start` and follows `sides` back to it,
    /// in the plane through `start` with the given normal.
    ///
    /// Fails if the outline does not close, leaves the plane, has a side
    /// of no length, or an arc whose ends are not equally far from its
    /// centre. Whether the outline crosses itself is not checked.
    pub fn new(start: Point3, normal: Vec3, sides: &[ProfileSide]) -> Result<Profile, ModelError> {
        let bad = ModelError::BadProfile;
        let normal = normal.normalized().ok_or(bad("the normal has no length"))?;
        let in_plane = |p: Point3| (p - start).dot(normal).abs() <= NEAR;
        let mut held = Vec::with_capacity(sides.len());
        let mut from = start;
        for &side in sides {
            let to = side.to();
            if !in_plane(to) {
                return Err(bad("a corner is off the plane"));
            }
            if from.distance(to) <= NEAR {
                return Err(bad("a side has no length"));
            }
            if let ProfileSide::Arc { centre, .. } = side {
                let (a, b) = (from.distance(centre), to.distance(centre));
                if !in_plane(centre) || (a - b).abs() > NEAR || a <= NEAR {
                    return Err(bad("an arc's ends are not equally far from its centre"));
                }
            }
            held.push((from, side));
            from = to;
        }
        if held.is_empty() || from.distance(start) > NEAR {
            return Err(bad("the outline does not close"));
        }
        let enough = match held.len() {
            1 => false,
            2 => held
                .iter()
                .any(|(_, s)| matches!(s, ProfileSide::Arc { .. })),
            _ => true,
        };
        if !enough {
            return Err(bad("too few sides to enclose anything"));
        }
        let mut profile = Profile {
            normal,
            sides: held,
        };
        let area = profile.signed_area();
        if area.abs() <= NEAR * NEAR {
            return Err(bad("the outline encloses nothing"));
        }
        if area < 0.0 {
            // The same outline is anticlockwise about the opposite normal.
            profile.normal = -normal;
            for (_, side) in &mut profile.sides {
                if let ProfileSide::Arc { anticlockwise, .. } = side {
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

    /// The area inside the outline, positive when it runs anticlockwise
    /// about the normal.
    fn signed_area(&self) -> f64 {
        let origin = self.sides[0].0;
        let mut twice = 0.0;
        for &(from, side) in &self.sides {
            let to = side.to();
            twice += (from - origin).cross(to - origin).dot(self.normal);
            if let ProfileSide::Arc {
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
    fn arc_angle(&self, from: Point3, side: ProfileSide) -> f64 {
        let ProfileSide::Arc {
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
    fn tangent(&self, from: Point3, side: ProfileSide, fraction: f64) -> Vec3 {
        match side {
            ProfileSide::Line { to } => (to - from).normalized().unwrap_or(Vec3::ZERO),
            ProfileSide::Arc {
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
    fn point_on(&self, from: Point3, side: ProfileSide, fraction: f64) -> Point3 {
        match side {
            ProfileSide::Line { to } => from.lerp(to, fraction),
            ProfileSide::Arc {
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
/// plane, since a slanted push would make their faces elliptical.
pub fn extrude(profile: &Profile, along: Vec3) -> Result<Body, ModelError> {
    let rise = along.dot(profile.normal);
    let length = along.norm();
    if !(length.is_finite() && rise.abs() > NEAR) {
        return Err(ModelError::BadDimension("extrusion vector"));
    }
    let square = along.cross(profile.normal).norm() <= 1e-12 * length;
    let has_arc = (profile.sides.iter()).any(|(_, s)| matches!(s, ProfileSide::Arc { .. }));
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
    let mut extremes = Vec::with_capacity(2 * count);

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
            ProfileSide::Line { to } => {
                let line = Line::new(from + lift, (to - from) / from.distance(to))?;
                solid.body.add_curve(line, Sense::Positive)
            }
            ProfileSide::Arc {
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
    let x_axis = n
        .any_perpendicular()
        .ok_or(ModelError::BadProfile("the normal has no length"))?;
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
            ProfileSide::Line { to } => {
                let travel = to - from;
                let outward = travel
                    .cross(up)
                    .normalized()
                    .ok_or(ModelError::BadDimension("extrusion vector"))?;
                Plane::new(from + base, outward, travel.normalized().unwrap_or(x_axis))?.into()
            }
            ProfileSide::Arc { centre, .. } => {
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

/// The solid swept by turning a profile once about an axis.
///
/// The profile's plane must contain the axis, and the profile must lie to
/// one side of it. A corner may be on the axis, and so may a straight
/// side, which then makes no face.
pub fn revolve(profile: &Profile, origin: Point3, axis: Vec3) -> Result<Body, ModelError> {
    let bad = ModelError::BadProfile;
    let axis = axis.normalized().ok_or(bad("the axis has no length"))?;
    let height = |p: Point3| (p - origin).dot(axis);
    let foot = |p: Point3| origin + axis * height(p);
    let radius = |p: Point3| p.distance(foot(p));
    let n = profile.normal;
    if axis.dot(n).abs() > 1e-9 || (profile.sides[0].0 - origin).dot(n).abs() > NEAR {
        return Err(bad("the axis is not in the profile's plane"));
    }
    // The direction away from the axis on the profile's side of it.
    let mut out = Vec3::ZERO;
    for &(from, side) in &profile.sides {
        for fraction in [0.0, 0.5] {
            let p = profile.point_on(from, side, fraction);
            let radial = p - foot(p);
            if radial.norm() > NEAR {
                if out == Vec3::ZERO {
                    out = radial / radial.norm();
                } else if radial.dot(out) < 0.0 {
                    return Err(bad("the profile crosses the axis"));
                }
            }
        }
    }
    if out == Vec3::ZERO {
        return Err(bad("the profile lies on the axis"));
    }
    let on_axis = |p: Point3| radius(p) <= NEAR;
    let count = profile.sides.len();
    let mut solid = Solid::new();
    let mut extremes = Vec::new();

    // A ring where each corner goes round, anticlockwise about the axis.
    let mut rings: Vec<Option<EdgeId>> = Vec::with_capacity(count);
    for &(corner, _) in &profile.sides {
        let (r, h) = (radius(corner), height(corner));
        for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            extremes.push(origin + axis * h + out * (r * a) + axis.cross(out) * (r * b));
        }
        rings.push(if on_axis(corner) {
            None
        } else {
            let circle = Circle::new(foot(corner), axis, out, r)?;
            let curve = solid.body.add_curve(circle, Sense::Positive);
            Some(solid.body.add_edge(None, Some(curve)))
        });
    }
    // The way round the axis at a point on the profile's side.
    let round = axis.cross(out);
    for i in 0..count {
        let next = (i + 1) % count;
        let (from, side) = profile.sides[i];
        let to = side.to();
        if on_axis(from) && on_axis(to) {
            match side {
                // A side along the axis sweeps nothing.
                ProfileSide::Line { .. } => continue,
                ProfileSide::Arc { .. } => {}
            }
        }
        let mut apex = None;
        let surface: Surface = match side {
            ProfileSide::Line { to } => {
                let (dr, dh) = (radius(to) - radius(from), height(to) - height(from));
                if dh.abs() <= NEAR {
                    Plane::new(foot(from), axis, out)?.into()
                } else if dr.abs() <= NEAR {
                    Cylinder::new(origin, axis, radius(from), out)?.into()
                } else {
                    // The cone's own axis points from its wide end to its
                    // apex, and its radius is measured where it is placed.
                    let (wide, narrow) = if dr > 0.0 { (to, from) } else { (from, to) };
                    let own = if height(narrow) > height(wide) {
                        axis
                    } else {
                        -axis
                    };
                    if on_axis(narrow) {
                        apex = Some(narrow);
                    }
                    Cone::new(foot(wide), own, radius(wide), dr.abs().atan2(dh.abs()), out)?.into()
                }
            }
            ProfileSide::Arc { centre, .. } => {
                let minor = from.distance(centre);
                if on_axis(centre) {
                    Sphere::new(centre, minor, axis, out)?.into()
                } else if radius(centre) > minor + NEAR {
                    Torus::new(foot(centre), axis, radius(centre), minor, out)?.into()
                } else {
                    return Err(ModelError::Unsupported(
                        "an arc turned about an axis that passes through its circle",
                    ));
                }
            }
        };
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
