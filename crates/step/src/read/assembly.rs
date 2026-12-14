//! Resolve each occurrence through its product definition and shape context.
use super::*;
use crate::{Assembly, Instance};
use openkernel_math::Transform;

impl Model<'_> {
    fn placement(&self, id: u32) -> Result<Transform> {
        let (p, z, x) = self.axes(id)?;
        let y = z.cross(x);
        let rows = [
            Vec3::new(x.x, y.x, z.x),
            Vec3::new(x.y, y.y, z.y),
            Vec3::new(x.z, y.z, z.z),
        ];
        Transform::from_parts(rows, 1., p).ok_or_else(|| invalid(id))
    }
    fn representation(&self, i: u32) -> Result<Vec<u32>> {
        let r = self.get(i)?;
        if !matches!(
            r.name.as_str(),
            "SHAPE_REPRESENTATION" | "ADVANCED_BREP_SHAPE_REPRESENTATION"
        ) {
            return Err(invalid(i));
        }
        r.links(i, 1)
    }
    fn product_of_shape(&self, i: u32) -> Result<u32> {
        self.expect(i, "PRODUCT_DEFINITION_SHAPE")?.link(i, 2)
    }
}

/// Read a flat assembly with a rigid transform on each occurrence. Child
/// part definitions are ordered by first use, instances by occurrence ID.
pub fn read_assembly(text: &str) -> Result<Assembly> {
    let d = part21::parse(text)?;
    let (scale, linear) = units(&d)?;
    let model = Model::new(&d, scale, false);
    let mut reprs = BTreeMap::new();
    let mut links = BTreeMap::new();
    let mut usages = BTreeSet::new();
    let mut shapes = BTreeSet::new();
    for (&id, records) in &d.data {
        for r in records {
            match r.name.as_str() {
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    let def = model.product_of_shape(r.link(id, 0)?)?;
                    model.expect(def, "PRODUCT_DEFINITION")?;
                    if reprs.insert(def, r.link(id, 1)?).is_some() {
                        return Err(invalid(id));
                    }
                }
                "NEXT_ASSEMBLY_USAGE_OCCURRENCE" => {
                    usages.insert(id);
                }
                "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION" => {
                    let usage = model.product_of_shape(r.link(id, 1)?)?;
                    if links.insert(usage, r.link(id, 0)?).is_some() {
                        return Err(invalid(id));
                    }
                }
                "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS" | "SHELL_BASED_SURFACE_MODEL" => {
                    shapes.insert(id);
                }
                "MAPPED_ITEM" | "FACETED_BREP" => return Err(Error::Unsupported(r.name.clone())),
                _ => {}
            }
        }
    }
    if usages.is_empty() || usages.len() != links.len() {
        return Err(Error::Unsupported(
            "missing assembly occurrence or placement".into(),
        ));
    }
    let mut result = Assembly {
        parts: vec![],
        instances: vec![],
    };
    // Index each representation once. A root can reference thousands of
    // placement records and occurs again in every relationship.
    let mut items = BTreeMap::new();
    for &id in reprs.values() {
        let list = model.representation(id)?;
        let set: BTreeSet<_> = list.iter().copied().collect();
        if set.len() != list.len() || items.insert(id, set).is_some() {
            return Err(invalid(id));
        }
    }
    let mut root = None;
    let mut indices = BTreeMap::new();
    for id in usages {
        let usage = model.get(id)?;
        let parent = usage.link(id, 3)?;
        let child = usage.link(id, 4)?;
        if parent == child || root.replace(parent).is_some_and(|other| other != parent) {
            return Err(Error::Unsupported(
                "nested or multiple assembly roots".into(),
            ));
        }
        let parent_repr = *reprs.get(&parent).ok_or_else(|| invalid(parent))?;
        let child_repr = *reprs.get(&child).ok_or_else(|| invalid(child))?;
        let relation = *links.get(&id).ok_or_else(|| invalid(id))?;
        let records = d.data.get(&relation).ok_or_else(|| invalid(relation))?;
        let find = |name: &str| {
            records
                .iter()
                .find(|r| r.name == name)
                .ok_or_else(|| invalid(relation))
        };
        if records.len() != 3 {
            return Err(invalid(relation));
        }
        find("SHAPE_REPRESENTATION_RELATIONSHIP")?;
        let link = find("REPRESENTATION_RELATIONSHIP")?;
        let pair = [link.link(relation, 2)?, link.link(relation, 3)?];
        if pair != [parent_repr, child_repr] && pair != [child_repr, parent_repr] {
            return Err(invalid(relation));
        }
        let tid = find("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")?.link(relation, 0)?;
        let t = model.expect(tid, "ITEM_DEFINED_TRANSFORMATION")?;
        let from = t.link(tid, 2)?;
        let to = t.link(tid, 3)?;
        let child_items = &items[&child_repr];
        if !child_items.contains(&from) || !items[&parent_repr].contains(&to) {
            return Err(invalid(tid));
        }
        let transform = model.placement(from)?.inverse().then(&model.placement(to)?);
        let part = if let Some(&index) = indices.get(&child) {
            index
        } else {
            let mut body = None;
            for &item in child_items {
                if model.get(item)?.name == "AXIS2_PLACEMENT_3D" {
                    continue;
                }
                if !shapes.remove(&item) || body.replace(item).is_some() {
                    return Err(invalid(item));
                }
            }
            let item = body.ok_or_else(|| invalid(child))?;
            let sheet = model.get(item)?.name == "SHELL_BASED_SURFACE_MODEL";
            let index = result.parts.len();
            result
                .parts
                .push(Model::new(&d, scale, sheet).load(item, linear)?);
            indices.insert(child, index);
            index
        };
        result.instances.push(Instance { part, transform });
    }
    if !shapes.is_empty() || reprs.len() != result.parts.len() + 1 {
        return Err(Error::Unsupported("unplaced product or geometry".into()));
    }
    Ok(result)
}
