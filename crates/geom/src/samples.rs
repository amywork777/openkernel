//! Points sampled from a curve or surface and kept with it, so that the
//! sample nearest to a point is found without evaluating the geometry
//! again or measuring to every sample.

use openkernel_math::{Interval, Point3, Transform, Vec3};
use std::fmt;
use std::sync::{Arc, OnceLock};

/// Something worked out from a value the first time it is wanted and kept
/// beside it. It is no part of the value: two values are equal whatever
/// either has worked out, and a copy shares what the original has.
pub(crate) struct Lazy<T>(OnceLock<Arc<T>>);

impl<T> Lazy<T> {
    pub fn get_or_init(&self, make: impl FnOnce() -> T) -> &T {
        self.0.get_or_init(|| Arc::new(make()))
    }

    /// What has been worked out, changed by `f` to fit a changed value.
    pub fn map(&self, f: impl FnOnce(&T) -> T) -> Lazy<T> {
        let held = OnceLock::new();
        if let Some(value) = self.0.get() {
            let _ = held.set(Arc::new(f(value)));
        }
        Lazy(held)
    }
}

impl<T> Default for Lazy<T> {
    fn default() -> Self {
        Lazy(OnceLock::new())
    }
}

impl<T> Clone for Lazy<T> {
    fn clone(&self) -> Self {
        Lazy(self.0.clone())
    }
}

impl<T> PartialEq for Lazy<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> fmt::Debug for Lazy<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}

/// Sample points in blocks of neighbours, each block with the box that
/// holds it: a block whose box is further from a point than the nearest
/// sample found so far need not be looked into.
#[derive(Clone)]
pub(crate) struct Cloud {
    points: Vec<Point3>,
    /// The indices of the points, block after block.
    order: Vec<u32>,
    blocks: Vec<Block>,
    tree: Vec<Node>,
}

#[derive(Clone)]
struct Block {
    low: Point3,
    high: Point3,
    from: u32,
    to: u32,
}

#[derive(Clone)]
struct Node {
    bounds: Block,
    children: Option<[usize; 2]>,
}

// A leaf keeps the original block's point range. Internal nodes enclose
// both children. Median splitting bounds tree depth even on folded grids.
fn hierarchy(blocks: &[Block]) -> Vec<Node> {
    fn build(blocks: &[Block], ids: &mut [usize], nodes: &mut Vec<Node>) -> usize {
        let mut bounds = blocks[ids[0]].clone();
        for &id in &ids[1..] {
            let b = &blocks[id];
            bounds.low = Point3::new(
                bounds.low.x.min(b.low.x),
                bounds.low.y.min(b.low.y),
                bounds.low.z.min(b.low.z),
            );
            bounds.high = Point3::new(
                bounds.high.x.max(b.high.x),
                bounds.high.y.max(b.high.y),
                bounds.high.z.max(b.high.z),
            );
        }
        let children = if ids.len() == 1 {
            None
        } else {
            let span = bounds.high - bounds.low;
            let axis = if span.x >= span.y && span.x >= span.z {
                0
            } else if span.y >= span.z {
                1
            } else {
                2
            };
            let coordinate = |p: Point3| [p.x, p.y, p.z][axis];
            let mid = ids.len() / 2;
            ids.select_nth_unstable_by(mid, |&a, &b| {
                let centre = |i: usize| coordinate(blocks[i].low) + coordinate(blocks[i].high);
                centre(a).total_cmp(&centre(b)).then(a.cmp(&b))
            });
            let (left, right) = ids.split_at_mut(mid);
            Some([build(blocks, left, nodes), build(blocks, right, nodes)])
        };
        let id = nodes.len();
        nodes.push(Node { bounds, children });
        id
    }
    let mut nodes = Vec::with_capacity(blocks.len().saturating_mul(2));
    if !blocks.is_empty() {
        build(
            blocks,
            &mut (0..blocks.len()).collect::<Vec<_>>(),
            &mut nodes,
        );
    }
    nodes
}

impl Block {
    /// The square of the distance from `p` to the box.
    fn gap(&self, p: Point3) -> f64 {
        let along = |x: f64, low: f64, high: f64| (low - x).max(x - high).max(0.0);
        let d = [
            along(p.x, self.low.x, self.high.x),
            along(p.y, self.low.y, self.high.y),
            along(p.z, self.low.z, self.high.z),
        ];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    }
}

impl Cloud {
    /// The most samples that are kept: geometry that would need more is
    /// searched afresh each time.
    pub const MOST: usize = 1 << 22;

    /// Points in order along a curve.
    pub fn line(points: Vec<Point3>) -> Cloud {
        Cloud::grid(points, 1)
    }

    /// Points in rows of `columns` over a surface, row after row.
    pub fn grid(points: Vec<Point3>, columns: usize) -> Cloud {
        let columns = columns.max(1);
        let rows = points.len() / columns;
        // Blocks of sixteen along a curve and eight by eight over a surface.
        let (tall, wide) = if columns == 1 { (16, 1) } else { (8, 8) };
        let mut order = Vec::with_capacity(points.len());
        let mut blocks = Vec::new();
        for row in (0..rows).step_by(tall) {
            for column in (0..columns).step_by(wide) {
                let from = order.len() as u32;
                let (mut low, mut high) = (
                    points[row * columns + column],
                    points[row * columns + column],
                );
                for i in row..(row + tall).min(rows) {
                    for j in column..(column + wide).min(columns) {
                        let index = i * columns + j;
                        let p = points[index];
                        low = Point3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
                        high = Point3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
                        order.push(index as u32);
                    }
                }
                blocks.push(Block {
                    low,
                    high,
                    from,
                    to: order.len() as u32,
                });
            }
        }
        let tree = hierarchy(&blocks);
        Cloud {
            points,
            order,
            blocks,
            tree,
        }
    }

    /// The same samples of the geometry moved by `t`.
    pub fn transformed(&self, t: &Transform) -> Cloud {
        let points: Vec<Point3> = self.points.iter().map(|&p| t.point(p)).collect();
        let mut moved = Cloud {
            points,
            order: self.order.clone(),
            blocks: self.blocks.clone(),
            tree: Vec::new(),
        };
        for block in &mut moved.blocks {
            let mut held = moved.order[block.from as usize..block.to as usize]
                .iter()
                .map(|&i| moved.points[i as usize]);
            let first = held.next().expect("a block holds a point");
            let (low, high) = held.fold((first, first), |(low, high), p| {
                (
                    Point3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z)),
                    Point3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z)),
                )
            });
            (block.low, block.high) = (low, high);
        }
        moved.tree = hierarchy(&moved.blocks);
        moved
    }

    /// The samples, in the order they were given in.
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    /// The longest diagonal of the box of a block.
    pub fn widest(&self) -> f64 {
        (self.blocks.iter())
            .map(|block| block.low.distance(block.high))
            .fold(0.0, f64::max)
    }

    /// The indices of the samples of every block whose box, grown by
    /// `reach` each way, holds some of the line `p + t d` for `t` in
    /// `span`.
    pub fn along_line(&self, p: Point3, d: Vec3, span: Interval, reach: f64) -> Vec<usize> {
        let mut found = Vec::new();
        for block in &self.blocks {
            let (mut from, mut to) = (span.low, span.high);
            for (at, along, low, high) in [
                (p.x, d.x, block.low.x, block.high.x),
                (p.y, d.y, block.low.y, block.high.y),
                (p.z, d.z, block.low.z, block.high.z),
            ] {
                let (low, high) = (low - reach, high + reach);
                if along == 0.0 {
                    if at < low || at > high {
                        to = f64::NEG_INFINITY;
                    }
                } else {
                    let (a, b) = ((low - at) / along, (high - at) / along);
                    from = from.max(a.min(b));
                    to = to.min(a.max(b));
                }
            }
            if from <= to {
                let held = &self.order[block.from as usize..block.to as usize];
                found.extend(held.iter().map(|&index| index as usize));
            }
        }
        found
    }

    /// The index of the sample nearest to `p`, the first of them if
    /// several are equally near, and its distance.
    pub fn nearest(&self, p: Point3) -> (usize, f64) {
        let mut best = (f64::INFINITY, usize::MAX);
        let scan = |block: &Block, best: &mut (f64, usize)| {
            for &index in &self.order[block.from as usize..block.to as usize] {
                let index = index as usize;
                let q = self.points[index] - p;
                let d = q.x * q.x + q.y * q.y + q.z * q.z;
                if d < best.0 || (d == best.0 && index < best.1) {
                    *best = (d, index);
                }
            }
        };
        fn visit(
            nodes: &[Node],
            id: usize,
            p: Point3,
            best: &mut (f64, usize),
            scan: &impl Fn(&Block, &mut (f64, usize)),
        ) {
            let node = &nodes[id];
            if node.bounds.gap(p) > best.0 {
                return;
            }
            if let Some([a, b]) = node.children {
                let (near, far) = if nodes[a].bounds.gap(p) <= nodes[b].bounds.gap(p) {
                    (a, b)
                } else {
                    (b, a)
                };
                visit(nodes, near, p, best, scan);
                visit(nodes, far, p, best, scan);
            } else {
                scan(&node.bounds, best);
            }
        }
        if !self.tree.is_empty() {
            visit(&self.tree, self.tree.len() - 1, p, &mut best, &scan);
        }
        if best.1 == usize::MAX {
            (0, f64::INFINITY)
        } else {
            (best.1, best.0.sqrt())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dense_folded_grid_keeps_nearest_ties_and_transformations_exact() {
        let points: Vec<_> = (0..128)
            .flat_map(|i| {
                (0..128).map(move |j| {
                    let (u, v) = (i as f64 / 15., j as f64 / 17.);
                    Vec3::new(u.sin() * v.cos(), u.cos() * v.cos(), v.sin())
                })
            })
            .collect();
        let cloud = Cloud::grid(points, 128);
        let transform = Transform::reflection(Vec3::X, Vec3::new(1., 2., 3.)).unwrap();
        for cloud in [cloud.clone(), cloud.transformed(&transform)] {
            for i in 0..128 {
                let p = Vec3::new((i as f64).sin(), (i as f64 / 3.).cos(), 0.7);
                let full = cloud
                    .points()
                    .iter()
                    .enumerate()
                    .map(|(j, q)| ((*q - p).norm_squared(), j))
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                    .unwrap();
                assert_eq!(cloud.nearest(p).0, full.1);
            }
        }
        assert_eq!(
            Cloud::grid(vec![Vec3::X; 16384], 128).nearest(Vec3::ZERO).0,
            0
        );
    }

    #[test]
    fn the_nearest_sample_is_the_one_a_full_search_finds() {
        // Points scattered by a fixed rule, as a line and as a grid.
        let mut state = 12345u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let points: Vec<Point3> = (0..600)
            .map(|i| {
                let t = i as f64 * 0.05;
                Point3::new(t.cos() * (1.0 + 0.01 * t), t.sin(), 0.02 * t + 0.1 * next())
            })
            .collect();
        for cloud in [Cloud::line(points.clone()), Cloud::grid(points.clone(), 24)] {
            for _ in 0..200 {
                let p = Point3::new(3.0 * next() - 1.5, 3.0 * next() - 1.5, next());
                let mut full = (f64::INFINITY, 0);
                for (i, q) in points.iter().enumerate() {
                    if q.distance(p) < full.0 {
                        full = (q.distance(p), i);
                    }
                }
                let (index, distance) = cloud.nearest(p);
                assert_eq!(index, full.1);
                assert!((distance - full.0).abs() < 1e-12);
            }
            // A sample itself, and one of two that are equally near.
            assert_eq!(cloud.nearest(points[77]).0, 77);
            let moved = cloud.transformed(&Transform::translation(Point3::new(1.0, 2.0, 3.0)));
            assert_eq!(moved.nearest(points[77] + Point3::new(1.0, 2.0, 3.0)).0, 77);
        }
        let twice = Cloud::line(vec![Point3::ZERO; 40]);
        assert_eq!(twice.nearest(Point3::new(1.0, 0.0, 0.0)).0, 0);
    }
}
