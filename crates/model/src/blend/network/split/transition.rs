//! A single four-support collision between trivalent centre cells and its dual flip.
//! No reversed centre guide is accepted without locating the collision first.
use super::*;

pub(super) struct Certificate {
    pub(super) constraints: BTreeSet<FaceId>,
    pub(super) extent: f64,
    event: Vec3,
    event_radius: f64,
    target_distance: f64,
}

pub(super) fn connector_extent(
    certificates: &BTreeMap<usize, Certificate>,
    branch: &Branch,
) -> Option<f64> {
    if branch.old.is_some() {
        return None;
    }
    let a = certificates.get(&branch.ends[0])?;
    let b = certificates.get(&branch.ends[1])?;
    (a.event == b.event && a.event_radius == b.event_radius)
        .then_some(a.target_distance + b.target_distance)
}

pub(super) fn apply(
    source: &Body,
    chosen: &BTreeSet<EdgeId>,
    parents: &[VertexId],
    balls: &mut [Corner],
    branches: &mut [Branch],
    radius: f64,
) -> Result<BTreeMap<usize, Certificate>> {
    let mut consumed = Vec::new();
    for (j, branch) in branches.iter().enumerate() {
        let Some(old) = branch.old.filter(|e| chosen.contains(e)) else {
            continue;
        };
        if branch.ends.iter().any(|&i| balls[i].seam.is_some()) {
            continue;
        }
        let (curve, _) = need(source.edge_curve(old), "transition source curve")?;
        let curve = match curve {
            Curve::Trimmed(t) => t.basis(),
            _ => curve,
        };
        let span = need(source.edge_interval(old), "transition source interval")?;
        let ts = [0, 1].map(|i| {
            projection(
                source,
                curve,
                span.at(i as f64),
                balls[branch.ends[i]].centre,
            )
        });
        if let [Some(a), Some(b)] = ts {
            if (b - a) * (span.end - span.start) <= 0. {
                consumed.push(j);
            }
        }
    }
    if consumed.is_empty() {
        return Ok(BTreeMap::new());
    }
    let [edge] = consumed.as_slice() else {
        return Err("coupled centre collisions require continuation".into());
    };
    let edge = *edge;
    let ends = branches[edge].ends;
    let shared = branches[edge].faces;
    if parents[ends[0]] == parents[ends[1]]
        || ends.iter().any(|&i| {
            balls[i].contacts.len() != 3
                || balls[i].seam.is_some()
                || branches.iter().filter(|b| b.ends.contains(&i)).count() != 3
        })
    {
        return Err("centre collision requires two distinct trivalent cells".into());
    }
    let opposite = ends.map(|i| {
        balls[i]
            .contacts
            .keys()
            .copied()
            .find(|f| !shared.contains(f))
    });
    let [Some(c), Some(d)] = opposite else {
        return Err(Failure::Overflow);
    };
    // Different components of the same two supports may already meet on
    // another edge. The oriented face cycles below validate the new local
    // incidence; a global face-pair uniqueness test would reject valid flips.
    if c == d {
        return Err("collision has no distinct opposite supports".into());
    }
    let collision = BTreeSet::from([shared[0], shared[1], c, d]);
    // A source vertex can split into several trivalent offset cells. Sharing
    // that parent does not couple a collision by itself. Certify every wall
    // of both original fans, not just the four active collision supports, so
    // no neighbouring cell can be crossed silently during continuation.
    let mut domain = collision.clone();
    for &i in &ends {
        for edge in source.edges_at(parents[i]) {
            domain.extend(source.faces_of_edge(edge));
        }
    }
    let old_faces = ends.map(|i| balls[i].contacts.keys().copied().collect::<BTreeSet<_>>());
    let other = [d, c];
    let residual = |point: Vec3, f: FaceId, r: f64| -> Result<f64> {
        Ok(
            support(source, f)?.signed_distance(point) * source.face_orientation(f).unwrap().sign()
                + r,
        )
    };
    let tolerance = 0.01 * source.res_linear();
    for i in 0..2 {
        if residual(source.position(parents[ends[i]]), other[i], 0.)? >= -tolerance
            || residual(balls[ends[i]].centre, other[i], radius)? <= tolerance
            || !continued_corner(source, parents[ends[i]], &balls[ends[i]], radius)
        {
            return Err("unbracketed signed centre collision".into());
        }
    }
    let mut low = 0.;
    let mut high = radius;
    for _ in 0..64 {
        let r = (low + high) * 0.5;
        let ball = super::super::corner_at(
            source,
            source.position(parents[ends[0]]),
            &old_faces[0],
            -1.,
            r,
        )?;
        if residual(ball.centre, d, r)? > 0. {
            high = r;
        } else {
            low = r;
        }
    }
    let event_radius = (low + high) * 0.5;
    if event_radius <= source.res_linear() || radius - event_radius <= source.res_linear() {
        return Err("unresolved endpoint centre collision".into());
    }
    let mut event_roots = Vec::new();
    for i in 0..2 {
        let ball = super::super::corner_at(
            source,
            source.position(parents[ends[i]]),
            &old_faces[i],
            -1.,
            event_radius,
        )?;
        let fs: [FaceId; 3] = old_faces[i]
            .iter()
            .copied()
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| Failure::Overflow)?;
        let incoming = follow_corner(
            source,
            fs,
            source.position(parents[ends[i]]),
            0.,
            event_radius,
            &domain,
        )
        .ok_or("infeasible incoming centre collision")?;
        if incoming.distance(ball.centre) > tolerance {
            return Err("disconnected incoming centre collision".into());
        }
        event_roots.push(ball.centre);
    }
    let event = event_roots[0];
    if event.distance(event_roots[1]) > tolerance
        || collision.iter().any(|&f| {
            residual(event, f, event_radius).map_or(true, |x| !x.is_finite() || x.abs() > tolerance)
        })
        || domain.iter().any(|&f| {
            residual(event, f, event_radius).map_or(true, |x| !x.is_finite() || x > tolerance)
        })
    {
        return Err("four supports did not meet at one centre collision".into());
    }
    let mut replacements = Vec::new();
    let mut certificates = BTreeMap::new();
    for i in 0..2 {
        let fs = [shared[i], c, d];
        let point = follow_corner(source, fs, event, event_radius, radius, &domain)
            .ok_or("disconnected outgoing centre collision")?;
        let ball = super::super::corner_at(source, point, &fs.into_iter().collect(), -1., radius)?;
        if ball.centre.distance(point) > tolerance {
            return Err("outgoing collision endpoint mismatch".into());
        }
        certificates.insert(
            ends[i],
            Certificate {
                constraints: domain.clone(),
                extent: source.position(parents[ends[i]]).distance(event)
                    + event.distance(ball.centre),
                event,
                event_radius,
                target_distance: event.distance(ball.centre),
            },
        );
        replacements.push(ball);
    }
    if replacements[0].centre.distance(replacements[1].centre) <= source.res_linear() {
        return Err("collapsed outgoing centre branch".into());
    }
    // Surviving A-C/A-D branches meet at the new A-C-D cell; B-C/B-D
    // meet at B-C-D. The consumed A-B edge is replaced by a new C-D edge.
    let mut rewired = Vec::new();
    for (j, branch) in branches.iter().enumerate() {
        if j == edge {
            continue;
        }
        let mut new_ends = branch.ends;
        for endpoint in &mut new_ends {
            if ends.contains(endpoint) {
                let matches: Vec<_> = (0..2)
                    .filter(|&i| {
                        branch
                            .faces
                            .iter()
                            .all(|f| replacements[i].contacts.contains_key(f))
                    })
                    .collect();
                let [i] = matches.as_slice() else {
                    return Err("ambiguous collision branch incidence".into());
                };
                *endpoint = ends[*i];
            }
        }
        if new_ends[0] == new_ends[1] {
            return Err("collision created a self branch".into());
        }
        rewired.push((j, new_ends));
    }
    for (j, new_ends) in rewired {
        branches[j].ends = new_ends;
    }
    branches[edge] = Branch {
        ends,
        faces: [c, d],
        old: None,
    };
    for (i, ball) in replacements.into_iter().enumerate() {
        balls[ends[i]] = ball;
    }
    Ok(certificates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::Plane;
    use openkernel_topo::BodyKind;

    #[test]
    fn continuation_preserves_signed_roots_and_rejects_a_fourth_wall_crossing() {
        let mut body = Body::new(BodyKind::Solid);
        body.set_resolution(100., 1e-8).unwrap();
        let void = body.add_shell(body.exterior());
        let region = body.add_region(true);
        let solid = body.add_shell(region);
        let fs = [Vec3::X, Vec3::Y, Vec3::Z].map(|normal| {
            let x = if normal == Vec3::X { Vec3::Y } else { Vec3::X };
            let surface =
                body.add_surface(Plane::new(Vec3::ZERO, normal, x).unwrap(), Sense::Positive);
            body.add_face(Some(surface), Sense::Positive, void, solid)
        });
        let domain = fs.into_iter().collect();
        let target = follow_corner(&body, fs, Vec3::ZERO, 0., 0.1, &domain).unwrap();
        assert!(target.distance(Vec3::new(-0.1, -0.1, -0.1)) < 0.01 * body.res_linear());
        let restarted = follow_corner(
            &body,
            fs,
            Vec3::new(-0.05, -0.05, -0.05),
            0.05,
            0.1,
            &domain,
        )
        .unwrap();
        assert!(restarted.distance(target) < 0.01 * body.res_linear());
        let surface = body.add_surface(
            Plane::new(Vec3::new(0., 0., -0.1), -Vec3::Z, Vec3::X).unwrap(),
            Sense::Positive,
        );
        let extra = body.add_face(Some(surface), Sense::Positive, void, solid);
        let mut blocked = domain;
        blocked.insert(extra);
        assert!(follow_corner(&body, fs, Vec3::ZERO, 0., 0.1, &blocked).is_none());
    }
}
