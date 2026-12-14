//! Derive XT chains from core traversal order. These are file indices only.
use crate::Index;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Chains {
    ends: HashMap<Index, (Index, Index)>,
    neighbors: HashMap<Index, (Index, Index)>,
}

impl Chains {
    pub fn push(&mut self, owner: Index, item: Index) {
        let (_, tail) = self.ends.entry(owner).or_insert((item, 0));
        if *tail != 0 {
            self.neighbors.get_mut(tail).unwrap().1 = item;
        }
        self.neighbors.insert(item, (*tail, 0));
        *tail = item;
    }
    pub fn first(&self, owner: Index) -> Index {
        self.ends.get(&owner).map_or(0, |&(first, _)| first)
    }
    pub fn pair(&self, item: Index) -> (Index, Index) {
        self.neighbors.get(&item).copied().unwrap_or_default()
    }
    pub fn close_rings(&mut self) {
        for &(first, last) in self.ends.values() {
            self.neighbors.get_mut(&first).unwrap().0 = last;
            self.neighbors.get_mut(&last).unwrap().1 = first;
        }
    }
}
