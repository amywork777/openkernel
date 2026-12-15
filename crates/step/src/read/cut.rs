use super::{invalid, part21, units, Body, Error, Lookup, Model, Plane, Result, Surface, Value};

/// Recover the uncut operand and outward cutting plane. Evaluate with
/// `openkernel_model::split_by_plane` and take the below half.
pub fn read_plane_cut(text: &str) -> Result<(Body, Plane)> {
    let doc = part21::parse(text)?;
    let (scale, radians, linear) = units(&doc)?;
    let lookup = Lookup::new(&doc);
    let model = Model::new(&lookup, scale, radians, false);
    let mut root = None;
    for (&id, records) in &doc.data {
        for r in records {
            match r.name.as_str() {
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    if root.replace(r.link(id, 1)?).is_some() {
                        return Err(Error::Unsupported("multiple products in plane cut".into()));
                    }
                }
                "MAPPED_ITEM" | "NEXT_ASSEMBLY_USAGE_OCCURRENCE" => {
                    return Err(Error::Unsupported(r.name.clone()))
                }
                _ => {}
            }
        }
    }
    let repr = root.ok_or_else(|| invalid(0))?;
    let rep = model.expect(repr, "CSG_SHAPE_REPRESENTATION")?;
    let mut solid = None;
    for item in rep.links(repr, 1)? {
        let r = model.get(item)?;
        match r.name.as_str() {
            "AXIS2_PLACEMENT_3D" => {}
            "CSG_SOLID" if solid.is_none() => solid = Some(r.link(item, 1)?),
            _ => return Err(invalid(item)),
        }
    }
    let op = solid.ok_or_else(|| invalid(repr))?;
    let result = model.expect(op, "BOOLEAN_RESULT")?;
    if !matches!(result.value(op,1)?,Value::Enum(s) if s=="INTERSECTION") {
        return Err(invalid(op));
    }
    let body = result.link(op, 2)?;
    if !matches!(
        model.get(body)?.name.as_str(),
        "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS"
    ) {
        return Err(invalid(body));
    }
    let half = result.link(op, 3)?;
    let space = model.expect(half, "HALF_SPACE_SOLID")?;
    let base = space.link(half, 1)?;
    model.expect(base, "PLANE")?;
    let (Surface::Plane(mut plane), _) = model.surface(base, &[])? else {
        return Err(invalid(base));
    };
    if !space.flag(half, 2)? {
        plane.normal = -plane.normal;
    }
    Ok((model.load(body, linear, false)?, plane))
}
