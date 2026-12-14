//! One real-valued RGB attribute per face or edge. Public XT reference
//! pp. 100–108, 126. The attribute and its owner have independent node IDs.
use crate::attribute::Payload;
use crate::{records::*, Error, Part, Result, WriteOptions};
use openkernel_topo::Body;
use Logical::{False as F, True as T};
use Node::*;

pub(crate) const LEGAL: [Logical; 14] = [F, F, F, F, T, F, T, F, F, F, F, F, F, F];
pub(crate) const ACTIONS: [u32; 8] = [0, 0, 0, 0, 3, 5, 0, 0];

/// Body-local node IDs, not file indices. Components range from zero to one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    pub id: u32,
    pub owner: u32,
    pub rgb: [f64; 3],
}

/// Import bodies with their colour tables, in file root order.
pub fn read_coloured(input: &str) -> Result<Vec<(Body, Vec<Colour>)>> {
    Part::read_all(input)?
        .iter()
        .map(|part| {
            let body = crate::import::decode(part, false)?;
            let mut colours = Vec::new();
            for (&index, &node) in &part.nodes {
                if let Attribute {
                    id,
                    owner,
                    definition,
                    ..
                } = node
                {
                    if !matches!(part.node(definition)?, Definition { token: 8001, .. }) {
                        return Err(Error::Unsupported("non-colour attribute"));
                    }
                    let (Face { id: owner, .. } | Edge { id: owner, .. }) = part.node(owner)?
                    else {
                        return Err(Error::InvalidNode(index, "colour owner"));
                    };
                    colours.push(Colour {
                        id,
                        owner,
                        rgb: part.rgb(index)?,
                    });
                }
            }
            Ok((body, colours))
        })
        .collect()
}

/// Export colours without modifying core entities. Duplicate IDs or owners
/// and stale references to deleted faces or edges are rejected.
pub fn write_coloured(bodies: &[(&Body, &[Colour])], _options: &WriteOptions) -> Result<String> {
    let mut parts = bodies.iter().map(|(body, colours)| {
        if body.attributes().next().is_some() || body.groups().next().is_some() {
            return Err(Error::Unsupported("use write_text for annotated bodies"));
        }
        let reserved = colours.iter().map(|c| c.id).max().unwrap_or(0);
        let mut part = crate::export::with_reserved_ids(body, reserved)?;
        if !colours.is_empty() {
            part.add_colours(colours)?;
        }
        Ok(part)
    });
    match bodies.len() {
        0 => Err(Error::Unsupported("empty part array")),
        1 => parts.next().unwrap()?.write(),
        _ => crate::multipart::write(parts),
    }
}

impl Part {
    fn add_colours(&mut self, colours: &[Colour]) -> Result<()> {
        let mut last = *self.nodes.keys().chain(self.arrays.keys()).max().unwrap();
        let mut allocate = || {
            last = last
                .checked_add(1)
                .ok_or(Error::Unsupported("too many colour records"))?;
            Ok(last)
        };
        let name = allocate()?;
        self.nodes.insert(name, Name {});
        self.tails
            .insert(name, Payload::Text("SDL/TYSA_COLOUR".into()));
        let definition = allocate()?;
        self.nodes.insert(
            definition,
            Definition {
                next: 0,
                name,
                token: 8001,
                actions: ACTIONS,
                fields: 0,
                owners: LEGAL,
            },
        );
        self.tails.insert(definition, Payload::Kinds(vec![2]));
        let mut owners: std::collections::HashMap<_, _> = self
            .nodes
            .iter()
            .filter_map(|(&k, n)| match n {
                Face { id, .. } | Edge { id, .. } => Some((*id, k)),
                _ => None,
            })
            .collect();
        let mut previous = 0;
        for &Colour { id, owner, rgb } in colours {
            let owner = owners
                .remove(&owner)
                .ok_or(Error::Unsupported("unknown or repeated colour owner"))?;
            let attribute = allocate()?;
            let value = allocate()?;
            self.nodes.insert(value, Reals {});
            self.tails.insert(value, Payload::Reals(rgb.to_vec()));
            self.tails.insert(attribute, Payload::Links(vec![value]));
            self.nodes.insert(
                attribute,
                Attribute {
                    id,
                    definition,
                    owner,
                    next: 0,
                    previous: 0,
                    previous_type: previous,
                    next_type: 0,
                },
            );
            if let Some(Face { attributes, .. } | Edge { attributes, .. }) =
                self.nodes.get_mut(&owner)
            {
                *attributes = attribute;
            }
            if previous == 0 {
                // The encoder reserves indices 2 and 3 for the list and first block.
                if let Some(List { length, .. }) = self.nodes.get_mut(&2) {
                    *length = 1;
                }
                if let Some(PointerBlock { used, entries, .. }) = self.nodes.get_mut(&3) {
                    *used = 1;
                    entries[0] = attribute;
                }
            } else if let Some(Attribute { next_type, .. }) = self.nodes.get_mut(&previous) {
                *next_type = attribute;
            }
            if let Some(Node::Body { highest_id, .. }) = self.nodes.get_mut(&1) {
                *highest_id = (*highest_id).max(id);
            }
            previous = attribute;
        }
        Ok(())
    }
}
