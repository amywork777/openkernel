//! Export-only partitions of closed periodic faces with real contact seams.
use super::*;
use openkernel_topo::Sense;
use std::f64::consts::PI;

pub(super) fn split_periodic(body: &Body) -> Result<Body> {
    let mut out = body.clone();
    let faces: Vec<_> = body.faces().collect();
    for face in faces {
        let outline = body
            .face_outline(face, f64::INFINITY, PI / 8.)
            .ok_or(Error::Invalid(0, "missing face outline"))?;
        if !outline.seams_only || !outline.periods.iter().all(Option::is_some) {
            continue;
        }
        let surface = body
            .face(face)
            .surface
            .and_then(|s| body.surface(s).def.as_basic());
        let Some(Surface::Torus(torus)) = surface else {
            return Err(Error::Unsupported(
                "closed periodic contact seam requires an analytic torus".into(),
            ));
        };
        let loops = &body.face(face).loops;
        if loops.len() != 2 || loops.iter().any(|&l| body.loop_(l).fins().len() != 1) {
            return Err(Error::Unsupported(
                "multiple closed periodic contact seams".into(),
            ));
        }
        let uses = loops
            .iter()
            .map(|&l| body.loop_(l).fins()[0])
            .collect::<Vec<_>>();
        let edge = body.fin(uses[0]).edge;
        if body.fin(uses[1]).edge != edge || body.edge_ends(edge).is_some() {
            return Err(Error::Unsupported(
                "segmented closed periodic contact seam".into(),
            ));
        }
        let (curve, sense) = body
            .edge_curve(edge)
            .ok_or(Error::Invalid(0, "missing contact curve"))?;
        let Curve::Circle(circle) = curve else {
            return Err(Error::Unsupported(
                "noncircular periodic contact seam".into(),
            ));
        };
        let winding = outline.loops[0].winding;
        let along = match winding {
            [1 | -1, 0] => true,
            [0, 1 | -1] => false,
            _ => return Err(Error::Unsupported("diagonal periodic contact seam".into())),
        };
        let p = circle.point(0.);
        let (u, v) = torus.parameters_of(p);
        let old = torus.derivs(u, v);
        let (next_u, next_v) = if along { (u, v + PI) } else { (u + PI, v) };
        let d = torus.derivs(next_u, next_v);
        let centre = if along {
            torus.centre + torus.axis * (torus.minor_radius * next_v.sin())
        } else {
            let radial = (torus.derivs(next_u, 0.).point - torus.centre)
                .normalized()
                .ok_or(Error::Invalid(0, "singular torus"))?;
            torus.centre + radial * torus.major_radius
        };
        let radial = d.point - centre;
        let tangent = if along { d.du } else { d.dv };
        let opposite = Circle::new(
            centre,
            radial
                .cross(tangent)
                .normalized()
                .ok_or(Error::Invalid(0, "singular torus tangent"))?,
            radial
                .normalized()
                .ok_or(Error::Invalid(0, "singular torus radius"))?,
            radial.norm(),
        )
        .map_err(|_| Error::Invalid(0, "invalid torus partition"))?;
        let direction = curve.derivs(0.).d1.dot(if along { old.du } else { old.dv }) * sense.sign();
        let (added, new_face) = out.make_ring_edge_face(face);
        let geometry = out.add_curve(
            Curve::Circle(opposite),
            if direction > 0. {
                Sense::Positive
            } else {
                Sense::Negative
            },
        );
        out.set_edge_curve(added, Some(geometry));
        let moved = uses
            .iter()
            .find(|&&f| body.fin(f).sense.is_positive())
            .ok_or(Error::Invalid(0, "unbalanced periodic seam"))?;
        out.move_loop(body.fin(*moved).loop_id, new_face)
            .map_err(|_| Error::Invalid(0, "periodic partition"))?;
    }
    crate::check(&out)?;
    Ok(out)
}
