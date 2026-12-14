//! Independent oracle for regularized booleans on axis-aligned blocks.
//! Cut the input extents into at most 27 rectangular cells and emit only
//! exposed faces, without relying on the production intersection algorithm.
use crate::{planar::Shell, Error, Result};
use openkernel_math::Vec3;
use openkernel_topo::Body;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Union,
    Intersection,
    Difference,
}

type Cell = [usize; 3];
type Bounds = [[f64; 2]; 3];

fn bounds(s: &Shell) -> Result<Bounds> {
    if s.points.len() != 8 || s.faces.len() != 6 || s.faces.iter().any(|f| f.len() != 4) {
        return Err(Error::Unsupported("requires blocks"));
    }
    let mut ranges = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
    for p in &s.points {
        for (k, limits) in ranges.iter_mut().enumerate() {
            limits[0] = limits[0].min(p[k]);
            limits[1] = limits[1].max(p[k]);
        }
    }
    let mut corners = BTreeSet::new();
    for p in &s.points {
        let mut corner = 0;
        for k in 0..3 {
            if p[k] == ranges[k][1] {
                corner |= 1 << k
            } else if p[k] != ranges[k][0] {
                return Err(Error::Unsupported("axis-aligned blocks only"));
            }
        }
        corners.insert(corner);
    }
    if corners.len() != 8 {
        return Err(Error::Invalid("duplicate corners"));
    }
    if s.faces
        .iter()
        .any(|face| !(0..3).any(|k| face.iter().all(|&i| s.points[i][k] == s.points[face[0]][k])))
    {
        return Err(Error::Invalid("non-rectangular box"));
    }
    Ok(ranges)
}

fn neighbor(mut c: Cell, k: usize, high: bool) -> Option<Cell> {
    c[k] = if high { c[k] + 1 } else { c[k].checked_sub(1)? };
    Some(c)
}
fn component(seed: Cell, remaining: &mut BTreeSet<Cell>) -> BTreeSet<Cell> {
    let mut found = BTreeSet::new();
    let mut stack = vec![seed];
    while let Some(c) = stack.pop() {
        if !remaining.remove(&c) {
            continue;
        }
        found.insert(c);
        for k in 0..3 {
            for side in [false, true] {
                if let Some(n) = neighbor(c, k, side) {
                    stack.push(n);
                }
            }
        }
    }
    found
}

/// Each connected result is a checked B-rep. Nearby corresponding input
/// planes are aligned to their midpoint. Thin or ambiguous features are
/// rejected instead of classifying a collapsed cell. Strict containment in subtraction
/// gives a separate void region and inward-facing inner boundary.
pub fn regularized(a: &Body, b: &Body, op: Operation, epsilon: f64) -> Result<Vec<Body>> {
    if !epsilon.is_finite() || epsilon < 0. {
        return Err(Error::Invalid("tolerance"));
    }
    let (mut left, right) = (Shell::read(a)?, Shell::read(b)?);
    let linear = left.linear.max(right.linear);
    let epsilon = epsilon.max(linear);
    let mut inputs = [bounds(&left)?, bounds(&right)?];
    let mut axes: [Vec<f64>; 3] = Default::default();
    for (k, planes) in axes.iter_mut().enumerate() {
        if inputs.iter().any(|r| r[k][1] - r[k][0] <= 2. * epsilon) {
            return Err(Error::Invalid("thin box"));
        }
        for i in 0..2 {
            for j in 0..2 {
                let (x, y) = (inputs[0][k][i], inputs[1][k][j]);
                if (x - y).abs() <= epsilon {
                    let mid = x + (y - x) * 0.5;
                    inputs[0][k][i] = mid;
                    inputs[1][k][j] = mid;
                }
            }
        }
        planes.extend(inputs[0][k]);
        planes.extend(inputs[1][k]);
        planes.sort_by(f64::total_cmp);
        planes.dedup();
    }
    if matches!(op, Operation::Difference)
        && (0..3).all(|k| inputs[0][k][0] < inputs[1][k][0] && inputs[1][k][1] < inputs[0][k][1])
    {
        left.linear = linear;
        left.size = left.size.max(right.size);
        return Ok(vec![left.build_with_void(Some(right))?]);
    }
    let mut occupied = BTreeSet::new();
    for i in 0..axes[0].len() - 1 {
        for j in 0..axes[1].len() - 1 {
            for k in 0..axes[2].len() - 1 {
                let cell = [i, j, k];
                let [l, r] = inputs.map(|bounds| {
                    (0..3).all(|d| {
                        axes[d][cell[d]] >= bounds[d][0] && axes[d][cell[d] + 1] <= bounds[d][1]
                    })
                });
                if match op {
                    Operation::Union => l || r,
                    Operation::Intersection => l && r,
                    Operation::Difference => l && !r,
                } {
                    occupied.insert(cell);
                }
            }
        }
    }
    let mut out = vec![];
    while let Some(&seed) = occupied.first() {
        let cells = component(seed, &mut occupied);
        let mut mesh = Shell {
            linear,
            size: left.size.max(right.size),
            ..Default::default()
        };
        let mut ids = BTreeMap::new();
        for &c in &cells {
            for d in 0..3 {
                for high in [false, true] {
                    if neighbor(c, d, high).is_some_and(|n| cells.contains(&n)) {
                        continue;
                    }
                    let mut face = Vec::new();
                    for (u, v) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                        let mut p = c;
                        p[d] += usize::from(high);
                        p[(d + 1) % 3] += u;
                        p[(d + 2) % 3] += v;
                        face.push(*ids.entry(p).or_insert_with(|| {
                            mesh.points.push(Vec3::new(
                                axes[0][p[0]],
                                axes[1][p[1]],
                                axes[2][p[2]],
                            ));
                            mesh.points.len() - 1
                        }));
                    }
                    if !high {
                        face.reverse()
                    }
                    mesh.faces.push(face);
                }
            }
        }
        out.push(mesh.build()?);
    }
    Ok(out)
}

/// Reference intersection of two cubes of side 2. Centres at Z and
/// 2Z, with the second turned 45 degrees around Z. The common section
/// satisfies |x|≤1, |y|≤1, |x|+|y|≤sqrt(2). No coincident faces.
pub fn octagonal_overlap() -> crate::spherical::Expected {
    let h = std::f64::consts::SQRT_2 - 1.;
    let ring = [
        (1., -h),
        (1., h),
        (h, 1.),
        (-h, 1.),
        (-1., h),
        (-1., -h),
        (-h, -1.),
        (h, -1.),
    ];
    let mut mesh = Shell::default();
    for z in [1., 2.] {
        mesh.points.extend(ring.map(|(x, y)| Vec3::new(x, y, z)));
    }
    mesh.faces.push((0..8).rev().collect());
    mesh.faces.push((8..16).collect());
    for i in 0..8 {
        let j = (i + 1) % 8;
        mesh.faces.push(vec![i, j, j + 8, i + 8]);
    }
    // A regular octagon with apothem one has area half the perimeter.
    crate::spherical::Expected {
        body: mesh.build().unwrap(),
        area: 32. * h,
        volume: 8. * h,
    }
}
