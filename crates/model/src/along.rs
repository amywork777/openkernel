//! Sweeps of a closed section along a path.
//!
//! The section is carried along the path without turning about it more
//! than the path makes it, and a wall is skinned through copies of it.
//! The wall follows the true sweep to within a tolerance that is checked.

use crate::loft::{loft, LoftOptions};
use crate::primitives::ModelError;
use openkernel_geom::{Curve, NurbsSurface, Surface};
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
/// The path must be smooth and must not close on itself or come back
/// through the solid, and it must not bend more tightly than the section
/// reaches towards the inside of the bend.
///
/// The result has the faces of a loft: one wall on a spline surface
/// through copies of the section, of degree three along the path, and
/// two flat ends on the section and its last copy. Copies are added until
/// the wall is within [`SweepOptions::tolerance`] of the section carried
/// exactly, as measured half way between every two copies.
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
    let stations = follow(path, from, to)?;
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
    let mut stretches = FEWEST;
    let mut failed = ModelError::Unsupported("sweeps that do not come within their tolerance");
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
            degree: 3,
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
            }
            Err(e @ (ModelError::BadProfile(_) | ModelError::Geometry(_))) => failed = e,
            Err(e) => return Err(e),
        }
        stretches *= 2;
    }
    Err(failed)
}

/// The path in [`STEPS`] steps, with a frame carried along it by double
/// reflection (Wang, Jüttler, Zheng and Liu, 2008): the frame at one step
/// is mirrored in the plane half way to the next, and again in the plane
/// that brings its first direction onto the path's direction there.
fn follow(path: &Curve, from: f64, to: f64) -> Result<Vec<Station>, ModelError> {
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
        let aside = (aside - along * aside.dot(along))
            .normalized()
            .ok_or(stalls)?;
        stations.push(Station {
            at,
            frame: [along, aside, along.cross(aside)],
            travelled: last.travelled + length.sqrt(),
        });
    }
    let reach = stations[STEPS].travelled;
    if stations[STEPS].at.distance(start) <= 1e-9 * reach {
        return Err(ModelError::Unsupported("sweeps along closed paths"));
    }
    Ok(stations)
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
