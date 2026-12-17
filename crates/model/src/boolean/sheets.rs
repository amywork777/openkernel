//! Reuse the native curve arrangement with void-only sheet shell planning.
use super::*;

pub(crate) fn imprint_sheet(a: &Body, b: &Body) -> Result<Body, BooleanError> {
    if a.kind() != BodyKind::Sheet
        || b.kind() != BodyKind::Sheet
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
    annotate(&mut body, &arrangement, bodies, &faces, &built);
    let faults = check(&body);
    if !faults.is_empty() {
        return Err(BooleanError::Invalid(faults.len()));
    }
    Ok(body)
}
