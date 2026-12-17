//! Native curved intersection arrangements retaining the original sheet skins.
use super::{bad, Body, ModelError};

/// Split a sheet along its intersections with a trimmed sheet tool, retaining
/// every part of the original sheet. Uses native surface intersections and
/// parameter-space loop reconstruction; no tessellation or material selection.
/// Unresolved tangencies, overlaps and cuts that cannot bound valid faces fail
/// explicitly. Neither input changes.
pub fn imprint_sheet(sheet: &Body, tool: &Body) -> Result<Body, ModelError> {
    crate::boolean::imprint_sheet(sheet, tool).map_err(|error| match error {
        crate::BooleanError::Intersection(_) => {
            ModelError::Unsupported("unresolved sheet surface intersection")
        }
        _ => bad("sheet intersection arrangement could not be resolved"),
    })
}

/// Imprint every sheet with every other input, returning one split sheet per
/// input in the same order. Intersection curves become face boundaries; no
/// parts are discarded and no solid inside/outside choice is implied. Each
/// input must itself be a valid sheet. This does not resolve self-crossings
/// inside one NURBS chart or certify the absence of untraced contacts.
pub fn arrange_sheets(sheets: &[&Body]) -> Result<Vec<Body>, ModelError> {
    if sheets.is_empty() {
        return Err(bad("sheet arrangement needs inputs"));
    }
    let mut result = Vec::new();
    for (i, source) in sheets.iter().enumerate() {
        if source.kind() != super::BodyKind::Sheet
            || source.faces().next().is_none()
            || !openkernel_topo::check(source).is_empty()
        {
            return Err(bad("sheet arrangement needs valid sheets"));
        }
        let mut body = (*source).clone();
        for (j, tool) in sheets.iter().enumerate() {
            if i != j {
                body = imprint_sheet(&body, tool)?;
            }
        }
        result.push(body);
    }
    Ok(result)
}
