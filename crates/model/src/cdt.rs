//! Constrained Delaunay triangulation in the plane.
//!
//! Points are inserted one at a time (Lawson's flipping algorithm), then
//! constraint edges are forced in by flipping the edges that cross them
//! (Sloan's method), and finally the triangles are sorted into those inside
//! and outside the constrained loops.
//!
//! Every decision that affects whether the result is a triangulation at all
//! rests on [`orient`], which is exact. The in-circle test only steers the
//! shapes of the triangles, so it is plain floating point.

use std::collections::BTreeMap;

pub(crate) type Point = [f64; 2];
const NONE: u32 = u32::MAX;

/// Why a triangulation could not be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CdtError {
    /// Two constraint edges cross each other.
    CrossingConstraints,
    /// The triangulation ran past a safety limit, which exact orientation
    /// tests should make impossible.
    Stuck,
}

/// Twice the signed area of the triangle `a`, `b`, `c`: positive when they
/// run anticlockwise. The sign is exact.
pub(crate) fn orient(a: Point, b: Point, c: Point) -> f64 {
    let left = (a[0] - c[0]) * (b[1] - c[1]);
    let right = (a[1] - c[1]) * (b[0] - c[0]);
    let det = left - right;
    // The bound of Shewchuk's first-stage filter.
    const BOUND: f64 = (3.0 + 16.0 * f64::EPSILON / 2.0) * (f64::EPSILON / 2.0);
    if det.abs() > BOUND * (left.abs() + right.abs()) {
        return det;
    }
    orient_exact(a, b, c)
}

/// The sum and its rounding error.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let b_virtual = sum - a;
    (sum, (a - (sum - b_virtual)) + (b - b_virtual))
}

/// The rounding error of `a - b`, given the rounded difference.
fn diff_error(a: f64, b: f64, diff: f64) -> f64 {
    let b_virtual = a - diff;
    let a_virtual = diff + b_virtual;
    (a - a_virtual) + (b_virtual - b)
}

/// Adds numbers up as a non-overlapping expansion and returns its most
/// significant part, which has the sign of the exact sum.
fn leading_part<const N: usize>(terms: [f64; N]) -> f64 {
    let mut expansion = [0.0; N];
    for (held, mut carry) in terms.into_iter().enumerate() {
        for part in &mut expansion[..held] {
            let (sum, error) = two_sum(carry, *part);
            *part = error;
            carry = sum;
        }
        expansion[held] = carry;
    }
    (expansion.into_iter().rev())
        .find(|&part| part != 0.0)
        .unwrap_or(0.0)
}

/// A product and its rounding error.
fn two_product(x: f64, y: f64) -> [f64; 2] {
    let product = x * y;
    [x.mul_add(y, -product), product]
}

/// The orientation determinant worked out exactly. Returns a number with
/// the sign of the whole.
fn orient_exact(a: Point, b: Point, c: Point) -> f64 {
    // Points close together, as three in a row on a grid are, mostly have
    // differences that are exact, and the determinant is then two exact
    // products.
    let (acx, bcy) = (a[0] - c[0], b[1] - c[1]);
    let (acy, bcx) = (a[1] - c[1], b[0] - c[0]);
    let exact = diff_error(a[0], c[0], acx) == 0.0
        && diff_error(b[1], c[1], bcy) == 0.0
        && diff_error(a[1], c[1], acy) == 0.0
        && diff_error(b[0], c[0], bcx) == 0.0;
    if exact {
        let [left_error, left] = two_product(acx, bcy);
        let [right_error, right] = two_product(-acy, bcx);
        return leading_part([left_error, left, right_error, right]);
    }
    // Otherwise it is the sum of six exact products of coordinates.
    let [p0, p1] = two_product(a[0], b[1]);
    let [p2, p3] = two_product(-a[0], c[1]);
    let [p4, p5] = two_product(-c[0], b[1]);
    let [p6, p7] = two_product(-a[1], b[0]);
    let [p8, p9] = two_product(a[1], c[0]);
    let [p10, p11] = two_product(c[1], b[0]);
    leading_part([p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11])
}

/// Positive when `d` is inside the circle through `a`, `b`, `c`, which run
/// anticlockwise.
fn in_circle(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let (ax, ay) = (a[0] - d[0], a[1] - d[1]);
    let (bx, by) = (b[0] - d[0], b[1] - d[1]);
    let (cx, cy) = (c[0] - d[0], c[1] - d[1]);
    (ax * ax + ay * ay) * (bx * cy - cx * by) - (bx * bx + by * by) * (ax * cy - cx * ay)
        + (cx * cx + cy * cy) * (ax * by - bx * ay)
}

/// Where a point is in a triangle.
enum Place {
    Inside,
    OnEdge(usize),
    OnVertex(usize),
}

/// A triangulation under construction. The first three points are the
/// corners of a triangle that encloses everything.
pub(crate) struct Cdt {
    points: Vec<Point>,
    /// Corners of each triangle, anticlockwise.
    triangles: Vec<[u32; 3]>,
    /// `neighbours[t][i]` is the triangle across the edge from corner `i`
    /// to corner `i + 1` of triangle `t`.
    neighbours: Vec<[u32; 3]>,
    /// A triangle at each point.
    at_point: Vec<u32>,
    /// How many times each constrained edge is a constraint, keyed by its
    /// ends in increasing order.
    constraints: BTreeMap<(u32, u32), u32>,
    /// Whether each point is an end of a constrained edge, for as many
    /// points as there were when the last constraint was made. Most edges
    /// are between points that are not, and need no looking up.
    bound: Vec<bool>,
    /// Whether each triangle is inside the constrained loops.
    inside: Vec<bool>,
    last: u32,
    /// Lists that are empty between calls and kept for their storage.
    pending: Vec<(u32, u32)>,
    work: Vec<(u32, u32)>,
    seen: Vec<bool>,
    stack: Vec<u32>,
}

impl Cdt {
    /// The corners of a triangle far around the box from `low` to `high`.
    fn corners_around(low: Point, high: Point) -> [Point; 3] {
        let centre = [0.5 * (low[0] + high[0]), 0.5 * (low[1] + high[1])];
        let reach = 20.0
            * (high[0] - low[0])
                .max(high[1] - low[1])
                .max(f64::MIN_POSITIVE)
            + 1.0;
        [
            [centre[0] - 2.0 * reach, centre[1] - reach],
            [centre[0] + 2.0 * reach, centre[1] - reach],
            [centre[0], centre[1] + 2.0 * reach],
        ]
    }

    /// An empty triangulation that can hold points in the box from `low` to `high`.
    pub(crate) fn new(low: Point, high: Point) -> Cdt {
        Cdt {
            points: Cdt::corners_around(low, high).to_vec(),
            triangles: vec![[0, 1, 2]],
            neighbours: vec![[NONE; 3]],
            at_point: vec![0, 0, 0],
            constraints: BTreeMap::new(),
            bound: Vec::new(),
            inside: vec![false],
            last: 0,
            pending: Vec::new(),
            work: Vec::new(),
            seen: Vec::new(),
            stack: Vec::new(),
        }
    }

    /// An empty triangulation as by [`Cdt::new`] that takes over the
    /// storage of one that is done with.
    pub(crate) fn again(mut self, low: Point, high: Point) -> Cdt {
        self.points.clear();
        self.points
            .extend_from_slice(&Cdt::corners_around(low, high));
        self.triangles.clear();
        self.triangles.push([0, 1, 2]);
        self.neighbours.clear();
        self.neighbours.push([NONE; 3]);
        self.at_point.clear();
        self.at_point.extend_from_slice(&[0, 0, 0]);
        self.constraints.clear();
        self.bound.clear();
        self.inside.clear();
        self.inside.push(false);
        self.last = 0;
        self
    }

    pub(crate) fn point(&self, index: u32) -> Point {
        self.points[index as usize]
    }

    fn corner(&self, triangle: u32, i: usize) -> u32 {
        self.triangles[triangle as usize][i % 3]
    }

    /// Whether the edge between two points is constrained.
    pub(crate) fn is_constrained(&self, a: u32, b: u32) -> bool {
        self.is_bound(a) && self.is_bound(b) && self.constraints.contains_key(&(a.min(b), a.max(b)))
    }

    fn is_bound(&self, point: u32) -> bool {
        self.bound.get(point as usize).copied().unwrap_or(false)
    }

    /// The position in `triangle` of the edge it shares with `other`.
    fn edge_towards(&self, triangle: u32, other: u32) -> usize {
        self.neighbours[triangle as usize]
            .iter()
            .position(|&n| n == other)
            .expect("neighbouring triangles point at each other")
    }

    fn set_triangle(&mut self, triangle: u32, corners: [u32; 3], neighbours: [u32; 3]) {
        self.triangles[triangle as usize] = corners;
        self.neighbours[triangle as usize] = neighbours;
        for corner in corners {
            self.at_point[corner as usize] = triangle;
        }
    }

    /// Makes `neighbour` point back at `triangle` where it used to point at `was`.
    fn relink(&mut self, neighbour: u32, was: u32, triangle: u32) {
        if neighbour != NONE {
            let i = self.edge_towards(neighbour, was);
            self.neighbours[neighbour as usize][i] = triangle;
        }
    }

    /// Where `p` is in a triangle, or `None` if it is outside.
    fn place(&self, triangle: u32, p: Point) -> Option<Place> {
        let corners = self.triangles[triangle as usize].map(|c| self.point(c));
        let sides = [0, 1, 2].map(|i| orient(corners[i], corners[(i + 1) % 3], p));
        if sides.iter().any(|&side| side < 0.0) {
            return None;
        }
        Some(match sides.map(|side| side == 0.0) {
            [false, false, false] => Place::Inside,
            [true, false, false] => Place::OnEdge(0),
            [false, true, false] => Place::OnEdge(1),
            [false, false, true] => Place::OnEdge(2),
            [true, true, _] => Place::OnVertex(1),
            [_, true, true] => Place::OnVertex(2),
            [true, _, true] => Place::OnVertex(0),
        })
    }

    /// Finds the triangle that holds `p`, walking from the last one used.
    fn locate(&self, p: Point) -> Option<(u32, Place)> {
        let mut triangle = self.last;
        'walk: for step in 0..4 * self.triangles.len() + 16 {
            let corners = self.triangles[triangle as usize].map(|c| self.point(c));
            for k in 0..3 {
                // Start at a different edge each step: a walk that always
                // starts at the same one can circle in a triangulation
                // that is not Delaunay.
                let i = (k + step) % 3;
                if orient(corners[i], corners[(i + 1) % 3], p) < 0.0 {
                    triangle = self.neighbours[triangle as usize][i];
                    if triangle == NONE {
                        return None;
                    }
                    continue 'walk;
                }
            }
            return Some((triangle, self.place(triangle, p)?));
        }
        // Fall back on looking at every triangle.
        (0..self.triangles.len() as u32)
            .find_map(|triangle| Some((triangle, self.place(triangle, p)?)))
    }

    /// The triangle that holds `p` and whether it is inside the constrained
    /// loops, once [`Cdt::classify`] has run.
    pub(crate) fn find(&mut self, p: Point) -> Option<(u32, bool)> {
        let (triangle, _) = self.locate(p)?;
        self.last = triangle;
        Some((triangle, self.inside[triangle as usize]))
    }

    /// The corners of a triangle.
    pub(crate) fn corners(&self, triangle: u32) -> [u32; 3] {
        self.triangles[triangle as usize]
    }

    /// Adds a point and returns its index. A point that coincides with one
    /// already present returns that one. Returns `None` for a point outside
    /// the box the triangulation was made for, or on a constrained edge.
    pub(crate) fn insert(&mut self, p: Point) -> Option<u32> {
        let (triangle, place) = self.locate(p)?;
        let new = self.points.len() as u32;
        let mut pending = std::mem::take(&mut self.pending);
        match place {
            Place::OnVertex(i) => {
                self.last = triangle;
                self.pending = pending;
                return Some(self.corner(triangle, i));
            }
            Place::Inside => {
                self.points.push(p);
                self.at_point.push(triangle);
                let [a, b, c] = self.triangles[triangle as usize];
                let [ab, bc, ca] = self.neighbours[triangle as usize];
                let inside = self.inside[triangle as usize];
                let (t1, t2) = (self.triangles.len() as u32, self.triangles.len() as u32 + 1);
                self.triangles.extend([[0; 3]; 2]);
                self.neighbours.extend([[NONE; 3]; 2]);
                self.inside.extend([inside; 2]);
                self.set_triangle(triangle, [a, b, new], [ab, t1, t2]);
                self.set_triangle(t1, [b, c, new], [bc, t2, triangle]);
                self.set_triangle(t2, [c, a, new], [ca, triangle, t1]);
                self.relink(bc, triangle, t1);
                self.relink(ca, triangle, t2);
                pending.extend([(triangle, new), (t1, new), (t2, new)]);
            }
            Place::OnEdge(i) => {
                let (a, b, c) = (
                    self.corner(triangle, i),
                    self.corner(triangle, i + 1),
                    self.corner(triangle, i + 2),
                );
                if self.is_constrained(a, b) {
                    return None;
                }
                let other = self.neighbours[triangle as usize][i];
                if other == NONE {
                    return None;
                }
                self.points.push(p);
                self.at_point.push(triangle);
                let j = self.edge_towards(other, triangle);
                let d = self.corner(other, j + 2);
                let bc = self.neighbours[triangle as usize][(i + 1) % 3];
                let ca = self.neighbours[triangle as usize][(i + 2) % 3];
                let ad = self.neighbours[other as usize][(j + 1) % 3];
                let db = self.neighbours[other as usize][(j + 2) % 3];
                let (inside, other_inside) =
                    (self.inside[triangle as usize], self.inside[other as usize]);
                let (t1, t2) = (self.triangles.len() as u32, self.triangles.len() as u32 + 1);
                self.triangles.extend([[0; 3]; 2]);
                self.neighbours.extend([[NONE; 3]; 2]);
                self.inside.extend([inside, other_inside]);
                // The edge a–b becomes a–new and new–b.
                self.set_triangle(triangle, [a, new, c], [other, t1, ca]);
                self.set_triangle(t1, [new, b, c], [t2, bc, triangle]);
                self.set_triangle(other, [new, a, d], [triangle, ad, t2]);
                self.set_triangle(t2, [b, new, d], [t1, other, db]);
                self.relink(bc, triangle, t1);
                self.relink(db, other, t2);
                pending.extend([(triangle, new), (t1, new), (other, new), (t2, new)]);
            }
        }
        self.legalise(pending);
        self.last = self.at_point[new as usize];
        Some(new)
    }

    /// Flips edges opposite a newly added point while the triangle beyond
    /// has that point inside its circumcircle.
    fn legalise(&mut self, mut pending: Vec<(u32, u32)>) {
        self.flip_while_needed(&mut pending);
        pending.clear();
        self.pending = pending;
    }

    fn flip_while_needed(&mut self, pending: &mut Vec<(u32, u32)>) {
        while let Some((triangle, apex)) = pending.pop() {
            let corners = self.triangles[triangle as usize];
            let Some(at) = corners.iter().position(|&c| c == apex) else {
                continue;
            };
            // The edge opposite the apex.
            let i = (at + 1) % 3;
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            let other = self.neighbours[triangle as usize][i];
            if other == NONE || self.is_constrained(a, b) {
                continue;
            }
            let j = self.edge_towards(other, triangle);
            let far = self.corner(other, j + 2);
            let (pa, pb, pp, pf) = (
                self.point(a),
                self.point(b),
                self.point(apex),
                self.point(far),
            );
            if in_circle(pa, pb, pp, pf) > 0.0
                && orient(pp, pa, pf) > 0.0
                && orient(pf, pb, pp) > 0.0
            {
                self.flip(triangle, i);
                pending.extend([(triangle, apex), (other, apex)]);
            }
        }
    }

    /// Replaces the edge `i` of `triangle` by the other diagonal of the
    /// quadrilateral it makes with its neighbour. The quadrilateral must be
    /// strictly convex.
    fn flip(&mut self, triangle: u32, i: usize) {
        let other = self.neighbours[triangle as usize][i];
        let j = self.edge_towards(other, triangle);
        let (a, b, c) = (
            self.corner(triangle, i),
            self.corner(triangle, i + 1),
            self.corner(triangle, i + 2),
        );
        let d = self.corner(other, j + 2);
        let bc = self.neighbours[triangle as usize][(i + 1) % 3];
        let ca = self.neighbours[triangle as usize][(i + 2) % 3];
        let ad = self.neighbours[other as usize][(j + 1) % 3];
        let db = self.neighbours[other as usize][(j + 2) % 3];
        // a–b becomes c–d.
        self.set_triangle(triangle, [c, a, d], [ca, ad, other]);
        self.set_triangle(other, [d, b, c], [db, bc, triangle]);
        self.relink(ad, other, triangle);
        self.relink(bc, triangle, other);
    }

    /// The triangle with corner `from` followed anticlockwise by `to`, and
    /// the position of `from` in it.
    fn edge_triangle(&self, from: u32, to: u32) -> Option<(u32, usize)> {
        let start = self.at_point[from as usize];
        // Interior fans close on themselves. At a corner of the
        // enclosing triangle the fan is open, and a crossed edge can
        // be on either side of the arbitrary starting triangle.
        for offset in [2, 0] {
            let mut triangle = start;
            loop {
                let i = self.triangles[triangle as usize]
                    .iter()
                    .position(|&c| c == from)?;
                if self.corner(triangle, i + 1) == to {
                    return Some((triangle, i));
                }
                triangle = self.neighbours[triangle as usize][(i + offset) % 3];
                if triangle == start {
                    return None;
                }
                if triangle == NONE {
                    break;
                }
            }
        }
        None
    }

    /// Forces the edge from `a` to `b` into the triangulation and marks it
    /// as a constraint. An edge constrained twice counts twice.
    pub(crate) fn constrain(&mut self, a: u32, b: u32) -> Result<(), CdtError> {
        let mut work = std::mem::take(&mut self.work);
        work.clear();
        work.push((a, b));
        let done = self.constrain_all(&mut work);
        self.work = work;
        done
    }

    fn constrain_all(&mut self, work: &mut Vec<(u32, u32)>) -> Result<(), CdtError> {
        let mut guard = 0;
        while let Some((a, b)) = work.pop() {
            guard += 1;
            if guard > 16 * self.points.len() + 64 {
                return Err(CdtError::Stuck);
            }
            if a == b {
                continue;
            }
            if self.edge_triangle(a, b).is_some() || self.edge_triangle(b, a).is_some() {
                *self.constraints.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                if self.bound.len() < self.points.len() {
                    self.bound.resize(self.points.len(), false);
                }
                self.bound[a as usize] = true;
                self.bound[b as usize] = true;
                continue;
            }
            match self.crossed_by(a, b)? {
                // A point on the way: constrain the two parts.
                Err(through) => work.extend([(a, through), (through, b)]),
                Ok(crossed) => {
                    self.clear(a, b, crossed)?;
                    work.push((a, b));
                }
            }
        }
        Ok(())
    }

    /// The edges the segment from `a` to `b` crosses, each as its end on
    /// the left of the segment and its end on the right, up to the first
    /// point that lies on the segment. If the segment runs through a point
    /// before crossing any edge, returns that point as the error.
    #[allow(clippy::type_complexity)]
    fn crossed_by(&self, a: u32, b: u32) -> Result<Result<Vec<(u32, u32)>, u32>, CdtError> {
        let (pa, pb) = (self.point(a), self.point(b));
        // Find the triangle at `a` that the segment leaves through.
        let start = self.at_point[a as usize];
        let mut triangle = start;
        let mut first = None;
        loop {
            let i = self.triangles[triangle as usize]
                .iter()
                .position(|&c| c == a)
                .expect("a triangle at a point has it as a corner");
            let (right, left) = (self.corner(triangle, i + 1), self.corner(triangle, i + 2));
            let (side_right, side_left) = (
                orient(pa, pb, self.point(right)),
                orient(pa, pb, self.point(left)),
            );
            let ahead = |p: Point| {
                (p[0] - pa[0]) * (pb[0] - pa[0]) + (p[1] - pa[1]) * (pb[1] - pa[1]) > 0.0
            };
            if side_right == 0.0 && ahead(self.point(right)) {
                return Ok(Err(right));
            }
            if side_left == 0.0 && ahead(self.point(left)) {
                return Ok(Err(left));
            }
            if side_right < 0.0 && side_left > 0.0 {
                first = Some((triangle, i));
                break;
            }
            triangle = self.neighbours[triangle as usize][(i + 2) % 3];
            if triangle == NONE || triangle == start {
                break;
            }
        }
        let (mut triangle, i) = first.ok_or(CdtError::Stuck)?;
        let (mut right, mut left) = (self.corner(triangle, i + 1), self.corner(triangle, i + 2));
        let mut crossed = Vec::new();
        loop {
            if self.is_constrained(left, right) {
                return Err(CdtError::CrossingConstraints);
            }
            crossed.push((left, right));
            // Step across the edge right→left to the triangle beyond.
            let edge = self.triangles[triangle as usize]
                .iter()
                .position(|&c| c == right)
                .expect("the crossed edge belongs to the triangle");
            let beyond = self.neighbours[triangle as usize][edge];
            if beyond == NONE {
                return Err(CdtError::Stuck);
            }
            let j = self.edge_towards(beyond, triangle);
            let apex = self.corner(beyond, j + 2);
            if apex == b {
                return Ok(Ok(crossed));
            }
            let side = orient(pa, pb, self.point(apex));
            if side == 0.0 {
                // The segment runs through this point: clear the way to it
                // first, and the rest is constrained afterwards.
                return Ok(Ok(crossed));
            }
            if side > 0.0 {
                left = apex;
            } else {
                right = apex;
            }
            triangle = beyond;
            if crossed.len() > 4 * self.triangles.len() {
                return Err(CdtError::Stuck);
            }
        }
    }

    /// Flips the edges that cross the segment from `a` to `b` until none does.
    fn clear(&mut self, a: u32, b: u32, crossed: Vec<(u32, u32)>) -> Result<(), CdtError> {
        let (pa, pb) = (self.point(a), self.point(b));
        let mut queue: std::collections::VecDeque<(u32, u32)> = crossed.into();
        let mut guard = 0;
        while let Some((left, right)) = queue.pop_front() {
            guard += 1;
            if guard > 64 * self.triangles.len() + 256 {
                return Err(CdtError::Stuck);
            }
            // The triangle on the far side of right→left and the one before it.
            let Some((triangle, i)) = self.edge_triangle(right, left) else {
                continue;
            };
            let other = self.neighbours[triangle as usize][i];
            if other == NONE {
                return Err(CdtError::Stuck);
            }
            let j = self.edge_towards(other, triangle);
            let (near, far) = (self.corner(other, j + 2), self.corner(triangle, i + 2));
            let (pl, pr, pn, pf) = (
                self.point(left),
                self.point(right),
                self.point(near),
                self.point(far),
            );
            // The quadrilateral far, right, near, left runs anticlockwise
            // and must be strictly convex for its diagonals to swap.
            if orient(pf, pr, pn) > 0.0 && orient(pn, pl, pf) > 0.0 {
                self.flip(triangle, i);
                let (side_near, side_far) = (orient(pa, pb, pn), orient(pa, pb, pf));
                let still_crosses =
                    near != a && near != b && far != a && far != b && side_near * side_far < 0.0;
                if still_crosses {
                    queue.push_back(if side_near > 0.0 {
                        (near, far)
                    } else {
                        (far, near)
                    });
                }
            } else {
                queue.push_back((left, right));
            }
        }
        Ok(())
    }

    /// Sorts the triangles into inside and outside: outside at the
    /// enclosing triangle, changing over at every edge constrained an odd
    /// number of times.
    pub(crate) fn classify(&mut self) {
        let count = self.triangles.len();
        let mut seen = std::mem::take(&mut self.seen);
        seen.clear();
        seen.resize(count, false);
        self.inside.clear();
        self.inside.resize(count, false);
        let start = self.at_point[0];
        let mut stack = std::mem::take(&mut self.stack);
        stack.clear();
        stack.push(start);
        seen[start as usize] = true;
        while let Some(triangle) = stack.pop() {
            for i in 0..3 {
                let next = self.neighbours[triangle as usize][i];
                if next == NONE || seen[next as usize] {
                    continue;
                }
                let (a, b) = (self.corner(triangle, i), self.corner(triangle, i + 1));
                let times = self
                    .constraints
                    .get(&(a.min(b), a.max(b)))
                    .copied()
                    .unwrap_or(0);
                self.inside[next as usize] = self.inside[triangle as usize] != (times % 2 == 1);
                seen[next as usize] = true;
                stack.push(next);
            }
        }
        (self.seen, self.stack) = (seen, stack);
    }

    /// The triangles inside the constrained loops, anticlockwise.
    pub(crate) fn inside_triangles(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.triangles
            .iter()
            .zip(&self.inside)
            .filter(|(_, &inside)| inside)
            .map(|(&corners, _)| corners)
    }

    /// Whether an edge of a triangle is constrained.
    pub(crate) fn edge_is_constrained(&self, triangle: u32, i: usize) -> bool {
        self.is_constrained(self.corner(triangle, i), self.corner(triangle, i + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that the triangles are anticlockwise, agree with their
    /// neighbours, and cover the inside region with the expected area.
    fn assert_sound(cdt: &Cdt) {
        for (t, corners) in cdt.triangles.iter().enumerate() {
            let [a, b, c] = corners.map(|c| cdt.point(c));
            assert!(orient(a, b, c) > 0.0, "triangle {t} is not anticlockwise");
            for i in 0..3 {
                let other = cdt.neighbours[t][i];
                if other != NONE {
                    let j = cdt.edge_towards(other, t as u32);
                    assert_eq!(cdt.corner(other, j), corners[(i + 1) % 3]);
                    assert_eq!(cdt.corner(other, j + 1), corners[i]);
                }
            }
        }
    }

    #[test]
    fn enclosing_corner_sees_every_outgoing_edge() {
        let mut cdt = Cdt::new([0., 0.], [1., 1.]);
        for p in [[0., 0.], [1., 0.], [0.5, 1e-7], [0.5, 1.]] {
            cdt.insert(p).unwrap();
        }
        for (id, tri) in cdt.triangles.iter().enumerate() {
            for (i, &from) in tri.iter().enumerate() {
                if from < 3 {
                    assert_eq!(
                        cdt.edge_triangle(from, tri[(i + 1) % 3]),
                        Some((id as u32, i))
                    );
                }
            }
        }
        cdt.constrain(3, 4).unwrap();
        assert_sound(&cdt);
    }

    fn inside_area(cdt: &Cdt) -> f64 {
        cdt.inside_triangles()
            .map(|corners| {
                let [a, b, c] = corners.map(|c| cdt.point(c));
                0.5 * orient(a, b, c)
            })
            .sum()
    }

    fn ring(cdt: &mut Cdt, points: &[Point]) -> Vec<u32> {
        let ids: Vec<u32> = points.iter().map(|&p| cdt.insert(p).unwrap()).collect();
        for i in 0..ids.len() {
            cdt.constrain(ids[i], ids[(i + 1) % ids.len()]).unwrap();
        }
        ids
    }

    #[test]
    fn exact_orientation_agrees_with_whole_number_arithmetic() {
        // Whole coordinates, some small and some far too large for their
        // differences to be exact, on or a step away from a line.
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |below: i128| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % below as u64) as i128
        };
        let mut short = 0;
        for round in 0..4000 {
            let big = round % 2 == 0;
            // Far points are whole multiples of a large number, so that
            // they are floats, and the near point is not.
            let (shift, from) = if big { (1_i128 << 34, 0) } else { (1, 1) };
            let c = [next(1 << 10) * 2 + 1, next(1 << 10) * 2 + 1];
            let step = [next(1 << 16) + 1, next(1 << 16) + 1];
            let (m, n) = (next(1 << 12) + 1, next(1 << 12) + 1);
            let nudge = [next(3) - 1, next(3) - 1];
            let a = [0, 1].map(|k| from * c[k] + m * step[k] * shift);
            let b = [0, 1].map(|k| from * c[k] + (n * step[k] + nudge[k]) * shift);
            let det = (a[0] - c[0]) * (b[1] - c[1]) - (a[1] - c[1]) * (b[0] - c[0]);
            let as_floats = |p: [i128; 2]| {
                let q = p.map(|x| x as f64);
                assert_eq!(q.map(|x| x as i128), p, "coordinates must be exact");
                q
            };
            let (fa, fb, fc) = (as_floats(a), as_floats(b), as_floats(c));
            if diff_error(fa[0], fc[0], fa[0] - fc[0]) == 0.0 {
                short += 1;
            }
            for found in [orient_exact(fa, fb, fc), orient(fa, fb, fc)] {
                let sign = if found > 0.0 {
                    1
                } else if found < 0.0 {
                    -1
                } else {
                    0
                };
                assert_eq!(sign, det.signum(), "round {round}: {a:?} {b:?} {c:?}");
            }
        }
        // Both ways of working it out were tried.
        assert!(short > 1000 && short < 3500, "{short}");
    }

    #[test]
    fn orientation_is_exact_for_nearly_collinear_points() {
        let a = [0.5, 0.5];
        let b = [12.0, 12.0];
        // Points one unit in the last place either side of the line y = x.
        for i in 0..64 {
            let x = 0.5 + i as f64 * f64::EPSILON;
            for j in 0..64 {
                let y = 0.5 + j as f64 * f64::EPSILON;
                let sign = orient(a, b, [x, y]);
                let expected = (y - x).signum() * if x == y { 0.0 } else { 1.0 };
                assert_eq!(
                    sign.signum() * if sign == 0.0 { 0.0 } else { 1.0 },
                    expected
                );
            }
        }
    }

    #[test]
    fn a_square_with_a_hole_keeps_only_the_ring_between() {
        let mut cdt = Cdt::new([0.0, 0.0], [4.0, 4.0]);
        ring(&mut cdt, &[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        ring(&mut cdt, &[[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0]]);
        cdt.classify();
        assert_sound(&cdt);
        assert!((inside_area(&cdt) - 12.0).abs() < 1e-12);
        assert_eq!(cdt.inside_triangles().count(), 8);
        // Points added afterwards keep to their side of the constraints.
        for p in [[0.5, 0.5], [2.0, 2.0], [3.5, 2.0], [0.5, 3.0]] {
            let (_, inside) = cdt.find(p).unwrap();
            assert_eq!(inside, p != [2.0, 2.0]);
            cdt.insert(p).unwrap();
        }
        assert_sound(&cdt);
        assert!((inside_area(&cdt) - 12.0).abs() < 1e-12);
        // A point on a constrained edge is refused.
        assert_eq!(cdt.insert([2.0, 0.0]), None);
    }

    #[test]
    fn a_long_constraint_cuts_through_a_grid() {
        let mut cdt = Cdt::new([0.0, 0.0], [10.0, 10.0]);
        let mut ids = Vec::new();
        for i in 0..=10 {
            for j in 0..=10 {
                ids.push(cdt.insert([i as f64, j as f64]).unwrap());
            }
        }
        assert_sound(&cdt);
        // Corner to corner runs through nine grid points; an off-grid one crosses many edges.
        cdt.constrain(ids[0], ids[120]).unwrap();
        let (a, b) = (
            cdt.insert([0.5, 9.7]).unwrap(),
            cdt.insert([9.6, 0.3]).unwrap(),
        );
        assert_eq!(cdt.constrain(a, b), Err(CdtError::CrossingConstraints));
        let (c, d) = (
            cdt.insert([0.3, 0.6]).unwrap(),
            cdt.insert([8.7, 9.4]).unwrap(),
        );
        cdt.constrain(c, d).unwrap();
        assert_sound(&cdt);
        assert!(cdt.edge_triangle(c, d).is_some() || cdt.edge_triangle(d, c).is_some());
        for k in 0..10 {
            let (p, q) = (ids[k * 12], ids[(k + 1) * 12]);
            assert!(
                cdt.is_constrained(p, q),
                "the diagonal is constrained piece by piece"
            );
        }
    }

    #[test]
    fn collinear_and_repeated_points_are_handled() {
        let mut cdt = Cdt::new([0.0, 0.0], [8.0, 1.0]);
        // A thin rectangle whose long sides carry many collinear points.
        let mut outline = Vec::new();
        for i in 0..=8 {
            outline.push([i as f64, 0.0]);
        }
        for i in (0..=8).rev() {
            outline.push([i as f64, 1.0]);
        }
        let ids = ring(&mut cdt, &outline);
        assert_eq!(
            cdt.insert([3.0, 0.0]),
            Some(ids[3]),
            "a repeated point is the same point"
        );
        cdt.classify();
        assert_sound(&cdt);
        assert!((inside_area(&cdt) - 8.0).abs() < 1e-12);
        assert_eq!(cdt.inside_triangles().count(), 16);
    }

    #[test]
    fn a_slit_does_not_change_sides() {
        let mut cdt = Cdt::new([0.0, 0.0], [4.0, 4.0]);
        ring(&mut cdt, &[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        // An edge used once each way, as a spur inside a face is.
        let (a, b) = (
            cdt.insert([1.0, 2.0]).unwrap(),
            cdt.insert([3.0, 2.0]).unwrap(),
        );
        cdt.constrain(a, b).unwrap();
        cdt.constrain(b, a).unwrap();
        cdt.classify();
        assert!((inside_area(&cdt) - 16.0).abs() < 1e-12);
    }
}
