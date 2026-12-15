//! A raised rectangular pad retains its rotation above the shoulder.
//! On the two shared sides use one line on each supporting plane.
use super::*;
use openkernel_geom::Line;
use openkernel_topo::Sense;
use std::collections::BTreeSet;

pub(super) fn rotate(mut b: Body, origin: Vec3, up: Vec3, turn: Transform) -> Option<Body> {
    let level = |p: Vec3| (p - origin).dot(up);
    let mut pad = BTreeSet::new();
    for f in b.faces().collect::<Vec<_>>() {
        let mut high = false;
        for &l in &b.face(f).loops {
            for &i in b.loop_(l).fins() {
                high |= level(b.position(b.fin_vertex(i)?)) > BAND;
            }
        }
        if !high {
            continue;
        }
        pad.insert(f);
        let old = b.face(f).surface?;
        let Surface::Plane(p) = b.surface(old).def.as_basic()? else {
            return None;
        };
        let id = b.add_surface(Surface::Plane(p.transformed(&turn)), b.surface(old).sense);
        b.set_face_surface(f, Some(id), b.face(f).sense);
        b.discard_if_unused(old);
    }
    if pad.len() != 5 {
        return None;
    }
    let mut paired = 0;
    for e in b.edges().collect::<Vec<_>>() {
        let [mut i, mut j] = b.edge(e).fins[..] else {
            return None;
        };
        if !pad.contains(&b.fin_face(i)) {
            std::mem::swap(&mut i, &mut j);
        }
        if !pad.contains(&b.fin_face(i)) {
            continue;
        }
        let [a, c] = b.edge_ends(e)?.map(|v| b.position(v));
        let old = b.edge(e).curve?;
        let rotated = Line::through(turn.point(a), turn.point(c))?;
        let other = b.fin_face(j);
        if !pad.contains(&other) && b.face_normal(other, 0., 0.)?.dot(up).abs() < tol::ANGULAR {
            let stock = Line::through(a, c)?;
            let gap = a.distance(turn.point(a)).max(c.distance(turn.point(c)));
            b.set_edge_tolerance(e, Some(gap + tol::LINEAR)).ok()?;
            b.set_edge_curve(e, None);
            for (fin, line) in [(i, rotated), (j, stock)] {
                let id = b.add_curve(Curve::Line(line), b.fin(fin).sense);
                b.set_fin_curve(fin, Some(id));
            }
            paired += 1;
        } else {
            let id = b.add_curve(Curve::Line(rotated), Sense::Positive);
            b.set_edge_curve(e, Some(id));
        }
        b.discard_if_unused(old);
    }
    if paired != 2 {
        return None;
    }
    for v in b.vertices().collect::<Vec<_>>() {
        let p = b.position(v);
        if level(p) < -tol::LINEAR {
            continue;
        }
        let mut q = turn.point(p);
        if level(p) <= tol::LINEAR {
            let faces = b
                .edges_at(v)
                .into_iter()
                .flat_map(|e| b.faces_of_edge(e))
                .collect::<BTreeSet<_>>();
            if faces.is_disjoint(&pad) {
                continue;
            }
            for f in faces.difference(&pad) {
                let n = b.face_normal(*f, 0., 0.)?;
                if n.dot(up).abs() < tol::ANGULAR {
                    q -= n * ((q - p).dot(n) * 0.5);
                }
            }
            let gap = q.distance(turn.point(p));
            if gap > 0. {
                b.set_vertex_tolerance(v, Some(gap + tol::LINEAR)).ok()?
            }
        }
        b.set_point_position(b.vertex(v).point, q);
    }
    check(&b).is_empty().then_some(b)
}
