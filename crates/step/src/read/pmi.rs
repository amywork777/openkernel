use super::{invalid, part21, units, Lookup, Model, Value};
use crate::{DatumKind, DatumTolerance, Error, FormKind, FormTolerance, Result};
use openkernel_topo::Body;
use std::collections::BTreeMap;

/// Read a single solid and its face-linked form
/// tolerances. Other PMI types and annotation graphics are not imported.
pub fn read_with_pmi(text: &str) -> Result<(Body, Vec<FormTolerance>)> {
    let (body, forms, _) = read_pmi(text, false)?;
    Ok((body, forms))
}

/// Import form tolerances and planar orientation tolerances with a
/// single unmodified datum. The face references belong to the returned body.
pub fn read_with_datums(text: &str) -> Result<(Body, Vec<FormTolerance>, Vec<DatumTolerance>)> {
    read_pmi(text, true)
}

fn read_pmi(
    text: &str,
    include_datums: bool,
) -> Result<(Body, Vec<FormTolerance>, Vec<DatumTolerance>)> {
    let doc = part21::parse(text)?;
    let ((scale, radians, linear), lengths) = units::with_lengths(&doc)?;
    let lookup = Lookup::new(&doc);
    let model = Model::new(&lookup, scale, radians, false);
    let mut root = None;
    let mut uses = BTreeMap::new();
    let mut shapes = std::collections::BTreeSet::new();
    let mut relations = BTreeMap::new();
    let mut oriented = Vec::new();
    let mut specs = Vec::new();
    for (&id, records) in &doc.data {
        for r in records {
            match r.name.as_str() {
                "CSG_SOLID" | "BOOLEAN_RESULT" => return Err(Error::Unsupported(r.name.clone())),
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
                "SHAPE_ASPECT_RELATIONSHIP" if include_datums => {
                    relations
                        .entry(r.link(id, 3)?)
                        .or_insert_with(Vec::new)
                        .push(r.link(id, 2)?);
                }
                name if include_datums && DatumKind::from_entity(name).is_some() => {
                    let kind = DatumKind::from_entity(name).ok_or_else(|| invalid(id))?;
                    let [base, refs, subtype] = records.as_slice() else {
                        return Err(Error::Unsupported("modified orientation tolerance".into()));
                    };
                    if base.name != "GEOMETRIC_TOLERANCE"
                        || base.args.len() != 4
                        || refs.name != "GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE"
                        || refs.args.len() != 1
                        || subtype.name != name
                        || !subtype.args.is_empty()
                    {
                        return Err(invalid(id));
                    }
                    let [system] = refs.links(id, 0)?[..] else {
                        return Err(invalid(id));
                    };
                    oriented.push((id, kind, base.link(id, 2)?, base.link(id, 3)?, system));
                }
                name => {
                    if let Some(kind) = FormKind::from_entity(name) {
                        if records.len() != 1 {
                            return Err(Error::Unsupported("complex form tolerance".into()));
                        }
                        specs.push((id, kind, r.link(id, 2)?, r.link(id, 3)?));
                    }
                }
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
    let resolve = |id, aspect, entity: &str| {
        let a = model.expect(aspect, entity)?;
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
        Ok((face, shape, repr))
    };
    let mut pmi = Vec::new();
    for (id, kind, measure, aspect) in specs {
        let (face, _, _) = resolve(id, aspect, "SHAPE_ASPECT")?;
        let spec = FormTolerance {
            face,
            kind,
            magnitude: units::magnitude(&doc, measure, &lengths)?,
        };
        spec.validate(&body, id)?;
        pmi.push(spec);
    }
    let mut datums = Vec::new();
    for (id, kind, measure, aspect, system) in oriented {
        let (face, shape, repr) = resolve(id, aspect, "SHAPE_ASPECT")?;
        let sys = model.expect(system, "DATUM_SYSTEM")?;
        let [compartment] = sys.links(system, 4)?[..] else {
            return Err(Error::Unsupported("multiple datum compartments".into()));
        };
        let slot = model.expect(compartment, "DATUM_REFERENCE_COMPARTMENT")?;
        if !matches!(slot.value(compartment, 5)?, Value::Omitted) {
            return Err(Error::Unsupported("datum reference modifiers".into()));
        }
        let base = slot.link(compartment, 4)?;
        let datum = model.expect(base, "DATUM")?;
        for (i, r) in [(system, sys), (compartment, slot), (base, datum)] {
            if r.link(i, 2)? != shape {
                return Err(invalid(i));
            }
        }
        let Value::Text(letter) = datum.value(base, 4)? else {
            return Err(invalid(base));
        };
        let [letter] = letter.as_bytes() else {
            return Err(invalid(base));
        };
        let Some(&[feature]) = relations.get(&base).map(Vec::as_slice) else {
            return Err(invalid(base));
        };
        let (datum_face, product, rep) = resolve(id, feature, "DATUM_FEATURE")?;
        if (product, rep) != (shape, repr) {
            return Err(invalid(id));
        }
        datums.push(DatumTolerance {
            face,
            kind,
            magnitude: units::magnitude(&doc, measure, &lengths)?,
            datum_face,
            datum: char::from(*letter),
        });
    }
    crate::validate_datums(&body, &datums)?;
    Ok((body, pmi, datums))
}
