//! Regularized inward normal layers of smooth line/circular-arc prisms.
use super::{bad, finish, Body, Curve, ModelError, Surface};
use crate::{Profile, ProfileSide};
use openkernel_math::Vec3;
use std::collections::BTreeSet;
fn unsupported() -> ModelError {
    ModelError::Unsupported("expected smooth line/arc prismatic walls")
}
#[derive(Clone, Copy)]
enum Side {
    Line,
    Arc {
        centre: Vec3,
        radius: f64,
        ccw: bool,
    },
}
impl Side {
    fn profile(self, to: Vec3) -> ProfileSide {
        match self {
            Self::Line => ProfileSide::Line { to },
            Self::Arc { centre, ccw, .. } => ProfileSide::Arc {
                to,
                centre,
                anticlockwise: ccw,
            },
        }
    }
    fn tangent(self, p: Vec3, line: Vec3, axis: Vec3) -> Vec3 {
        match self {
            Self::Line => line,
            Self::Arc { centre, ccw, .. } => {
                axis.cross(p - centre).normalized().unwrap() * if ccw { 1. } else { -1. }
            }
        }
    }
}
pub(super) fn thicken(sheet: &Body, distance: f64) -> Result<Body, ModelError> {
    if distance >= 0.
        || sheet.edges().any(|e| sheet.edge(e).tolerance.is_some())
        || sheet.faces().any(|f| sheet.face(f).loops.len() != 1)
    {
        return Err(unsupported());
    }
    let boundary: Vec<_> = sheet
        .edges()
        .filter(|&e| sheet.edge(e).fins.len() == 1)
        .collect();
    if boundary.len() < 6 {
        return Err(unsupported());
    }
    let mut remaining: BTreeSet<_> = boundary.iter().copied().collect();
    let mut rims = Vec::new();
    while let Some(&first) = remaining.iter().next() {
        let ends = sheet.edge(first).ends.ok_or_else(unsupported)?;
        let start = ends[0];
        let mut current = ends[1];
        let mut rim = vec![sheet.position(start)];
        remaining.remove(&first);
        while current != start {
            rim.push(sheet.position(current));
            let next: Vec<_> = remaining
                .iter()
                .copied()
                .filter(|&e| sheet.edge(e).ends.is_some_and(|v| v.contains(&current)))
                .collect();
            if next.len() != 1 {
                return Err(unsupported());
            }
            let e = next[0];
            remaining.remove(&e);
            let v = sheet.edge(e).ends.unwrap();
            current = if v[0] == current { v[1] } else { v[0] };
        }
        rims.push(rim);
    }
    if rims.len() != 2 || rims[0].len() != rims[1].len() {
        return Err(unsupported());
    }
    let mut p = rims.remove(0);
    let n = p.len();
    let origin = p[0];
    let area = (0..n)
        .map(|i| (p[i] - origin).cross(p[(i + 1) % n] - origin))
        .fold(Vec3::ZERO, |a, b| a + b);
    let mut axis = area.normalized().ok_or_else(unsupported)?;
    let mut height = (rims[0][0] - origin).dot(axis);
    if height < 0. {
        axis = -axis;
        height = -height;
        p.reverse();
    }
    let eps = sheet.res_linear();
    if height <= eps
        || p.iter().any(|q| (*q - origin).dot(axis).abs() > eps)
        || rims[0]
            .iter()
            .any(|q| !p.iter().any(|a| (*a + axis * height).distance(*q) <= eps))
        || sheet.faces().count() != n
    {
        return Err(unsupported());
    }
    let mut sides = Vec::new();
    let mut arcs = 0;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let e = *boundary
            .iter()
            .find(|&&e| {
                sheet.edge(e).ends.is_some_and(|v| {
                    let q = v.map(|v| sheet.position(v));
                    q == [a, b] || q == [b, a]
                })
            })
            .ok_or_else(unsupported)?;
        let f = sheet.faces_of_edge(e)[0];
        let orientation = sheet.face_orientation(f).ok_or_else(unsupported)?.sign();
        let s = sheet
            .face(f)
            .surface
            .and_then(|id| sheet.surface(id).def.as_basic())
            .ok_or_else(unsupported)?;
        let (mut c, _) = sheet.edge_curve(e).ok_or_else(unsupported)?;
        while let Curve::Trimmed(t) = c {
            c = t.basis();
        }
        let side = match (c, s) {
            (Curve::Line(_), Surface::Plane(plane)) => {
                let inward = axis.cross((b - a).normalized().ok_or_else(unsupported)?);
                if (plane.normal * orientation).distance(-inward) > 1e-10 {
                    return Err(unsupported());
                }
                Side::Line
            }
            (Curve::Circle(circle), Surface::Cylinder(cylinder)) => {
                let span = sheet.edge_interval(e).ok_or_else(unsupported)?;
                let forward = sheet.position(sheet.edge(e).ends.unwrap()[0]) == a;
                let ccw = (span.end - span.start)
                    * circle.normal.dot(axis)
                    * if forward { 1. } else { -1. }
                    > 0.;
                if circle.normal.cross(axis).norm() > 1e-10
                    || cylinder.axis.cross(axis).norm() > 1e-10
                    || (circle.radius - cylinder.radius).abs() > eps
                    || (circle.centre - cylinder.point).cross(axis).norm() > eps
                    || orientation != if ccw { 1. } else { -1. }
                {
                    return Err(unsupported());
                }
                arcs += 1;
                Side::Arc {
                    centre: circle.centre,
                    radius: circle.radius,
                    ccw,
                }
            }
            _ => return Err(unsupported()),
        };
        sides.push(side);
    }
    if arcs == 0 {
        return Err(unsupported());
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let ta = sides[i].tangent(
            p[j],
            (p[j] - p[i]).normalized().ok_or_else(unsupported)?,
            axis,
        );
        let tb = sides[j].tangent(
            p[j],
            (p[(j + 1) % n] - p[j])
                .normalized()
                .ok_or_else(unsupported)?,
            axis,
        );
        if ta.distance(tb) > 1e-9 {
            return Err(unsupported());
        }
    }
    let make = |start, edges: &[ProfileSide]| {
        crate::extrude(&Profile::new(start, axis, edges)?, axis * height)
    };
    let edges: Vec<_> = (0..n).map(|i| sides[i].profile(p[(i + 1) % n])).collect();
    let base = make(p[0], &edges)?;
    let mut layer: Option<Body> = None;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let d = -distance;
        let edges = match sides[i] {
            Side::Line => {
                let shift = axis.cross((b - a).normalized().unwrap()) * d;
                vec![
                    ProfileSide::Line { to: b },
                    ProfileSide::Line { to: b + shift },
                    ProfileSide::Line { to: a + shift },
                    ProfileSide::Line { to: a },
                ]
            }
            Side::Arc {
                centre,
                radius,
                ccw,
            } => {
                let target = if ccw { radius - d } else { radius + d };
                if target <= eps {
                    vec![
                        sides[i].profile(b),
                        ProfileSide::Line { to: centre },
                        ProfileSide::Line { to: a },
                    ]
                } else {
                    let at = centre + (a - centre) * (target / radius);
                    let bt = centre + (b - centre) * (target / radius);
                    vec![
                        sides[i].profile(b),
                        ProfileSide::Line { to: bt },
                        ProfileSide::Arc {
                            to: at,
                            centre,
                            anticlockwise: !ccw,
                        },
                        ProfileSide::Line { to: a },
                    ]
                }
            }
        };
        let piece = make(a, &edges)?;
        let clipped =
            crate::intersect(&base, &piece).map_err(|_| bad("curved prism clipping failed"))?;
        layer = Some(match layer.take() {
            None => clipped,
            Some(old) => {
                crate::unite(&old, &clipped).map_err(|_| bad("curved prism union failed"))?
            }
        });
    }
    finish(layer.ok_or(bad("empty curved prism layer"))?)
}
