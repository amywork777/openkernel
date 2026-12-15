//! XT indices are usually sequential but may have arbitrary gaps. Bound
//! the direct lookup table by the number of records, never by a file ID.
use crate::Index;
use std::collections::HashSet;

pub(crate) struct Seen {
    dense: Vec<bool>,
    sparse: HashSet<Index>,
}

impl Seen {
    pub fn new(count: usize) -> Self {
        Self {
            dense: vec![false; count + 1],
            sparse: HashSet::new(),
        }
    }
    pub fn insert(&mut self, i: Index) -> bool {
        match self.dense.get_mut(i as usize) {
            Some(slot) => !std::mem::replace(slot, true),
            None => self.sparse.insert(i),
        }
    }
    pub fn remove(&mut self, i: Index) {
        if let Some(slot) = self.dense.get_mut(i as usize) {
            *slot = false;
        } else {
            self.sparse.remove(&i);
        }
    }
    pub fn contains(&self, i: Index) -> bool {
        self.dense
            .get(i as usize)
            .copied()
            .unwrap_or_else(|| self.sparse.contains(&i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_and_sparse_indices_are_distinct() {
        let mut visited = Seen::new(2);
        for i in [0, 1, 2, 3, 5000, Index::MAX] {
            assert!(!visited.contains(i));
            assert!(visited.insert(i));
            assert!(visited.contains(i));
            assert!(!visited.insert(i));
            visited.remove(i);
            assert!(!visited.contains(i));
            assert!(visited.insert(i));
        }
    }
}
