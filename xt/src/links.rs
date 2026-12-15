//! Derive XT chains from core traversal order. Only writer-assigned
//! indices occur here. Sparse input indices never reach these tables.
use crate::Index;

type Pair = (Index, Index);
const PAGE: usize = 64;

// A chain usually covers one run of consecutive records within the
// body (e.g. just the fins). Do not allocate entries for other runs.
#[derive(Default)]
struct Links(Vec<Option<Box<[Pair; PAGE]>>>);

impl Links {
    fn pair(&self, i: Index) -> Pair {
        let i = i as usize;
        self.0
            .get(i / PAGE)
            .and_then(Option::as_ref)
            .map_or((0, 0), |page| page[i % PAGE])
    }

    fn slot(&mut self, i: Index) -> &mut Pair {
        let i = i as usize;
        if self.0.len() <= i / PAGE {
            self.0.resize_with(i / PAGE + 1, || None);
        }
        let page = self.0[i / PAGE].get_or_insert_with(|| Box::new([(0, 0); PAGE]));
        &mut page[i % PAGE]
    }
}

#[derive(Default)]
pub(crate) struct Chains {
    ends: Links,
    neighbors: Links,
}

impl Chains {
    pub fn push(&mut self, owner: Index, item: Index) {
        let (first, tail) = self.ends.slot(owner);
        if *tail != 0 {
            self.neighbors.slot(*tail).1 = item;
        } else {
            *first = item;
        }
        *self.neighbors.slot(item) = (*tail, 0);
        *tail = item;
    }
    pub fn first(&self, owner: Index) -> Index {
        self.ends.pair(owner).0
    }
    pub fn pair(&self, item: Index) -> Pair {
        self.neighbors.pair(item)
    }
    pub fn close_rings(&mut self) {
        for page in self.ends.0.iter().flatten() {
            for &(first, last) in page.iter() {
                if first != 0 {
                    self.neighbors.slot(first).0 = last;
                    self.neighbors.slot(last).1 = first;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaved_rings_span_pages_and_leave_gaps() {
        let mut chains = Chains::default();
        for (owner, item) in [(65, 64), (1, 200), (65, 63), (65, 257), (1, 2), (300, 1)] {
            chains.push(owner, item);
        }
        assert_eq!(chains.first(65), 64);
        assert_eq!(chains.first(2), 0);
        assert_eq!(chains.pair(63), (64, 257));
        assert_eq!(chains.pair(64), (0, 63));
        assert_eq!(chains.pair(257), (63, 0));
        chains.close_rings();
        assert_eq!(chains.pair(64), (257, 63));
        assert_eq!(chains.pair(257), (63, 64));
        assert_eq!(chains.pair(2), (200, 200));
        assert_eq!(chains.pair(1), (1, 1));
        assert_eq!(chains.pair(129), (0, 0));
        assert_eq!(chains.pair(Index::MAX), (0, 0));
    }
}
