//! One real-valued RGB attribute per face or edge. Public XT reference
//! pp. 100–108, 126. The attribute and its owner have independent node IDs.
use crate::{records::*, Error, Part, Result, Seen, WriteOptions};
use openkernel_topo::Body;
use Logical::{False as F, True as T};
use Node::*;

const LEGAL: [Logical; 14] = [F, F, F, F, T, F, T, F, F, F, F, F, F, F];
const ACTIONS: [u32; 8] = [0, 0, 0, 0, 3, 5, 0, 0];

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
            let body = crate::import::decode(part)?;
            let mut colours = Vec::new();
            for node in part.nodes.values() {
                if let Attribute {
                    id, owner, value, ..
                } = *node
                {
                    let (Face { id: owner, .. } | Edge { id: owner, .. }) = part.node(owner)?
                    else {
                        return Err(Error::InvalidNode(owner, "colour owner"));
                    };
                    let Rgb { rgb } = part.node(value)? else {
                        return Err(Error::InvalidNode(value, "RGB"));
                    };
                    colours.push(Colour { id, owner, rgb });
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
        let mut part = crate::export::checked_part(body)?;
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
        self.nodes.insert(name, Name { name: ColourName });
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
                kind: 2,
            },
        );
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
            self.nodes.insert(value, Rgb { rgb });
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
                    value,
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
    pub(crate) fn check_colours(&self, lists: Index, linked: &mut Seen) -> Result<()> {
        if lists == 0 {
            return Ok(());
        }
        let List {
            id: 0,
            owner: 1,
            next: 0,
            previous: 0,
            kind: 4,
            length,
            capacity: 20,
            block,
            ..
        } = self.node(lists)?
        else {
            return Err(Error::Unsupported("attribute list"));
        };
        let PointerBlock {
            used,
            next: 0,
            entries,
        } = self.node(block)?
        else {
            return Err(Error::InvalidNode(block, "invalid attribute block"));
        };
        if used != length
            || used > 1
            || entries[used as usize..].iter().any(|&v| v != 0)
            || (used == 1 && entries[0] == 0)
        {
            return Err(Error::InvalidNode(block, "attribute heads"));
        }
        linked.insert(lists);
        linked.insert(block);
        let mut i = entries[0];
        let mut previous = 0;
        let mut expected = 0;
        let mut owners = std::collections::HashSet::new();
        while i != 0 {
            let Attribute {
                definition,
                owner,
                next_type,
                previous_type,
                value,
                ..
            } = self.node(i)?
            else {
                return Err(Error::InvalidNode(i, "colour chain"));
            };
            if previous_type != previous
                || !owners.insert(owner)
                || !linked.insert(i)
                || !matches!(self.node(owner)?, Face { .. } | Edge { .. })
            {
                return Err(Error::InvalidNode(i, "colour owner or type links"));
            }
            if previous == 0 {
                let Definition {
                    next: 0,
                    name,
                    token: 8001,
                    actions: ACTIONS,
                    fields: 0,
                    owners: LEGAL,
                    kind: 2,
                } = self.node(definition)?
                else {
                    return Err(Error::Unsupported("attribute definition"));
                };
                if !matches!(self.node(name)?, Name { .. }) {
                    return Err(Error::InvalidNode(name, "colour name"));
                }
                linked.insert(name);
                linked.insert(definition);
                expected = definition;
            }
            if definition != expected
                || !matches!(self.node(value)?,Rgb{rgb} if rgb.iter().all(|x|(0.0..=1.).contains(x)))
                || !linked.insert(value)
            {
                return Err(Error::InvalidNode(i, "colour definition or components"));
            }
            previous = i;
            i = next_type;
        }
        Ok(())
    }
}
