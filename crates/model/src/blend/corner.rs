//! A setback blend between three cylindrical rounds.
mod mixed;
use super::{analyse, blend_edges, surface_of, BlendError, Shape, FLAT};
use openkernel_geom::{Curve, KnotVector, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{check, Body, EdgeId, FaceId, FinId, Sense, VertexId};

/// Blend the three edges incident to a vertex, with a radius per edge.
/// Unequal radii use a smooth setback at a planar corner.
/// Mixed corners may have an oblique end plane. Stops must be planar,
/// with room for the initial rounds and uninterrupted side strips.
pub fn blend_corner(
    body: &Body,
    vertex: VertexId,
    mut rounds: [(EdgeId, f64); 3],
) -> Result<Body, BlendError> {
    rounds.sort_by_key(|p| p.0);
    let edges = rounds.map(|p| p.0);
    let r = rounds.map(|p| p.1);
    if r.iter().any(|x| !x.is_finite() || *x <= 0.) {
        return Err(BlendError::BadRadius);
    }
    let bad = |why| BlendError::Unsupported(edges[0], why);
    for e in edges {
        if !body.contains(e) {
            return Err(BlendError::NotAnEdge(e));
        }
        if !body.edge_ends(e).is_some_and(|vs| vs.contains(&vertex)) {
            return Err(bad("a nonincident edge"));
        }
    }
    if edges[0] == edges[1] || edges[1] == edges[2] || body.edges_at(vertex).len() != 3 {
        return Err(bad("expected three distinct edges at a trivalent corner"));
    }
    let seed = r.into_iter().fold(0., f64::max);

    let staged_error = if r == [seed; 3] {
        // The staged operation needs a circular end. An oblique mixed
        // corner leaves an ellipse, handled by the direct construction.
        match blend_edges(body, &edges, seed) {
            Err(err @ BlendError::Unsupported(_, _)) => Some(err),
            result => return result,
        }
    } else {
        None
    };
    let origin = body.position(vertex);
    let mut axes = [Vec3::ZERO; 3];
    let mut ends = [origin; 3];
    let mut convex = [false; 3];
    for (i, e) in edges.into_iter().enumerate() {
        let held = analyse(body, e)?;
        let Shape::Straight { ends: pair } = held.shape else {
            return Err(bad("a curved corner edge"));
        };
        if held.has_round_wall() {
            return Err(bad("a curved corner wall"));
        }
        convex[i] = held.convex;
        let far = if pair[0] == vertex { pair[1] } else { pair[0] };
        ends[i] = body.position(far);
        let d = ends[i] - origin;
        if d.norm() <= seed + body.res_linear() {
            return Err(BlendError::TooLarge(e));
        }
        let axis = d.normalized().ok_or(BlendError::TooLarge(e))?;
        axes[i] = axis;
        if super::variable::stop(body, &held, far).is_none() {
            return Err(bad("a non-planar far end on a setback round"));
        }
    }
    if convex != [convex[0]; 3] {
        let i = (0..3)
            .find(|&i| convex[i] != convex[(i + 1) % 3] && convex[i] != convex[(i + 2) % 3])
            .unwrap();
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        if r[j] == r[k] && axes[i].dot(axes[j]).abs() <= FLAT && axes[i].dot(axes[k]).abs() <= FLAT
        {
            return crate::blend_vertex(body, vertex, edges[i], [r[i], r[j]]);
        }
        return mixed::roll(body, vertex, rounds, i, axes, ends);
    }
    if let Some(err) = staged_error {
        return Err(err);
    }
    // Inward unit normals and their dual basis. Each distance to a wall
    // changes only the coefficient of the opposite edge direction.
    let mut normals = [Vec3::ZERO; 3];
    let mut dual = [Vec3::ZERO; 3];
    for i in 0..3 {
        let n = axes[(i + 1) % 3]
            .cross(axes[(i + 2) % 3])
            .normalized()
            .ok_or(bad("parallel corner edges"))?;
        let projection = axes[i].dot(n);
        if projection.abs() < FLAT {
            return Err(bad("a flat corner"));
        }
        normals[i] = n * projection.signum();
        dual[i] = axes[i] / projection.abs();
    }
    let corner = Corner {
        origin,
        axes,
        normals,
        dual,
        ends,
        r,
        seed,
        convex: convex[0],
    };
    // Let the ordinary tool check clearance and establish the neighbours.
    // Only shrink intact cylindrical strips, never a strip cut by a hole.
    let template = blend_edges(body, &edges, seed)?;
    corner
        .install(&template)
        .ok_or(bad("interrupted or folded setback transition"))
}

struct Corner {
    origin: Vec3,
    axes: [Vec3; 3],
    normals: [Vec3; 3],
    dual: [Vec3; 3],
    ends: [Vec3; 3],
    r: [f64; 3],
    seed: f64,
    convex: bool,
}

fn fins(body: &Body, f: FaceId) -> Option<&[FinId]> {
    let &[ring] = body.face(f).loops.as_slice() else {
        return None;
    };
    Some(body.loop_(ring).fins())
}

fn arriving(body: &Body, f: FaceId, v: VertexId) -> Option<FinId> {
    fins(body, f)?
        .iter()
        .copied()
        .find(|&h| body.fin_vertex(h) == Some(v))
}

fn replace(body: &mut Body, e: EdgeId, curve: Curve, sense: Sense) {
    let old = body.edge(e).curve;
    let id = body.add_curve(curve, sense);
    body.set_edge_curve(e, Some(id));
    if let Some(old) = old {
        body.discard_if_unused(old);
    }
}

impl Corner {
    // A direction within the spherical triangle of face normals. On
    // w_i=0 the distances to walls j,k are r_i (1-n_j.d), r_i (1-n_k.d).
    // The result lies on cylinder i. The squared weights have zero
    // transverse derivative there, so the tangent plane also agrees.
    // At a pole the ambiguous weight multiplies a vanishing distance.
    fn point(&self, w: [f64; 3]) -> Vec3 {
        let n = self.normals;
        let ray = n[0] * w[0] + n[1] * w[1] + n[2] * w[2];
        let d = ray / ray.norm();
        let mut p = self.origin;
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let a = n[j].cross(n[i]).norm_squared() * w[j] * w[j];
            let b = n[k].cross(n[i]).norm_squared() * w[k] * w[k];
            if a + b > 0. {
                let radius = (self.r[k] * a + self.r[j] * b) / (a + b);
                // 1 - n.d without cancellation near n.
                p += self.dual[i] * (0.5 * radius * (n[i] - d).norm_squared());
            }
        }
        p
    }

    fn patch(&self, i: usize, tol: f64) -> Option<(NurbsSurface, Sense)> {
        let n = self.normals;
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        // The two principal sections at an oblique pole can have
        // different curvatures. Cubic spacing concentrates knots near
        // the pole without forcing dense refinement over the whole net.
        let knots = if n[j].cross(n[i]).dot(n[k].cross(n[i])).abs() > FLAT && self.r[j] != self.r[k]
        {
            let mut values = vec![0.; 7];
            values.extend((1..32).map(|m| (m as f64 / 32.).powi(3)));
            values.extend([1.; 7]);
            KnotVector::new(values).ok()?
        } else {
            KnotVector::bezier(6, 0., 1.).ok()?
        };
        let sample = |u, v| {
            let mut d = [1., u, v];
            d.rotate_right(i);
            self.point(d)
        };
        let patch = NurbsSurface::approximating(
            (6, knots.clone()),
            (6, knots),
            (false, false),
            (true, true),
            0.05 * tol,
            &mut |u, v| Some((sample(u, v), 1.)),
        )
        .ok()?;
        let hand = self.axes[0].cross(self.axes[1]).dot(self.axes[2]);
        for a in 0..=12 {
            for b in 0..=12 {
                let (u, v) = (a as f64 / 12., b as f64 / 12.);
                let radial = n[i] + n[j] * u + n[k] * v;
                if patch.normal(u, v)?.dot(radial) * hand <= 0.
                    || patch.point(u, v).distance(sample(u, v)) > tol
                {
                    return None;
                }
            }
        }
        let sense = if self.convex == (hand < 0.) {
            Sense::Positive
        } else {
            Sense::Negative
        };
        Some((patch, sense))
    }

    fn install(&self, base: &Body) -> Option<Body> {
        let centre = self.origin + (self.dual[0] + self.dual[1] + self.dual[2]) * self.seed;
        let tol = base.res_linear();
        let cap = base.faces().find(|&f| {
            matches!(surface_of(base, f), Some(Surface::Sphere(s))
                if s.centre.distance(centre) < tol && (s.radius - self.seed).abs() < tol)
        })?;
        let mut out = base.clone();
        let mut mids = [None; 3];
        let mut poles = [None; 3];
        for &h in fins(base, cap)? {
            let edge = base.fin(h).edge;
            let side = base.faces_of_edge(edge).into_iter().find(|&f| f != cap)?;
            let Surface::Cylinder(c) = surface_of(base, side)? else {
                return None;
            };
            let i = self
                .axes
                .iter()
                .position(|a| a.cross(c.axis).norm() < FLAT)?;
            resize(base, &mut out, side, edge, self.ends[i], self.r[i], |q| {
                (q - self.origin).dot(self.normals[i]) > self.seed + base.res_linear()
            })?;
            let v = base.fin_vertex(h)?;
            let k = self
                .normals
                .iter()
                .position(|a| base.position(v).distance(centre - *a * self.seed) < tol)?;
            let mut d = [0.; 3];
            d[k] = 1.;
            out.set_point_position(base.vertex(v).point, self.point(d));
            poles[k] = Some(v);
            let mut d = [1.; 3];
            d[i] = 0.;
            mids[i] = Some(out.split_edge(edge, self.point(d)).0);
        }
        // Connect the three boundary midpoints to one interior vertex.
        let first = arriving(&out, cap, mids[0]?)?;
        let (_, hub) = out
            .make_edge_vertex(out.fin(first).loop_id, Some(first), self.point([1.; 3]))
            .ok()?;
        let mut faces = vec![cap];
        for mid in &mids[1..] {
            let (a, b) = faces
                .iter()
                .find_map(|&f| Some((arriving(&out, f, hub)?, arriving(&out, f, (*mid)?)?)))?;
            faces.push(out.make_edge_face(a, b).ok()?.1);
        }
        for f in faces {
            let i = poles
                .iter()
                .position(|&v| v.is_some_and(|v| arriving(&out, f, v).is_some()))?;
            let (patch, sense) = self.patch(i, tol)?;
            let verts = [poles[i]?, mids[(i + 2) % 3]?, mids[(i + 1) % 3]?, hub];
            for (a, b, u, t) in [
                (0, 1, true, 0.),
                (0, 2, false, 0.),
                (2, 3, true, 1.),
                (1, 3, false, 1.),
            ] {
                let pair = [verts[a], verts[b]];
                let e = fins(&out, f)?.iter().map(|&h| out.fin(h).edge).find(|&e| {
                    out.edge_ends(e)
                        .is_some_and(|ends| ends.iter().all(|v| pair.contains(v)))
                })?;
                if matches!(out.edge_curve(e), Some((Curve::Nurbs(_), _))) {
                    continue;
                }
                let way = if out.edge_ends(e)? == pair {
                    Sense::Positive
                } else {
                    Sense::Negative
                };
                replace(&mut out, e, Curve::Nurbs(patch.iso_curve(u, t).ok()?), way);
            }
            let surface = out.add_surface(Surface::Nurbs(patch), Sense::Positive);
            out.set_face_surface(f, Some(surface), sense);
        }
        out.discard_if_unused(base.face(cap).surface?);
        check(&out).is_empty().then_some(out)
    }
}

fn resize(
    base: &Body,
    out: &mut Body,
    side: FaceId,
    edge: EdgeId,
    far: Vec3,
    radius: f64,
    clear: impl Fn(Vec3) -> bool,
) -> Option<()> {
    let Surface::Cylinder(mut c) = *surface_of(base, side)? else {
        return None;
    };
    // Homothety about the unrounded endpoint preserves both wall
    // planes and the stop, even when it cuts an ellipse. The same
    // scale carries both rail ends and the entire section.
    let ratio = radius / c.radius;
    let scale = |p| far.lerp(p, ratio);
    c.point = scale(c.point);
    c.radius = radius;
    let ring = fins(base, side)?;
    if ring.len() != 4 {
        return None;
    }
    let mut rails = 0;
    let near = base.edge_ends(edge)?;
    for &h in ring {
        let e = base.fin(h).edge;
        if e == edge {
            continue;
        }
        let (curve, sense) = base.edge_curve(e)?;
        let new = match *curve {
            Curve::Circle(mut arc) => {
                arc.centre = scale(arc.centre);
                arc.radius = radius;
                Curve::Circle(arc)
            }
            Curve::Ellipse(mut arc) => {
                arc.centre = scale(arc.centre);
                arc.major_radius *= ratio;
                arc.minor_radius *= ratio;
                Curve::Ellipse(arc)
            }
            Curve::Line(mut line) => {
                let v = base.edge_ends(e)?.into_iter().find(|v| !near.contains(v))?;
                let p = base.position(v);
                let q = scale(p);
                if !clear(q) {
                    return None;
                }
                out.set_point_position(base.vertex(v).point, q);
                line.point += q - p;
                rails += 1;
                Curve::Line(line)
            }
            _ => return None,
        };
        replace(out, e, new, sense);
    }
    if rails != 2 {
        return None;
    }
    let surface = out.add_surface(Surface::Cylinder(c), Sense::Positive);
    out.set_face_surface(side, Some(surface), base.face_orientation(side)?);
    out.discard_if_unused(base.face(side).surface?);
    Some(())
}
