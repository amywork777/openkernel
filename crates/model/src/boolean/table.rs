//! Temporary data for the live entities of one input body.
//! Keep values packed in arena order. A removed entity costs only one
//! index, even for large values such as edge geometry and its lazy outline.
use openkernel_topo::Id;
use std::ops::Index;

pub(crate) struct Table<T, V> {
    slots: Vec<usize>,
    entries: Vec<(Id<T>, V)>,
}

impl<T, V> Default for Table<T, V> {
    fn default() -> Self {
        Self::with_capacity(0)
    }
}

impl<T, V> Table<T, V> {
    pub fn with_capacity(count: usize) -> Self {
        Self {
            slots: Vec::with_capacity(count),
            entries: Vec::with_capacity(count),
        }
    }

    /// Input ids come from the body's ascending arena iterator.
    pub fn push(&mut self, id: Id<T>, value: V) {
        assert!(id.index() >= self.slots.len());
        self.slots.resize(id.index(), usize::MAX);
        self.slots.push(self.entries.len());
        self.entries.push((id, value));
    }

    pub fn get(&self, id: &Id<T>) -> Option<&V> {
        self.entries
            .get(*self.slots.get(id.index())?)
            .map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (Id<T>, &V)> {
        self.entries.iter().map(|(id, v)| (*id, v))
    }
}

impl<T, V> Index<&Id<T>> for Table<T, V> {
    type Output = V;
    fn index(&self, id: &Id<T>) -> &V {
        self.get(id).expect("missing input entity")
    }
}

#[cfg(test)]
mod tests {
    use super::Table;
    use openkernel_topo::{Body, BodyKind};
    #[test]
    fn gaps_do_not_shift_live_ids() {
        let mut body = Body::new(BodyKind::Solid);
        let ids = [0., 1., 2., 3., 4.].map(|x| body.add_point(openkernel_math::Vec3::X * x));
        let mut data = Table::with_capacity(2);
        data.push(ids[1], 7);
        data.push(ids[3], 8);
        for i in [0, 2, 4] {
            assert_eq!(data.get(&ids[i]), None);
        }
        assert_eq!(data[&ids[3]], 8);
        assert_eq!(
            data.iter().collect::<Vec<_>>(),
            [(ids[1], &7), (ids[3], &8)]
        );
    }
}
