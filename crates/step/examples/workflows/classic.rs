//! Runs the steps of a case of `tests/workflows/classic_cases.txt`, which
//! explains them at its top.
use crate::plan::Result;
use openkernel_geom::{Circle, NurbsCurve, Plane};
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, blend_variable, block, chamfer_edges, cylinder, draft_faces, extrude, hollow,
    intersect, nearest_point, offset_faces, revolve, revolve_through, sphere, subtract,
    sweep_along, unite, Profile, ProfileSide, SweepOptions,
};
use openkernel_topo::{Body, EdgeId, EntityRef, FaceId, VertexId};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

fn numbers(words: &[&str]) -> Result<Vec<f64>> {
    Ok(words
        .iter()
        .map(|w| w.parse())
        .collect::<std::result::Result<_, _>>()?)
}

/// The outline of a `prism` or a `spin`, put in space by `place`.
fn outline(words: &[&str], normal: Vec3, place: &dyn Fn(f64, f64) -> Point3) -> Result<Profile> {
    let (mut sides, mut at, mut last) = (Vec::new(), 0, Vec3::ZERO);
    while at < words.len() {
        let side = if words[at] == "L" {
            let n = numbers(&words[at + 1..at + 3])?;
            at += 3;
            last = place(n[0], n[1]);
            ProfileSide::Line { to: last }
        } else {
            let n = numbers(&words[at + 1..at + 5])?;
            let anticlockwise = words[at + 5] == "left";
            at += 6;
            last = place(n[0], n[1]);
            ProfileSide::Arc {
                to: last,
                centre: place(n[2], n[3]),
                anticlockwise,
            }
        };
        sides.push(side);
    }
    Ok(Profile::new(last, normal, &sides)?)
}

fn edge_at(body: &Body, p: Point3) -> Result<EdgeId> {
    let near: Vec<EdgeId> = (body.edges())
        .filter(|&e| {
            let Some(line) = body.edge_polyline(e, 1e-4, 0.05) else {
                return false;
            };
            line.points.windows(2).any(|w| {
                let d = w[1] - w[0];
                let t = (p - w[0]).dot(d) / d.dot(d).max(f64::MIN_POSITIVE);
                p.distance(w[0] + d * t.clamp(0.0, 1.0)) < 1e-3
            })
        })
        .collect();
    match near[..] {
        [edge] => Ok(edge),
        _ => Err(format!("{} edges at a picked point", near.len()).into()),
    }
}

fn face_at(body: &Body, p: Point3) -> Result<FaceId> {
    let found = nearest_point(body, p)?;
    match found.on {
        EntityRef::Face(face) if found.distance < 1e-3 => Ok(face),
        _ => Err("no one face at a picked point".into()),
    }
}

/// The way an edge leaves one of its ends.
fn leaving(body: &Body, edge: EdgeId, from: VertexId) -> Option<Vec3> {
    let ([start, _], span) = (body.edge_ends(edge)?, body.edge_interval(edge)?);
    let (curve, _) = body.edge_curve(edge)?;
    let (at, way) = if start == from {
        (span.start, span.end - span.start)
    } else {
        (span.end, span.start - span.end)
    };
    Some(curve.tangent(at)? * way.signum())
}

/// Whether the two faces of an edge meet at an angle half way along it.
fn sharp(body: &Body, edge: EdgeId) -> bool {
    let found = (|| {
        let (curve, _) = body.edge_curve(edge)?;
        let p = curve.point(body.edge_interval(edge)?.at(0.5));
        let mut normals = body.faces_of_edge(edge).into_iter().map(|f| {
            let surface = body.surface(body.face(f).surface?).def.as_basic()?;
            let (u, v) = surface.parameters_of(p);
            body.face_normal(f, u, v)
        });
        Some(normals.next()??.cross(normals.next()??).norm() > 1e-6)
    })();
    found == Some(true)
}

/// The picked edges, and those that run on smoothly from them.
fn runs(body: &Body, picks: &[Point3]) -> Result<Vec<EdgeId>> {
    let mut chosen: Vec<EdgeId> = Vec::new();
    for &p in picks {
        let edge = edge_at(body, p)?;
        if !chosen.contains(&edge) {
            chosen.push(edge);
        }
    }
    let mut next = 0;
    while next < chosen.len() {
        let edge = chosen[next];
        next += 1;
        for vertex in body.edge_ends(edge).into_iter().flatten() {
            let Some(way) = leaving(body, edge, vertex) else {
                continue;
            };
            for other in body.edges_at(vertex) {
                let on = leaving(body, other, vertex).is_some_and(|w| w.dot(way) < -1.0 + 1e-9);
                if on && !chosen.contains(&other) && sharp(body, other) {
                    chosen.push(other);
                }
            }
        }
    }
    Ok(chosen)
}

/// A disc of radius `n[2]` swept along a helix from (R, 0, z).
fn coil(n: &[f64]) -> Result<Body> {
    let (radius, pitch, rho, z, turns) = (n[0], n[1], n[2], n[3], n[4]);
    let steps = (turns * 48.0) as usize;
    let points: Vec<Point3> = (0..=steps)
        .map(|k| {
            let t = TAU * turns * k as f64 / steps as f64;
            Point3::new(radius * t.cos(), radius * t.sin(), z + pitch * t / TAU)
        })
        .collect();
    let helix = NurbsCurve::interpolate(&points, 5)?;
    let along = Vec3::new(0.0, TAU * radius, pitch) / (TAU * radius).hypot(pitch);
    let disc = Circle::new(points[0], along, Vec3::X, rho)?;
    let options = SweepOptions { tolerance: 1e-7 };
    Ok(sweep_along(
        &disc.into(),
        &helix.into(),
        0.0,
        1.0,
        &options,
    )?)
}

fn change(body: &Body, word: &str, n: &[f64]) -> Result<Body> {
    let picks = |from: usize| -> Vec<Point3> {
        (n[from..].chunks(3))
            .map(|p| Point3::new(p[0], p[1], p[2]))
            .collect()
    };
    let faces = |from: usize| -> Result<Vec<FaceId>> {
        picks(from).into_iter().map(|p| face_at(body, p)).collect()
    };
    Ok(match word {
        "fillet" => blend_edges(body, &runs(body, &picks(1))?, n[0])?,
        "chamfer" => chamfer_edges(body, &runs(body, &picks(1))?, n[0])?,
        "vary" => {
            let edge = edge_at(body, picks(5)[0])?;
            let [start, _] = body.edge_ends(edge).ok_or("a ring edge")?;
            let forwards = body.position(start).distance(picks(2)[0]) < 1e-6;
            let radii = if forwards { [n[0], n[1]] } else { [n[1], n[0]] };
            blend_variable(body, edge, radii)?
        }
        "shell" => hollow(body, n[0], &faces(1)?)?,
        "offset" => {
            let moved: BTreeMap<FaceId, f64> = faces(1)?.into_iter().map(|f| (f, n[0])).collect();
            offset_faces(body, 0.0, &moved)?
        }
        "draft" => {
            let neutral = Plane::new(Vec3::Z * n[1], Vec3::Z, Vec3::X)?;
            draft_faces(body, &faces(2)?, &neutral, Vec3::Z, n[0].to_radians())?
        }
        _ => return Err(format!("no step called {word}").into()),
    })
}

pub fn build(text: &str, id: &str) -> Result<Body> {
    let mut stack: Vec<Body> = Vec::new();
    let steps = (text.lines())
        .skip_while(|line| line.strip_prefix("case ") != Some(id))
        .skip(1)
        .take_while(|line| *line != "end");
    for line in steps {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (word, rest) = (words[0], &words[1..]);
        match word {
            "exact" => continue,
            "prism" => {
                let n = numbers(&rest[..2])?;
                let profile = outline(&rest[2..], Vec3::Z, &|x, y| Vec3::new(x, y, n[0]))?;
                stack.push(extrude(&profile, Vec3::Z * n[1])?);
                continue;
            }
            "spin" => {
                let turn: f64 = rest[0].parse()?;
                // Anticlockwise in (x, z) is anticlockwise about -y.
                let profile = outline(&rest[1..], -Vec3::Y, &|x, z| Vec3::new(x, 0.0, z))?;
                stack.push(if turn == 360.0 {
                    revolve(&profile, Vec3::ZERO, Vec3::Z)?
                } else {
                    revolve_through(&profile, Vec3::ZERO, Vec3::Z, turn.to_radians())?
                });
                continue;
            }
            _ => {}
        }
        let n = numbers(rest)?;
        let made = match word {
            "box" => {
                let (x, y) = (0.5 * (n[0] + n[3]), 0.5 * (n[1] + n[4]));
                let frame = Frame::at(Point3::new(x, y, n[2]));
                block(&frame, n[3] - n[0], n[4] - n[1], n[5] - n[2])?
            }
            "cylinder" => {
                let axis = Vec3::new(n[3], n[4], n[5]);
                let frame =
                    Frame::from_z(Point3::new(n[0], n[1], n[2]), axis).ok_or("no such axis")?;
                cylinder(&frame, n[6], n[7])?
            }
            "ball" => sphere(&Frame::at(Point3::new(n[0], n[1], n[2])), n[3])?,
            "move" => {
                let by = Transform::translation(Vec3::new(n[0], n[1], n[2]));
                let mut body = stack.pop().ok_or("no solid")?;
                body.transform(&by);
                body
            }
            "coil" => coil(&n)?,
            "add" | "cut" | "common" => {
                let (b, a) = (
                    stack.pop().ok_or("no solid")?,
                    stack.pop().ok_or("no solid")?,
                );
                match word {
                    "add" => unite(&a, &b)?,
                    "cut" => subtract(&a, &b)?,
                    _ => intersect(&a, &b)?,
                }
            }
            _ => {
                let body = stack.pop().ok_or("no solid")?;
                change(&body, word, &n).map_err(|e| format!("{word}: {e}"))?
            }
        };
        stack.push(made);
    }
    stack.pop().ok_or_else(|| "no such case".into())
}
