//! Global intersections of a body's faceted surface, including within one face.
use super::{bad, Body, ModelError};
use openkernel_math::Vec3;
use openkernel_topo::FaceId;
use std::collections::HashSet;

/// One witness for a pair of faces; equal ids mean a face intersects itself.
#[derive(Clone, Debug)]
pub struct SurfaceIntersection {
    pub faces: [FaceId; 2],
    pub point: Vec3,
}
/// A global screen of the mesh generated at `chord`. An empty report is not
/// a certificate for continuous surfaces: sub-chord contacts may be missed,
/// and chord crossings near tangencies may be false positives. Shared mesh
/// vertices/edges are excluded only at their actual common geometry.
#[derive(Clone, Debug)]
pub struct SurfaceIntersectionReport {
    pub chord: f64,
    pub triangles: usize,
    pub candidate_pairs: usize,
    pub intersections: Vec<SurfaceIntersection>,
}

/// Search all nonlocal triangle pairs, including triangles of the same face.
/// Reports proper crossings, disconnected touches and coplanar overlaps.
/// One witness is returned per face pair. No input geometry is changed.
pub fn sheet_self_intersections(
    body: &Body,
    chord: f64,
) -> Result<SurfaceIntersectionReport, ModelError> {
    if !chord.is_finite() || chord <= 0. || !openkernel_topo::check(body).is_empty() {
        return Err(bad(
            "intersection screen needs valid geometry and positive chord",
        ));
    }
    let mesh = crate::tessellate(body, &crate::FacetOptions::new(chord, std::f64::consts::PI))
        .map_err(|_| bad("cannot tessellate intersection screen"))?;
    let mut report = SurfaceIntersectionReport {
        chord,
        triangles: mesh.triangles.len(),
        candidate_pairs: 0,
        intersections: Vec::new(),
    };
    let eps = body.res_linear().max(chord * 1e-8);
    let bounds: Vec<_> = mesh
        .triangles
        .iter()
        .map(|t| Bounds::points(t.map(|i| mesh.points[i as usize])))
        .collect();
    if bounds.is_empty() {
        return Ok(report);
    }
    let tree = Tree::build((0..bounds.len()).collect(), &bounds);
    let mut found = HashSet::new();
    tree.pairs(&tree, true, eps, &mut |i, j| {
        let (a, b) = (mesh.triangles[i], mesh.triangles[j]);
        let faces = if mesh.faces[i].index() <= mesh.faces[j].index() {
            [mesh.faces[i], mesh.faces[j]]
        } else {
            [mesh.faces[j], mesh.faces[i]]
        };
        if found.contains(&(faces[0].index(), faces[1].index())) {
            return;
        }
        report.candidate_pairs += 1;
        let pa = a.map(|k| mesh.points[k as usize]);
        let pb = b.map(|k| mesh.points[k as usize]);
        let Some(point) = crossing(pa, pb, eps) else {
            return;
        };
        let common: Vec<_> = a
            .iter()
            .filter(|k| b.contains(k))
            .map(|&k| mesh.points[k as usize])
            .collect();
        let shared = match common.as_slice() {
            [v] => point.distance(*v) <= eps * 4.,
            [a, b] => {
                let d = *b - *a;
                let t = ((point - *a).dot(d) / d.norm_squared()).clamp(0., 1.);
                point.distance(*a + d * t) <= eps * 4.
            }
            _ => false,
        };
        if !shared {
            found.insert((faces[0].index(), faces[1].index()));
            report
                .intersections
                .push(SurfaceIntersection { faces, point });
        }
    });
    report
        .intersections
        .sort_by_key(|p| (p.faces[0].index(), p.faces[1].index()));
    Ok(report)
}
#[derive(Clone, Copy)]
struct Bounds {
    low: Vec3,
    high: Vec3,
}
impl Bounds {
    fn points(p: [Vec3; 3]) -> Self {
        let mut b = Self {
            low: p[0],
            high: p[0],
        };
        for q in &p[1..] {
            b = b.union(Self { low: *q, high: *q });
        }
        b
    }
    fn union(self, b: Self) -> Self {
        Self {
            low: Vec3::new(
                self.low.x.min(b.low.x),
                self.low.y.min(b.low.y),
                self.low.z.min(b.low.z),
            ),
            high: Vec3::new(
                self.high.x.max(b.high.x),
                self.high.y.max(b.high.y),
                self.high.z.max(b.high.z),
            ),
        }
    }
    fn overlaps(self, b: Self, e: f64) -> bool {
        self.low.x <= b.high.x + e
            && b.low.x <= self.high.x + e
            && self.low.y <= b.high.y + e
            && b.low.y <= self.high.y + e
            && self.low.z <= b.high.z + e
            && b.low.z <= self.high.z + e
    }
}
struct Tree {
    bounds: Bounds,
    indices: Vec<usize>,
    children: Option<Box<[Tree; 2]>>,
}
impl Tree {
    fn build(mut ids: Vec<usize>, bounds: &[Bounds]) -> Self {
        let bbox = ids
            .iter()
            .skip(1)
            .fold(bounds[ids[0]], |a, &i| a.union(bounds[i]));
        if ids.len() <= 8 {
            return Self {
                bounds: bbox,
                indices: ids,
                children: None,
            };
        }
        let d = bbox.high - bbox.low;
        let axis = if d.x >= d.y && d.x >= d.z {
            Vec3::X
        } else if d.y >= d.z {
            Vec3::Y
        } else {
            Vec3::Z
        };
        ids.sort_by(|&a, &b| {
            (bounds[a].low + bounds[a].high)
                .dot(axis)
                .total_cmp(&(bounds[b].low + bounds[b].high).dot(axis))
        });
        let right = ids.split_off(ids.len() / 2);
        Self {
            bounds: bbox,
            indices: Vec::new(),
            children: Some(Box::new([
                Self::build(ids, bounds),
                Self::build(right, bounds),
            ])),
        }
    }
    fn pairs(&self, other: &Self, same: bool, eps: f64, visit: &mut impl FnMut(usize, usize)) {
        if !self.bounds.overlaps(other.bounds, eps) {
            return;
        }
        match (&self.children, &other.children) {
            (Some(a), Some(_)) if same => {
                a[0].pairs(&a[0], true, eps, visit);
                a[0].pairs(&a[1], false, eps, visit);
                a[1].pairs(&a[1], true, eps, visit);
            }
            (Some(a), _) => {
                a[0].pairs(other, false, eps, visit);
                a[1].pairs(other, false, eps, visit);
            }
            (_, Some(b)) => {
                self.pairs(&b[0], false, eps, visit);
                self.pairs(&b[1], false, eps, visit);
            }
            _ => {
                for &i in &self.indices {
                    for &j in &other.indices {
                        if !same || i < j {
                            visit(i, j);
                        }
                    }
                }
            }
        }
    }
}
fn inside(p: Vec3, t: [Vec3; 3], n: Vec3, eps: f64) -> bool {
    (0..3).all(|i| {
        let e = t[(i + 1) % 3] - t[i];
        e.cross(p - t[i]).dot(n) >= -eps * e.norm()
    })
}
fn crossing(a: [Vec3; 3], b: [Vec3; 3], eps: f64) -> Option<Vec3> {
    let na = (a[1] - a[0]).cross(a[2] - a[0]).normalized()?;
    let nb = (b[1] - b[0]).cross(b[2] - b[0]).normalized()?;
    let da = a.map(|p| (p - b[0]).dot(nb));
    let db = b.map(|p| (p - a[0]).dot(na));
    if [da, db]
        .iter()
        .any(|d| d.iter().all(|&x| x > eps) || d.iter().all(|&x| x < -eps))
    {
        return None;
    }
    let mut points = Vec::new();
    if na.cross(nb).norm() < 1e-10 && da.iter().all(|x| x.abs() <= eps) {
        points.extend(a);
        for i in 0..3 {
            let edge = b[(i + 1) % 3] - b[i];
            let old = std::mem::take(&mut points);
            for k in 0..old.len() {
                let (p, q) = (old[k], old[(k + 1) % old.len()]);
                let x = edge.cross(p - b[i]).dot(nb);
                let y = edge.cross(q - b[i]).dot(nb);
                let pin = x >= -eps * edge.norm();
                let qin = y >= -eps * edge.norm();
                if pin {
                    points.push(p);
                }
                if pin != qin && (x - y).abs() > f64::MIN_POSITIVE {
                    points.push(p + (q - p) * (x / (x - y)).clamp(0., 1.));
                }
            }
            if points.is_empty() {
                return None;
            }
        }
    } else {
        for (from, to, n) in [(a, b, nb), (b, a, na)] {
            for i in 0..3 {
                let p = from[i];
                let q = from[(i + 1) % 3];
                let x = (p - to[0]).dot(n);
                let y = (q - to[0]).dot(n);
                if x.abs() <= eps && inside(p, to, n, eps) {
                    points.push(p);
                }
                if (x > 0. && y < 0.) || (x < 0. && y > 0.) {
                    let r = p + (q - p) * (x / (x - y));
                    if inside(r, to, n, eps) {
                        points.push(r);
                    }
                }
            }
        }
    }
    (!points.is_empty())
        .then(|| points.iter().copied().fold(Vec3::ZERO, |a, b| a + b) / points.len() as f64)
}

/// Thicken only if both the input and output pass the global faceted screen.
/// `chord` controls the approximation; this does not certify continuous surfaces.
pub fn thicken_sheet_checked(sheet: &Body, distance: f64, chord: f64) -> Result<Body, ModelError> {
    if !sheet_self_intersections(sheet, chord)?
        .intersections
        .is_empty()
    {
        return Err(bad("faceted input self-intersection"));
    }
    let result = super::thicken_sheet(sheet, distance)?;
    if !sheet_self_intersections(&result, chord)?
        .intersections
        .is_empty()
    {
        return Err(bad("faceted thickened self-intersection"));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coplanar_overlap_and_disconnected_touch_are_found() {
        let a = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let b = a.map(|p| p + Vec3::new(0.2, 0.2, 0.));
        assert!(crossing(a, b, 1e-9).is_some());
        assert!(crossing(a, [b[2], b[1], b[0]], 1e-9).is_some());
        let touch = [Vec3::X, Vec3::new(2., 0., 1.), Vec3::new(2., 1., 1.)];
        assert!(crossing(a, touch, 1e-9).unwrap().distance(Vec3::X) < 1e-9);
        assert!(crossing(a, a.map(|p| p + Vec3::Z * 1e-3), 1e-9).is_none());
        assert!(crossing(a, a.map(|p| p + Vec3::X * 2.), 1e-9).is_none());
    }
}
