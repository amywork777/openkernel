//! Keep ordinary consecutive file indices directly addressable. An
//! unusually large ID never determines the size of an allocation.
//! The map contains only indices above the end of the vector, so the
//! concatenated traversal remains sorted for deterministic output.
use crate::{Index, Node};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub(crate) struct Nodes {
    slots: Vec<(Index, Option<Node>)>,
    extra: BTreeMap<Index, Node>,
    len: usize,
}
impl Nodes {
    // The exporter knows how many indices it reserved, even when it
    // emits the corresponding entities in a different order.
    pub fn reserved(n: usize) -> Self {
        Self {
            slots: (1..=n).map(|i| (i as Index, None)).collect(),
            ..Default::default()
        }
    }
    // Only for the dense parser. It discards the entire table if
    // any worker fails to initialize its complete slice.
    #[cfg(feature = "rayon")]
    pub(super) fn try_dense(
        n: usize,
        skip: usize,
        fill: impl FnOnce(&mut [(Index, Option<Node>)]) -> Option<()>,
    ) -> Option<Self> {
        let mut table = Self::reserved(n);
        let slots = table.slots.get_mut(skip..)?;
        fill(slots)?;
        debug_assert!(slots.iter().all(|(_, node)| node.is_some()));
        table.len = slots.len();
        Some(table)
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn get(&self, i: &Index) -> Option<&Node> {
        match self.slots.get(i.wrapping_sub(1) as usize) {
            Some((_, n)) => n.as_ref(),
            None => self.extra.get(i),
        }
    }
    pub fn get_mut(&mut self, i: &Index) -> Option<&mut Node> {
        match self.slots.get_mut(i.wrapping_sub(1) as usize) {
            Some((_, n)) => n.as_mut(),
            None => self.extra.get_mut(i),
        }
    }
    pub fn contains_key(&self, i: &Index) -> bool {
        self.get(i).is_some()
    }
    pub fn insert(&mut self, i: Index, n: Node) -> Option<Node> {
        debug_assert_ne!(i, 0);
        let pos = i as usize - 1;
        let old = if let Some(slot) = self.slots.get_mut(pos) {
            slot.1.replace(n)
        } else if pos == self.slots.len() && !self.extra.contains_key(&i) {
            self.slots.push((i, Some(n)));
            None
        } else {
            self.extra.insert(i, n)
        };
        self.len += usize::from(old.is_none());
        old
    }
    pub fn remove(&mut self, i: &Index) -> Option<Node> {
        let old = match self.slots.get_mut(i.wrapping_sub(1) as usize) {
            Some((_, n)) => n.take(),
            None => self.extra.remove(i),
        };
        self.len -= usize::from(old.is_some());
        old
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&Index, &Node)> + Clone {
        self.slots
            .iter()
            .filter_map(|(i, n)| Some((i, n.as_ref()?)))
            .chain(&self.extra)
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Index, &mut Node)> {
        self.slots
            .iter_mut()
            .filter_map(|(i, n)| Some((&*i, n.as_mut()?)))
            .chain(&mut self.extra)
    }
    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &Index> + Clone {
        self.iter().map(|(i, _)| i)
    }
    pub fn values(&self) -> impl Iterator<Item = &Node> {
        self.iter().map(|(_, n)| n)
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.iter_mut().map(|(_, n)| n)
    }
}
impl std::ops::Index<&Index> for Nodes {
    type Output = Node;
    fn index(&self, i: &Index) -> &Node {
        self.get(i).expect("validated node")
    }
}
impl PartialEq for Nodes {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_forward_references_and_dense_replacements_stay_ordered() {
        for mut nodes in [Nodes::default(), Nodes::reserved(5)] {
            let mut oracle = BTreeMap::new();
            for i in [3, 1, 2, 3, Index::MAX, 6, 5, 4, 6] {
                assert_eq!(
                    nodes.insert(i, Node::Name {}),
                    oracle.insert(i, Node::Name {})
                );
                assert_eq!(nodes.len(), oracle.len());
                assert!(nodes.iter().eq(oracle.iter()));
            }
            assert_eq!(nodes.get(&0), None);
            for i in [1, Index::MAX, 2, 5, 5, 4, 6, 3] {
                assert_eq!(nodes.remove(&i), oracle.remove(&i));
                assert!(nodes.iter().eq(oracle.iter()));
                assert_eq!(nodes.len(), oracle.len());
            }
        }
    }
}
