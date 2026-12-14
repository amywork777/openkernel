//! Collective assemblies, public XT reference pp. 78–79, 83–87.
use crate::{
    export, import, links::Chains, multipart, text, Error, Index, Node, Part, Result, Seen,
    UserFields,
};
use openkernel_math::{Transform, Vec3};
use openkernel_topo::Body;
use std::collections::{HashMap, HashSet};

/// A single root with shared, untransformed body definitions.
pub struct Assembly {
    pub size: f64,
    pub resolution: f64,
    pub highest_id: u32,
    pub parts: Vec<Body>,
    pub instances: Vec<Instance>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<P = usize> {
    pub id: u32,
    /// Flat assemblies use a body index. Graphs use a typed reference.
    pub part: P,
    /// Transform node ID and placement. Absence means identity.
    pub transform: Option<(u32, Transform)>,
}

fn components(rows: [Vec3; 3], offset: Vec3, scale: f64) -> u32 {
    let [x, y, z] = rows;
    u32::from(offset != Vec3::ZERO)
        | (u32::from(rows != [Vec3::X, Vec3::Y, Vec3::Z]) << 1)
        | (u32::from(scale != 1.) << 2)
        | (u32::from(x.cross(y).dot(z) < 0.) << 3)
}

/// An assembly graph, rooted at assemblies[0]. Each definition is stored
/// once regardless of how many paths from the root refer to it.
pub struct AssemblyGraph {
    pub parts: Vec<Body>,
    pub assemblies: Vec<AssemblyDefinition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssemblyDefinition {
    pub size: f64,
    pub resolution: f64,
    pub highest_id: u32,
    pub instances: Vec<Instance<Component>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Body(usize),
    Assembly(usize),
}

// Topological elimination checks the entire graph without recursion or
// expanding a shared subassembly for each incoming instance.
fn validate(defs: &[AssemblyDefinition], bodies: usize) -> Result<()> {
    let bad = Error::Unsupported("invalid or disconnected assembly graph");
    if defs.is_empty() {
        return Err(bad);
    }
    let mut incoming = vec![0usize; defs.len()];
    let mut used = vec![false; bodies];
    for def in defs {
        if !(def.size.is_finite() && def.size > def.resolution && def.resolution > 0.)
            || def.instances.is_empty()
        {
            return Err(Error::Unsupported("empty assembly or invalid precision"));
        }
        let mut ids = HashSet::new();
        for inst in &def.instances {
            match inst.part {
                Component::Body(i) => *used.get_mut(i).ok_or_else(|| bad.clone())? = true,
                Component::Assembly(i) => *incoming.get_mut(i).ok_or_else(|| bad.clone())? += 1,
            }
            for id in std::iter::once(inst.id).chain(inst.transform.map(|v| v.0)) {
                if id == 0 || id > def.highest_id || !ids.insert(id) {
                    return Err(Error::Unsupported("invalid or duplicate assembly node ID"));
                }
            }
        }
    }
    if used.contains(&false) || incoming[0] != 0 {
        return Err(bad);
    }
    let mut queue = vec![0];
    let mut visited = 0;
    while let Some(i) = queue.pop() {
        visited += 1;
        for inst in &defs[i].instances {
            if let Component::Assembly(next) = inst.part {
                incoming[next] -= 1;
                if incoming[next] == 0 {
                    queue.push(next)
                }
            }
        }
    }
    if visited != defs.len() {
        return Err(bad);
    }
    Ok(())
}

pub fn read_assembly(input: &str) -> Result<Assembly> {
    let mut graph = read_graph(input)?;
    if graph.assemblies.len() != 1 {
        return Err(Error::Unsupported("nested assembly requires read_graph"));
    }
    let def = graph.assemblies.pop().unwrap();
    let instances = def
        .instances
        .into_iter()
        .map(|i| {
            let Component::Body(part) = i.part else {
                unreachable!()
            };
            Instance {
                id: i.id,
                transform: i.transform,
                part,
            }
        })
        .collect();
    Ok(Assembly {
        size: def.size,
        resolution: def.resolution,
        highest_id: def.highest_id,
        parts: graph.parts,
        instances,
    })
}

/// Definitions are indexed in order of discovery, scanning assembly lists
/// breadth first. Instance IDs are local to the containing definition.
pub fn read_graph(input: &str) -> Result<AssemblyGraph> {
    let (file, roots) = Part::parse(input)?;
    decode_graph(file, roots)
}

/// Read shared assembly definitions and retain opaque application words
/// by global file index, including words on instances and transforms.
pub fn read_graph_with_user_fields(input: &str) -> Result<(AssemblyGraph, UserFields)> {
    let mut fields = UserFields::new();
    let (file, roots) = Part::parse_fields(input, Some(&mut fields))?;
    Ok((decode_graph(file, roots)?, fields))
}

fn decode_graph(file: Part, roots: Option<Vec<Index>>) -> Result<AssemblyGraph> {
    let (assemblies, parts) = split_graph(file, roots)?;
    let parts = parts.iter().map(import::plain).collect::<Result<_>>()?;
    Ok(AssemblyGraph { parts, assemblies })
}

pub(super) fn split_graph(
    mut file: Part,
    roots: Option<Vec<Index>>,
) -> Result<(Vec<AssemblyDefinition>, Vec<Part>)> {
    if roots.is_some() {
        return Err(Error::Unsupported("assembly root array"));
    }
    let mut parts = Vec::new();
    let mut queue = vec![1];
    let mut lookup = HashMap::from([(1, Component::Assembly(0))]);
    let mut assemblies = Vec::new();
    let mut uses = HashMap::new();
    let mut heads = Vec::new();
    while assemblies.len() < queue.len() {
        let root = queue[assemblies.len()];
        let Some(Node::Assembly {
            highest_id,
            attributes: 0,
            lists,
            list: 0,
            surfaces: 0,
            curves: 0,
            points: 0,
            size,
            resolution,
            instance,
            kind: 1,
            first: mut i,
            ..
        }) = file.nodes.remove(&root)
        else {
            return Err(Error::Unsupported("expected collective assembly"));
        };
        if root == 1 && instance != 0 {
            return Err(Error::InvalidNode(root, "root assembly has parent"));
        }
        heads.push((root, instance));
        if lists != 0 {
            let Node::List {
                length: 0, block, ..
            } = file.node(lists)?
            else {
                return Err(Error::Unsupported("assembly metadata"));
            };
            file.check_attributes(lists, &mut Seen::new(file.nodes.len()))?;
            if !matches!(file.node(block)?, Node::PointerBlock { next: 0, .. }) {
                return Err(Error::Unsupported("assembly list blocks"));
            }
            file.nodes.remove(&lists);
            file.nodes.remove(&block);
        }
        let mut instances = vec![];
        let mut before = 0;
        while i != 0 {
            let Some(Node::Instance {
                id,
                attributes: 0,
                kind: 1,
                part,
                transform,
                assembly,
                next,
                previous,
                next_use,
                previous_use,
            }) = file.nodes.remove(&i)
            else {
                return Err(Error::InvalidNode(i, "missing or unsupported instance"));
            };
            if assembly != root || previous != before {
                return Err(Error::InvalidNode(i, "broken assembly links"));
            }
            uses.insert(i, (part, previous_use, next_use));
            let part = if let Some(&component) = lookup.get(&part) {
                component
            } else {
                let component = match file.node(part)? {
                    Node::Body { .. } => {
                        parts.push(part);
                        Component::Body(parts.len() - 1)
                    }
                    Node::Assembly { .. } => {
                        queue.push(part);
                        Component::Assembly(queue.len() - 1)
                    }
                    _ => return Err(Error::InvalidNode(part, "expected part")),
                };
                lookup.insert(part, component);
                component
            };
            let transform = if transform == 0 {
                None
            } else {
                let Some(Node::Transform {
                    id,
                    owner,
                    next: 0,
                    previous: 0,
                    x,
                    y,
                    z,
                    translation,
                    scale,
                    flags,
                    perspective,
                }) = file.nodes.remove(&transform)
                else {
                    return Err(Error::InvalidNode(transform, "expected instance transform"));
                };
                let rows = [x.into(), y.into(), z.into()];
                let offset = Vec3::from(translation);
                // XT scales the entire translated point. Transform instead
                // stores the displacement applied after scaling.
                let t = Transform::from_parts(rows, scale, offset * scale)
                    .ok_or(Error::InvalidNode(transform, "invalid similarity"))?;
                if owner != i
                    || perspective.unwrap_or_default() != [0.; 3]
                    || flags != components(rows, offset, scale)
                {
                    return Err(Error::InvalidNode(
                        transform,
                        "transform owner, flags or perspective",
                    ));
                }
                Some((id, t))
            };
            instances.push(Instance {
                id,
                part,
                transform,
            });
            before = i;
            i = next;
        }

        assemblies.push(AssemblyDefinition {
            size,
            resolution,
            highest_id,
            instances,
        });
    }
    for &part in &parts {
        let Some(Node::Body { instance, .. }) = file.nodes.get_mut(&part) else {
            return Err(Error::InvalidNode(part, "expected body"));
        };
        heads.push((part, std::mem::take(instance)));
    }
    for (part, mut current) in heads {
        let mut before = 0;
        while current != 0 {
            let Some((body, previous, next)) = uses.remove(&current) else {
                return Err(Error::InvalidNode(current, "broken instance chain"));
            };
            if body != part || previous != before {
                return Err(Error::InvalidNode(current, "incorrect part reference"));
            }
            before = current;
            current = next;
        }
    }
    if !uses.is_empty() {
        return Err(Error::InvalidNode(1, "unlinked instance"));
    }
    validate(&assemblies, parts.len())?;
    Ok((assemblies, file.extract(parts)?))
}

pub fn write_assembly(a: &Assembly) -> Result<String> {
    let instances = a
        .instances
        .iter()
        .map(|i| Instance {
            id: i.id,
            transform: i.transform,
            part: Component::Body(i.part),
        })
        .collect();
    let def = AssemblyDefinition {
        size: a.size,
        resolution: a.resolution,
        highest_id: a.highest_id,
        instances,
    };
    emit(&[def], &a.parts)
}

pub fn write_graph(graph: &AssemblyGraph) -> Result<String> {
    emit(&graph.assemblies, &graph.parts)
}

fn emit(defs: &[AssemblyDefinition], parts: &[Body]) -> Result<String> {
    validate(defs, parts.len())?;
    let too_many = Error::Unsupported("assembly too large");
    let n = Index::try_from(defs.iter().map(|d| d.instances.len()).sum::<usize>())
        .map_err(|_| too_many.clone())?;
    let count = Index::try_from(defs.len()).map_err(|_| too_many.clone())?;
    let mut base = n
        .checked_mul(2)
        .and_then(|n| n.checked_add(count))
        .ok_or(too_many.clone())?;
    let key = |part| match part {
        Component::Assembly(i) => i as Index,
        Component::Body(i) => count + i as Index,
    };
    let mut uses = Chains::default();
    for (i, inst) in (count + 1..).zip(defs.iter().flat_map(|d| &d.instances)) {
        uses.push(key(inst.part), i)
    }
    let mut roots: Vec<_> = (1..=count).collect();
    let mut records = String::new();
    let mut defs_table = multipart::Definitions::default();
    for (p, body) in parts.iter().enumerate() {
        roots.push(base.checked_add(1).ok_or(too_many.clone())?);
        base = multipart::append(
            export::checked_part(body)?,
            base,
            uses.first(count + p as Index),
            &mut records,
            &mut defs_table,
        )?;
    }
    let mut out = String::new();
    let mut first = count + 1;
    for (root, a) in (1..).zip(defs) {
        let last = first + a.instances.len() as Index - 1;
        Node::Assembly {
            highest_id: a.highest_id,
            attributes: 0,
            lists: 0,
            list: 0,
            surfaces: 0,
            curves: 0,
            points: 0,
            key: 0,
            size: a.size,
            resolution: a.resolution,
            instance: uses.first(root - 1),
            next: 0,
            previous: 0,
            state: 1,
            owner: 0,
            kind: 1,
            first,
        }
        .emit(root, None, &mut out)?;
        for (i, inst) in (first..).zip(&a.instances) {
            let (previous_use, next_use) = uses.pair(i);
            let transform = if let Some((id, t)) = inst.transform {
                let [x, y, z] = t.rotation_rows().map(Vec3::to_array);
                Node::Transform {
                    id,
                    owner: i,
                    next: 0,
                    previous: 0,
                    x,
                    y,
                    z,
                    translation: (t.offset() / t.scale()).into(),
                    scale: t.scale(),
                    flags: components(t.rotation_rows(), t.offset() / t.scale(), t.scale()),
                    perspective: None,
                }
                .emit(i + n, None, &mut out)?;
                i + n
            } else {
                0
            };
            Node::Instance {
                id: inst.id,
                attributes: 0,
                kind: 1,
                part: roots[key(inst.part) as usize],
                transform,
                assembly: root,
                next: if i == last { 0 } else { i + 1 },
                previous: if i == first { 0 } else { i - 1 },
                next_use,
                previous_use,
            }
            .emit(i, None, &mut out)?;
        }
        first = last + 1;
    }
    out.push_str(&records);
    text::wrap(&out)
}
