//! Resolve each occurrence through its product definition and shape context.
use super::*;
use crate::{Assembly, AssemblyGraph, Component, Instance};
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
    fn representation_items(
        &self,
        id: u32,
        associated: &BTreeMap<u32, Vec<u32>>,
    ) -> Result<BTreeSet<u32>> {
        let list = self.representation(id)?;
        let mut set: BTreeSet<_> = list.iter().copied().collect();
        if set.len() != list.len() {
            return Err(invalid(id));
        }
        // Untransformed representation relationships can separate a product's
        // coordinate representation from its B-rep or other representation items.
        let mut pending = vec![id];
        let mut visited = BTreeSet::from([id]);
        while let Some(current) = pending.pop() {
            for &related in associated.get(&current).into_iter().flatten() {
                if visited.insert(related) {
                    set.extend(self.representation(related)?);
                    pending.push(related);
                }
            }
        }
        Ok(set)
    }
    fn product_of_shape(&self, i: u32) -> Result<u32> {
        self.expect(i, "PRODUCT_DEFINITION_SHAPE")?.link(i, 2)
    }
}

/// Read a flat assembly with a rigid transform on each occurrence. Child
/// part definitions are ordered by first use, instances by occurrence ID.
pub fn read_assembly(text: &str) -> Result<Assembly> {
    let mut graph = read_graph(text)?;
    if graph.assemblies.len() != 1 {
        return Err(Error::Unsupported(
            "nested assembly requires read_graph".into(),
        ));
    }
    let instances = graph
        .assemblies
        .pop()
        .unwrap()
        .into_iter()
        .map(|i| {
            let Component::Body(part) = i.part else {
                unreachable!()
            };
            Instance {
                part,
                transform: i.transform,
            }
        })
        .collect();
    Ok(Assembly {
        parts: graph.parts,
        instances,
    })
}

/// Decode assembly definitions for explicit repair, preserving local placements.
/// Returned bodies may be invalid and must be checked after healing.
pub fn read_graph_for_healing(text: &str, tolerance: f64) -> Result<AssemblyGraph> {
    if !tolerance.is_finite() || tolerance <= 0. {
        return Err(Error::Invalid(0, "invalid import tolerance"));
    }
    read_graph_with_budget(text, Some(tolerance))
}

/// Preserve definition sharing and local placements in a nested product graph.
pub fn read_graph(text: &str) -> Result<AssemblyGraph> {
    read_graph_with_budget(text, None)
}

fn read_graph_with_budget(text: &str, tolerance: Option<f64>) -> Result<AssemblyGraph> {
    let d = part21::parse(text)?;
    let (scale, radians, linear) = units(&d)?;
    let linear = tolerance.map_or(linear, |budget| linear.max(budget));
    let lookup = Lookup::new(&d);
    let model = Model::new(&lookup, scale, radians, false);
    let mut reprs = BTreeMap::new();
    let mut occurrence_reprs = BTreeMap::new();
    let mut links = BTreeMap::new();
    let mut usages = BTreeSet::new();
    let mut shapes = BTreeSet::new();
    let mut associated = BTreeMap::<u32, Vec<u32>>::new();
    let presentation = presentation_items(&d);
    for (&id, records) in &d.data {
        for r in records {
            match r.name.as_str() {
                "SHAPE_REPRESENTATION_RELATIONSHIP" if records.len() == 1 => {
                    let a = r.link(id, 2)?;
                    let b = r.link(id, 3)?;
                    associated.entry(a).or_default().push(b);
                    associated.entry(b).or_default().push(a);
                }
                "CSG_SOLID" | "BOOLEAN_RESULT" => return Err(Error::Unsupported(r.name.clone())),
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    let def = model.product_of_shape(r.link(id, 0)?)?;
                    let representations = match model.get(def)?.name.as_str() {
                        "PRODUCT_DEFINITION" => &mut reprs,
                        "NEXT_ASSEMBLY_USAGE_OCCURRENCE" => &mut occurrence_reprs,
                        _ => return Err(invalid(def)),
                    };
                    if representations.insert(def, r.link(id, 1)?).is_some() {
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
                "MAPPED_ITEM" if presentation.contains(&id) => (),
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

    // Index each representation once. A root can reference thousands of
    // placement records and occurs again in every relationship.
    let mut items = BTreeMap::new();
    for &id in reprs.values() {
        let set = model.representation_items(id, &associated)?;
        if items.insert(id, set).is_some() {
            return Err(invalid(id));
        }
    }
    let mut outgoing = BTreeMap::<u32, Vec<_>>::new();
    let mut roots: BTreeSet<_> = reprs.keys().copied().collect();
    for id in usages {
        let usage = model.get(id)?;
        let parent = usage.link(id, 3)?;
        let child = usage.link(id, 4)?;
        if parent == child {
            return Err(invalid(id));
        }
        roots.remove(&child);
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
        let parent_items = &items[&parent_repr];
        let (child_frame, parent_frame) =
            if child_items.contains(&from) && parent_items.contains(&to) {
                (from, to)
            } else if child_items.contains(&to) && parent_items.contains(&from) {
                (to, from)
            } else {
                return Err(invalid(tid));
            };
        if let Some(&representation) = occurrence_reprs.get(&id) {
            // An occurrence can carry a shape representation of its placement.
            // Only the already resolved parent frame is redundant. A different
            // frame or any direct/associated geometry could override the child
            // definition and must not be silently discarded.
            let annotation = model.representation_items(representation, &associated)?;
            if annotation != BTreeSet::from([parent_frame]) {
                return Err(Error::Unsupported(
                    "occurrence-specific shape representation".into(),
                ));
            }
        }
        let transform = model
            .placement(child_frame)?
            .inverse()
            .then(&model.placement(parent_frame)?);
        outgoing.entry(parent).or_default().push((child, transform));
    }
    if roots.len() != 1 {
        return Err(Error::Unsupported(
            "multiple or missing assembly roots".into(),
        ));
    }
    let root = *roots.first().unwrap();
    let mut result = AssemblyGraph {
        parts: vec![],
        assemblies: vec![],
    };
    // A product may own B-rep geometry as well as child occurrences. Its
    // geometry stays in that product's local coordinates and is shared by
    // every occurrence of the containing assembly, just like a leaf part.
    let mut load_part = |definition: u32, parts: &mut Vec<Body>| -> Result<Option<usize>> {
        let mut roots = Vec::new();
        for &item in &items[&reprs[&definition]] {
            if model.get(item)?.name == "AXIS2_PLACEMENT_3D" {
                continue;
            }
            if !shapes.remove(&item) {
                return Err(invalid(item));
            }
            roots.push(item);
        }
        let Some(&item) = roots.first() else {
            return Ok(None);
        };
        let sheet = model.get(item)?.name == "SHELL_BASED_SURFACE_MODEL";
        for &id in &roots {
            if (model.get(id)?.name == "SHELL_BASED_SURFACE_MODEL") != sheet {
                return Err(Error::Unsupported(
                    "mixed sheet and solid part definition".into(),
                ));
            }
        }
        let index = parts.len();
        let mut part = Model::new(&lookup, scale, radians, sheet);
        part.for_healing = tolerance.is_some();
        parts.push(part.load_roots(&roots, linear, false, None)?);
        Ok(Some(index))
    };
    let mut queue = vec![root];
    let mut indices = BTreeMap::from([(root, Component::Assembly(0))]);
    while result.assemblies.len() < queue.len() {
        let parent = queue[result.assemblies.len()];
        let mut list = vec![];
        if let Some(part) = load_part(parent, &mut result.parts)? {
            list.push(Instance {
                part: Component::Body(part),
                transform: Transform::IDENTITY,
            });
        }
        for &(child, transform) in outgoing.get(&parent).into_iter().flatten() {
            let part = if let Some(&i) = indices.get(&child) {
                i
            } else if outgoing.contains_key(&child) {
                let i = Component::Assembly(queue.len());
                queue.push(child);
                indices.insert(child, i);
                i
            } else {
                let i = if let Some(index) = load_part(child, &mut result.parts)? {
                    Component::Body(index)
                } else {
                    // A geometry-free product is still an occurrence with a
                    // frame. Preserve it as an empty assembly rather than
                    // dropping the instance or inventing a material body.
                    let i = Component::Assembly(queue.len());
                    queue.push(child);
                    i
                };
                indices.insert(child, i);
                i
            };
            list.push(Instance { part, transform });
        }
        result.assemblies.push(list);
    }
    crate::validate_graph(&result.assemblies, result.parts.len())?;
    if !shapes.is_empty() || reprs.len() != indices.len() {
        return Err(Error::Unsupported("unplaced product or geometry".into()));
    }
    Ok(result)
}
