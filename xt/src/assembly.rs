//! Flat collective assemblies, public XT reference pp. 78–79, 83–87.
use crate::{
    export, import, links::Chains, multipart, text, Error, Index, Node, Part, Result, Seen,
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
pub struct Instance {
    pub id: u32,
    /// Zero-based index into Assembly::parts.
    pub part: usize,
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

impl Assembly {
    fn validate(&self) -> Result<()> {
        if !(self.size.is_finite() && self.size > self.resolution && self.resolution > 0.)
            || self.instances.is_empty()
        {
            return Err(Error::InvalidNode(1, "empty assembly or invalid precision"));
        }
        let mut ids = HashSet::new();
        let mut uses = vec![false; self.parts.len()];
        for inst in &self.instances {
            *uses
                .get_mut(inst.part)
                .ok_or(Error::InvalidNode(1, "invalid instance part"))? = true;
            for id in std::iter::once(inst.id).chain(inst.transform.map(|v| v.0)) {
                if id == 0 || id > self.highest_id || !ids.insert(id) {
                    return Err(Error::InvalidNode(
                        1,
                        "invalid or duplicate assembly node ID",
                    ));
                }
            }
        }
        if uses.contains(&false) {
            return Err(Error::InvalidNode(1, "unused assembly part"));
        }
        Ok(())
    }
}

/// The two occurrence chains may have different traversal orders.
pub fn read_assembly(input: &str) -> Result<Assembly> {
    let (mut file, roots) = Part::parse(input)?;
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
        instance: 0,
        kind: 1,
        first: mut i,
        ..
    }) = file.nodes.remove(&1)
    else {
        return Err(Error::Unsupported("expected flat collective assembly"));
    };
    if roots.is_some() {
        return Err(Error::Unsupported("assembly root array"));
    }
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
    let mut parts = vec![];
    let mut lookup = HashMap::new();
    let mut instances = vec![];
    let mut uses = HashMap::new();
    let mut before = 0;
    while i != 0 {
        let Some(Node::Instance {
            id,
            attributes: 0,
            kind: 1,
            part,
            transform,
            assembly: 1,
            next,
            previous,
            next_use,
            previous_use,
        }) = file.nodes.remove(&i)
        else {
            return Err(Error::InvalidNode(i, "missing or unsupported instance"));
        };
        if previous != before {
            return Err(Error::InvalidNode(i, "broken assembly links"));
        }
        uses.insert(i, (part, previous_use, next_use));
        let part = *lookup.entry(part).or_insert_with(|| {
            parts.push(part);
            parts.len() - 1
        });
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
    for &part in &parts {
        let Some(Node::Body { instance, .. }) = file.nodes.get_mut(&part) else {
            return Err(Error::Unsupported("expected body instance"));
        };
        let mut current = std::mem::take(instance);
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
    let parts = file
        .extract(parts)?
        .iter()
        .map(import::plain)
        .collect::<Result<_>>()?;
    let assembly = Assembly {
        size,
        resolution,
        highest_id,
        parts,
        instances,
    };
    assembly.validate()?;
    Ok(assembly)
}

/// Write each referenced body once, with assembly-local IDs for occurrences.
pub fn write_assembly(a: &Assembly) -> Result<String> {
    a.validate()?;
    let too_many = Error::Unsupported("assembly too large");
    let n = Index::try_from(a.instances.len()).map_err(|_| too_many.clone())?;
    let mut base = n
        .checked_mul(2)
        .and_then(|n| n.checked_add(1))
        .ok_or(too_many.clone())?;
    let mut uses = Chains::default();
    for (i, inst) in (2..).zip(&a.instances) {
        uses.push(inst.part as Index, i)
    }
    let mut roots = vec![];
    let mut records = String::new();
    for (p, body) in a.parts.iter().enumerate() {
        roots.push(base.checked_add(1).ok_or(too_many.clone())?);
        base = multipart::append(
            export::checked_part(body)?,
            base,
            uses.first(p as Index),
            &mut records,
        )?;
    }
    let mut out = String::new();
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
        instance: 0,
        next: 0,
        previous: 0,
        state: 1,
        owner: 0,
        kind: 1,
        first: 2,
    }
    .emit(1, None, &mut out)?;
    for (i, inst) in (2..).zip(&a.instances) {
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
            part: roots[inst.part],
            transform,
            assembly: 1,
            next: if i == n + 1 { 0 } else { i + 1 },
            previous: if i == 2 { 0 } else { i - 1 },
            next_use,
            previous_use,
        }
        .emit(i, None, &mut out)?;
    }
    out.push_str(&records);
    text::wrap(&out)
}
