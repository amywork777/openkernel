//! Minimum-change polynomial hole patches constrained by incident face normals.
use super::{bad, Body, EdgeId, ModelError, Rail};
use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::Vec3;

fn bernstein(n: usize, t: f64) -> Vec<f64> {
    let mut b = vec![0.; n + 1];
    b[0] = 1.;
    for d in 1..=n {
        for i in (1..=d).rev() {
            b[i] = b[i - 1] * t + b[i] * (1. - t);
        }
        b[0] *= 1. - t;
    }
    b
}
fn basis(n: usize, t: f64) -> (Vec<f64>, Vec<f64>) {
    let b = bernstein(n, t);
    let lower = bernstein(n - 1, t);
    let d = (0..=n)
        .map(|i| {
            n as f64 * (if i > 0 { lower[i - 1] } else { 0. } - if i < n { lower[i] } else { 0. })
        })
        .collect();
    (b, d)
}
fn normal(rail: &Rail<'_>, t: f64) -> Option<Vec3> {
    let p = rail.parameter(t);
    let trace = crate::mass::parameter_trace(rail.curve, rail.surface, rail.body.res_linear());
    let uv = trace.as_ref().map_or_else(
        || rail.surface.parameters_of(rail.curve.point(p)),
        |c| c.uv(p),
    );
    rail.body.face_normal(rail.face, uv.0, uv.1)
}
struct Constraints {
    rows: Vec<(Vec<f64>, f64)>,
}
impl Constraints {
    fn add(&mut self, row: Vec<f64>, value: f64) {
        self.rows.push((row, value));
    }
    fn solve(mut self, n: usize) -> Result<Vec<f64>, ModelError> {
        let norm = |row: &[f64]| row.iter().map(|x| x * x).sum::<f64>().sqrt();
        for (row, rhs) in &mut self.rows {
            let length = norm(row);
            if length > 0. {
                for a in row {
                    *a /= length;
                }
                *rhs /= length;
            }
        }
        let mut basis = Vec::new();
        while !self.rows.is_empty() {
            // Pivot on the largest remaining independent equation. Processing
            // redundant edge samples in boundary order can otherwise normalize
            // roundoff into a spurious constraint and destroy compatibility.
            let pivot = (0..self.rows.len())
                .max_by(|&a, &b| norm(&self.rows[a].0).total_cmp(&norm(&self.rows[b].0)))
                .unwrap();
            let length = norm(&self.rows[pivot].0);
            if length <= 1e-10 {
                if self.rows.iter().any(|(_, rhs)| rhs.abs() > 1e-8) {
                    return Err(bad(
                        "adjacent-face fill constraints are incompatible at this degree",
                    ));
                }
                break;
            }
            let (mut q, mut rhs) = self.rows.swap_remove(pivot);
            for a in &mut q {
                *a /= length;
            }
            rhs /= length;
            for (row, value) in &mut self.rows {
                for _ in 0..2 {
                    let projection = row.iter().zip(&q).map(|(a, b)| a * b).sum::<f64>();
                    for (a, b) in row.iter_mut().zip(&q) {
                        *a -= projection * b;
                    }
                    *value -= projection * rhs;
                }
            }
            basis.push((q, rhs));
        }
        let mut values = vec![0.; n];
        for (row, rhs) in basis {
            for (value, a) in values.iter_mut().zip(row) {
                *value += a * rhs;
            }
        }
        Ok(values)
    }
}

/// Fill an ordered closed cycle of free sheet edges, taking G1 tangent planes
/// directly from their incident faces. The corresponding convex CCW UV polygon
/// lies in [0,1]²; degree is 3..=8. Edge directions are aligned automatically.
/// A polynomial tensor net minimizes its control displacement from the boundary
/// centroid subject to sampled position/normal constraints. Independent dense
/// checks require positional agreement within the smallest input resolution and
/// tangent-plane angle within 1e-6 radians. Incompatible constraints are refused.
/// This is a numerical G1 fill, not a G2 or global regularity certificate.
pub fn fill_sheet_edges(
    sides: &[(&Body, EdgeId)],
    polygon: &[[f64; 2]],
    degree: usize,
) -> Result<Body, ModelError> {
    let n = sides.len();
    if n < 3
        || polygon.len() != n
        || !(3..=8).contains(&degree)
        || polygon
            .iter()
            .flatten()
            .any(|x| !x.is_finite() || !(0. ..=1.).contains(x))
    {
        return Err(bad(
            "adjacent-face fill needs three or more edges, a unit UV polygon, and degree 3..8",
        ));
    }
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        for (j, p) in polygon.iter().enumerate() {
            if j != i
                && j != (i + 1) % n
                && (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) <= 1e-12
            {
                return Err(bad(
                    "fill polygon must be strictly convex and counterclockwise",
                ));
            }
        }
    }
    let eps = sides
        .iter()
        .map(|(b, _)| b.res_linear())
        .fold(f64::INFINITY, f64::min);
    let mut rails = sides
        .iter()
        .map(|(b, e)| Rail::new(b, *e))
        .collect::<Result<Vec<_>, _>>()?;
    let mut joined = false;
    for reverse in [false, true] {
        rails[0].reverse = reverse;
        for i in 1..n {
            rails[i].reverse = false;
            let previous = rails[i - 1].point(1.);
            rails[i].reverse =
                previous.distance(rails[i].point(1.)) < previous.distance(rails[i].point(0.));
        }
        if (0..n).all(|i| rails[i].point(1.).distance(rails[(i + 1) % n].point(0.)) <= eps) {
            joined = true;
            break;
        }
    }
    if !joined {
        return Err(bad("fill edges do not form the supplied closed cycle"));
    }
    let centre = rails
        .iter()
        .map(|r| r.point(0.))
        .fold(Vec3::ZERO, |a, b| a + b)
        / n as f64;
    let count = (degree + 1) * (degree + 1);
    let mut system = Constraints { rows: Vec::new() };
    // Position rows first, then tangency, so no boundary is displaced to
    // satisfy an incompatible normal field. Chebyshev sites reduce endpoint
    // conditioning; the validation grid below is uniform and independent.
    for tangency in [false, true] {
        for (edge, rail) in rails.iter().enumerate() {
            let a = polygon[edge];
            let b = polygon[(edge + 1) % n];
            let inward = [a[1] - b[1], b[0] - a[0]];
            for k in 0..=2 * degree {
                let t = 0.5 * (1. - (std::f64::consts::PI * k as f64 / (2 * degree) as f64).cos());
                let u = a[0] + t * (b[0] - a[0]);
                let v = a[1] + t * (b[1] - a[1]);
                let (bu, du) = basis(degree, u);
                let (bv, dv) = basis(degree, v);
                if tangency {
                    let normal = normal(rail, t).ok_or(bad("singular neighboring fill face"))?;
                    let mut row = vec![0.; 3 * count];
                    for i in 0..=degree {
                        for j in 0..=degree {
                            let d = inward[0] * du[i] * bv[j] + inward[1] * bu[i] * dv[j];
                            for axis in 0..3 {
                                row[3 * (i * (degree + 1) + j) + axis] = d * normal[axis];
                            }
                        }
                    }
                    system.add(row, 0.);
                } else {
                    let position = rail.point(t) - centre;
                    for axis in 0..3 {
                        let mut row = vec![0.; 3 * count];
                        for i in 0..=degree {
                            for j in 0..=degree {
                                row[3 * (i * (degree + 1) + j) + axis] = bu[i] * bv[j];
                            }
                        }
                        system.add(row, position[axis]);
                    }
                }
            }
        }
    }
    let values = system.solve(3 * count)?;
    let dir = NurbsDirection {
        degree,
        knots: KnotVector::bezier(degree, 0., 1.)?,
        count: degree + 1,
    };
    let surface = NurbsSurface::new(
        dir.clone(),
        dir,
        values
            .chunks_exact(3)
            .map(|p| centre + Vec3::new(p[0], p[1], p[2]))
            .collect(),
        None,
    )?;
    let mut orientation = None;
    for (edge, rail) in rails.iter().enumerate() {
        let a = polygon[edge];
        let b = polygon[(edge + 1) % n];
        for k in 0..=8 * degree + 1 {
            let t = k as f64 / (8 * degree + 1) as f64;
            let u = a[0] + t * (b[0] - a[0]);
            let v = a[1] + t * (b[1] - a[1]);
            let actual = surface
                .normal(u, v)
                .ok_or(bad("singular filled boundary"))?;
            let expected = normal(rail, t).ok_or(bad("singular neighboring fill normal"))?;
            let sign = actual.dot(expected) > 0.;
            if surface.point(u, v).distance(rail.point(t)) > eps
                || actual.cross(expected).norm() > 1e-6
                || orientation.is_some_and(|held| held != sign)
            {
                return Err(bad(
                    "adjacent-face fill exceeds boundary position or tangency tolerance",
                ));
            }
            orientation = Some(sign);
        }
    }
    let mut body = super::super::filling::bounded(surface, polygon)?;
    if orientation == Some(false) {
        body.reverse_orientation();
    }
    super::super::finish(body)
}
