//! Reuse the native curve arrangement with void-only sheet shell planning.
use super::*;

pub(crate) fn imprint_sheet(a: &Body, b: &Body) -> Result<Body, BooleanError> {
    if a.kind() != BodyKind::Sheet
        || b.kind() != BodyKind::Sheet
        || a.faces().next().is_none()
        || b.faces().next().is_none()
        || !check(a).is_empty()
        || !check(b).is_empty()
    {
        return Err(BooleanError::NotSolid);
    }
    let tolerance = a.res_linear().max(b.res_linear());
    let prepared = Prepared::pair(a, b, tolerance)?;
    let bodies = [&prepared[0], &prepared[1]];
    let arrangement = arrange(bodies, tolerance, None, false)?;
    let faces: Vec<_> = split(&arrangement, bodies, tolerance)?
        .into_iter()
        .filter(|part| part.body == 0)
        .map(|part| NewFace {
            body: 0,
            face: part.face,
            flip: false,
            loops: part.loops,
            isolated: part.isolated,
        })
        .collect();
    let mut sets = Sets::new(faces.len());
    let mut owner = vec![usize::MAX; arrangement.pieces.len()];
    for (i, face) in faces.iter().enumerate() {
        for used in face.loops.iter().flatten() {
            match owner[used.piece] {
                usize::MAX => owner[used.piece] = i,
                j => sets.join(i, j),
            }
        }
    }
    let (set_of, count) = sets.numbered();
    let plan = Plan {
        regions: vec![false],
        sides: vec![],
        general: Some(general::Shells {
            regions: vec![0; count],
            faces: set_of.iter().map(|&i| (i, i)).collect(),
        }),
    };
    let (mut body, built) = build(&arrangement, bodies, &faces, &set_of, &plan)?;
    body.set_kind(BodyKind::Sheet);
    // A sheet cut partitions one support into several faces. Keep the source
    // support identity when its exact chart is unchanged; otherwise implicit
    // edge curves have several indistinguishable incident support owners.
    let mut supports: BTreeMap<openkernel_topo::SurfaceId, Vec<openkernel_topo::SurfaceId>> =
        BTreeMap::new();
    for (&face, part) in built.faces.iter().zip(&faces) {
        let source = a
            .face(prepared[0].faces[part.face].id)
            .surface
            .ok_or(BooleanError::MissingGeometry)?;
        let sid = body
            .face(face)
            .surface
            .ok_or(BooleanError::MissingGeometry)?;
        let candidates = supports.entry(source).or_default();
        if let Some(&same) = candidates.iter().find(|&&other| {
            body.surface(other).def == body.surface(sid).def
                && body.surface(other).sense == body.surface(sid).sense
        }) {
            body.set_face_surface(face, Some(same), body.face(face).sense);
            body.discard_if_unused(sid);
        } else {
            candidates.push(sid);
        }
    }
    // Implicit intersection edges still depend on the tool's support even
    // though none of the tool's faces belongs to the imprinted sheet.
    fn carriers(curve: &Curve, out: &mut Vec<Surface>) {
        match curve {
            Curve::Trimmed(t) => carriers(t.basis(), out),
            Curve::Sp(s) => out.push(s.surface().clone()),
            Curve::Intersection(i) => out.extend(i.surfaces().map(Clone::clone)),
            _ => (),
        }
    }
    let mut needed = Vec::new();
    for id in body.curves() {
        if let Some(c) = body.curve(id).def.as_basic() {
            carriers(c, &mut needed);
        }
    }
    for support in needed {
        if !body
            .surfaces()
            .any(|id| body.surface(id).def.as_basic() == Some(&support))
        {
            body.add_surface(support, Sense::Positive);
        }
    }
    annotate(&mut body, &arrangement, bodies, &faces, &built);
    let faults = check(&body);
    if !faults.is_empty() {
        return Err(BooleanError::Invalid(faults.len()));
    }
    Ok(body)
}
