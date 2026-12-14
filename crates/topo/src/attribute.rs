//! Attributes and groups: data that applications hang on a body.
//!
//! The model follows the public XT format reference (attribute definitions,
//! attributes, groups and members of groups). An [`AttributeDef`] names a
//! kind of attribute, lists the types of its fields, says which entity
//! classes may own it and says what happens to it when its owner is moved,
//! split, merged, transferred or changed. An [`Attribute`] is one instance
//! with field values, owned by the body, by one entity or by a group. A
//! [`Group`] is a set of entities of one class, or of mixed classes.
//!
//! A file stores all of this as chains of nodes. Here the body keeps tables,
//! with an index from each owner to its attributes and from each entity to
//! the groups it is in, so both directions are cheap to look up.

use crate::body::Body;
use crate::entity::EntityRef;
use crate::id::{Arena, Id, NodeId};
use openkernel_math::{Point3, Transform, Vec3};
use std::collections::BTreeMap;
use std::fmt;

pub type AttributeDefId = Id<AttributeDef>;
pub type AttributeId = Id<Attribute>;
pub type GroupId = Id<Group>;

/// The type of one field of an attribute. Each field holds any number of
/// values of its type. The discriminants are the XT field type codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldKind {
    Int = 1,
    Real = 2,
    /// Single-byte characters.
    Text = 3,
    Point = 4,
    Vector = 5,
    Direction = 6,
    /// A point and a direction.
    Axis = 7,
    /// Entity tags. These occur only in certain system attributes.
    Tag = 8,
    /// A pointer, which is always transmitted empty.
    Pointer = 9,
    /// Sixteen-bit characters.
    Unicode = 10,
}

impl FieldKind {
    /// The field type with this XT code.
    pub fn from_code(code: u8) -> Option<FieldKind> {
        use FieldKind::*;
        [
            Int, Real, Text, Point, Vector, Direction, Axis, Tag, Pointer, Unicode,
        ]
        .into_iter()
        .find(|kind| *kind as u8 == code)
    }

    /// The XT code of this field type.
    pub fn code(self) -> u8 {
        self as u8
    }
}

/// The values of one field of an attribute.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    Ints(Vec<i32>),
    Reals(Vec<f64>),
    Text(String),
    Points(Vec<Point3>),
    Vectors(Vec<Vec3>),
    Directions(Vec<Vec3>),
    /// Each axis is a point and a direction.
    Axes(Vec<(Point3, Vec3)>),
    Tags(Vec<i32>),
    /// A pointer field, which carries nothing.
    Pointer,
    /// UTF-16 code units, kept as they are so that nothing is lost.
    Unicode(Vec<u16>),
}

impl FieldValue {
    /// A unicode field holding `text`.
    pub fn unicode(text: &str) -> FieldValue {
        FieldValue::Unicode(text.encode_utf16().collect())
    }

    pub fn kind(&self) -> FieldKind {
        match self {
            FieldValue::Ints(_) => FieldKind::Int,
            FieldValue::Reals(_) => FieldKind::Real,
            FieldValue::Text(_) => FieldKind::Text,
            FieldValue::Points(_) => FieldKind::Point,
            FieldValue::Vectors(_) => FieldKind::Vector,
            FieldValue::Directions(_) => FieldKind::Direction,
            FieldValue::Axes(_) => FieldKind::Axis,
            FieldValue::Tags(_) => FieldKind::Tag,
            FieldValue::Pointer => FieldKind::Pointer,
            FieldValue::Unicode(_) => FieldKind::Unicode,
        }
    }

    /// The image of the field under a transformation. Only points, vectors,
    /// directions and axes move.
    fn transformed(&self, t: &Transform) -> FieldValue {
        match self {
            FieldValue::Points(v) => FieldValue::Points(v.iter().map(|&p| t.point(p)).collect()),
            FieldValue::Vectors(v) => FieldValue::Vectors(v.iter().map(|&d| t.vector(d)).collect()),
            FieldValue::Directions(v) => {
                FieldValue::Directions(v.iter().map(|&d| t.direction(d)).collect())
            }
            FieldValue::Axes(v) => FieldValue::Axes(
                v.iter()
                    .map(|&(p, d)| (t.point(p), t.direction(d)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// Whether two fields hold the same values, reals to within `tolerance`.
    pub fn near(&self, other: &FieldValue, tolerance: f64) -> bool {
        let close = |a: f64, b: f64| (a - b).abs() <= tolerance;
        let close3 = |a: Vec3, b: Vec3| close(a.x, b.x) && close(a.y, b.y) && close(a.z, b.z);
        fn all<T>(a: &[T], b: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y))
        }
        match (self, other) {
            (FieldValue::Reals(a), FieldValue::Reals(b)) => all(a, b, |&x, &y| close(x, y)),
            (FieldValue::Points(a), FieldValue::Points(b)) => all(a, b, |&x, &y| close3(x, y)),
            (FieldValue::Vectors(a), FieldValue::Vectors(b))
            | (FieldValue::Directions(a), FieldValue::Directions(b)) => {
                all(a, b, |&x, &y| close3(x, y))
            }
            (FieldValue::Axes(a), FieldValue::Axes(b)) => {
                all(a, b, |x, y| close3(x.0, y.0) && close3(x.1, y.1))
            }
            _ => self == other,
        }
    }
}

/// Something that can happen to the owner of an attribute. The discriminants
/// are positions in [`AttributeDef::actions`], in the XT order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Event {
    Rotate = 0,
    Scale = 1,
    Translate = 2,
    Reflect = 3,
    /// The owner is split in two.
    Split = 4,
    /// The owner is merged with another entity of its class.
    Merge = 5,
    /// The owner moves to another body.
    Transfer = 6,
    /// The owner is changed in some other way.
    Change = 7,
}

/// What happens to an attribute at an [`Event`]. The discriminants are the
/// XT action codes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// The attribute stays as it is.
    #[default]
    DoNothing = 0,
    /// The attribute is deleted.
    Delete = 1,
    /// Point, vector, direction and axis fields are moved by the matching
    /// part of the transformation.
    Transform = 2,
    /// At a split, the attribute is copied onto the new entity.
    Propagate = 3,
    /// At a merge, the attributes of the entity that goes replace those of
    /// the same definition on the entity that stays.
    KeepSubDominant = 4,
    /// At a merge, the attribute stays only if both entities had it with
    /// the same field values.
    KeepIfEqual = 5,
    /// At a merge, the attributes of the entity that goes move onto the
    /// entity that stays, beside its own.
    Combine = 6,
}

impl Action {
    /// The action with this XT code.
    pub fn from_code(code: u8) -> Option<Action> {
        use Action::*;
        [
            DoNothing,
            Delete,
            Transform,
            Propagate,
            KeepSubDominant,
            KeepIfEqual,
            Combine,
        ]
        .into_iter()
        .find(|action| *action as u8 == code)
    }

    /// The XT code of this action.
    pub fn code(self) -> u8 {
        self as u8
    }

    /// The actions of one of the seven standard attribute classes the XT
    /// reference tabulates, or `None` for a class outside 1 to 7.
    ///
    /// | class | split, merge | transfer, change | rotate, scale, translate, reflect |
    /// |---|---|---|---|
    /// | 1 | propagate, keep if equal | nothing | nothing |
    /// | 2 | delete | delete | scale deletes, the others do nothing |
    /// | 3 | delete | delete | delete |
    /// | 4 | propagate, keep if equal | nothing | transform |
    /// | 5 | delete | delete | transform |
    /// | 6 | propagate, combine | nothing | nothing |
    /// | 7 | propagate, combine | nothing | transform |
    pub fn for_class(class: u8) -> Option<[Action; 8]> {
        use Action::*;
        let moves = |action: Action| [action; 4];
        // Events are indexed rotate, scale, translate, reflect, split,
        // merge, transfer, change.
        let (motion, rest) = match class {
            1 => (
                moves(DoNothing),
                [Propagate, KeepIfEqual, DoNothing, DoNothing],
            ),
            2 => ([DoNothing, Delete, DoNothing, DoNothing], [Delete; 4]),
            3 => (moves(Delete), [Delete; 4]),
            4 => (
                moves(Transform),
                [Propagate, KeepIfEqual, DoNothing, DoNothing],
            ),
            5 => (moves(Transform), [Delete; 4]),
            6 => (moves(DoNothing), [Propagate, Combine, DoNothing, DoNothing]),
            7 => (moves(Transform), [Propagate, Combine, DoNothing, DoNothing]),
            _ => return None,
        };
        let mut actions = [DoNothing; 8];
        actions[..4].copy_from_slice(&motion);
        actions[4..].copy_from_slice(&rest);
        Some(actions)
    }
}

/// A class of thing that can own an attribute. The discriminants are
/// positions in [`AttributeDef::legal_owners`], in the XT order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OwnerKind {
    Assembly = 0,
    Instance = 1,
    Body = 2,
    Shell = 3,
    Face = 4,
    Loop = 5,
    Edge = 6,
    Vertex = 7,
    Group = 8,
    Surface = 9,
    Curve = 10,
    Point = 11,
    Region = 12,
    Fin = 13,
}

impl OwnerKind {
    /// Every owner class, in the XT order.
    pub const ALL: [OwnerKind; 14] = [
        OwnerKind::Assembly,
        OwnerKind::Instance,
        OwnerKind::Body,
        OwnerKind::Shell,
        OwnerKind::Face,
        OwnerKind::Loop,
        OwnerKind::Edge,
        OwnerKind::Vertex,
        OwnerKind::Group,
        OwnerKind::Surface,
        OwnerKind::Curve,
        OwnerKind::Point,
        OwnerKind::Region,
        OwnerKind::Fin,
    ];
}

/// The owner of an attribute: the body itself, one of its entities or one
/// of its groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    Body,
    Entity(EntityRef),
    Group(GroupId),
}

impl Owner {
    pub fn kind(self) -> OwnerKind {
        match self {
            Owner::Body => OwnerKind::Body,
            Owner::Group(_) => OwnerKind::Group,
            Owner::Entity(entity) => match entity {
                EntityRef::Region(_) => OwnerKind::Region,
                EntityRef::Shell(_) => OwnerKind::Shell,
                EntityRef::Face(_) => OwnerKind::Face,
                EntityRef::Loop(_) => OwnerKind::Loop,
                EntityRef::Fin(_) => OwnerKind::Fin,
                EntityRef::Edge(_) => OwnerKind::Edge,
                EntityRef::Vertex(_) => OwnerKind::Vertex,
                EntityRef::Point(_) => OwnerKind::Point,
                EntityRef::Curve(_) => OwnerKind::Curve,
                EntityRef::Surface(_) => OwnerKind::Surface,
            },
        }
    }
}

impl<T: Into<EntityRef>> From<T> for Owner {
    fn from(entity: T) -> Owner {
        Owner::Entity(entity.into())
    }
}

impl From<GroupId> for Owner {
    fn from(group: GroupId) -> Owner {
        Owner::Group(group)
    }
}

/// The definition of a kind of attribute.
#[derive(Clone, Debug, PartialEq)]
pub struct AttributeDef {
    /// The identifier, for example `"SDL/TYSA_COLOUR"`. Unique in a body.
    pub name: String,
    /// The numeric id: 9000 for user definitions, other values for the
    /// system definitions the XT reference lists.
    pub type_id: i32,
    /// The action at each [`Event`], indexed by the event.
    pub actions: [Action; 8],
    /// Whether each [`OwnerKind`] may own the attribute, indexed by the kind.
    pub legal_owners: [bool; 14],
    /// The type of each field.
    pub fields: Vec<FieldKind>,
    /// The name of each field, when the fields are named.
    pub field_names: Option<Vec<String>>,
}

impl AttributeDef {
    /// The type id of a user definition.
    pub const USER_TYPE_ID: i32 = 9000;

    /// A user definition with the actions of a standard class.
    ///
    /// # Panics
    ///
    /// Panics for a class outside 1 to 7.
    pub fn new(
        name: impl Into<String>,
        class: u8,
        owners: &[OwnerKind],
        fields: Vec<FieldKind>,
    ) -> AttributeDef {
        let mut legal_owners = [false; 14];
        for &owner in owners {
            legal_owners[owner as usize] = true;
        }
        AttributeDef {
            name: name.into(),
            type_id: AttributeDef::USER_TYPE_ID,
            actions: Action::for_class(class).expect("attribute classes run from 1 to 7"),
            legal_owners,
            fields,
            field_names: None,
        }
    }

    /// The action at an event.
    pub fn action(&self, event: Event) -> Action {
        self.actions[event as usize]
    }

    /// Whether an owner of this kind may have the attribute.
    pub fn allows(&self, owner: OwnerKind) -> bool {
        self.legal_owners[owner as usize]
    }
}

/// One attribute.
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    pub node_id: NodeId,
    pub def: AttributeDefId,
    pub owner: Owner,
    /// One value per field of the definition, of the field's type.
    pub fields: Vec<FieldValue>,
}

/// The class of entity a group may hold. The discriminants are the XT group
/// type codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GroupKind {
    /// Instances of an assembly. A body has none, so in a body such a group
    /// stays empty.
    Instance = 1,
    Face = 2,
    Loop = 3,
    Edge = 4,
    Vertex = 5,
    Surface = 6,
    Curve = 7,
    Point = 8,
    /// Any of the other classes, mixed.
    Mixed = 9,
    Region = 10,
}

impl GroupKind {
    /// The group type with this XT code.
    pub fn from_code(code: u8) -> Option<GroupKind> {
        use GroupKind::*;
        [
            Instance, Face, Loop, Edge, Vertex, Surface, Curve, Point, Mixed, Region,
        ]
        .into_iter()
        .find(|kind| *kind as u8 == code)
    }

    /// The XT code of this group type.
    pub fn code(self) -> u8 {
        self as u8
    }

    /// Whether a group of this type may hold the entity.
    pub fn allows(self, entity: EntityRef) -> bool {
        match (self, entity) {
            (_, EntityRef::Shell(_) | EntityRef::Fin(_)) | (GroupKind::Instance, _) => false,
            (GroupKind::Mixed, _) => true,
            (GroupKind::Face, EntityRef::Face(_))
            | (GroupKind::Loop, EntityRef::Loop(_))
            | (GroupKind::Edge, EntityRef::Edge(_))
            | (GroupKind::Vertex, EntityRef::Vertex(_))
            | (GroupKind::Surface, EntityRef::Surface(_))
            | (GroupKind::Curve, EntityRef::Curve(_))
            | (GroupKind::Point, EntityRef::Point(_))
            | (GroupKind::Region, EntityRef::Region(_)) => true,
            _ => false,
        }
    }
}

/// A group: a set of entities of a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub node_id: NodeId,
    pub kind: GroupKind,
    /// The members, in the order they were added.
    pub members: Vec<EntityRef>,
}

/// Why an attribute, definition or group member was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttributeError {
    /// The body already has a different definition with this name.
    NameTaken(String),
    /// The definition names its fields but not one name per field.
    FieldNames,
    /// The definition does not allow this kind of owner.
    IllegalOwner(OwnerKind),
    /// The owner or member is not live in the body.
    NotInBody,
    /// The field values do not match the definition: the count, or the type
    /// of the field at this position.
    FieldMismatch(usize),
    /// The group's type does not allow this entity.
    IllegalMember,
}

impl fmt::Display for AttributeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttributeError::NameTaken(name) => {
                write!(
                    f,
                    "a different attribute definition is already called {name}"
                )
            }
            AttributeError::FieldNames => f.write_str("field names do not match the fields"),
            AttributeError::IllegalOwner(kind) => {
                write!(f, "the definition does not allow an owner of kind {kind:?}")
            }
            AttributeError::NotInBody => f.write_str("the owner or member is not in this body"),
            AttributeError::FieldMismatch(at) => {
                write!(f, "field values do not match the definition at field {at}")
            }
            AttributeError::IllegalMember => {
                f.write_str("the group's type does not allow this entity")
            }
        }
    }
}

impl std::error::Error for AttributeError {}

/// The attribute and group tables of a body.
#[derive(Clone, Debug, Default)]
pub(crate) struct Annotations {
    defs: Arena<AttributeDef>,
    attributes: Arena<Attribute>,
    groups: Arena<Group>,
    /// The attributes of each owner that has any, in the order attached.
    by_owner: BTreeMap<Owner, Vec<AttributeId>>,
    /// The groups each entity is in, for entities in any.
    by_member: BTreeMap<EntityRef, Vec<GroupId>>,
}

impl Annotations {
    pub(crate) fn is_empty(&self) -> bool {
        self.attributes.len() == 0 && self.groups.len() == 0
    }

    pub(crate) fn node_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        (self.attributes.iter().map(|(_, a)| a.node_id))
            .chain(self.groups.iter().map(|(_, g)| g.node_id))
    }

    fn detach(&mut self, id: AttributeId) -> Option<Attribute> {
        let attribute = self.attributes.remove(id)?;
        if let Some(list) = self.by_owner.get_mut(&attribute.owner) {
            list.retain(|&a| a != id);
            if list.is_empty() {
                self.by_owner.remove(&attribute.owner);
            }
        }
        Some(attribute)
    }

    fn rehome(&mut self, id: AttributeId, to: Owner) {
        let Some(attribute) = self.attributes.get_mut(id) else {
            return;
        };
        let from = std::mem::replace(&mut attribute.owner, to);
        if let Some(list) = self.by_owner.get_mut(&from) {
            list.retain(|&a| a != id);
            if list.is_empty() {
                self.by_owner.remove(&from);
            }
        }
        self.by_owner.entry(to).or_default().push(id);
    }

    fn owned(&self, owner: Owner) -> Vec<AttributeId> {
        self.by_owner.get(&owner).cloned().unwrap_or_default()
    }

    fn leave(&mut self, group: GroupId, entity: EntityRef) -> bool {
        let Some(g) = self.groups.get_mut(group) else {
            return false;
        };
        let before = g.members.len();
        g.members.retain(|&m| m != entity);
        if let Some(list) = self.by_member.get_mut(&entity) {
            list.retain(|&x| x != group);
            if list.is_empty() {
                self.by_member.remove(&entity);
            }
        }
        g.members.len() != before
    }

    fn join(&mut self, group: GroupId, entity: EntityRef) {
        let list = self.by_member.entry(entity).or_default();
        if !list.contains(&group) {
            list.push(group);
            if let Some(g) = self.groups.get_mut(group) {
                g.members.push(entity);
            }
        }
    }
}

impl Body {
    // ---- Attribute definitions ----------------------------------------

    /// Adds an attribute definition, or finds the identical one the body
    /// already has.
    pub fn add_attribute_def(
        &mut self,
        def: AttributeDef,
    ) -> Result<AttributeDefId, AttributeError> {
        if let Some(names) = &def.field_names {
            if names.len() != def.fields.len() {
                return Err(AttributeError::FieldNames);
            }
        }
        if let Some(id) = self.find_attribute_def(&def.name) {
            return if *self.attribute_def(id) == def {
                Ok(id)
            } else {
                Err(AttributeError::NameTaken(def.name))
            };
        }
        Ok(self.notes.defs.insert(def))
    }

    /// The attribute definition with this id.
    pub fn attribute_def(&self, id: AttributeDefId) -> &AttributeDef {
        self.notes
            .defs
            .get(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    /// The attribute definitions, in the order they were added.
    pub fn attribute_defs(&self) -> impl Iterator<Item = AttributeDefId> + '_ {
        self.notes.defs.ids()
    }

    /// The definition with this name.
    pub fn find_attribute_def(&self, name: &str) -> Option<AttributeDefId> {
        (self.notes.defs.iter()).find_map(|(id, def)| (def.name == name).then_some(id))
    }

    // ---- Attributes ---------------------------------------------------

    /// Attaches a new attribute to the body, an entity or a group.
    ///
    /// The definition must allow the kind of owner, and `fields` must hold
    /// one value per field of the definition, each of the field's type. An
    /// owner may have several attributes of one definition.
    pub fn add_attribute(
        &mut self,
        def: AttributeDefId,
        owner: impl Into<Owner>,
        fields: Vec<FieldValue>,
    ) -> Result<AttributeId, AttributeError> {
        let owner = owner.into();
        let definition = self.attribute_def(def);
        if !definition.allows(owner.kind()) {
            return Err(AttributeError::IllegalOwner(owner.kind()));
        }
        check_fields(definition, &fields)?;
        let live = match owner {
            Owner::Body => true,
            Owner::Entity(entity) => self.contains(entity),
            Owner::Group(group) => self.notes.groups.get(group).is_some(),
        };
        if !live {
            return Err(AttributeError::NotInBody);
        }
        let node_id = self.fresh_node_id();
        Ok(self.insert_attribute(Attribute {
            node_id,
            def,
            owner,
            fields,
        }))
    }

    fn insert_attribute(&mut self, attribute: Attribute) -> AttributeId {
        let owner = attribute.owner;
        let id = self.notes.attributes.insert(attribute);
        self.notes.by_owner.entry(owner).or_default().push(id);
        id
    }

    /// The attribute with this id.
    pub fn attribute(&self, id: AttributeId) -> &Attribute {
        self.notes
            .attributes
            .get(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    /// Every attribute in the body, in the order created.
    pub fn attributes(&self) -> impl Iterator<Item = AttributeId> + '_ {
        self.notes.attributes.ids()
    }

    /// The attributes of one owner, in the order attached.
    pub fn attributes_of(&self, owner: impl Into<Owner>) -> &[AttributeId] {
        (self.notes.by_owner.get(&owner.into())).map_or(&[], Vec::as_slice)
    }

    /// The attributes with one definition, in the order created.
    pub fn attributes_with(&self, def: AttributeDefId) -> Vec<AttributeId> {
        (self.notes.attributes.iter())
            .filter_map(|(id, a)| (a.def == def).then_some(id))
            .collect()
    }

    /// The first attribute of an owner with the given definition.
    pub fn find_attribute(
        &self,
        owner: impl Into<Owner>,
        def: AttributeDefId,
    ) -> Option<AttributeId> {
        (self.attributes_of(owner).iter().copied()).find(|&a| self.attribute(a).def == def)
    }

    /// Replaces the field values of an attribute.
    pub fn set_attribute_fields(
        &mut self,
        id: AttributeId,
        fields: Vec<FieldValue>,
    ) -> Result<(), AttributeError> {
        check_fields(self.attribute_def(self.attribute(id).def), &fields)?;
        self.notes
            .attributes
            .get_mut(id)
            .expect("checked above")
            .fields = fields;
        Ok(())
    }

    /// Sets the node-id of an attribute, for a reader that restores a body.
    pub fn set_attribute_node_id(&mut self, id: AttributeId, node_id: NodeId) {
        self.attribute(id);
        self.notes
            .attributes
            .get_mut(id)
            .expect("checked above")
            .node_id = node_id;
        self.note_node_id(node_id);
    }

    /// Deletes an attribute. Deleting one that has already gone does nothing.
    pub fn remove_attribute(&mut self, id: AttributeId) {
        self.notes.detach(id);
    }

    // ---- Groups -------------------------------------------------------

    /// Adds an empty group.
    pub fn add_group(&mut self, kind: GroupKind) -> GroupId {
        let node_id = self.fresh_node_id();
        self.notes.groups.insert(Group {
            node_id,
            kind,
            members: Vec::new(),
        })
    }

    /// The group with this id.
    pub fn group(&self, id: GroupId) -> &Group {
        self.notes
            .groups
            .get(id)
            .unwrap_or_else(|| panic!("{id:?} is not in this body"))
    }

    /// The groups, in the order they were added.
    pub fn groups(&self) -> impl Iterator<Item = GroupId> + '_ {
        self.notes.groups.ids()
    }

    /// The groups an entity is in, in the order it joined them.
    pub fn groups_of(&self, entity: impl Into<EntityRef>) -> &[GroupId] {
        (self.notes.by_member.get(&entity.into())).map_or(&[], Vec::as_slice)
    }

    /// Adds an entity to a group. Adding a member again does nothing.
    pub fn add_to_group(
        &mut self,
        group: GroupId,
        entity: impl Into<EntityRef>,
    ) -> Result<(), AttributeError> {
        let entity = entity.into();
        if !self.group(group).kind.allows(entity) {
            return Err(AttributeError::IllegalMember);
        }
        if !self.contains(entity) {
            return Err(AttributeError::NotInBody);
        }
        self.notes.join(group, entity);
        Ok(())
    }

    /// Takes an entity out of a group. Returns whether it was a member.
    pub fn remove_from_group(&mut self, group: GroupId, entity: impl Into<EntityRef>) -> bool {
        self.notes.leave(group, entity.into())
    }

    /// Sets the node-id of a group, for a reader that restores a body.
    pub fn set_group_node_id(&mut self, id: GroupId, node_id: NodeId) {
        self.group(id);
        self.notes
            .groups
            .get_mut(id)
            .expect("checked above")
            .node_id = node_id;
        self.note_node_id(node_id);
    }

    /// Deletes a group and the attributes it owns. Its members stay.
    pub fn remove_group(&mut self, id: GroupId) {
        let Some(group) = self.notes.groups.remove(id) else {
            return;
        };
        for member in group.members {
            if let Some(list) = self.notes.by_member.get_mut(&member) {
                list.retain(|&g| g != id);
                if list.is_empty() {
                    self.notes.by_member.remove(&member);
                }
            }
        }
        for attribute in self.notes.owned(Owner::Group(id)) {
            self.notes.detach(attribute);
        }
    }

    // ---- Events -------------------------------------------------------

    /// Tells the attributes of an entity that it has been changed in a way
    /// no other event covers: those whose definition deletes on change go.
    pub fn notify_changed(&mut self, owner: impl Into<Owner>) {
        let owner = owner.into();
        for id in self.notes.owned(owner) {
            if self.action_of(id, Event::Change) == Action::Delete {
                self.notes.detach(id);
            }
        }
    }

    fn action_of(&self, id: AttributeId, event: Event) -> Action {
        self.attribute_def(self.attribute(id).def).action(event)
    }

    /// Applies a transformation of the whole body to its attributes.
    ///
    /// The transformation counts as a reflection if it reverses handedness
    /// and otherwise as a rotation if it turns anything, as a scale if its
    /// factor is not one and as a translation if its offset is not zero. An
    /// attribute is deleted if its definition deletes at any of the events
    /// that occur. Otherwise its geometric fields are moved by the parts of
    /// the transformation whose events its definition transforms at.
    pub(crate) fn transform_attributes(&mut self, t: &Transform) {
        if self.notes.attributes.len() == 0 {
            return;
        }
        let identity = Transform::IDENTITY;
        let turns = t.rotation_rows() != identity.rotation_rows();
        let turn = match (t.is_reflection(), turns) {
            (true, _) => Some(Event::Reflect),
            (false, true) => Some(Event::Rotate),
            (false, false) => None,
        };
        let scale = (t.scale() != 1.0).then_some(Event::Scale);
        let shift = (t.offset() != Vec3::ZERO).then_some(Event::Translate);
        let ids: Vec<AttributeId> = self.notes.attributes.ids().collect();
        for id in ids {
            let def = self.attribute_def(self.attribute(id).def);
            let at = |event: Option<Event>| event.map(|e| def.action(e));
            let actions = [at(turn), at(scale), at(shift)];
            if actions.contains(&Some(Action::Delete)) {
                self.notes.detach(id);
                continue;
            }
            let moved = |action: Option<Action>| action == Some(Action::Transform);
            if !actions.iter().any(|&a| moved(a)) {
                continue;
            }
            let part = Transform::from_parts(
                if moved(actions[0]) {
                    t.rotation_rows()
                } else {
                    identity.rotation_rows()
                },
                if moved(actions[1]) { t.scale() } else { 1.0 },
                if moved(actions[2]) {
                    t.offset()
                } else {
                    Vec3::ZERO
                },
            )
            .unwrap_or(*t);
            let attribute = self.notes.attributes.get_mut(id).expect("listed above");
            for field in &mut attribute.fields {
                *field = field.transformed(&part);
            }
        }
    }

    /// Applies a split to attributes and groups: `piece` has just been split
    /// off `original`.
    ///
    /// Attributes that propagate are copied onto the piece, those that
    /// delete are removed from the original and the rest stay where they
    /// are. The piece joins every group the original is in.
    pub(crate) fn split_notes(&mut self, original: EntityRef, piece: EntityRef) {
        if self.notes.is_empty() {
            return;
        }
        for id in self.notes.owned(Owner::Entity(original)) {
            match self.action_of(id, Event::Split) {
                Action::Propagate => {
                    let mut copy = self.attribute(id).clone();
                    copy.node_id = self.fresh_node_id();
                    copy.owner = Owner::Entity(piece);
                    self.insert_attribute(copy);
                }
                Action::Delete => {
                    self.notes.detach(id);
                }
                _ => {}
            }
        }
        for group in self.groups_of(original).to_vec() {
            self.notes.join(group, piece);
        }
    }

    /// Applies a merge to attributes and groups: `dying` is about to be
    /// merged into `survivor` and deleted.
    ///
    /// Each definition's merge action decides what the survivor ends with,
    /// as [`Action`] describes. The survivor joins every group the dying
    /// entity is in.
    pub(crate) fn merge_notes(&mut self, survivor: EntityRef, dying: EntityRef) {
        if self.notes.is_empty() {
            return;
        }
        let (keep, lose) = (Owner::Entity(survivor), Owner::Entity(dying));
        let kept = self.notes.owned(keep);
        let lost = self.notes.owned(lose);
        let resolution = self.res_linear();
        for &id in &kept {
            let def = self.attribute(id).def;
            let rivals = || {
                lost.iter()
                    .filter(|&&other| self.attribute(other).def == def)
            };
            let stays = match self.action_of(id, Event::Merge) {
                Action::Delete => false,
                Action::KeepSubDominant => rivals().next().is_none(),
                Action::KeepIfEqual => {
                    let mine = &self.attribute(id).fields;
                    rivals().any(|&other| {
                        let theirs = &self.attribute(other).fields;
                        mine.len() == theirs.len()
                            && mine.iter().zip(theirs).all(|(a, b)| a.near(b, resolution))
                    })
                }
                _ => true,
            };
            if !stays {
                self.notes.detach(id);
            }
        }
        for &id in &lost {
            match self.action_of(id, Event::Merge) {
                Action::KeepSubDominant | Action::Combine => self.notes.rehome(id, keep),
                _ => {
                    self.notes.detach(id);
                }
            }
        }
        for group in self.groups_of(dying).to_vec() {
            self.notes.join(group, survivor);
        }
    }

    /// Removes the attributes of an entity that is being deleted and takes
    /// it out of its groups.
    pub(crate) fn forget(&mut self, entity: EntityRef) {
        if self.notes.is_empty() {
            return;
        }
        for id in self.notes.owned(Owner::Entity(entity)) {
            self.notes.detach(id);
        }
        for group in self.groups_of(entity).to_vec() {
            self.notes.leave(group, entity);
        }
    }

    pub(crate) fn notes(&self) -> &Annotations {
        &self.notes
    }
}

fn check_fields(def: &AttributeDef, fields: &[FieldValue]) -> Result<(), AttributeError> {
    if fields.len() != def.fields.len() {
        return Err(AttributeError::FieldMismatch(
            fields.len().min(def.fields.len()),
        ));
    }
    match (fields.iter().zip(&def.fields)).position(|(value, &kind)| value.kind() != kind) {
        Some(at) => Err(AttributeError::FieldMismatch(at)),
        None => Ok(()),
    }
}
