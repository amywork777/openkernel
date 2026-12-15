//! Materialise validated XT attribute and membership chains on a Body.
//! Definitions and values use separate file records (XT pp. 103–115).
use crate::{
    attribute::Payload,
    Error, Index, Logical,
    Node::{self, *},
    Part, Result,
};
use openkernel_topo::{
    self as topo, Action, AttributeDef, EntityRef, FieldKind, FieldValue, GroupKind, NodeId, Owner,
};
use std::collections::HashMap;

/// An attribute of the auxiliary fin of an isolated vertex. The definition
/// handle belongs to the returned body. The loop ID is its persistent node ID.
#[derive(Clone, Debug, PartialEq)]
pub struct VertexLoopAttribute {
    pub loop_id: NodeId,
    pub node_id: NodeId,
    pub def: topo::AttributeDefId,
    pub fields: Vec<FieldValue>,
}

impl Part {
    fn field_value(&self, kind: FieldKind, i: Index) -> Result<FieldValue> {
        use FieldValue::*;
        let bad = Error::InvalidNode(i, "invalid field");
        if i == 0 {
            return Ok(match kind {
                FieldKind::Int => Ints(vec![]),
                FieldKind::Real => Reals(vec![]),
                FieldKind::Text => Text(String::new()),
                FieldKind::Point => Points(vec![]),
                FieldKind::Vector => Vectors(vec![]),
                FieldKind::Direction => Directions(vec![]),
                FieldKind::Axis => Axes(vec![]),
                FieldKind::Tag => Tags(vec![]),
                FieldKind::Pointer => Pointer,
                FieldKind::Unicode => Unicode(vec![]),
            });
        }
        Ok(match (kind, self.payload(i)?) {
            (FieldKind::Int, Payload::Integers(v)) => Ints(v.clone()),
            (FieldKind::Real, Payload::Reals(v)) => Reals(v.clone()),
            (FieldKind::Text, Payload::Text(v)) => Text(v.clone()),
            (FieldKind::Point, Payload::Triples(v)) => {
                Points(v.iter().copied().map(Into::into).collect())
            }
            (FieldKind::Vector, Payload::Triples(v)) => {
                Vectors(v.iter().copied().map(Into::into).collect())
            }
            (FieldKind::Direction, Payload::Triples(v)) => {
                Directions(v.iter().copied().map(Into::into).collect())
            }
            (FieldKind::Axis, Payload::Triples(v)) => Axes(
                v.chunks_exact(2)
                    .map(|p| (p[0].into(), p[1].into()))
                    .collect(),
            ),
            (FieldKind::Tag, Payload::Integers(v)) => Tags(v.clone()),
            (FieldKind::Unicode, Payload::Unicode(v)) => Unicode(v.clone()),
            _ => return Err(bad),
        })
    }

    pub(crate) fn definition(&self, i: Index) -> Result<AttributeDef> {
        let Definition {
            name,
            token,
            actions,
            fields,
            owners,
            ..
        } = self.node(i)?
        else {
            return Err(Error::InvalidNode(i, "definition"));
        };
        let Payload::Text(label) = self.payload(name)? else {
            return Err(Error::InvalidNode(name, "definition name"));
        };
        let Payload::Kinds(kinds) = self.payload(i)? else {
            return Err(Error::InvalidNode(i, "definition kinds"));
        };
        let mut rules = [Action::DoNothing; 8];
        for (rule, code) in rules.iter_mut().zip(actions) {
            *rule = Action::from_code(code as u8).ok_or(Error::InvalidNode(i, "unknown action"))?;
        }
        let field_names = if fields == 0 {
            None
        } else {
            Some(
                self.links(fields)?
                    .iter()
                    .map(|&j| match self.payload(j)? {
                        Payload::Text(v) => Ok(v.clone()),
                        Payload::Unicode(v) => String::from_utf16(v)
                            .map_err(|_| Error::InvalidNode(j, "field label encoding")),
                        _ => Err(Error::InvalidNode(j, "field name")),
                    })
                    .collect::<Result<_>>()?,
            )
        };
        Ok(AttributeDef {
            name: label.clone(),
            type_id: token as i32,
            actions: rules,
            legal_owners: owners.map(|flag| flag == Logical::True),
            fields: kinds
                .iter()
                .map(|&k| FieldKind::from_code(k).ok_or(Error::InvalidNode(i, "field type")))
                .collect::<Result<_>>()?,
            field_names,
        })
    }

    pub(crate) fn restore_annotations(
        &self,
        b: &mut topo::Body,
        ids: &[(Index, EntityRef, NodeId)],
        fins: &HashMap<Index, topo::FinId>,
        mut extra: Option<&mut Vec<VertexLoopAttribute>>,
    ) -> Result<()> {
        let mut owners: std::collections::BTreeMap<_, _> =
            ids.iter().map(|&(i, e, _)| (i, Owner::Entity(e))).collect();
        owners.insert(1, Owner::Body);
        owners.extend(fins.iter().map(|(&i, &f)| (i, Owner::Entity(f.into()))));
        #[derive(Clone, Copy)]
        enum Target {
            Core(Owner),
            VertexLoop(NodeId),
        }
        let mut detached = 0;
        let mut isolated = Vec::new();
        let mut groups = vec![];
        let mut attributes = vec![];
        let mut defs = HashMap::new();
        let node_id = |id| NodeId::new(id).ok_or(Error::InvalidNode(id, "attribute or group ID"));
        for (&i, &n) in self.nodes.iter() {
            match n {
                Fin {
                    edge: 0,
                    attributes: 1..,
                    parent_loop,
                    ..
                } => {
                    let Loop { id, .. } = self.node(parent_loop)? else {
                        return Err(Error::InvalidNode(i, "missing vertex loop"));
                    };
                    isolated.push((i, Target::VertexLoop(node_id(id)?)));
                }
                Definition { .. } => {
                    let def = self.definition(i)?;
                    if b.find_attribute_def(&def.name).is_some() {
                        return Err(Error::InvalidNode(i, "duplicate attribute definition"));
                    }
                    defs.insert(
                        i,
                        b.add_attribute_def(def)
                            .map_err(|_| Error::InvalidNode(i, "invalid definition"))?,
                    );
                }
                Group {
                    id,
                    kind,
                    mut first,
                    ..
                } => {
                    let kind = GroupKind::from_code(kind as u8)
                        .ok_or(Error::InvalidNode(i, "invalid group kind"))?;
                    let g = b.add_group(kind);
                    groups.push((g, node_id(id)?));
                    owners.insert(i, Owner::Group(g));
                    while first != 0 {
                        let Member {
                            owner, next_member, ..
                        } = self.node(first)?
                        else {
                            return Err(Error::InvalidNode(first, "group member"));
                        };
                        let Some(&Owner::Entity(e)) = owners.get(&owner) else {
                            return Err(Error::Unsupported("member not representable"));
                        };
                        b.add_to_group(g, e)
                            .map_err(|_| Error::InvalidNode(first, "invalid member"))?;
                        first = next_member;
                    }
                }
                _ => {}
            }
        }
        // Preserve the per-owner order even for arbitrary file index order.
        for (owner, handle) in owners
            .into_iter()
            .map(|(i, h)| (i, Target::Core(h)))
            .chain(isolated)
        {
            let mut cursor = match self.node(owner)? {
                Body { attributes, .. }
                | Shell { attributes, .. }
                | Group { attributes, .. }
                | Fin { attributes, .. } => attributes,
                n => n.member_links().map_or(0, |(_, head)| head),
            };
            while cursor != 0 {
                match self.node(cursor)? {
                    Attribute {
                        id,
                        definition,
                        next,
                        ..
                    } => {
                        let def = *defs
                            .get(&definition)
                            .ok_or(Error::InvalidNode(cursor, "attribute definition"))?;
                        let values = b
                            .attribute_def(def)
                            .fields
                            .iter()
                            .zip(self.links(cursor)?)
                            .map(|(&kind, &i)| self.field_value(kind, i))
                            .collect::<Result<_>>()?;
                        match handle {
                            Target::Core(owner) => {
                                let a = b
                                    .add_attribute(def, owner, values)
                                    .map_err(|_| Error::InvalidNode(cursor, "invalid attribute"))?;
                                attributes.push((a, node_id(id)?));
                            }
                            Target::VertexLoop(loop_id) => {
                                extra
                                    .as_deref_mut()
                                    .ok_or(Error::Unsupported(
                                        "use read_with_vertex_loop_attributes",
                                    ))?
                                    .push(VertexLoopAttribute {
                                        loop_id,
                                        node_id: node_id(id)?,
                                        def,
                                        fields: values,
                                    });
                                detached += 1;
                            }
                        }
                        cursor = next;
                    }
                    Group { next, .. } | Member { next, .. } => cursor = next,
                    _ => return Err(Error::InvalidNode(cursor, "invalid owner chain")),
                }
            }
        }
        if attributes.len() + detached
            != self
                .nodes
                .values()
                .filter(|n| matches!(n, Attribute { .. }))
                .count()
        {
            return Err(Error::Unsupported("attribute owner not representable"));
        }
        // Restore sparse IDs only after allocating every entity.
        for (g, id) in groups {
            b.set_group_node_id(g, id);
        }
        for (a, id) in attributes {
            b.set_attribute_node_id(a, id);
        }
        Ok(())
    }
}

fn field_record(value: &FieldValue) -> Option<(Node, Payload)> {
    use FieldValue as F;
    let triples =
        |v: &[openkernel_math::Vec3]| Payload::Triples(v.iter().copied().map(Into::into).collect());
    Some(match value {
        F::Ints(v) => (Integers {}, Payload::Integers(v.clone())),
        F::Reals(v) => (Reals {}, Payload::Reals(v.clone())),
        F::Text(v) => (Characters {}, Payload::Text(v.clone())),
        F::Points(v) => (Positions {}, triples(v)),
        F::Vectors(v) => (Vectors {}, triples(v)),
        F::Directions(v) => (Directions {}, triples(v)),
        F::Axes(v) => (
            Axes {},
            Payload::Triples(v.iter().flat_map(|&(o, d)| [o.into(), d.into()]).collect()),
        ),
        F::Tags(v) => (Tags {}, Payload::Integers(v.clone())),
        F::Unicode(v) => (Unicode {}, Payload::Unicode(v.clone())),
        F::Pointer => return None,
    })
}

// Keep the end of each partial owner chain. The previous link points
// either to a group, a membership record, or an attribute.
struct Writer<'a> {
    file: &'a mut Part,
    last: Index,
    ends: HashMap<Index, Index>,
}
impl Writer<'_> {
    fn allocate(&mut self) -> Result<Index> {
        self.last = self
            .last
            .checked_add(1)
            .ok_or(Error::Unsupported("annotation count"))?;
        Ok(self.last)
    }

    fn variable(&mut self, header: Node, data: Payload) -> Result<Index> {
        if let Payload::Text(text) = &data {
            if !text.bytes().all(|b| matches!(b, 32..=126)) {
                return Err(Error::Unsupported("use a Unicode field for non-ASCII text"));
            }
        }
        let i = self.allocate()?;
        self.file.nodes.insert(i, header);
        self.file.tails.insert(i, data);
        Ok(i)
    }

    fn attach(&mut self, owner: Index, i: Index) -> Result<Index> {
        let prev = self.ends.insert(owner, i).unwrap_or(0);
        let slot = if prev == 0 {
            match self.file.nodes.get_mut(&owner) {
                Some(
                    Body { attributes, .. }
                    | Region { attributes, .. }
                    | Shell { attributes, .. }
                    | Face { attributes, .. }
                    | Loop { attributes, .. }
                    | Edge { attributes, .. }
                    | Fin { attributes, .. }
                    | Vertex { attributes, .. }
                    | Point { attributes, .. }
                    | Group { attributes, .. }
                    | Line { attributes, .. }
                    | Circle { attributes, .. }
                    | Ellipse { attributes, .. }
                    | Intersection { attributes, .. }
                    | Trim { attributes, .. }
                    | SurfaceCurve { attributes, .. }
                    | BCurve { attributes, .. }
                    | Plane { attributes, .. }
                    | Cylinder { attributes, .. }
                    | Sphere { attributes, .. }
                    | Cone { attributes, .. }
                    | Torus { attributes, .. }
                    | BSurface { attributes, .. },
                ) => attributes,
                _ => return Err(Error::Unsupported("annotation owner")),
            }
        } else {
            match self.file.nodes.get_mut(&prev) {
                Some(Attribute { next, .. } | Group { next, .. } | Member { next, .. }) => next,
                _ => return Err(Error::InvalidNode(prev, "attachment chain")),
            }
        };
        *slot = i;
        Ok(prev)
    }

    fn write_def(&mut self, def: &AttributeDef) -> Result<Index> {
        let name = self.variable(Name {}, Payload::Text(def.name.clone()))?;
        let fields = if let Some(labels) = &def.field_names {
            let mut links = Vec::new();
            for label in labels {
                let j = if label.bytes().all(|b| matches!(b, 32..=126)) {
                    self.variable(Characters {}, Payload::Text(label.clone()))?
                } else {
                    self.variable(Unicode {}, Payload::Unicode(label.encode_utf16().collect()))?
                };
                links.push(j);
            }
            self.variable(FieldNames {}, Payload::Links(links))?
        } else {
            0
        };
        let kinds = def.fields.iter().map(|k| k.code()).collect();
        self.variable(
            Definition {
                next: 0,
                name,
                fields,
                token: def.type_id as u32,
                actions: def.actions.map(|a| a.code() as u32),
                owners: def
                    .legal_owners
                    .map(|v| if v { Logical::True } else { Logical::False }),
            },
            Payload::Kinds(kinds),
        )
    }

    fn list(&mut self, heads: &[Index]) -> Result<()> {
        let Some(List { length, .. }) = self.file.nodes.get_mut(&2) else {
            return Err(Error::InvalidNode(2, "missing list"));
        };
        *length = heads.len() as u32;
        let mut block = 3;
        let mut chunks = heads.chunks(20).peekable();
        while let Some(chunk) = chunks.next() {
            let mut entries = [0; 20];
            entries[..chunk.len()].copy_from_slice(chunk);
            let next = if chunks.peek().is_some() {
                self.allocate()?
            } else {
                0
            };
            self.file.nodes.insert(
                block,
                PointerBlock {
                    used: chunk.len() as u32,
                    next,
                    entries,
                },
            );
            block = next;
        }
        Ok(())
    }
}

impl Part {
    pub(crate) fn write_annotations(
        &mut self,
        b: &topo::Body,
        map: &HashMap<EntityRef, Index>,
        extra: &[VertexLoopAttribute],
    ) -> Result<()> {
        if extra.is_empty() && b.attributes().next().is_none() && b.groups().next().is_none() {
            return Ok(());
        }
        let last = *self
            .nodes
            .keys()
            .next_back()
            .max(self.arrays.keys().next_back())
            .unwrap();
        let mut w = Writer {
            file: self,
            last,
            ends: HashMap::new(),
        };
        let entity = |e| {
            map.get(&e)
                .copied()
                .ok_or(Error::Unsupported("missing attribute owner"))
        };
        let mut groups = HashMap::new();
        for g in b.groups() {
            let group = b.group(g);
            let index = w.allocate()?;
            groups.insert(g, index);
            let previous = w.attach(1, index)?;
            let mut first = 0;
            let mut tail = 0;
            for &e in &group.members {
                let owner = entity(e)?;
                let member = w.allocate()?;
                let previous = w.attach(owner, member)?;
                if let Some(Member { next_member, .. }) = w.file.nodes.get_mut(&tail) {
                    *next_member = member;
                } else {
                    first = member;
                }
                w.file.nodes.insert(
                    member,
                    Member {
                        label: 0,
                        group: index,
                        owner,
                        previous,
                        next: 0,
                        next_member: 0,
                        previous_member: tail,
                    },
                );
                tail = member;
            }
            w.file.nodes.insert(
                index,
                Group {
                    id: group.node_id.get(),
                    attributes: 0,
                    owner: 1,
                    next: 0,
                    previous,
                    kind: group.kind.code() as u32,
                    first,
                },
            );
        }
        let mut types = HashMap::new();
        let mut heads = vec![];
        let ordinary = b.attributes().map(|id| {
            let a = b.attribute(id);
            let owner = match a.owner {
                Owner::Body => 1,
                Owner::Group(g) => *groups.get(&g).ok_or(Error::Unsupported("missing group"))?,
                Owner::Entity(e) => entity(e)?,
            };
            Ok((owner, a.node_id, a.def, &a.fields))
        });
        let mut loops = HashMap::new();
        if !extra.is_empty() {
            for (&i, &node) in w.file.nodes.iter() {
                if let Fin {
                    edge: 0,
                    parent_loop,
                    ..
                } = node
                {
                    if let Loop { id, .. } = w.file.node(parent_loop)? {
                        loops.insert(id, i);
                    }
                }
            }
        }
        let detached = extra.iter().map(|a| {
            let &owner = loops
                .get(&a.loop_id.get())
                .ok_or(Error::Unsupported("missing vertex loop"))?;
            if !b.attribute_defs().any(|d| d == a.def)
                || !b
                    .attribute_def(a.def)
                    .fields
                    .iter()
                    .copied()
                    .eq(a.fields.iter().map(FieldValue::kind))
            {
                return Err(Error::Unsupported("vertex loop attribute definition"));
            }
            Ok((owner, a.node_id, a.def, &a.fields))
        });
        for item in ordinary.chain(detached) {
            let (owner, node_id, def_id, values) = item?;
            let i = w.allocate()?;
            let previous = w.attach(owner, i)?;
            let (definition, previous_type) = if let Some(&(def, tail)) = types.get(&def_id) {
                if let Some(Attribute { next_type, .. }) = w.file.nodes.get_mut(&tail) {
                    *next_type = i;
                }
                (def, tail)
            } else {
                heads.push(i);
                (w.write_def(b.attribute_def(def_id))?, 0)
            };
            types.insert(def_id, (definition, i));
            let mut fields = vec![];
            for field in values {
                let link = match field_record(field) {
                    Some((node, data)) if data.len() != 0 => w.variable(node, data)?,
                    _ => 0,
                };
                fields.push(link);
            }
            w.file.nodes.insert(
                i,
                Attribute {
                    id: node_id.get(),
                    definition,
                    owner,
                    next: 0,
                    previous,
                    previous_type,
                    next_type: 0,
                },
            );
            w.file.tails.insert(i, Payload::Links(fields));
        }
        w.list(&heads)
    }
}
