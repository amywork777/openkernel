//! A median-split hierarchy over the same boxes the linear searches use.
use super::{box_along_ray, distance_to_box, Prepared};
use openkernel_math::{Aabb, Point3, Vec3};
use std::cell::{Cell, OnceCell};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default)]
pub(super) struct Index {
    used: Cell<bool>,
    tree: OnceCell<Tree>,
}

impl Index {
    // The free functions ask one question. Avoid paying for a tree there
    // or for bodies small enough that a linear pass is cheap.
    pub(super) fn repeated(&self, body: &Prepared) -> Option<&Tree> {
        if body.faces.len() < 64 || !self.used.replace(true) {
            return None;
        }
        Some(self.tree.get_or_init(|| Tree::new(body)))
    }
}

pub(super) struct Tree {
    nodes: Vec<Node>,
    order: Vec<usize>,
}

struct Node {
    bounds: Aabb,
    children: Children,
}

enum Children {
    Pair([usize; 2]),
    Leaf(std::ops::Range<usize>),
}

// At a tie expand every box first, then visit faces in body order,
// including faces that lie in different subtrees.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Node(usize),
    Face(usize),
}

impl Tree {
    fn new(body: &Prepared) -> Self {
        let mut order: Vec<_> = (0..body.faces.len()).collect();
        let mut nodes = Vec::new();
        Self::build(body, &mut nodes, &mut order, 0);
        Self { nodes, order }
    }

    fn build(body: &Prepared, nodes: &mut Vec<Node>, indices: &mut [usize], start: usize) -> usize {
        let bounds = Aabb::from_points(indices.iter().flat_map(|&i| {
            let b = body.faces[i].bounds;
            [b.min, b.max]
        }))
        .expect("nonempty node");
        let id = nodes.len();
        nodes.push(Node {
            bounds,
            children: Children::Leaf(start..start + indices.len()),
        });
        if indices.len() > 8 {
            let size = bounds.max - bounds.min;
            let axis = (0..3).max_by(|&a, &b| size[a].total_cmp(&size[b])).unwrap();
            let middle = |i: usize| {
                let b = body.faces[i].bounds;
                b.min[axis] + b.max[axis]
            };
            let mid = indices.len() / 2;
            indices.select_nth_unstable_by(mid, |&a, &b| middle(a).total_cmp(&middle(b)));
            let (left, right) = indices.split_at_mut(mid);
            let a = Self::build(body, nodes, left, start);
            let b = Self::build(body, nodes, right, start + mid);
            nodes[id].children = Children::Pair([a, b]);
        }
        id
    }

    fn visit(&self, id: usize, test: &impl Fn(&Aabb) -> bool, out: &mut Vec<usize>) {
        let node = &self.nodes[id];
        if test(&node.bounds) {
            match &node.children {
                Children::Pair(pair) => {
                    for &child in pair {
                        self.visit(child, test, out);
                    }
                }
                Children::Leaf(range) => out.extend_from_slice(&self.order[range.clone()]),
            }
        }
    }

    pub(super) fn along(&self, p: Point3, d: Vec3, margin: f64) -> Vec<usize> {
        let mut out = Vec::new();
        self.visit(0, &|b| box_along_ray(p, d, b, margin).is_some(), &mut out);
        // Preserve the original order for hits tied on shared edges.
        out.sort_unstable();
        out
    }

    pub(super) fn nearest<'a>(
        &'a self,
        body: &'a Prepared,
        p: Point3,
    ) -> impl Iterator<Item = (f64, usize)> + 'a {
        // Nonnegative distances have the same order as their unsigned bits.
        let mut queue = BinaryHeap::from([Reverse((0_u64, Item::Node(0)))]);
        std::iter::from_fn(move || loop {
            let Reverse((key, item)) = queue.pop()?;
            let mut push = |bounds: &Aabb, item| {
                queue.push(Reverse((distance_to_box(bounds, p).to_bits(), item)));
            };
            match item {
                Item::Face(i) => return Some((f64::from_bits(key), i)),
                Item::Node(i) => match &self.nodes[i].children {
                    Children::Pair(pair) => {
                        for &child in pair {
                            push(&self.nodes[child].bounds, Item::Node(child));
                        }
                    }
                    Children::Leaf(range) => {
                        for &face in &self.order[range.clone()] {
                            push(&body.faces[face].bounds, Item::Face(face));
                        }
                    }
                },
            }
        })
    }
}
