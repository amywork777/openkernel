//! Two unequal side rounds turning around the odd edge at a mixed corner.
use super::{analyse, fins, replace, resize, surface_of, BlendError, FLAT};
use crate::blend_vertex;
use openkernel_geom::{Curve, KnotVector, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{check, Body, EdgeId, Sense, VertexId};

pub(super) fn roll(
    body: &Body,
    vertex: VertexId,
    rounds: [(EdgeId, f64); 3],
    primary: usize,
    axes: [Vec3; 3],
    ends: [Vec3; 3],
) -> Result<Body, BlendError> {
    let (edge, first) = rounds[primary];
    let axis = axes[primary];
    let (a, b) = ((primary + 1) % 3, (primary + 2) % 3);
    if axes[a].dot(axis).abs() > FLAT || axes[b].dot(axis).abs() > FLAT {
        return Err(BlendError::Unsupported(
            edge,
            "an oblique end on a mixed corner",
        ));
    }
    let sides = [rounds[a].1, rounds[b].1];
    let seed = sides[0].max(sides[1]);
    let base = blend_vertex(body, vertex, edge, [first, seed])?;
    if sides[0] == sides[1] {
        return Ok(base);
    }
    let centre = body.position(vertex) + analyse(body, edge)?.to_centre(first);
    let bad = || BlendError::Unsupported(edge, "interrupted mixed corner transition");
    let tol = base.res_linear();
    let cap = base
        .faces()
        .find(|&f| {
            let Some(Surface::Torus(t)) = surface_of(&base, f) else {
                return false;
            };
            t.centre.distance(centre + axis * seed) < tol
                && (t.major_radius - first - seed).abs() < tol
                && (t.minor_radius - seed).abs() < tol
        })
        .ok_or_else(bad)?;
    let mut out = base.clone();
    let mut vertices = [[None; 2]; 2];
    let mut radials = [Vec3::ZERO; 2];
    let boundary = fins(&base, cap)
        .filter(|ring| ring.len() == 4)
        .ok_or_else(bad)?;
    for &h in boundary {
        let e = base.fin(h).edge;
        let f = base
            .faces_of_edge(e)
            .into_iter()
            .find(|&f| f != cap)
            .ok_or_else(bad)?;
        let Some(Surface::Cylinder(c)) = surface_of(&base, f) else {
            continue;
        };
        let Some(k) = [a, b]
            .iter()
            .position(|&i| axes[i].cross(c.axis).norm() < FLAT)
        else {
            continue;
        };
        let i = [a, b][k];
        if (c.radius - seed).abs() > tol {
            return Err(bad());
        }
        let mut pair = base.edge_ends(e).ok_or_else(bad)?;
        let height = |v| (base.position(v) - centre).dot(axis);
        if height(pair[0]) > height(pair[1]) {
            pair.swap(0, 1);
        }
        if height(pair[0]).abs() > tol || (height(pair[1]) - seed).abs() > tol {
            return Err(bad());
        }
        let foot = base.position(pair[1]) - axis * seed;
        let radial = (foot - centre).normalized().ok_or_else(bad)?;
        if base.position(pair[0]).distance(foot + radial * seed) > tol {
            return Err(bad());
        }
        vertices[k] = pair.map(Some);
        radials[k] = radial;
        resize(&base, &mut out, f, e, ends[i], sides[k], |p| {
            (p - foot).dot(axes[i]) > tol
        })
        .ok_or_else(bad)?;
        for v in pair {
            out.set_point_position(
                base.vertex(v).point,
                foot.lerp(base.position(v), sides[k] / seed),
            );
        }
    }
    let [[Some(p), Some(q)], [Some(r), Some(s)]] = vertices else {
        return Err(bad());
    };
    // Each transverse section is a quarter circle tangent to the
    // primary cylinder and the end plane. Zero slope of the radius at
    // each end makes the tangent plane there match the side cylinder.
    let sample = |u: f64, v: f64| {
        let radius = sides[0] + (sides[1] - sides[0]) * u * u * (3. - 2. * u);
        let radial = radials[0].lerp(radials[1], u).normalized()?;
        let (sin, cos) = (v * std::f64::consts::FRAC_PI_2).sin_cos();
        Some(centre + radial * (first + radius * (1. - sin)) + axis * (radius * (1. - cos)))
    };
    let knots = KnotVector::bezier(6, 0., 1.).map_err(|_| bad())?;
    let patch = NurbsSurface::approximating(
        (6, knots.clone()),
        (6, knots),
        (false, false),
        (true, true),
        0.05 * tol,
        &mut |u, v| Some((sample(u, v)?, 1.)),
    )
    .map_err(|_| bad())?;
    let at_plane = super::super::outward(&base, cap, base.position(p)).ok_or_else(bad)?;
    let sense = if patch.normal(0., 0.).ok_or_else(bad)?.dot(at_plane) > 0. {
        Sense::Positive
    } else {
        Sense::Negative
    };
    for (start, end, along, t) in [
        (p, q, false, 0.),
        (r, s, false, 1.),
        (p, r, true, 0.),
        (q, s, true, 1.),
    ] {
        let edge = boundary
            .iter()
            .map(|&f| base.fin(f).edge)
            .find(|&e| {
                base.edge_ends(e)
                    .is_some_and(|pair| pair == [start, end] || pair == [end, start])
            })
            .ok_or_else(bad)?;
        let way = if base.edge_ends(edge) == Some([start, end]) {
            Sense::Positive
        } else {
            Sense::Negative
        };
        replace(
            &mut out,
            edge,
            Curve::Nurbs(patch.iso_curve(along, t).map_err(|_| bad())?),
            way,
        );
    }
    let id = out.add_surface(Surface::Nurbs(patch), Sense::Positive);
    out.set_face_surface(cap, Some(id), sense);
    out.discard_if_unused(base.face(cap).surface.ok_or_else(bad)?);
    if !check(&out).is_empty() {
        return Err(bad());
    }
    Ok(out)
}
