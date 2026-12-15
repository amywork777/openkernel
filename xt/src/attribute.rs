//! Variable tails of XT records, public reference pp. 46–47 and 102–112.
//! Keeping these apart from fixed headers makes topology walks independent
//! of the size of user data.
use crate::{text::Reader, Error, Field, Index, Result, Vector};
use std::fmt::Write;

pub(crate) const CLASS_ONE: [u32; 8] = [0, 0, 0, 0, 3, 5, 0, 0];

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Payload {
    Text(String),
    Kinds(Vec<u8>),
    Links(Vec<Index>),
    Integers(Vec<i32>),
    Reals(Vec<f64>),
    Triples(Vec<Vector>),
    Unicode(Vec<u16>),
}
impl Payload {
    pub fn read(tag: u32, n: usize, r: &mut Reader<'_>) -> Result<Self> {
        if n > r.0.len() {
            return Err(Error::Syntax("attribute length"));
        }
        Ok(match tag {
            79 | 84 | 102 => Self::Text(r.take(n)?.to_string()),
            80 => Self::Kinds((0..n).map(|_| r.number()).collect::<Result<_>>()?),
            81 | 99 => Self::Links((0..n).map(|_| r.number()).collect::<Result<_>>()?),
            82 | 88 => Self::Integers((0..n).map(|_| r.number()).collect::<Result<_>>()?),
            83 => Self::Reals((0..n).map(|_| f64::read(r)).collect::<Result<_>>()?),
            40 | 41 | 85..=87 | 89 => {
                Self::Triples((0..n).map(|_| Vector::read(r)).collect::<Result<_>>()?)
            }
            98 => Self::Unicode((0..n).map(|_| r.number()).collect::<Result<_>>()?),
            _ => return Err(Error::Unsupported("attribute record")),
        })
    }
    pub fn resolve(&mut self, f: impl FnMut(&mut Index)) {
        if let Self::Links(v) = self {
            v.iter_mut().for_each(f);
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Self::Text(v) => v.len(),
            Self::Kinds(v) => v.len(),
            Self::Links(v) => v.len(),
            Self::Integers(v) => v.len(),
            Self::Reals(v) => v.len(),
            Self::Triples(v) => v.len(),
            Self::Unicode(v) => v.len(),
        }
    }
    pub fn emit(&self, out: &mut String) -> Result<()> {
        match self {
            Self::Text(v) => {
                out.push_str(v);
            }
            Self::Kinds(v) => {
                for k in v {
                    write!(out, "{k} ").unwrap();
                }
            }
            Self::Links(v) => {
                for n in v {
                    n.emit(out)?;
                }
            }
            Self::Integers(v) => {
                for n in v {
                    write!(out, "{n} ").unwrap();
                }
            }
            Self::Unicode(v) => {
                for n in v {
                    write!(out, "{n} ").unwrap();
                }
            }
            Self::Reals(v) => {
                for n in v {
                    n.emit(out)?;
                }
            }
            Self::Triples(v) => {
                for n in v {
                    n.emit(out)?;
                }
            }
        }
        Ok(())
    }
}

use crate::{
    Logical,
    Node::{self, *},
    Part, Seen,
};
use openkernel_math::{tol, Vec3};
use std::collections::HashSet;
impl Part {
    pub(crate) fn payload(&self, i: Index) -> Result<&Payload> {
        self.tails
            .get(&i)
            .ok_or(Error::InvalidNode(i, "missing variable data"))
    }
    pub(crate) fn links(&self, i: Index) -> Result<&[Index]> {
        match self.payload(i)? {
            Payload::Links(v) => Ok(v),
            _ => Err(Error::InvalidNode(i, "expected field links")),
        }
    }
    pub(crate) fn rgb(&self, i: Index) -> Result<Vector> {
        if let [v] = self.links(i)? {
            if let Payload::Reals(rgb) = self.payload(*v)? {
                if rgb.len() == 3 && rgb.iter().all(|c| (0.0..=1.).contains(c)) {
                    return Ok([rgb[0], rgb[1], rgb[2]]);
                }
            }
        }
        Err(Error::InvalidNode(i, "invalid RGB field"))
    }

    fn field(&self, i: Index, kind: u8, linked: &mut Seen) -> Result<()> {
        if i == 0 {
            return Ok(());
        }
        let unit = |p: &Vector| Vec3::from(*p).is_unit(tol::UNIT);
        let ok = match (kind, self.node(i)?, self.payload(i)?) {
            (1, Integers {}, _)
            | (2, Reals {}, _)
            | (3, Characters {}, _)
            | (4, Positions {}, _)
            | (5, Vectors {}, _)
            | (8, Tags {}, _)
            | (10, Unicode {}, _) => true,
            (6, Directions {}, Payload::Triples(v)) => v.iter().all(unit),
            (7, Axes {}, Payload::Triples(v)) => {
                v.len() % 2 == 0 && v.iter().skip(1).step_by(2).all(unit)
            }
            _ => false,
        };
        if !ok || !linked.insert(i) {
            return Err(Error::InvalidNode(i, "field type or ownership"));
        }
        Ok(())
    }

    fn check_type(&self, mut i: Index, linked: &mut Seen) -> Result<()> {
        let Attribute { definition, .. } = self.node(i)? else {
            return Err(Error::InvalidNode(i, "attribute list head"));
        };
        let Definition {
            token,
            actions,
            name,
            owners,
            fields,
            ..
        } = self.node(definition)?
        else {
            return Err(Error::InvalidNode(definition, "missing definition"));
        };
        let Payload::Kinds(kinds) = self.payload(definition)? else {
            return Err(Error::InvalidNode(definition, "field kinds"));
        };
        let Payload::Text(label) = self.payload(name)? else {
            return Err(Error::InvalidNode(name, "attribute name"));
        };
        if !matches!(self.node(name)?, Name {})
            || label.is_empty()
            || !linked.insert(definition)
            || !linked.insert(name)
            || actions.iter().any(|&a| a > 6)
            || kinds.iter().any(|k| !(1..=10).contains(k))
        {
            return Err(Error::InvalidNode(
                definition,
                "invalid attribute definition",
            ));
        }
        if fields != 0 {
            if !matches!(self.node(fields)?, FieldNames {})
                || !linked.insert(fields)
                || self.links(fields)?.len() != kinds.len()
            {
                return Err(Error::InvalidNode(fields, "attribute field names"));
            }
            for &id in self.links(fields)? {
                if !matches!(self.node(id)?, Characters {} | Unicode {}) || !linked.insert(id) {
                    return Err(Error::InvalidNode(id, "field label"));
                }
            }
        }
        match token {
            8001 if label == "SDL/TYSA_COLOUR"
                && kinds == &[2]
                && actions == CLASS_ONE
                && owners == crate::colour::LEGAL => {}
            8017 if label == "SDL/TYSA_NAME" && kinds == &[3] => {}
            // Preserve the two additional metadata layouts observed on public
            // referee fixtures as ordinary fields, without assigning semantics.
            8038 if label == "SDL/TYSA_UNAME" && kinds == &[10] => {}
            8040 if label == "SDL/TYSA_COLOUR_2" && kinds == &[2] => {}
            8004 | 8015 | 8023..=8026 => {
                // Public system definitions, printed pp. 123–127.
                let (identifier, slot) = match token {
                    8004 => ("SDL/TYSA_DENSITY", 2),
                    8023 => ("SDL/TYSA_REGION_DENSITY", 12),
                    8024 => ("SDL/TYSA_FACE_DENSITY", 4),
                    8025 => ("SDL/TYSA_EDGE_DENSITY", 6),
                    8026 => ("SDL/TYSA_VERTEX_DENSITY", 7),
                    _ => ("SDL/TYSA_TRANSLUCENCY", 4),
                };
                let expected: &[u8] = if token == 8015 { &[2] } else { &[2, 3] };
                let mut legal = [Logical::False; 14];
                legal[slot] = Logical::True;
                if label != identifier
                    || owners != legal
                    || kinds != expected
                    || actions != CLASS_ONE
                {
                    return Err(Error::InvalidNode(definition, "system attribute layout"));
                }
            }
            9000 if !kinds.contains(&8) => {}
            _ => return Err(Error::Unsupported("attribute definition")),
        }
        let mut prev = 0;
        let mut painted = HashSet::new();
        while i != 0 {
            let Attribute {
                definition: d,
                owner,
                next_type,
                previous_type,
                ..
            } = self.node(i)?
            else {
                return Err(Error::InvalidNode(i, "attribute type chain"));
            };
            let class = owner_slot(self.node(owner)?)
                .ok_or(Error::InvalidNode(owner, "attribute owner class"))?;
            let links = self.links(i)?;
            if !linked.insert(i)
                || prev != previous_type
                || d != definition
                || owners[class] != Logical::True
                || links.len() != kinds.len()
            {
                return Err(Error::InvalidNode(i, "invalid attribute links"));
            }
            for (&v, &kind) in links.iter().zip(kinds) {
                self.field(v, kind, linked)?;
            }
            if matches!(token, 8004 | 8015 | 8023..=8026) {
                let Payload::Reals(values) = self.payload(links[0])? else {
                    return Err(Error::InvalidNode(i, "missing material value"));
                };
                if values.len() != 1 || (token == 8015 && !(0.0..=1.).contains(&values[0])) {
                    return Err(Error::InvalidNode(i, "invalid material value"));
                }
            }
            if token == 8001 {
                self.rgb(i)?;
                if !painted.insert(owner) {
                    return Err(Error::InvalidNode(i, "repeated colour owner"));
                }
            }
            prev = i;
            i = next_type;
        }
        Ok(())
    }

    pub(crate) fn check_attributes(&self, lists: Index, linked: &mut Seen) -> Result<()> {
        if lists == 0 {
            return Ok(());
        }
        let List {
            owner: 1,
            next: 0,
            previous: 0,
            kind: 4,
            length,
            capacity: 20,
            mut block,
            ..
        } = self.node(lists)?
        else {
            return Err(Error::Unsupported("attribute list"));
        };
        linked.insert(lists);
        let mut remaining = length;
        loop {
            let PointerBlock {
                used,
                next,
                entries,
            } = self.node(block)?
            else {
                return Err(Error::InvalidNode(block, "attribute block"));
            };
            if !linked.insert(block)
                || used > 20
                || used > remaining
                || (used == 0 && remaining != 0)
                || entries[used as usize..].iter().any(|&v| v != 0)
            {
                return Err(Error::InvalidNode(block, "attribute count or cycle"));
            }
            for &head in &entries[..used as usize] {
                self.check_type(head, linked)?;
            }
            remaining -= used;
            if next == 0 && remaining == 0 {
                return Ok(());
            }
            if next == 0 || remaining == 0 {
                return Err(Error::InvalidNode(block, "attribute block length"));
            }
            block = next;
        }
    }
}

fn owner_slot(n: Node) -> Option<usize> {
    Some(match n {
        Body { .. } => 2,
        Shell { .. } => 3,
        Fin {
            parent_loop: 1.., ..
        } => 13,
        Group { .. } => 8,
        _ => match n.member_links()?.0 {
            2 => 4,
            3 => 5,
            4 => 6,
            5 => 7,
            6 => 9,
            7 => 10,
            8 => 11,
            10 => 12,
            _ => return None,
        },
    })
}
