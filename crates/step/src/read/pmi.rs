use super::{invalid, part21, units, Lookup, Model};
use crate::{Error, FormKind, FormTolerance, Result};
use openkernel_topo::Body;
use std::collections::BTreeMap;

/// Read a single solid and its face-linked flatness and cylindricity
/// tolerances. Other PMI types and annotation graphics are not imported.
pub fn read_with_pmi(text: &str) -> Result<(Body, Vec<FormTolerance>)> {
    let doc = part21::parse(text)?;
    let ((scale, radians, linear), lengths) = units::with_lengths(&doc)?;
    let lookup = Lookup::new(&doc);
    let model = Model::new(&lookup, scale, radians, false);
    let mut root = None;
    let mut uses = BTreeMap::new();
    let mut shapes = std::collections::BTreeSet::new();
    let mut specs = Vec::new();
    for (&id, records) in &doc.data {
        for r in records {
            match r.name.as_str() {
                "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" => {
                    if root.replace(id).is_some() {
                        return Err(Error::Unsupported("PMI on multiple solids".into()));
                    }
                }
                "SHELL_BASED_SURFACE_MODEL"
                | "NEXT_ASSEMBLY_USAGE_OCCURRENCE"
                | "MAPPED_ITEM"
                | "FACETED_BREP" => return Err(Error::Unsupported(r.name.clone())),
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    shapes.insert((r.link(id, 0)?, r.link(id, 1)?));
                }
                "GEOMETRIC_ITEM_SPECIFIC_USAGE" => {
                    let aspect = r.link(id, 2)?;
                    uses.entry(aspect)
                        .or_insert_with(Vec::new)
                        .push((r.link(id, 3)?, r.link(id, 4)?));
                }
                "FLATNESS_TOLERANCE" | "CYLINDRICITY_TOLERANCE" => {
                    if records.len() != 1 {
                        return Err(Error::Unsupported("complex form tolerance".into()));
                    }
                    let kind = if r.name == "FLATNESS_TOLERANCE" {
                        FormKind::Flatness
                    } else {
                        FormKind::Cylindricity
                    };
                    specs.push((id, kind, r.link(id, 2)?, r.link(id, 3)?));
                }
                _ => {}
            }
        }
    }
    let solid = root.ok_or_else(|| Error::Unsupported("PMI without a solid".into()))?;
    let mut faces = BTreeMap::new();
    let body = Model::new(&lookup, scale, radians, false).load_faces(
        solid,
        linear,
        false,
        Some(&mut faces),
    )?;
    let mut pmi = Vec::new();
    for (id, kind, measure, aspect) in specs {
        let a = model.expect(aspect, "SHAPE_ASPECT")?;
        let shape = a.link(aspect, 2)?;
        model.expect(shape, "PRODUCT_DEFINITION_SHAPE")?;
        let Some(&[(repr, item)]) = uses.get(&aspect).map(Vec::as_slice) else {
            return Err(invalid(id));
        };
        let rep = model.expect(repr, "ADVANCED_BREP_SHAPE_REPRESENTATION")?;
        if !shapes.contains(&(shape, repr)) || !rep.links(repr, 1)?.contains(&solid) {
            return Err(invalid(id));
        }
        let face = *faces.get(&item).ok_or_else(|| invalid(id))?;
        let spec = FormTolerance {
            face,
            kind,
            magnitude: units::magnitude(&doc, measure, &lengths)?,
        };
        spec.validate(&body, id)?;
        pmi.push(spec);
    }
    Ok((body, pmi))
}
