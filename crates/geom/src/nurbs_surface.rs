use crate::bspline::{self, homogeneous, xyz, Homogeneous, Row};
use crate::error::{GeomError, Result};
use crate::knots::KnotVector;
use crate::nurbs_curve::{check_net, join_vertices, split_vertices, NurbsCurve};
use crate::param::ParamRange;
use crate::samples::{Cloud, Lazy};
use crate::surface::SurfaceDerivs;
use openkernel_math::{tol, Aabb, Interval, Point3, Transform, Vec3};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, SQRT_2};

/// Position and partial derivatives through order two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceDerivs2 {
    pub first: SurfaceDerivs,
    pub duu: Vec3,
    pub duv: Vec3,
    pub dvv: Vec3,
}

impl SurfaceDerivs2 {
    /// Signed normal curvature along a parameter direction (u', v').
    /// Positive bends toward the natural normal. Undefined at a singular
    /// parametrisation or for a zero direction.
    pub fn normal_curvature(&self, u: f64, v: f64) -> Option<f64> {
        let SurfaceDerivs { du, dv, .. } = self.first;
        let normal = unit_normal(du, dv)?;
        let tangent = du * u + dv * v;
        let bend = self.duu * (u * u) + self.duv * (2. * u * v) + self.dvv * (v * v);
        let k = normal.dot(bend) / tangent.norm_squared();
        k.is_finite().then_some(k)
    }
    // The normal map stays before both focal distances exactly when I-dS
    // is positive definite in the tangent metric. Checking only its
    // determinant (or the fitted normal) misses reversal of both directions.
    fn regular_offset(&self, normal: Vec3, distance: f64) -> bool {
        let (u, v) = (self.first.du.norm(), self.first.dv.norm());
        if u == 0. || v == 0. || !u.is_finite() || !v.is_finite() {
            return false;
        }
        let corr = (self.first.du / u).dot(self.first.dv / v);
        let l = normal.dot(self.duu / u) * (distance / u);
        let m = normal.dot(self.duv / u) * (distance / v);
        let n = normal.dot(self.dvv / v) * (distance / v);
        let (a, b, c) = (1. - l, corr - m, 1. - n);
        let slack = 64. * f64::EPSILON * (1. + l.abs() + m.abs() + n.abs());
        a.is_finite()
            && b.is_finite()
            && c.is_finite()
            && a > slack
            && c > slack
            && a * c - b * b > slack * (a.abs() + c.abs() + 2. * b.abs())
    }
}

fn unit_normal(du: Vec3, dv: Vec3) -> Option<Vec3> {
    // Compare area with area. A dimensionless Jacobian test retains
    // regular small patches but rejects collapsed pole directions whose
    // tiny residual derivative is only coordinate roundoff.
    let scale = du.norm().max(dv.norm());
    if !scale.is_finite() || scale == 0. {
        return None;
    }
    let n = (du / scale).cross(dv / scale);
    (n.norm() > tol::ANGULAR).then(|| n.normalized()).flatten()
}

/// A tensor-product non-uniform B-spline surface, rational when it has weights.
///
/// Control points are stored with `v` varying fastest: the point with
/// indices `(i, j)` in `u` and `v` is at `i * n_v + j`.
#[derive(Clone, Debug, PartialEq)]
pub struct NurbsSurface {
    u_degree: usize,
    v_degree: usize,
    u_knots: KnotVector,
    v_knots: KnotVector,
    n_u: usize,
    n_v: usize,
    points: Vec<Point3>,
    weights: Option<Vec<f64>>,
    u_periodic: bool,
    v_periodic: bool,
    samples: Lazy<Samples>,
    sparse_projection: Lazy<Vec<ProjectionPatch>>,
}

/// Points of a surface over a grid of parameters, `v` varying fastest.
#[derive(Clone)]
struct Samples {
    us: Vec<f64>,
    vs: Vec<f64>,
    cloud: Cloud,
    patches: Lazy<Vec<ProjectionPatch>>,
}

/// Positive rational basis functions keep each knot patch inside the box of
/// its active control points. Unlike a sampled box, this can exclude a patch
/// from a nearest-point search without missing an excursion between samples.
#[derive(Clone)]
struct ProjectionPatch {
    bounds: Aabb,
    sample_bounds: Aabb,
    // First sample of this knot patch in each retained grid direction.
    u_index: usize,
    v_index: usize,
    controls: Vec<Point3>,
    u: Interval,
    v: Interval,
}

impl ProjectionPatch {
    fn transformed(&self, t: &Transform) -> Self {
        let controls: Vec<_> = self.controls.iter().map(|&p| t.point(p)).collect();
        Self {
            bounds: Aabb::from_points(controls.iter().copied()).expect("nonempty control patch"),
            controls,
            sample_bounds: Aabb::from_points(
                [self.sample_bounds.min.x, self.sample_bounds.max.x]
                    .into_iter()
                    .flat_map(|x| {
                        [self.sample_bounds.min.y, self.sample_bounds.max.y]
                            .into_iter()
                            .flat_map(move |y| {
                                [self.sample_bounds.min.z, self.sample_bounds.max.z]
                                    .into_iter()
                                    .map(move |z| t.point(Vec3::new(x, y, z)))
                            })
                    }),
            )
            .expect("box corners"),
            ..self.clone()
        }
    }

    fn sample_parameters(&self, u_degree: usize, v_degree: usize) -> (Vec<f64>, Vec<f64>) {
        let samples = |range: Interval, degree| {
            (0..2 * degree + 2)
                .map(|i| range.low + range.length() * i as f64 / (2 * degree + 1) as f64)
                .collect()
        };
        (samples(self.u, u_degree), samples(self.v, v_degree))
    }

    fn directional_bound(&self, p: Point3, axis: Vec3) -> f64 {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for &point in &self.controls {
            let d = (point - p).dot(axis);
            low = low.min(d);
            high = high.max(d);
        }
        low.max(-high).max(0.)
    }

    fn roundoff(&self, p: Point3) -> f64 {
        // Account for world-coordinate subtraction and convex knot insertion.
        let size = self
            .bounds
            .min
            .norm()
            .max(self.bounds.max.norm())
            .max(p.norm());
        64. * f64::EPSILON * size.max(1.)
    }

    fn distance_bound(&self, p: Point3) -> f64 {
        Self::box_distance(&self.bounds, p)
    }

    fn box_distance(bounds: &Aabb, p: Point3) -> f64 {
        Vec3::new(
            (bounds.min.x - p.x).max(p.x - bounds.max.x).max(0.),
            (bounds.min.y - p.y).max(p.y - bounds.max.y).max(0.),
            (bounds.min.z - p.z).max(p.z - bounds.max.z).max(0.),
        )
        .norm()
    }
}

/// One parametric direction of a surface definition: degree, knots and the
/// number of control points in that direction.
#[derive(Clone, Debug, PartialEq)]
pub struct NurbsDirection {
    pub degree: usize,
    pub knots: KnotVector,
    pub count: usize,
}

impl NurbsSurface {
    /// A surface from its two directions, its control points (`v` varying
    /// fastest) and, for a rational surface, one positive weight per point.
    pub fn new(
        u: NurbsDirection,
        v: NurbsDirection,
        points: Vec<Point3>,
        weights: Option<Vec<f64>>,
    ) -> Result<NurbsSurface> {
        u.knots.check_for(u.degree, u.count)?;
        v.knots.check_for(v.degree, v.count)?;
        if points.len() != u.count * v.count {
            return Err(GeomError::CountMismatch(
                "control points and the u and v counts",
            ));
        }
        check_net(&points, weights.as_deref())?;
        Ok(NurbsSurface {
            u_degree: u.degree,
            v_degree: v.degree,
            u_knots: u.knots,
            v_knots: v.knots,
            n_u: u.count,
            n_v: v.count,
            points,
            weights,
            u_periodic: false,
            v_periodic: false,
            samples: Lazy::default(),
            sparse_projection: Lazy::default(),
        })
    }

    /// A surface from flat control vertices, `vertex_dim` reals per vertex
    /// with `v` varying fastest. Dimension 3 is `x, y, z` and dimension 4 is
    /// `w·x, w·y, w·z, w`.
    pub fn from_homogeneous(
        u: NurbsDirection,
        v: NurbsDirection,
        vertex_dim: usize,
        coords: &[f64],
    ) -> Result<NurbsSurface> {
        let (points, weights) = split_vertices(vertex_dim, coords)?;
        NurbsSurface::new(u, v, points, weights)
    }

    /// The control vertices in flat form, with their dimension.
    pub fn to_homogeneous(&self) -> (usize, Vec<f64>) {
        join_vertices(&self.points, self.weights.as_deref())
    }

    /// Marks the surface as periodic in `u`, in `v`, or both.
    ///
    /// Fails for a direction in which the surface is not closed.
    pub fn with_periodic(mut self, u_periodic: bool, v_periodic: bool) -> Result<NurbsSurface> {
        let (closed_u, closed_v) = self.is_closed();
        if (u_periodic && !closed_u) || (v_periodic && !closed_v) {
            return Err(GeomError::OutOfRange("periodic surface is not closed"));
        }
        self.u_periodic = u_periodic;
        self.v_periodic = v_periodic;
        Ok(self)
    }

    /// The image of the surface, with the image of each point at the same
    /// parameters. Under a reflection the natural normal of the image is
    /// the opposite of the image of the natural normal.
    pub fn transformed(&self, t: &Transform) -> NurbsSurface {
        let points: Vec<_> = self.points.iter().map(|&p| t.point(p)).collect();
        let samples = self.samples.map(|held| Samples {
            us: held.us.clone(),
            vs: held.vs.clone(),
            cloud: held.cloud.transformed(t),
            patches: held
                .patches
                .map(|patches| patches.iter().map(|patch| patch.transformed(t)).collect()),
        });
        NurbsSurface {
            points,
            samples,
            sparse_projection: self
                .sparse_projection
                .map(|patches| patches.iter().map(|patch| patch.transformed(t)).collect()),
            ..self.clone()
        }
    }

    /// Recognize a tensor translation: a spline profile plus one constant
    /// ruling vector. The boolean says the profile runs along u (otherwise v).
    /// Equal paired weights are required. Control-net residuals must fit the
    /// supplied model-space budget; this is geometric recognition, not an
    /// interval injectivity certificate.
    pub fn translation_profile(&self, tolerance: f64) -> Option<(NurbsCurve, Vec3, bool)> {
        if !tolerance.is_finite() || tolerance < 0. {
            return None;
        }
        for along_u in [true, false] {
            let (degree, count, run_degree, knots, n) = if along_u {
                (
                    self.v_degree,
                    self.n_v,
                    self.u_degree,
                    &self.u_knots,
                    self.n_u,
                )
            } else {
                (
                    self.u_degree,
                    self.n_u,
                    self.v_degree,
                    &self.v_knots,
                    self.n_v,
                )
            };
            if degree != 1 || count != 2 {
                continue;
            }
            let at = |i, side| {
                if along_u {
                    i * self.n_v + side
                } else {
                    side * self.n_v + i
                }
            };
            let ruling = self.points[at(0, 1)] - self.points[at(0, 0)];
            if ruling.norm() <= tolerance {
                continue;
            }
            if !(0..n).all(|i| {
                (self.points[at(i, 1)] - self.points[at(i, 0)] - ruling).norm() <= tolerance
                    && self
                        .weights
                        .as_ref()
                        .map_or(true, |w| w[at(i, 0)] == w[at(i, 1)])
            }) {
                continue;
            }
            let profile = NurbsCurve::new(
                run_degree,
                knots.clone(),
                (0..n).map(|i| self.points[at(i, 0)]).collect(),
                self.weights
                    .as_ref()
                    .map(|w| (0..n).map(|i| w[at(i, 0)]).collect()),
            )
            .ok()?;
            return Some((profile, ruling, along_u));
        }
        None
    }

    pub fn u_degree(&self) -> usize {
        self.u_degree
    }

    pub fn v_degree(&self) -> usize {
        self.v_degree
    }

    pub fn u_knots(&self) -> &KnotVector {
        &self.u_knots
    }

    pub fn v_knots(&self) -> &KnotVector {
        &self.v_knots
    }

    /// The number of control points in `u` and in `v`.
    pub fn counts(&self) -> (usize, usize) {
        (self.n_u, self.n_v)
    }

    /// The control points, `v` varying fastest.
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    pub fn weights(&self) -> Option<&[f64]> {
        self.weights.as_deref()
    }

    pub fn is_rational(&self) -> bool {
        self.weights.is_some()
    }

    pub fn is_periodic(&self) -> (bool, bool) {
        (self.u_periodic, self.v_periodic)
    }

    /// Whether the surface is closed in `u` and in `v`: whether the two
    /// opposite boundary curves coincide. Sampled, so approximate.
    pub fn is_closed(&self) -> (bool, bool) {
        let (u, v) = (self.u_domain(), self.v_domain());
        let samples = |count: usize, degree: usize| 2 * count * degree;
        let closed_u = (0..=samples(self.n_v, self.v_degree)).all(|i| {
            let t = v.at(i as f64 / samples(self.n_v, self.v_degree) as f64);
            self.point(u.low, t).distance(self.point(u.high, t)) <= tol::LINEAR
        });
        let closed_v = (0..=samples(self.n_u, self.u_degree)).all(|i| {
            let t = u.at(i as f64 / samples(self.n_u, self.u_degree) as f64);
            self.point(t, v.low).distance(self.point(t, v.high)) <= tol::LINEAR
        });
        (closed_u, closed_v)
    }

    pub fn u_domain(&self) -> Interval {
        let k = self.u_knots.as_slice();
        Interval::new(k[self.u_degree], k[self.n_u])
    }

    pub fn v_domain(&self) -> Interval {
        let k = self.v_knots.as_slice();
        Interval::new(k[self.v_degree], k[self.n_v])
    }

    pub fn u_range(&self) -> ParamRange {
        ParamRange {
            interval: self.u_domain(),
            periodic: self.u_periodic,
        }
    }

    pub fn v_range(&self) -> ParamRange {
        ParamRange {
            interval: self.v_domain(),
            periodic: self.v_periodic,
        }
    }

    fn control(&self, i: usize, j: usize) -> Homogeneous {
        let index = i * self.n_v + j;
        homogeneous(
            self.points[index],
            self.weights.as_ref().map_or(1.0, |w| w[index]),
        )
    }

    /// Homogeneous `(S, dS/du, dS/dv)` at `(u, v)`. Each parameter is
    /// wrapped into its domain where the surface is periodic and clamped
    /// to it otherwise.
    fn homogeneous_derivs(&self, u: f64, v: f64) -> [Homogeneous; 3] {
        self.homogeneous_orders::<true>(u, v)
    }

    fn homogeneous_orders<const FIRST: bool>(&self, u: f64, v: f64) -> [Homogeneous; 3] {
        let (u, v, su, sv) = self.active_spans(u, v);
        let (uk, vk) = (self.u_knots.as_slice(), self.v_knots.as_slice());
        if self.u_degree < Row::INLINE && self.v_degree < Row::INLINE {
            // Each active control point times its basis function each
            // way, or the slope of one of them.
            let basis = |knots: &[f64], degree, span, t| {
                if FIRST {
                    bspline::basis_and_slopes(knots, degree, span, t)
                } else {
                    (
                        bspline::basis_values(knots, degree, span, t),
                        [0.; Row::INLINE],
                    )
                }
            };
            let (nu, du) = basis(uk, self.u_degree, su, u);
            let (nv, dv) = basis(vk, self.v_degree, sv, v);
            let mut sums = [[0.0; 4]; 3];
            for a in 0..=self.u_degree {
                let i = su - self.u_degree + a;
                // The row's sums along v, of values and of slopes.
                let mut row = [[0.0; 4]; 2];
                for b in 0..=self.v_degree {
                    let pole = self.control(i, sv - self.v_degree + b);
                    for k in 0..4 {
                        row[0][k] += nv[b] * pole[k];
                        if FIRST {
                            row[1][k] += dv[b] * pole[k];
                        }
                    }
                }
                for k in 0..4 {
                    sums[0][k] += nu[a] * row[0][k];
                    if FIRST {
                        sums[1][k] += du[a] * row[0][k];
                        sums[2][k] += nu[a] * row[1][k];
                    }
                }
            }
            return sums;
        }
        if FIRST {
            self.homogeneous_derivs_by_rows(u, v, su, sv)
        } else {
            [self.partial_rows::<1>(u, v, su, sv)[0][0], [0.; 4], [0.; 4]]
        }
    }

    /// The same by de Boor's algorithm, for any degree.
    fn homogeneous_derivs_by_rows(&self, u: f64, v: f64, su: usize, sv: usize) -> [Homogeneous; 3] {
        let [value, du] = self.partial_rows::<2>(u, v, su, sv);
        [value[0], du[0], value[1]]
    }

    fn active_spans(&self, u: f64, v: f64) -> (f64, f64, usize, usize) {
        let (du, dv) = (self.u_domain(), self.v_domain());
        let u = bspline::settle(u, du.low, du.high, self.u_periodic);
        let v = bspline::settle(v, dv.low, dv.high, self.v_periodic);
        let (uk, vk) = (self.u_knots.as_slice(), self.v_knots.as_slice());
        let su = bspline::find_span(uk, self.u_degree, self.n_u, u);
        let sv = bspline::find_span(vk, self.v_degree, self.n_v, v);
        (u, v, su, sv)
    }

    // Entry [i][j] has i derivatives in u and j in v. Only fill i+j < N.
    fn partial_rows<const N: usize>(
        &self,
        u: f64,
        v: f64,
        su: usize,
        sv: usize,
    ) -> [[Homogeneous; N]; N] {
        let (uk, vk) = (self.u_knots.as_slice(), self.v_knots.as_slice());
        let mut rows: [Row; N] = std::array::from_fn(|_| Row::new());
        for j in sv - self.v_degree..=sv {
            let mut active = Row::new();
            for i in su - self.u_degree..=su {
                active.push(self.control(i, j));
            }
            let mut d = [[0.0; 4]; N];
            bspline::derivs(uk, self.u_degree, su, u, active.as_slice(), &mut d);
            for (row, value) in rows.iter_mut().zip(d) {
                row.push(value);
            }
        }
        std::array::from_fn(|i| {
            let mut d = [[0.0; 4]; N];
            bspline::derivs(
                vk,
                self.v_degree,
                sv,
                v,
                rows[i].as_slice(),
                &mut d[..N - i],
            );
            d
        })
    }

    pub fn point(&self, u: f64, v: f64) -> Point3 {
        let a = self.homogeneous_orders::<false>(u, v)[0];
        xyz(a) / a[3]
    }

    /// Evaluate a rectangular parameter grid, with v varying fastest.
    /// Each axis follows the same wrapping and clamping rules as [Self::point].
    /// Parameters may repeat or appear in any order. Adjacent u values
    /// in the same span share the evaluations of the active control rows.
    pub fn points_on_grid(&self, us: &[f64], vs: &[f64]) -> Vec<Point3> {
        if us.is_empty() || vs.is_empty() {
            return Vec::new();
        }
        if self.u_degree >= Row::INLINE || self.v_degree >= Row::INLINE {
            return us
                .iter()
                .flat_map(|&u| vs.iter().map(move |&v| self.point(u, v)))
                .collect();
        }
        let basis = |knots: &KnotVector, degree, count, domain: Interval, periodic, t| {
            let t = bspline::settle(t, domain.low, domain.high, periodic);
            let knots = knots.as_slice();
            let span = bspline::find_span(knots, degree, count, t);
            (
                span - degree,
                bspline::basis_and_slopes(knots, degree, span, t).0,
            )
        };
        // Keep scratch bounded even for a long, thin grid. A column
        // group fits in cache and results are written in row order.
        let mut points = vec![Point3::ZERO; us.len() * vs.len()];
        const WIDTH: usize = 128;
        for (block, columns) in vs.chunks(WIDTH).enumerate() {
            let columns: Vec<_> = columns
                .iter()
                .map(|&v| {
                    basis(
                        &self.v_knots,
                        self.v_degree,
                        self.n_v,
                        self.v_domain(),
                        self.v_periodic,
                        v,
                    )
                })
                .collect();
            let mut rows = vec![[0.; 4]; columns.len() * (self.u_degree + 1)];
            let mut previous = None;
            for (&u, out) in us.iter().zip(points.chunks_exact_mut(vs.len())) {
                let (start, nu) = basis(
                    &self.u_knots,
                    self.u_degree,
                    self.n_u,
                    self.u_domain(),
                    self.u_periodic,
                    u,
                );
                if previous != Some(start) {
                    for (i, row) in rows.chunks_exact_mut(columns.len()).enumerate() {
                        for (sum, (j, nv)) in row.iter_mut().zip(&columns) {
                            *sum = [0.; 4];
                            for (b, &weight) in nv[..=self.v_degree].iter().enumerate() {
                                let pole = self.control(start + i, j + b);
                                for k in 0..4 {
                                    sum[k] += weight * pole[k];
                                }
                            }
                        }
                    }
                    previous = Some(start);
                }
                for (j, p) in out[block * WIDTH..]
                    .iter_mut()
                    .take(columns.len())
                    .enumerate()
                {
                    let mut sum = [0.; 4];
                    for (i, &weight) in nu[..=self.u_degree].iter().enumerate() {
                        let row = rows[i * columns.len() + j];
                        for k in 0..4 {
                            sum[k] += weight * row[k];
                        }
                    }
                    *p = xyz(sum) / sum[3];
                }
            }
        }
        points
    }

    /// The point and first partial derivatives at `(u, v)`.
    pub fn derivs(&self, u: f64, v: f64) -> SurfaceDerivs {
        Self::first_partials(self.homogeneous_derivs(u, v))
    }

    /// Prepare repeated position/partial evaluations along one isoparametric
    /// line. Contracts the fixed parameter once; the returned derivatives
    /// remain with respect to the original surface u and v coordinates.
    /// `along_u` fixes v at `at`; otherwise it fixes u.
    pub fn iso_derivatives(&self, along_u: bool, at: f64) -> impl Fn(f64) -> SurfaceDerivs + '_ {
        let (
            run_degree,
            run_knots,
            count,
            periodic,
            held_degree,
            held_knots,
            held_count,
            held_periodic,
        ) = if along_u {
            (
                self.u_degree,
                &self.u_knots,
                self.n_u,
                self.u_periodic,
                self.v_degree,
                &self.v_knots,
                self.n_v,
                self.v_periodic,
            )
        } else {
            (
                self.v_degree,
                &self.v_knots,
                self.n_v,
                self.v_periodic,
                self.u_degree,
                &self.u_knots,
                self.n_u,
                self.u_periodic,
            )
        };
        // Contract in a local frame. World-coordinate cancellation can swamp
        // the derivative of a narrow rational strip and trigger spurious
        // adaptive integration all the way to its subdivision limit.
        let origin = self.points[0];
        let local_control = |i, j| {
            let index = i * self.n_v + j;
            homogeneous(
                self.points[index] - origin,
                self.weights.as_ref().map_or(1., |w| w[index]),
            )
        };
        let held = held_knots.as_slice();
        let at = bspline::settle(at, held[held_degree], held[held_count], held_periodic);
        let span = bspline::find_span(held, held_degree, held_count, at);
        let mut values = Vec::with_capacity(count);
        let mut slopes = Vec::with_capacity(count);
        for i in 0..count {
            let mut controls = Row::new();
            for j in span - held_degree..=span {
                controls.push(if along_u {
                    local_control(i, j)
                } else {
                    local_control(j, i)
                });
            }
            let mut out = [[0.; 4]; 2];
            bspline::derivs(held, held_degree, span, at, controls.as_slice(), &mut out);
            values.push(out[0]);
            slopes.push(out[1]);
        }
        move |t| {
            let knots = run_knots.as_slice();
            let t = bspline::settle(t, knots[run_degree], knots[count], periodic);
            let span = bspline::find_span(knots, run_degree, count, t);
            let mut sums = [[0.; 4]; 3];
            if run_degree < Row::INLINE {
                let (basis, slopes_) = bspline::basis_and_slopes(knots, run_degree, span, t);
                for i in 0..=run_degree {
                    let j = span - run_degree + i;
                    for k in 0..4 {
                        sums[0][k] += basis[i] * values[j][k];
                        sums[1][k] += slopes_[i] * values[j][k];
                        sums[2][k] += basis[i] * slopes[j][k];
                    }
                }
            } else {
                let range = span - run_degree..=span;
                let mut out = [[0.; 4]; 2];
                bspline::derivs(knots, run_degree, span, t, &values[range.clone()], &mut out);
                sums[0] = out[0];
                sums[1] = out[1];
                bspline::derivs(knots, run_degree, span, t, &slopes[range], &mut sums[2..]);
            }
            if !along_u {
                sums.swap(1, 2);
            }
            let mut result = Self::first_partials(sums);
            result.point += origin;
            result
        }
    }

    fn first_partials([a, au, av]: [Homogeneous; 3]) -> SurfaceDerivs {
        let w = a[3];
        let point = xyz(a) / w;
        SurfaceDerivs {
            point,
            du: (xyz(au) - point * au[3]) / w,
            dv: (xyz(av) - point * av[3]) / w,
        }
    }

    /// Analytic partials, taken from the right at interior knots and
    /// from the left at the high end of each parameter range.
    pub fn derivs2(&self, u: f64, v: f64) -> SurfaceDerivs2 {
        let (u, v, su, sv) = self.active_spans(u, v);
        let [[a, av, avv], [au, auv, _], [auu, _, _]] = self.partial_rows::<3>(u, v, su, sv);
        let first = Self::first_partials([a, au, av]);
        let SurfaceDerivs { point, du, dv } = first;
        // Differentiate A = w S twice, then isolate w S_ij.
        SurfaceDerivs2 {
            first,
            duu: (xyz(auu) - point * auu[3] - du * (2. * au[3])) / a[3],
            duv: (xyz(auv) - point * auv[3] - du * av[3] - dv * au[3]) / a[3],
            dvv: (xyz(avv) - point * avv[3] - dv * (2. * av[3])) / a[3],
        }
    }

    /// The natural unit normal, or `None` where the parametrisation is
    /// degenerate, for example at a pole.
    pub fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let d = self.derivs(u, v);
        unit_normal(
            d.du * self.u_domain().length(),
            d.dv * self.v_domain().length(),
        )
    }

    /// Share the homogeneous evaluation when projection needs both values.
    pub(crate) fn point_and_normal(&self, u: f64, v: f64) -> (Point3, Option<Vec3>) {
        let d = self.derivs(u, v);
        (
            d.point,
            unit_normal(
                d.du * self.u_domain().length(),
                d.dv * self.v_domain().length(),
            ),
        )
    }

    /// The parameters that searches start from: several to each knot
    /// span, each way.
    fn grid(&self) -> (Vec<f64>, Vec<f64>) {
        let samples = |low: f64, high: f64, degree: usize| {
            let n = 2 * degree + 1;
            (0..=n).map(move |i| low + (high - low) * i as f64 / n as f64)
        };
        let us = bspline::spans(self.u_knots.as_slice(), self.u_degree, self.n_u)
            .flat_map(|(a, b)| samples(a, b, self.u_degree))
            .collect();
        let vs = bspline::spans(self.v_knots.as_slice(), self.v_degree, self.n_v)
            .flat_map(|(a, b)| samples(a, b, self.v_degree))
            .collect();
        (us, vs)
    }

    /// The points of the surface at the parameters searches start from,
    /// which are kept: only the first search evaluates them. `None` for
    /// a surface with too many to keep.
    fn kept(&self) -> Option<&Samples> {
        // Repeated knots do not create grid spans. In particular, fitted
        // piecewise strips often repeat each join by the degree; counting
        // control vertices would reject a small cache and repeat both the
        // sampling and the restricted projection hulls at every query.
        let samples = |knots: &KnotVector, degree, n| {
            bspline::spans(knots.as_slice(), degree, n)
                .count()
                .saturating_mul(2 * degree + 2)
        };
        let many = samples(&self.u_knots, self.u_degree, self.n_u).saturating_mul(samples(
            &self.v_knots,
            self.v_degree,
            self.n_v,
        ));
        (many <= Cloud::MOST).then(|| {
            self.samples.get_or_init(|| {
                let (us, vs) = self.grid();
                let points = self.points_on_grid(&us, &vs);
                let cloud = Cloud::grid(points, vs.len());
                Samples {
                    us,
                    vs,
                    cloud,
                    patches: Lazy::default(),
                }
            })
        })
    }

    /// When the full sample grid is too large, retain only the control hulls.
    /// Their control count obeys the same point budget as the grid cache.
    fn kept_sparse_projection(&self) -> Option<&[ProjectionPatch]> {
        let count = |knots: &KnotVector, degree, n| {
            bspline::spans(knots.as_slice(), degree, n)
                .count()
                .saturating_mul(degree + 1)
        };
        let controls = count(&self.u_knots, self.u_degree, self.n_u).saturating_mul(count(
            &self.v_knots,
            self.v_degree,
            self.n_v,
        ));
        (controls <= Cloud::MOST).then(|| {
            self.sparse_projection
                .get_or_init(|| self.projection_patches(&self.points))
                .as_slice()
        })
    }

    /// Find exactly the original grid seed, evaluating only knot patches whose
    /// positive control hull can beat it. Keep row-major ties even though the
    /// patches are visited in a different order from the full grid.
    fn sparse_projection_seed(&self, p: Point3, patches: &[ProjectionPatch]) -> (f64, f64, f64) {
        let (ud, vd) = (self.u_domain(), self.v_domain());
        let mut best = (f64::INFINITY, ud.low, vd.low);
        let mut first = (usize::MAX, usize::MAX);
        // Establish a useful upper bound before traversing the grid order.
        // Every remaining hull is still checked, and ties use original indices.
        let nearest = patches.iter().min_by(|a, b| {
            ProjectionPatch::box_distance(&a.sample_bounds, p)
                .total_cmp(&ProjectionPatch::box_distance(&b.sample_bounds, p))
        });
        for patch in nearest.into_iter().chain(patches) {
            // A periodic high endpoint wraps to the opposite side. Even a
            // tolerance-closed seam need not have bit-identical endpoints.
            let wraps = (self.u_periodic && patch.u.high == ud.high)
                || (self.v_periodic && patch.v.high == vd.high);
            let size = patch
                .sample_bounds
                .min
                .norm()
                .max(patch.sample_bounds.max.norm())
                .max(p.norm())
                .max(1.);
            if !wraps
                && ProjectionPatch::box_distance(&patch.sample_bounds, p)
                    > best.0 + 64. * f64::EPSILON * size
            {
                continue;
            }
            let (us, vs) = patch.sample_parameters(self.u_degree, self.v_degree);
            let points = (self.u_degree < Row::INLINE && self.v_degree < Row::INLINE)
                .then(|| self.points_on_grid(&us, &vs));
            for (i, &u) in us.iter().enumerate() {
                for (j, &v) in vs.iter().enumerate() {
                    let point = points
                        .as_ref()
                        .map_or_else(|| self.point(u, v), |points| points[i * vs.len() + j]);
                    let distance = point.distance(p);
                    let index = (patch.u_index + i, patch.v_index + j);
                    if distance < best.0 || (distance == best.0 && index < first) {
                        best = (distance, u, v);
                        first = index;
                    }
                }
            }
        }
        best
    }

    fn projection_patches(&self, controls: &[Point3]) -> Vec<ProjectionPatch> {
        let (uk, vk) = (self.u_knots.as_slice(), self.v_knots.as_slice());
        // The unchanged grid arithmetic can round its high sample just past
        // the nominal knot. Bound the active controls at that actual parameter
        // as well; a following very short span can move it a finite distance.
        let sample_end = |knots: &[f64], degree, count, span: usize, domain: Interval, periodic| {
            let steps = (2 * degree + 1) as f64;
            let end = knots[span] + (knots[span + 1] - knots[span]) * steps / steps;
            if end <= knots[span + 1] {
                return span;
            }
            span.max(bspline::find_span(
                knots,
                degree,
                count,
                bspline::settle(end, domain.low, domain.high, periodic),
            ))
        };
        let mut patches = Vec::new();
        let mut u_index = 0;
        for i in self.u_degree..self.n_u {
            if uk[i] == uk[i + 1] {
                continue;
            }
            let sample_i = sample_end(
                uk,
                self.u_degree,
                self.n_u,
                i,
                self.u_domain(),
                self.u_periodic,
            );
            let mut v_index = 0;
            for j in self.v_degree..self.n_v {
                if vk[j] == vk[j + 1] {
                    continue;
                }
                let u = Interval::new(uk[i], uk[i + 1]);
                let v = Interval::new(vk[j], vk[j + 1]);
                let indices: Vec<_> = (i - self.u_degree..=i)
                    .flat_map(|a| (j - self.v_degree..=j).map(move |b| a * self.n_v + b))
                    .collect();
                let points: Vec<_> = indices.iter().map(|&k| controls[k]).collect();
                let sample_j = sample_end(
                    vk,
                    self.v_degree,
                    self.n_v,
                    j,
                    self.v_domain(),
                    self.v_periodic,
                );
                let sample_bounds =
                    Aabb::from_points((i - self.u_degree..=sample_i).flat_map(|a| {
                        (j - self.v_degree..=sample_j).map(move |b| controls[a * self.n_v + b])
                    }))
                    .expect("sample-active control net");
                // Clamp only the active local tensor net. This is exact knot
                // insertion, so its positive-weight control hull encloses the
                // same knot patch much more tightly than the original net.
                let local = NurbsSurface::new(
                    NurbsDirection {
                        degree: self.u_degree,
                        count: self.u_degree + 1,
                        knots: KnotVector::new(
                            uk[i - self.u_degree..i + self.u_degree + 2].to_vec(),
                        )
                        .expect("valid local knots"),
                    },
                    NurbsDirection {
                        degree: self.v_degree,
                        count: self.v_degree + 1,
                        knots: KnotVector::new(
                            vk[j - self.v_degree..j + self.v_degree + 2].to_vec(),
                        )
                        .expect("valid local knots"),
                    },
                    points.clone(),
                    self.weights
                        .as_ref()
                        .map(|w| indices.iter().map(|&k| w[k]).collect()),
                )
                .and_then(|net| net.restricted(u, v));
                let points = local.map_or(points, |net| net.points().to_vec());
                patches.push(ProjectionPatch {
                    sample_bounds,
                    bounds: Aabb::from_points(points.iter().copied())
                        .expect("nonempty control patch"),
                    u_index,
                    v_index,
                    controls: points,
                    u,
                    v,
                });
                v_index += 2 * self.v_degree + 2;
            }
            u_index += 2 * self.u_degree + 2;
        }
        patches
    }

    /// The parameters `t` in `span` at which the line `p + t d` meets the
    /// surface, in order.
    ///
    /// The kept samples divide the surface into patches, each between
    /// four samples that are next to each other. The search starts from
    /// the middle of every patch whose corners the line passes among, and
    /// follows the nearest approach of the surface to the line from
    /// there. Two meetings in one patch may be found as one.
    ///
    /// `None` when this does not settle the matter and the caller must
    /// look along the line instead: the samples are not kept, the line
    /// touches the surface or lies in it, or a search does not come to
    /// rest.
    pub(crate) fn line_meetings(
        &self,
        p: Point3,
        d: Vec3,
        span: Interval,
        tolerance: f64,
    ) -> Option<Vec<f64>> {
        /// Sines of the angle between line and surface below this are
        /// those of a line that touches.
        const GRAZING: f64 = 1e-6;
        let held = self.kept()?;
        let length = d.norm();
        let unit = d.normalized()?;
        let offset = |q: Point3| {
            let w = q - p;
            w - unit * w.dot(unit)
        };
        let points = held.cloud.points();
        let (rows, columns) = (held.us.len(), held.vs.len());
        // A block is looked into when the line comes within a step of
        // its samples, and no step is longer than a block's box is wide.
        let reach = held.cloud.widest() + tolerance;
        let (ud, vd) = (self.u_domain(), self.v_domain());
        let mut found: Vec<f64> = Vec::new();
        for index in held.cloud.along_line(p, d, span, reach) {
            // The patch between this sample and the next each way.
            let (i, j) = (index / columns, index % columns);
            if i + 1 == rows || j + 1 == columns {
                continue;
            }
            let (us, vs) = ([held.us[i], held.us[i + 1]], [held.vs[j], held.vs[j + 1]]);
            if us[0] == us[1] || vs[0] == vs[1] {
                // Two samples at one knot.
                continue;
            }
            let corners =
                [index, index + 1, index + columns, index + columns + 1].map(|k| points[k]);
            let middle = (corners[0] + corners[1] + corners[2] + corners[3]) / 4.0;
            let round = (corners.iter())
                .map(|corner| corner.distance(middle))
                .fold(0.0, f64::max);
            // The patch bulges a little way out of the ball round its
            // corners.
            const BULGE: f64 = 1.25;
            if offset(middle).norm() > BULGE * round + tolerance {
                continue;
            }
            let (mut u, mut v) = (0.5 * (us[0] + us[1]), 0.5 * (vs[0] + vs[1]));
            let mut rested = false;
            // The least offset so far, and how many steps have gone by
            // without shortening it much.
            let (mut least, mut idle) = (f64::INFINITY, 0);
            for _ in 0..40 {
                let s = self.derivs(u, v);
                let off = offset(s.point);
                let size = off.norm();
                if size < 0.9 * least {
                    (least, idle) = (size, 0);
                } else {
                    idle += 1;
                    if idle == 6 {
                        break;
                    }
                }
                // The surface's derivatives as the offset sees them, and
                // the normal equations for the step that shortens it.
                let across = |w: Vec3| w - unit * w.dot(unit);
                let (du, dv) = (across(s.du), across(s.dv));
                let (a, b, c) = (du.norm_squared(), du.dot(dv), dv.norm_squared());
                let (f, g) = (du.dot(off), dv.dot(off));
                let det = a * c - b * b;
                let (step_u, step_v) = if det.abs() > f64::EPSILON * a * c {
                    ((b * g - c * f) / det, (b * f - a * g) / det)
                } else {
                    (
                        if a > 0.0 { -f / a } else { 0.0 },
                        if c > 0.0 { -g / c } else { 0.0 },
                    )
                };
                let next_u = bspline::settle(u + step_u, ud.low, ud.high, self.u_periodic);
                let next_v = bspline::settle(v + step_v, vd.low, vd.high, self.v_periodic);
                let gone = |from: f64, to: f64, step: f64, periodic: bool| {
                    if periodic {
                        step.abs()
                    } else {
                        (to - from).abs()
                    }
                };
                let moved = gone(u, next_u, step_u, self.u_periodic) * s.du.norm()
                    + gone(v, next_v, step_v, self.v_periodic) * s.dv.norm();
                (u, v) = (next_u, next_v);
                if moved <= 0.01 * tol::LINEAR {
                    rested = true;
                    break;
                }
            }
            let s = self.derivs(u, v);
            let off = offset(s.point).norm();
            if !rested {
                // A search that closes on a meeting comes to rest in a
                // few steps. One that does not, well away from the line,
                // is closing on nothing; near the line it may be closing
                // slowly on a place where the line touches.
                if off.min(least) <= 1e3 * tolerance {
                    return None;
                }
                continue;
            }
            if off > tolerance {
                // The nearest the surface comes to the line here.
                continue;
            }
            let normal = s.du.cross(s.dv);
            let steep = normal.dot(unit).abs();
            if steep.is_nan() || steep <= GRAZING * normal.norm() {
                return None;
            }
            let t = (s.point - p).dot(unit) / length;
            if t >= span.low && t <= span.high {
                found.push(t);
            }
        }
        found.sort_by(f64::total_cmp);
        found.dedup_by(|b, a| (*b - *a) * length <= tolerance);
        Some(found)
    }

    /// The parameters of a point on the surface nearest to `p`.
    ///
    /// Refines the nearest sample, then the closest sample of other knot
    /// patches whose control hulls could contain a closer point. This avoids capture by a
    /// nearby return branch. The local searches are not a global certificate
    /// for a patch containing multiple unresolved minima.
    pub fn parameters_of(&self, p: Point3) -> (f64, f64) {
        let (ud, vd) = (self.u_domain(), self.v_domain());
        let held = self.kept();
        let sparse = if held.is_none() {
            self.kept_sparse_projection()
        } else {
            None
        };
        let best = if let Some(held) = held {
            let (index, distance) = held.cloud.nearest(p);
            let columns = held.vs.len();
            (distance, held.us[index / columns], held.vs[index % columns])
        } else if let Some(patches) = sparse {
            self.sparse_projection_seed(p, patches)
        } else {
            let (us, vs) = self.grid();
            let mut best = (f64::INFINITY, ud.low, vd.low);
            for &u in &us {
                for &v in &vs {
                    let distance = self.point(u, v).distance(p);
                    if distance < best.0 {
                        best = (distance, u, v);
                    }
                }
            }
            best
        };
        // Position tolerance alone is too loose near a slow rational
        // endpoint: a tiny spatial error can still change the normal.
        let stop = 8. * f64::EPSILON * p.norm().max(1.);
        let (u, v, _) = self.settle_on(p, best.1, best.2, stop);
        let first_seed = (best.1, best.2);
        let distance = self.point(u, v).distance(p);
        let mut best = if distance <= best.0 {
            (distance, u, v)
        } else {
            best
        };
        if best.0 <= stop {
            return (best.1, best.2);
        }
        let fresh;
        let patches = if let Some(held) = held {
            held.patches
                .get_or_init(|| self.projection_patches(&self.points))
                .as_slice()
        } else if let Some(patches) = sparse {
            patches
        } else {
            fresh = self.projection_patches(&self.points);
            &fresh
        };
        let mut axis = (self.point(best.1, best.2) - p)
            .normalized()
            .unwrap_or(Vec3::X);
        for patch in patches {
            let threshold = best.0 - stop - patch.roundoff(p);
            if patch.distance_bound(p) >= threshold {
                continue;
            }
            // Any unit direction bounds the distance to the positive-weight
            // control hull. The current residual direction is especially
            // useful for nearby, nearly planar patches in arbitrary poses.
            if patch.directional_bound(p, axis) >= threshold {
                continue;
            }
            // Keep the already evaluated grid values and avoid repeating the
            // global seed. A patch centre can need many needless local steps.
            let mut seed = (f64::INFINITY, patch.u.low, patch.v.low);
            let sparse_points =
                (sparse.is_some() && self.u_degree < Row::INLINE && self.v_degree < Row::INLINE)
                    .then(|| {
                        let (us, vs) = patch.sample_parameters(self.u_degree, self.v_degree);
                        self.points_on_grid(&us, &vs)
                    });
            for i in 0..2 * self.u_degree + 2 {
                let u = held.map_or_else(
                    || patch.u.low + patch.u.length() * i as f64 / (2 * self.u_degree + 1) as f64,
                    |h| h.us[patch.u_index + i],
                );
                for j in 0..2 * self.v_degree + 2 {
                    let v = held.map_or_else(
                        || {
                            patch.v.low
                                + patch.v.length() * j as f64 / (2 * self.v_degree + 1) as f64
                        },
                        |h| h.vs[patch.v_index + j],
                    );
                    let point = if let Some(held) = held {
                        held.cloud.points()[(patch.u_index + i) * held.vs.len() + patch.v_index + j]
                    } else if let Some(points) = &sparse_points {
                        points[i * (2 * self.v_degree + 2) + j]
                    } else {
                        self.point(u, v)
                    };
                    let distance = (point - p).norm_squared();
                    if distance < seed.0 {
                        seed = (distance, u, v);
                    }
                }
            }
            // At an interior upper knot the evaluator uses the next patch's
            // derivative. Start just inside this patch to retain its side.
            let inside = |t: f64, range: Interval, domain: Interval| {
                if t != range.high || t == domain.high {
                    return t;
                }
                let back = range.high - 32. * f64::EPSILON * range.high.abs().max(range.length());
                if range.low < back && back < range.high {
                    back
                } else {
                    range.at(0.5)
                }
            };
            let (u, v) = (inside(seed.1, patch.u, ud), inside(seed.2, patch.v, vd));
            if (u, v) == first_seed {
                continue;
            }
            let (u, v, _) = self.settle_on(p, u, v, stop);
            let distance = self.point(u, v).distance(p);
            if distance < best.0 {
                best = (distance, u, v);
                if distance <= stop {
                    break;
                }
                axis = (self.point(u, v) - p).normalized().unwrap_or(axis);
            }
        }
        (best.1, best.2)
    }

    /// The parameters of `p`, a point of the surface, searched for from a
    /// guess that is close, such as the parameters of a neighbouring point
    /// of a curve in the surface. `None` if the search does not end on
    /// `p`: the guess was not close enough, or `p` is off the surface, and
    /// [`NurbsSurface::parameters_of`] is the one to ask.
    pub fn parameters_near(&self, p: Point3, guess: (f64, f64)) -> Option<(f64, f64)> {
        let (ud, vd) = (self.u_domain(), self.v_domain());
        let u = bspline::settle(guess.0, ud.low, ud.high, self.u_periodic);
        let v = bspline::settle(guess.1, vd.low, vd.high, self.v_periodic);
        // Keep the parameters accurate enough to evaluate the normal,
        // even where a rational parameter barely moves the surface.
        let stop = 8. * f64::EPSILON * p.norm().max(1.);
        let (u, v, left) = self.settle_on(p, u, v, stop);
        (left <= tol::LINEAR).then_some((u, v))
    }

    /// Gauss–Newton steps from a start towards the point of the surface
    /// nearest `p`, until one is no longer than `stop`. Returns where the
    /// last step went and how far from `p` the surface was reckoned to be
    /// there when it was taken, which is infinite if the steps never
    /// became that short.
    fn settle_on(&self, p: Point3, mut u: f64, mut v: f64, stop: f64) -> (f64, f64, f64) {
        let (ud, vd) = (self.u_domain(), self.v_domain());
        for iteration in 0..50 {
            let d = self.derivs(u, v);
            let offset = d.point - p;
            // Normal equations of the linearised least-squares problem.
            let (a, b, c) = (d.du.norm_squared(), d.du.dot(d.dv), d.dv.norm_squared());
            let (f, g) = (d.du.dot(offset), d.dv.dot(offset));
            // Off-surface Gauss--Newton convergence can be arbitrarily
            // slow near a centre of curvature. Once close, include the
            // curvature terms of the squared-distance Hessian. Accept only
            // a positive-definite Hessian; the existing line search still
            // checks every step against the actual distance.
            let (mut aa, mut bb, mut cc) = (a, b, c);
            if iteration >= 3 && offset.norm() > 4. * stop {
                let second = self.derivs2(u, v);
                let (x, y, z) = (
                    a + offset.dot(second.duu),
                    b + offset.dot(second.duv),
                    c + offset.dot(second.dvv),
                );
                if x > 0. && z > 0. && x * z - y * y > f64::EPSILON * x * z {
                    (aa, bb, cc) = (x, y, z);
                }
            }
            let det = aa * cc - bb * bb;
            let (mut step_u, mut step_v) = if det.abs() > f64::EPSILON * aa * cc {
                ((bb * g - cc * f) / det, (bb * f - aa * g) / det)
            } else {
                // A degenerate direction, as at a pole: move along whichever
                // derivative has length.
                (
                    if a > 0.0 { -f / a } else { 0.0 },
                    if c > 0.0 { -g / c } else { 0.0 },
                )
            };
            // A step past the edge carries on round where the surface is
            // periodic and stops at the edge where it is not.
            // Rational weights can make a small spatial displacement
            // demand a large parameter step near an endpoint. Clamping
            // that step can bounce between opposite ends of the patch.
            // Backtrack against the actual surface before accepting it.
            let mut next_u = bspline::settle(u + step_u, ud.low, ud.high, self.u_periodic);
            let mut next_v = bspline::settle(v + step_v, vd.low, vd.high, self.v_periodic);
            // Do not reject a converged step for evaluation roundoff.
            let allowed = offset.norm() * (1. + 1e-9) + f64::EPSILON * (1. + p.norm());
            for _ in 0..32 {
                if self.point(next_u, next_v).distance(p) <= allowed {
                    break;
                }
                step_u *= 0.5;
                step_v *= 0.5;
                next_u = bspline::settle(u + step_u, ud.low, ud.high, self.u_periodic);
                next_v = bspline::settle(v + step_v, vd.low, vd.high, self.v_periodic);
            }
            if self.point(next_u, next_v).distance(p) > allowed {
                return (u, v, offset.norm());
            }
            let gone = |from: f64, to: f64, step: f64, periodic: bool| {
                if periodic {
                    step.abs()
                } else {
                    (to - from).abs()
                }
            };
            let moved = gone(u, next_u, step_u, self.u_periodic) * a.sqrt()
                + gone(v, next_v, step_v, self.v_periodic) * c.sqrt();
            let went = |from: f64, to: f64, step: f64, periodic: bool| {
                if periodic {
                    step
                } else {
                    to - from
                }
            };
            let left = offset
                + d.du * went(u, next_u, step_u, self.u_periodic)
                + d.dv * went(v, next_v, step_v, self.v_periodic);
            u = next_u;
            v = next_v;
            if moved <= stop {
                return (u, v, left.norm());
            }
        }
        (u, v, f64::INFINITY)
    }

    /// The weighted point at `(u, v)`, where beyond the range of the
    /// surface its first and last spans are carried on as the
    /// polynomials they are.
    fn homogeneous_beyond(&self, u: f64, v: f64) -> Homogeneous {
        let (uk, vk) = (self.u_knots.as_slice(), self.v_knots.as_slice());
        let su = bspline::find_span(uk, self.u_degree, self.n_u, u);
        let sv = bspline::find_span(vk, self.v_degree, self.n_v, v);
        let nu = bspline::basis(uk, self.u_degree, su, u);
        let nv = bspline::basis(vk, self.v_degree, sv, v);
        let mut sum = [0.0; 4];
        for (a, &along_u) in nu.iter().enumerate() {
            for (b, &along_v) in nv.iter().enumerate() {
                let held = self.control(su - self.u_degree + a, sv - self.v_degree + b);
                for part in 0..4 {
                    sum[part] += along_u * along_v * held[part];
                }
            }
        }
        sum
    }

    /// The surface on the given knots, repeated at their ends, that has
    /// the weighted points `value(u, v)` at the means of successive knots
    /// each way. In a direction it `closes` in, it is then made to close
    /// exactly, and if it is to be `smooth` there, with one slope of its
    /// weighted points across the join, which moves it from those points
    /// by no more than the fit is out elsewhere. Values that are already
    /// those of a surface on these knots must not be smoothed: a circle
    /// written as a quadratic turns the slope of its weights at its join.
    fn fitted(
        u: (usize, KnotVector),
        v: (usize, KnotVector),
        closes: (bool, bool),
        smooth: (bool, bool),
        mut value: impl FnMut(f64, f64) -> Result<Homogeneous>,
    ) -> Result<NurbsSurface> {
        let unsolved = GeomError::OutOfRange("knots of a surface to fit");
        let (uk, vk) = (u.1.as_slice(), v.1.as_slice());
        let (us, vs) = (bspline::sites(uk, u.0), bspline::sites(vk, v.0));
        let (n_u, n_v) = (us.len(), vs.len());
        // The values, a row to each site in u, and from them the control
        // values of the curves along u at each site in v.
        let mut across: Vec<Vec<Homogeneous>> = Vec::with_capacity(n_u);
        for &at_u in &us {
            let mut row = Vec::with_capacity(n_v);
            for &at_v in &vs {
                row.push(value(at_u, at_v)?);
            }
            across.push(row);
        }
        if !bspline::fit_through(uk, u.0, &us, &mut across) {
            return Err(unsolved);
        }
        // Then the same along v, a row to each site in v.
        let mut along: Vec<Vec<Homogeneous>> = (0..n_v)
            .map(|j| across.iter().map(|row| row[j]).collect())
            .collect();
        if !bspline::fit_through(vk, v.0, &vs, &mut along) {
            return Err(unsolved);
        }
        // A surface that closes on itself does so exactly, and where it
        // is to be smooth, with one slope across the join: the fit leaves
        // the slopes at its two ends different by about as much as it is
        // out anywhere, and each gives way half of that. The end knots are repeated, so
        // the slope at an end is the step between its last two control
        // values over the length of its last span.
        let ends = |knots: &[f64], degree: usize, count: usize| {
            (
                knots[degree + 1] - knots[degree],
                knots[count] - knots[count - 1],
            )
        };
        let mean = |a: Homogeneous, b: Homogeneous, first: f64, last: f64| {
            let mut slope = [0.0; 4];
            for part in 0..4 {
                slope[part] = 0.5 * (a[part] / first + b[part] / last);
            }
            slope
        };
        let apart =
            |a: Homogeneous, b: Homogeneous| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
        let moved = |a: Homogeneous, slope: Homogeneous, by: f64| {
            [0, 1, 2, 3].map(|part| a[part] + slope[part] * by)
        };
        if closes.1 {
            along[n_v - 1] = along[0].clone();
            if smooth.1 && v.0 >= 2 && n_v >= 4 {
                let (first, last) = ends(vk, v.0, n_v);
                // Four rows are read and two written at each place.
                #[allow(clippy::needless_range_loop)]
                for i in 0..n_u {
                    let slope = mean(
                        apart(along[1][i], along[0][i]),
                        apart(along[n_v - 1][i], along[n_v - 2][i]),
                        first,
                        last,
                    );
                    along[1][i] = moved(along[0][i], slope, first);
                    along[n_v - 2][i] = moved(along[n_v - 1][i], slope, -last);
                }
            }
        }
        if closes.0 {
            let (first, last) = ends(uk, u.0, n_u);
            for row in &mut along {
                row[n_u - 1] = row[0];
                if smooth.0 && u.0 >= 2 && n_u >= 4 {
                    let slope = mean(
                        apart(row[1], row[0]),
                        apart(row[n_u - 1], row[n_u - 2]),
                        first,
                        last,
                    );
                    row[1] = moved(row[0], slope, first);
                    row[n_u - 2] = moved(row[n_u - 1], slope, -last);
                }
            }
        }
        let mut points = Vec::with_capacity(n_u * n_v);
        let mut weights = Vec::with_capacity(n_u * n_v);
        for i in 0..n_u {
            for row in &along {
                let held = row[i];
                points.push(xyz(held) / held[3]);
                weights.push(held[3]);
            }
        }
        let plain = weights.iter().all(|&w| (w - 1.0).abs() <= 1e-14);
        NurbsSurface::new(
            NurbsDirection {
                degree: u.0,
                knots: u.1,
                count: n_u,
            },
            NurbsDirection {
                degree: v.0,
                knots: v.1,
                count: n_v,
            },
            points,
            (!plain).then_some(weights),
        )?
        .with_periodic(closes.0, closes.1)
    }

    /// Whether the first and last knots each way are repeated once more
    /// than the degree.
    fn is_clamped(&self) -> bool {
        let clamped = |knots: &KnotVector, degree: usize, count: usize| {
            let held = knots.as_slice();
            held[0] == held[degree] && held[count] == held[count + degree]
        };
        clamped(&self.u_knots, self.u_degree, self.n_u)
            && clamped(&self.v_knots, self.v_degree, self.n_v)
    }

    /// The same surface over its valid range, with the first and last
    /// knots each way repeated once more than the degree. A surface whose
    /// knots run on beyond its range, as those of one that closes smoothly
    /// on itself may, loses the knots and control points beyond.
    pub fn clamped(&self) -> Result<NurbsSurface> {
        let clamp = |knots: &KnotVector, degree: usize, count: usize| {
            let held = knots.as_slice();
            let (low, high) = (held[degree], held[count]);
            if held[0] == low && held[count + degree] == high {
                return Ok((knots.clone(), true));
            }
            let mut kept = vec![low; degree + 1];
            kept.extend(held.iter().copied().filter(|&k| k > low && k < high));
            kept.extend(std::iter::repeat(high).take(degree + 1));
            KnotVector::new(kept).map(|knots| (knots, false))
        };
        let (u_knots, u_was) = clamp(&self.u_knots, self.u_degree, self.n_u)?;
        let (v_knots, v_was) = clamp(&self.v_knots, self.v_degree, self.n_v)?;
        if u_was && v_was {
            return Ok(self.clone());
        }
        // The surface is one of those on the new knots: the one that
        // agrees with it at as many places as it has control points.
        NurbsSurface::fitted(
            (self.u_degree, u_knots),
            (self.v_degree, v_knots),
            (self.u_periodic, self.v_periodic),
            (false, false),
            |u, v| Ok(self.homogeneous_derivs(u, v)[0]),
        )
    }

    /// The same surface carried on beyond its edges to cover the ranges
    /// `u` and `v`, which must hold the ranges it has. Its first and last
    /// spans go on as the polynomials they are, so every point keeps its
    /// parameters. A direction in which the surface is periodic cannot be
    /// carried on, and a rational surface cannot be carried further than
    /// its weights stay positive.
    pub fn extended(&self, u: Interval, v: Interval) -> Result<NurbsSurface> {
        if !self.is_clamped() {
            return self.clamped()?.extended(u, v);
        }
        let stretch = |knots: &KnotVector, degree: usize, count: usize, to: Interval, periodic| {
            let held = knots.as_slice();
            let (low, high) = (held[degree], held[count]);
            if to.low == low && to.high == high {
                return Ok(knots.clone());
            }
            let whole = held[0] == low && held[count + degree] == high;
            if periodic || !whole || !(to.low <= low && to.high >= high) {
                return Err(GeomError::OutOfRange("range to carry a surface on over"));
            }
            let moved = (held.iter().enumerate())
                .map(|(k, &knot)| match k {
                    k if k <= degree => to.low,
                    k if k >= count => to.high,
                    _ => knot,
                })
                .collect();
            KnotVector::new(moved)
        };
        let u_knots = stretch(&self.u_knots, self.u_degree, self.n_u, u, self.u_periodic)?;
        let v_knots = stretch(&self.v_knots, self.v_degree, self.n_v, v, self.v_periodic)?;
        NurbsSurface::fitted(
            (self.u_degree, u_knots),
            (self.v_degree, v_knots),
            (self.u_periodic, self.v_periodic),
            (false, false),
            |u, v| Ok(self.homogeneous_beyond(u, v)),
        )
    }

    /// A surface that lies the signed `distance` from this one along its
    /// natural normal, to within `tolerance`, with each point at the
    /// parameters of the point it comes from.
    ///
    /// The surface that is exactly that far away is not a spline surface
    /// except in special cases: those are tried first, on the knots and
    /// with the weights of this surface, which gives the offsets of
    /// planes, cylinders, cones, spheres and tori written as splines
    /// exactly. Otherwise a surface of degree five or more each way is
    /// put through points of the true offset, on knots halved in whichever
    /// direction is still out, until it is within the tolerance half way
    /// between those points. That surface has one slope across every knot
    /// and across the join of a periodic direction, so it has one normal
    /// everywhere; a surface whose curvature jumps at a knot, whose true
    /// offset turns its slope there, is met only slowly or not at all. Fails if the offset turns the surface inside
    /// out, which it does where the distance is more than the radius the
    /// surface curves with on that side, or if the tolerance cannot be
    /// met with a few hundred thousand control points. Principal focal crossings
    /// are rejected at the fitting/validation samples, including simultaneous
    /// reversal of both tangent directions. This is not a continuous regularity
    /// or global injectivity certificate.
    pub fn offset(&self, distance: f64, tolerance: f64) -> Result<NurbsSurface> {
        // The least degree of a fitted offset. To a hundred millionth of
        // its size a cubic needs some hundreds of spans each way where
        // this needs some tens: the error falls as the sixth power of
        // the span, not the fourth.
        const RAISED: usize = 5;
        if !(distance.is_finite() && tolerance > 0.0) {
            return Err(GeomError::OutOfRange("distance or tolerance of an offset"));
        }
        if !self.is_clamped() {
            return self.clamped()?.offset(distance, tolerance);
        }
        let (ud, vd) = (self.u_domain(), self.v_domain());
        // The point of the true offset, the normal there and the weight
        // of this surface. Where the normal is not defined, as at a pole,
        // it is taken from a little way in.
        let turned = GeomError::OutOfRange("distance to offset a surface by, which folds it");
        let target = |u: f64, v: f64| -> Result<(Point3, Vec3, f64)> {
            let [held, ..] = self.homogeneous_derivs(u, v);
            let point = xyz(held) / held[3];
            let inward = |t: f64, range: Interval| {
                let step = 1e-6 * (range.high - range.low);
                if t - range.low < range.high - t {
                    t + step
                } else {
                    t - step
                }
            };
            let (at, normal) = [
                (u, v),
                (u, inward(v, vd)),
                (inward(u, ud), v),
                (inward(u, ud), inward(v, vd)),
            ]
            .into_iter()
            .find_map(|at| self.normal(at.0, at.1).map(|normal| (at, normal)))
            .ok_or(GeomError::OutOfRange(
                "surface to offset, which has no normal",
            ))?;
            if !self.derivs2(at.0, at.1).regular_offset(normal, distance) {
                return Err(turned);
            }
            Ok((point + normal * distance, normal, held[3]))
        };
        // How far a fitted surface is from the true offset at the worst
        // of some places, and whether it faces the other way there.
        let strays = |fit: &NurbsSurface, us: &[f64], vs: &[f64]| -> Result<f64> {
            let mut worst: f64 = 0.0;
            for &u in us {
                for &v in vs {
                    let (point, normal, _) = target(u, v)?;
                    worst = worst.max(fit.point(u, v).distance(point));
                    if fit.normal(u, v).is_some_and(|n| n.dot(normal) < 0.0) {
                        return Err(turned);
                    }
                }
            }
            Ok(worst)
        };
        // With this surface's weights or with none, and smoothed across
        // the join of a periodic direction or left as it comes.
        type Way = (usize, KnotVector);
        let fit = |u: &Way, v: &Way, weighted: bool, smooth: (bool, bool)| {
            NurbsSurface::fitted(
                u.clone(),
                v.clone(),
                (self.u_periodic, self.v_periodic),
                smooth,
                |u, v| {
                    let (point, _, weight) = target(u, v)?;
                    Ok(homogeneous(point, if weighted { weight } else { 1.0 }))
                },
            )
        };
        // Half way from each place a fit goes through to the next, where
        // it is furthest from them.
        let between = |sites: &[f64]| {
            (sites.windows(2))
                .filter(|pair| pair[1] > pair[0])
                .map(|pair| 0.5 * (pair[0] + pair[1]))
                .collect::<Vec<f64>>()
        };
        let measure = |fit: &NurbsSurface, u: &(usize, KnotVector), v: &(usize, KnotVector)| {
            let (us, vs) = (
                bspline::sites(u.1.as_slice(), u.0),
                bspline::sites(v.1.as_slice(), v.0),
            );
            let (mid_u, mid_v) = (between(&us), between(&vs));
            // Out along u alone, along v alone, and anywhere.
            Ok::<_, GeomError>([
                strays(fit, &mid_u, &vs)?,
                strays(fit, &us, &mid_v)?,
                strays(fit, &mid_u, &mid_v)?,
            ])
        };

        // On this surface's own knots, with its own weights.
        let mut u = (self.u_degree, self.u_knots.clone());
        let mut v = (self.v_degree, self.v_knots.clone());
        let mut keep = (false, false);
        if let Ok(same) = fit(&u, &v, true, (false, false)) {
            let [out_u, out_v, out] = measure(&same, &u, &v)?;
            // Knots repeated as often as the degree let the slope turn
            // there, and so does the join of a periodic direction, so
            // with either the fit has to be the offset itself, not
            // merely near it.
            let creased = |knots: &KnotVector, degree: usize, periodic: bool| {
                let (_, repeats) = knots.distinct();
                let inner = &repeats[1..repeats.len() - 1];
                periodic || inner.iter().any(|&m| m >= degree)
            };
            let allowed =
                if creased(&u.1, u.0, self.u_periodic) || creased(&v.1, v.0, self.v_periodic) {
                    1e-3 * tolerance
                } else {
                    tolerance
                };
            if out_u.max(out_v).max(out) <= allowed {
                return Ok(same);
            }
            // A direction along which the offset is the kind of curve
            // the surface already has, as up the side of a prism, stays
            // as it is.
            let exact = 1e-3 * tolerance;
            keep = (out_u <= exact, out_v <= exact);
            if keep == (true, true) {
                keep = (false, false);
            }
        }
        // Otherwise of degree five at least, one step less smooth at the knots
        // than this surface is, since the normal is a derivative, but
        // with one slope across every knot and every join: a surface
        // that has one normal everywhere by the way it is written. For
        // that its weights must be smooth too, which this surface's own
        // need not be, so it has none, unless a direction is kept as it
        // is and needs them.
        let weighted = keep.0 || keep.1;
        let smooth = (!keep.0, !keep.1);
        let raised = |degree: usize, knots: &KnotVector| {
            let to = degree.max(RAISED);
            let (values, repeats) = knots.distinct();
            let last = values.len() - 1;
            let repeats: Vec<usize> = (repeats.iter().enumerate())
                .map(|(k, &m)| match k {
                    k if k == 0 || k == last => to + 1,
                    _ => (m + to - degree + 1).min(to - 1),
                })
                .collect();
            KnotVector::from_distinct(&values, &repeats).map(|knots| (to, knots))
        };
        let halved = |held: &(usize, KnotVector)| {
            let (values, repeats) = held.1.distinct();
            let mut finer = Vec::with_capacity(2 * held.1.len());
            for (k, (&value, &m)) in values.iter().zip(&repeats).enumerate() {
                finer.extend(std::iter::repeat(value).take(m));
                if let Some(&next) = values.get(k + 1) {
                    finer.push(0.5 * (value + next));
                }
            }
            KnotVector::new(finer).map(|knots| (held.0, knots))
        };
        if !keep.0 {
            u = raised(u.0, &u.1)?;
        }
        if !keep.1 {
            v = raised(v.0, &v.1)?;
        }
        loop {
            let found = fit(&u, &v, weighted, smooth)?;
            let [out_u, out_v, out] = measure(&found, &u, &v)?;
            if out_u.max(out_v).max(out) <= tolerance {
                return Ok(found);
            }
            let (counts, limit) = (found.counts(), 400_000);
            // A direction kept as it is stays so.
            let (finer_u, finer_v) = match (
                !keep.0 && out_u > 0.5 * tolerance,
                !keep.1 && out_v > 0.5 * tolerance,
            ) {
                (false, false) => (!keep.0, !keep.1),
                both => both,
            };
            let next = (
                if finer_u { 2 * counts.0 } else { counts.0 },
                if finer_v { 2 * counts.1 } else { counts.1 },
            );
            if next.0 * next.1 > limit {
                return Err(GeomError::OutOfRange(
                    "tolerance of an offset surface, which could not be met",
                ));
            }
            if finer_u {
                u = halved(&u)?;
            }
            if finer_v {
                v = halved(&v)?;
            }
        }
    }

    /// A surface of the given degrees through the points `value(u, v)`
    /// gives with their weights, which need not come from a spline.
    ///
    /// It starts on the knots given, which must be repeated at their
    /// ends, and goes through the points at the means of successive
    /// knots. Spans containing probe errors are then halved in the
    /// directions marked in `refine`, until the surface is within
    /// `tolerance` of the points half way between those it goes through.
    /// In a `periodic` direction it closes on itself exactly, and with
    /// one slope if that direction is refined. Fails where `value` gives
    /// no point, and if the tolerance cannot be met within 64 refinements
    /// and a few hundred thousand control points.
    pub fn approximating(
        u: (usize, KnotVector),
        v: (usize, KnotVector),
        periodic: (bool, bool),
        refine: (bool, bool),
        tolerance: f64,
        value: &mut dyn FnMut(f64, f64) -> Option<(Point3, f64)>,
    ) -> Result<NurbsSurface> {
        const LIMIT: usize = 400_000;
        let unmet = GeomError::OutOfRange("tolerance of a fitted surface, which could not be met");
        let lost = GeomError::OutOfRange("point of a surface to fit, which could not be found");
        let smooth = (periodic.0 && refine.0, periodic.1 && refine.1);
        let refined = |held: &(usize, KnotVector), spans: &std::collections::BTreeSet<usize>| {
            let mut knots = held.1.as_slice().to_vec();
            for &span in spans {
                let (a, b) = (knots[span], knots[span + 1]);
                let middle = 0.5 * (a + b);
                if middle == a || middle == b {
                    return Err(unmet);
                }
                knots.push(middle);
            }
            knots.sort_by(f64::total_cmp);
            KnotVector::new(knots).map(|knots| (held.0, knots))
        };
        let between = |sites: &[f64]| {
            (sites.windows(2))
                .filter(|pair| pair[1] > pair[0])
                .map(|pair| 0.5 * (pair[0] + pair[1]))
                .collect::<Vec<f64>>()
        };
        let (mut u, mut v) = (u, v);
        for _ in 0..64 {
            let found = NurbsSurface::fitted(u.clone(), v.clone(), periodic, smooth, |u, v| {
                let (point, weight) = value(u, v).ok_or(lost)?;
                Ok(homogeneous(point, weight))
            })?;
            let (us, vs) = (
                bspline::sites(u.1.as_slice(), u.0),
                bspline::sites(v.1.as_slice(), v.0),
            );
            let (mid_u, mid_v) = (between(&us), between(&vs));
            let mut strays = |us: &[f64], vs: &[f64]| -> Result<_> {
                // Verification is a tensor grid too: share basis evaluations.
                let samples = found.points_on_grid(us, vs);
                let mut samples = samples.into_iter();
                let (mut bad_u, mut bad_v) = (
                    std::collections::BTreeSet::new(),
                    std::collections::BTreeSet::new(),
                );
                let mut worst: f64 = 0.0;
                for &at_u in us {
                    for &at_v in vs {
                        let (point, _) = value(at_u, at_v).ok_or(lost)?;
                        let error = samples.next().unwrap().distance(point);
                        worst = worst.max(error);
                        if error > 0.5 * tolerance {
                            bad_u.insert(bspline::find_span(u.1.as_slice(), u.0, found.n_u, at_u));
                            bad_v.insert(bspline::find_span(v.1.as_slice(), v.0, found.n_v, at_v));
                        }
                    }
                }
                Ok((worst, bad_u, bad_v))
            };
            let (out_u, bad_u, _) = strays(&mid_u, &vs)?;
            let (out_v, _, bad_v) = strays(&us, &mid_v)?;
            let (out, cross_u, cross_v) = strays(&mid_u, &mid_v)?;
            if out_u.max(out_v).max(out) <= tolerance {
                return Ok(found);
            }
            let (mut finer_u, mut finer_v) = (
                if refine.0 { bad_u } else { Default::default() },
                if refine.1 { bad_v } else { Default::default() },
            );
            // If only the mixed probes reveal the error, refine their spans
            // in the permitted directions. All three grids are checked again.
            if finer_u.is_empty() && finer_v.is_empty() {
                if refine.0 {
                    finer_u = cross_u;
                }
                if refine.1 {
                    finer_v = cross_v;
                }
            }
            let next = (found.n_u + finer_u.len(), found.n_v + finer_v.len());
            if (finer_u.is_empty() && finer_v.is_empty()) || next.0 * next.1 > LIMIT {
                return Err(unmet);
            }
            if !finer_u.is_empty() {
                u = refined(&u, &finer_u)?;
            }
            if !finer_v.is_empty() {
                v = refined(&v, &finer_v)?;
            }
        }
        Err(unmet)
    }

    /// The curve of the surface at one value of `v`, which runs along `u`,
    /// or with `along_u` false the curve at one value of `u`, which runs
    /// along `v`. The curve has the surface's own parameter along it.
    pub fn iso_curve(&self, along_u: bool, at: f64) -> Result<NurbsCurve> {
        // The direction the curve runs along, and the one held fixed.
        let (run, held) = if along_u {
            (
                (self.u_degree, &self.u_knots, self.n_u),
                (self.v_degree, &self.v_knots, self.n_v),
            )
        } else {
            (
                (self.v_degree, &self.v_knots, self.n_v),
                (self.u_degree, &self.u_knots, self.n_u),
            )
        };
        let (periodic, held_periodic) = if along_u {
            (self.u_periodic, self.v_periodic)
        } else {
            (self.v_periodic, self.u_periodic)
        };
        let (degree, knots, count) = held;
        let knots = knots.as_slice();
        let at = bspline::settle(at, knots[degree], knots[count], held_periodic);
        let span = bspline::find_span(knots, degree, count, at);
        let shares = bspline::basis(knots, degree, span, at);
        let mut points = Vec::with_capacity(run.2);
        let mut weights = Vec::with_capacity(run.2);
        for along in 0..run.2 {
            let mut sum = [0.0; 4];
            for (k, share) in shares.iter().enumerate() {
                let across = span - degree + k;
                let pole = if along_u {
                    self.control(along, across)
                } else {
                    self.control(across, along)
                };
                for (total, part) in sum.iter_mut().zip(pole) {
                    *total += share * part;
                }
            }
            points.push(xyz(sum) / sum[3]);
            weights.push(sum[3]);
        }
        let weights = self.weights.is_some().then_some(weights);
        NurbsCurve::new(run.0, run.1.clone(), points, weights)?.with_periodic(periodic)
    }

    /// The surface through `sections` in order: `u` runs along each
    /// section and `v` from the first to the last.
    ///
    /// The sections must be alike as curves: of one degree and on one knot
    /// vector, which [`NurbsCurve::made_alike`] makes them. Each is the curve
    /// of constant `v` at its parameter in `parameters`, which must
    /// increase. Without parameters, they grow from zero to one with the
    /// mean distance between the control points of successive sections.
    /// Across the sections the surface is of the given degree, lowered to
    /// fit when there are few, on averaged knots (Piegl and Tiller, *The
    /// NURBS Book*, sections 9.2.1 and 10.3). It is periodic in `u` if the
    /// sections are periodic.
    ///
    /// Sections with one set of weights, or none, are joined point by
    /// point and the surface has those weights along every section.
    /// Sections whose weights differ are joined as points of four
    /// coordinates, weight and all, and the surface is refused if that
    /// gives a control point a weight that is not positive.
    pub fn skin(
        sections: &[NurbsCurve],
        parameters: Option<&[f64]>,
        degree: usize,
    ) -> Result<NurbsSurface> {
        let n = sections.len();
        let Some(first) = sections.first().filter(|_| n >= 2 && degree >= 1) else {
            return Err(GeomError::CountMismatch("sections to skin"));
        };
        let m = first.points().len();
        let alike = sections.iter().all(|section| {
            section.degree() == first.degree()
                && section.knots() == first.knots()
                && section.points().len() == m
                && section.is_periodic() == first.is_periodic()
        });
        if !alike {
            return Err(GeomError::CountMismatch(
                "sections to skin, which must share a degree and knots",
            ));
        }
        let one_set_of_weights =
            sections
                .iter()
                .all(|section| match (section.weights(), first.weights()) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1e-12 * b),
                    _ => false,
                });
        let at: Vec<f64> = match parameters {
            Some(given) => {
                let rising = given.windows(2).all(|pair| pair[1] > pair[0]);
                if given.len() != n || !rising || given.iter().any(|t| !t.is_finite()) {
                    return Err(GeomError::OutOfRange("parameters of sections to skin"));
                }
                given.to_vec()
            }
            None => {
                let apart: Vec<f64> = (sections.windows(2))
                    .map(|pair| {
                        let (a, b) = (pair[0].points(), pair[1].points());
                        a.iter().zip(b).map(|(a, b)| a.distance(*b)).sum::<f64>() / m as f64
                    })
                    .collect();
                let total: f64 = apart.iter().sum();
                if apart.iter().any(|&d| d.is_nan() || d <= 0.0) || !total.is_finite() {
                    return Err(GeomError::OutOfRange("distance between sections to skin"));
                }
                let mut at = vec![0.0];
                let mut run = 0.0;
                for d in &apart[..n - 2] {
                    run += d;
                    at.push(run / total);
                }
                at.push(1.0);
                at
            }
        };
        let degree = degree.min(n - 1);
        let (low, high) = (at[0], at[n - 1]);
        let mut knots = vec![low; degree + 1];
        for j in 1..n - degree {
            knots.push(at[j..j + degree].iter().sum::<f64>() / degree as f64);
        }
        knots.extend(std::iter::repeat(high).take(degree + 1));
        // Row k says that the surface at the k-th parameter is the k-th
        // section. The rows are few, so they are solved in full, once for
        // all the columns of control points.
        let mut rows = vec![vec![0.0; n]; n];
        for (k, &t) in at.iter().enumerate() {
            let span = bspline::find_span(&knots, degree, n, t);
            let values = bspline::basis(&knots, degree, span, t);
            rows[k][span - degree..=span].copy_from_slice(&values);
        }
        // Each column of the net, down the sections. Where the weights
        // differ, the points are taken times their weights and the weights
        // follow as columns of their own.
        let weight = |s: &NurbsCurve, j: usize| s.weights().map_or(1.0, |w| w[j]);
        let mut columns: Vec<Vec<Point3>> = if one_set_of_weights {
            (0..m)
                .map(|j| sections.iter().map(|s| s.points()[j]).collect())
                .collect()
        } else {
            let weighted =
                (0..m).map(|j| (sections.iter().map(|s| s.points()[j] * weight(s, j))).collect());
            let weights = (0..m)
                .map(|j| (sections.iter().map(|s| Vec3::new(weight(s, j), 0.0, 0.0))).collect());
            weighted.chain(weights).collect()
        };
        for k in 0..n {
            let pivot = (k..n)
                .max_by(|&a, &b| rows[a][k].abs().total_cmp(&rows[b][k].abs()))
                .expect("a row at or below the diagonal");
            if rows[pivot][k].abs() < 1e-14 {
                return Err(GeomError::OutOfRange("parameters of sections to skin"));
            }
            rows.swap(k, pivot);
            for column in &mut columns {
                column.swap(k, pivot);
            }
            let (above, rest) = rows.split_at_mut(k + 1);
            let lead = &above[k];
            for (offset, row) in rest.iter_mut().enumerate() {
                let below = k + 1 + offset;
                let factor = row[k] / lead[k];
                if factor == 0.0 {
                    continue;
                }
                for (entry, &held) in row[k..].iter_mut().zip(&lead[k..]) {
                    *entry -= factor * held;
                }
                for column in &mut columns {
                    let held = column[k];
                    column[below] -= held * factor;
                }
            }
        }
        for column in &mut columns {
            for k in (0..n).rev() {
                let mut value = column[k];
                for i in k + 1..n {
                    value -= column[i] * rows[k][i];
                }
                column[k] = value / rows[k][k];
            }
        }
        let (points, weights): (Vec<Point3>, Option<Vec<f64>>) = if one_set_of_weights {
            let weights = first.weights().map(|weights| {
                (weights.iter())
                    .flat_map(|&w| std::iter::repeat(w).take(n))
                    .collect()
            });
            (columns.into_iter().flatten().collect(), weights)
        } else {
            let weights: Vec<f64> = columns[m..].iter().flatten().map(|w| w.x).collect();
            if weights.iter().any(|&w| w.is_nan() || w <= 0.0) {
                return Err(GeomError::OutOfRange(
                    "weights of sections to skin, which leave a weight that is not positive",
                ));
            }
            let points = (columns[..m].iter().flatten().zip(&weights))
                .map(|(&p, &w)| p / w)
                .collect();
            (points, Some(weights))
        };
        let u = NurbsDirection {
            degree: first.degree(),
            knots: first.knots().clone(),
            count: m,
        };
        let v = NurbsDirection {
            degree,
            knots: KnotVector::new(knots)?,
            count: n,
        };
        NurbsSurface::new(u, v, points, weights)?.with_periodic(first.is_periodic(), false)
    }

    /// The surface swept by turning `profile` once about the axis through
    /// `origin` along `axis`, as an exact rational surface.
    ///
    /// `u` is the angle of rotation on `[0, 2π]`, measured so that the
    /// profile itself is the curve `u = 0`, and `v` is the profile parameter.
    /// The surface is periodic in `u`.
    pub fn revolve(profile: &NurbsCurve, origin: Point3, axis: Vec3) -> Result<NurbsSurface> {
        let axis = axis
            .normalized()
            .ok_or(GeomError::NotUnit("axis of revolution"))?;
        let n_v = profile.points().len();
        let quarter_turns = 4;
        let n_u = 2 * quarter_turns + 1;
        let mut points = vec![Vec3::ZERO; n_u * n_v];
        let mut weights = vec![0.0; n_u * n_v];
        for (j, &q) in profile.points().iter().enumerate() {
            let profile_weight = profile.weights().map_or(1.0, |w| w[j]);
            let on_axis = origin + axis * (q - origin).dot(axis);
            // Radial and tangential offsets of this control point's circle.
            let radial = q - on_axis;
            let tangential = axis.cross(radial);
            for i in 0..n_u {
                // Even columns lie on the circle. Odd columns are the corners
                // of its circumscribed square, with weight cos 45°.
                let angle = FRAC_PI_2 * 0.5 * i as f64;
                let (reach, weight) = if i % 2 == 0 {
                    (1.0, 1.0)
                } else {
                    (SQRT_2, FRAC_1_SQRT_2)
                };
                points[i * n_v + j] =
                    on_axis + (radial * angle.cos() + tangential * angle.sin()) * reach;
                weights[i * n_v + j] = weight * profile_weight;
            }
        }
        let turn: Vec<f64> = (0..=quarter_turns).map(|k| FRAC_PI_2 * k as f64).collect();
        let mut multiplicities = vec![2; quarter_turns + 1];
        multiplicities[0] = 3;
        multiplicities[quarter_turns] = 3;
        let u = NurbsDirection {
            degree: 2,
            knots: KnotVector::from_distinct(&turn, &multiplicities)?,
            count: n_u,
        };
        let v = NurbsDirection {
            degree: profile.degree(),
            knots: profile.knots().clone(),
            count: n_v,
        };
        NurbsSurface::new(u, v, points, Some(weights))?.with_periodic(true, profile.is_periodic())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Circle;

    #[test]
    fn point_only_evaluation_preserves_full_evaluator() {
        let direction = |degree| {
            let mut knots = vec![0.; degree + 1];
            knots.push(0.13);
            knots.extend(std::iter::repeat(0.37).take(degree));
            knots.push(0.81);
            knots.extend(std::iter::repeat(1.).take(degree + 1));
            NurbsDirection {
                degree,
                count: knots.len() - degree - 1,
                knots: KnotVector::new(knots).unwrap(),
            }
        };
        let mut surfaces = vec![];
        for degree in 1..=9 {
            for rational in [false, true] {
                let (u, v) = (direction(degree), direction(1 + degree % 4));
                let points: Vec<_> = (0..u.count)
                    .flat_map(|i| {
                        (0..v.count)
                            .map(move |j| Vec3::new(i as f64, j as f64, ((i + j * 3) as f64).sin()))
                    })
                    .collect();
                let weights =
                    rational.then(|| (0..points.len()).map(|i| 0.3 + (i % 7) as f64).collect());
                surfaces.push(NurbsSurface::new(u, v, points, weights).unwrap());
            }
        }
        let circle = Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, 2.).unwrap();
        let profile = NurbsCurve::arc(&circle, -1., 1.).unwrap();
        surfaces.push(NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap());
        for surface in surfaces {
            let samples = [
                -0.1,
                0.,
                0.13,
                0.37 - 1e-10,
                0.37,
                0.37 + 1e-10,
                0.81,
                1.,
                1.1,
            ];
            for u in samples {
                for v in samples {
                    let (u, v) = (surface.u_domain().at(u), surface.v_domain().at(v));
                    assert_eq!(surface.point(u, v), surface.derivs(u, v).point);
                }
            }
        }
    }

    #[test]
    fn fitting_local_curvature_changes_does_not_refine_the_whole_tensor_grid() {
        let value = |u: f64, v: f64| {
            Vec3::new(
                u,
                v,
                (u - 0.37).abs().powi(3) + 0.6 * (v - 0.63).abs().powi(3),
            )
        };
        let tolerance = 1e-10;
        let surface = NurbsSurface::approximating(
            (3, KnotVector::bezier(3, 0., 1.).unwrap()),
            (3, KnotVector::bezier(3, 0., 1.).unwrap()),
            (false, false),
            (true, true),
            tolerance,
            &mut |u, v| Some((value(u, v), 1.)),
        )
        .unwrap();
        assert!(surface.points().len() < 10000, "{:?}", surface.counts());
        let mut us: Vec<_> = (0..=100).map(|i| i as f64 / 100.).collect();
        let mut vs = us.clone();
        for power in 1..=8 {
            for sign in [-1., 1.] {
                us.push(0.37 + sign * 10f64.powi(-power));
                vs.push(0.63 + sign * 10f64.powi(-power));
            }
        }
        for &u in &us {
            for &v in &vs {
                assert!(surface.point(u, v).distance(value(u, v)) < 2. * tolerance);
            }
        }
    }

    #[test]
    fn prepared_isoparametric_partials_match_direct_rational_evaluation() {
        let dir = |degree| NurbsDirection {
            degree,
            knots: KnotVector::bezier(degree, -2., 3.).unwrap(),
            count: degree + 1,
        };
        let points = (0..10)
            .flat_map(|i| {
                (0..5).map(move |j| Vec3::new(i as f64, j as f64, ((i + 2 * j) as f64).sin()))
            })
            .collect();
        let weights = (0..50).map(|i| 0.5 + (i % 7) as f64).collect();
        let high = NurbsSurface::new(dir(9), dir(4), points, Some(weights)).unwrap();
        let circle = Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, 2.).unwrap();
        let profile = NurbsCurve::arc(&circle, -1., 1.).unwrap();
        let periodic = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
        for surface in [patch(), high, periodic] {
            for along in [false, true] {
                let (run, held) = if along {
                    (surface.u_domain(), surface.v_domain())
                } else {
                    (surface.v_domain(), surface.u_domain())
                };
                for k in -1..=11 {
                    let at = held.at(k as f64 / 10.);
                    let prepared = surface.iso_derivatives(along, at);
                    for j in -1..=21 {
                        let t = run.at(j as f64 / 20.);
                        let expected = if along {
                            surface.derivs(t, at)
                        } else {
                            surface.derivs(at, t)
                        };
                        let got = prepared(t);
                        for (a, b) in [
                            (got.point, expected.point),
                            (got.du, expected.du),
                            (got.dv, expected.dv),
                        ] {
                            assert!(a.distance(b) < 2e-11 * (1. + b.norm()));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_search_from_nearby_finds_what_the_whole_search_finds() {
        // Part of a torus, turned the whole way round its axis.
        let arc = Circle::new(Point3::new(3.0, 0.0, 0.0), Vec3::Y, Vec3::X, 1.0).unwrap();
        let turned = NurbsSurface::revolve(
            &NurbsCurve::arc(&arc, -1.0, 2.0).unwrap(),
            Point3::ZERO,
            Vec3::Z,
        )
        .unwrap();
        let (ud, vd) = (turned.u_domain(), turned.v_domain());
        // Along a slanted path over the surface, each point from the one
        // before, far enough round to pass the seam.
        let at = |k: usize| {
            let t = k as f64 / 200.0;
            (
                ud.low + (ud.high - ud.low) * (0.2 + 1.3 * t),
                vd.low + (vd.high - vd.low) * (0.1 + 0.8 * t),
            )
        };
        let mut before: Option<(f64, f64)> = None;
        for k in 0..=200 {
            let (u, v) = at(k);
            let p = turned.point(u, v);
            let whole = turned.parameters_of(p);
            assert!(turned.point(whole.0, whole.1).distance(p) < 1e-9);
            if let Some(guess) = before {
                let near = turned.parameters_near(p, guess).expect("close enough");
                assert!(turned.point(near.0, near.1).distance(p) < 1e-9, "{k}");
                let round = (near.0 - whole.0).abs();
                let round = round.min((round - (ud.high - ud.low)).abs());
                assert!(round < 1e-8 && (near.1 - whole.1).abs() < 1e-8, "{k}");
                assert!(ud.contains(near.0, 0.0) && vd.contains(near.1, 0.0));
            }
            before = Some(whole);
        }
        // A point off the surface is not found this way, and neither is
        // one that lies beyond an edge the search runs into.
        let (u, v) = at(40);
        let d = turned.derivs(u, v);
        let off = d.point + d.du.cross(d.dv).normalized().unwrap() * 1e-4;
        assert!(turned.parameters_near(off, (u, v)).is_none());
        let past = turned.point(u, vd.high) + turned.derivs(u, vd.high).dv * 0.05;
        assert!(turned.parameters_near(past, (u, vd.high - 0.01)).is_none());
    }

    /// A gently waved patch, cubic each way on uneven knots, with or
    /// without uneven weights.
    fn waved(rational: bool) -> NurbsSurface {
        let direction = || NurbsDirection {
            degree: 3,
            knots: KnotVector::new(vec![0.0, 0.0, 0.0, 0.0, 0.8, 1.7, 3.0, 3.0, 3.0, 3.0]).unwrap(),
            count: 6,
        };
        let points: Vec<Point3> = (0..6)
            .flat_map(|i| {
                (0..6).map(move |j| {
                    let (x, y) = (i as f64, j as f64);
                    Point3::new(x, y, 0.4 * (0.7 * x).sin() * (0.6 * y + 0.3).cos())
                })
            })
            .collect();
        let weights = rational.then(|| (0..36).map(|k| 1.0 + 0.3 * (k as f64).sin()).collect());
        NurbsSurface::new(direction(), direction(), points, weights).unwrap()
    }

    #[test]
    fn a_clamped_surface_is_the_same_surface_and_can_be_offset() {
        // A tube whose knots run on round it past where it closes.
        let count = 9;
        let direction = |degree: usize, knots: Vec<f64>, count: usize| NurbsDirection {
            degree,
            knots: KnotVector::new(knots).unwrap(),
            count,
        };
        let round = direction(
            3,
            (0..count + 7).map(|i| i as f64 - 3.0).collect(),
            count + 3,
        );
        let up = direction(2, vec![-1.0, -0.5, 0.0, 1.0, 2.0, 2.5, 3.0], 4);
        let points: Vec<Point3> = (0..count + 3)
            .flat_map(|i| {
                let t = std::f64::consts::TAU * (i % count) as f64 / count as f64;
                (0..4).map(move |j| {
                    let r = 2.0 + 0.3 * (2.0 * t).cos() + 0.1 * j as f64;
                    Point3::new(r * t.cos(), r * t.sin(), j as f64)
                })
            })
            .collect();
        let tube = NurbsSurface::new(round, up, points, None)
            .unwrap()
            .with_periodic(true, false)
            .unwrap();
        let clamped = tube.clamped().unwrap();
        let (ud, vd) = (tube.u_domain(), tube.v_domain());
        assert_eq!((clamped.u_domain(), clamped.v_domain()), (ud, vd));
        assert_eq!(clamped.counts(), (count + 3, 4));
        assert_eq!(clamped.is_periodic(), (true, false));
        assert!(clamped.is_clamped() && !tube.is_clamped());
        for i in 0..=60 {
            for j in 0..=12 {
                let (u, v) = (ud.at(i as f64 / 60.0), vd.at(j as f64 / 12.0));
                assert!(clamped.point(u, v).distance(tube.point(u, v)) < 1e-13);
            }
        }
        // Offsetting and carrying on clamp it first.
        let moved = tube.offset(0.2, 1e-6).unwrap();
        let taller = tube
            .extended(ud, Interval::new(vd.low - 0.5, vd.high + 0.5))
            .unwrap();
        for i in 0..=60 {
            for j in 0..=12 {
                let (u, v) = (ud.at(i as f64 / 60.0), vd.at(j as f64 / 12.0));
                let exact = tube.point(u, v) + tube.normal(u, v).unwrap() * 0.2;
                assert!(moved.point(u, v).distance(exact) < 1.5e-6);
                assert!(taller.point(u, v).distance(tube.point(u, v)) < 1e-13);
            }
        }
    }

    #[test]
    fn a_surface_carried_on_is_the_same_polynomial_beyond_its_edges() {
        // (u, v, u²v) over the unit square, as one span each way.
        let u = NurbsDirection {
            degree: 2,
            knots: KnotVector::bezier(2, 0.0, 1.0).unwrap(),
            count: 3,
        };
        let v = NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0.0, 1.0).unwrap(),
            count: 2,
        };
        let points: Vec<Point3> = [(0.0, 0.0), (0.5, 0.0), (1.0, 1.0)]
            .into_iter()
            .flat_map(|(x, squared)| [0.0, 1.0].map(|y| Point3::new(x, y, squared * y)))
            .collect();
        let patch = NurbsSurface::new(u, v, points, None).unwrap();
        let wider = patch
            .extended(Interval::new(-0.5, 2.0), Interval::new(-1.0, 3.0))
            .unwrap();
        assert_eq!(wider.u_domain(), Interval::new(-0.5, 2.0));
        assert_eq!(wider.v_domain(), Interval::new(-1.0, 3.0));
        assert_eq!(wider.counts(), patch.counts());
        for i in 0..=20 {
            for j in 0..=20 {
                let (u, v) = (-0.5 + 2.5 * i as f64 / 20.0, -1.0 + 4.0 * j as f64 / 20.0);
                let apart = wider.point(u, v).distance(Point3::new(u, v, u * u * v));
                assert!(apart < 1e-13, "{u} {v}: {apart}");
            }
        }
        // A waved patch keeps every point where it was, and a quarter of
        // a cylinder carried on round is more of the same cylinder.
        for patch in [waved(false), waved(true)] {
            let wider = patch
                .extended(Interval::new(-0.2, 3.1), Interval::new(0.0, 3.4))
                .unwrap();
            for i in 0..=30 {
                for j in 0..=30 {
                    let (u, v) = (3.0 * i as f64 / 30.0, 3.0 * j as f64 / 30.0);
                    assert!(wider.point(u, v).distance(patch.point(u, v)) < 1e-12);
                }
            }
            assert!(patch
                .extended(Interval::new(0.5, 3.0), Interval::new(0.0, 3.0))
                .is_err());
        }
        let ring = Circle::new(Point3::ZERO, Vec3::Z, Vec3::X, 2.0).unwrap();
        let arc = NurbsCurve::arc(&ring, 0.0, FRAC_PI_2).unwrap();
        let above = arc.transformed(&Transform::translation(Vec3::Z * 3.0));
        let quarter = NurbsSurface::skin(&[arc, above], None, 1).unwrap();
        let (ud, vd) = (quarter.u_domain(), quarter.v_domain());
        let more = quarter
            .extended(
                Interval::new(ud.low - 0.3, ud.high + 0.3),
                Interval::new(vd.low, vd.high + 1.0),
            )
            .unwrap();
        for i in 0..=40 {
            let p = more.point(
                ud.low - 0.3 + (ud.length() + 0.6) * i as f64 / 40.0,
                vd.high + 1.0,
            );
            assert!((p.x.hypot(p.y) - 2.0).abs() < 1e-12 && p.z > 3.0);
        }
        // Round a whole turn there is nowhere to carry on to.
        let turned = NurbsSurface::revolve(
            &NurbsCurve::segment(Point3::new(2.0, 0.0, 0.0), Point3::new(2.0, 0.0, 1.0)).unwrap(),
            Point3::ZERO,
            Vec3::Z,
        )
        .unwrap();
        let (ud, vd) = (turned.u_domain(), turned.v_domain());
        assert!(turned
            .extended(Interval::new(ud.low - 0.1, ud.high), vd)
            .is_err());
        assert!(turned
            .extended(ud, Interval::new(vd.low - 0.5, vd.high + 0.5))
            .is_ok());
    }

    #[test]
    fn offsets_of_turned_surfaces_are_exact_and_others_are_within_tolerance() {
        // A cylinder and part of a torus as splines: their offsets are
        // splines on the same knots, found at the first try.
        let upright = NurbsCurve::segment(Point3::new(2.0, 0.0, 0.0), Point3::new(2.0, 0.0, 3.0));
        let cylinder = NurbsSurface::revolve(&upright.unwrap(), Point3::ZERO, Vec3::Z).unwrap();
        for by in [0.5, -0.75] {
            let moved = cylinder.offset(by, 1e-10).unwrap();
            assert_eq!(moved.counts(), cylinder.counts());
            assert_eq!(moved.is_periodic(), (true, false));
            let (ud, vd) = (moved.u_domain(), moved.v_domain());
            for i in 0..=50 {
                for j in 0..=5 {
                    let (u, v) = (ud.at(i as f64 / 50.0), vd.at(j as f64 / 5.0));
                    let (p, q) = (moved.point(u, v), cylinder.point(u, v));
                    assert!((p.x.hypot(p.y) - 2.0 - by).abs() < 1e-12);
                    // Each point at the parameters of the one it came from.
                    assert!((p.distance(q) - by.abs()).abs() < 1e-12);
                }
            }
        }
        let arc = Circle::new(Point3::new(3.0, 0.0, 0.0), Vec3::Y, Vec3::X, 1.0).unwrap();
        let tube = NurbsSurface::revolve(
            &NurbsCurve::arc(&arc, -1.0, 2.0).unwrap(),
            Point3::ZERO,
            Vec3::Z,
        )
        .unwrap();
        let (ud, vd) = (tube.u_domain(), tube.v_domain());
        let outward = (tube.point(ud.low, vd.at(0.5)) - Point3::new(3.0, 0.0, 0.0))
            .dot(tube.normal(ud.low, vd.at(0.5)).unwrap());
        for by in [0.25, -0.25] {
            let moved = tube.offset(by, 1e-10).unwrap();
            assert_eq!(moved.counts(), tube.counts());
            for i in 0..=40 {
                for j in 0..=20 {
                    let p = moved.point(ud.at(i as f64 / 40.0), vd.at(j as f64 / 20.0));
                    let from_ring = (p.x.hypot(p.y) - 3.0).hypot(p.z);
                    assert!((from_ring - 1.0 - by * outward).abs() < 1e-12);
                }
            }
        }
        // A cylinder cannot shrink past its axis.
        assert!(cylinder.offset(-2.5, 1e-9).is_err());
        assert!(cylinder.offset(0.5, 0.0).is_err());

        // A waved patch: the offset is not a spline, and is met to the
        // tolerance asked for, with more control points the finer it is.
        for rational in [false, true] {
            let patch = waved(rational);
            let mut counts = Vec::new();
            for tolerance in [1e-4, 1e-6] {
                let moved = patch.offset(0.15, tolerance).unwrap();
                counts.push(moved.counts().0 * moved.counts().1);
                let mut worst: f64 = 0.0;
                for i in 0..=77 {
                    for j in 0..=77 {
                        let (u, v) = (3.0 * i as f64 / 77.0, 3.0 * j as f64 / 77.0);
                        let exact = patch.point(u, v) + patch.normal(u, v).unwrap() * 0.15;
                        worst = worst.max(moved.point(u, v).distance(exact));
                    }
                }
                assert!(worst <= 1.5 * tolerance, "{rational} {tolerance}: {worst}");
            }
            assert!(counts[1] > counts[0] && counts[0] > 36, "{counts:?}");
        }

        // The wall of a prism on a closed wavy curve: straight up and
        // down it stays as it was, and it still closes on itself.
        let count = 11;
        let around: Vec<Point3> = (0..count + 3)
            .map(|i| {
                let t = std::f64::consts::TAU * (i % count) as f64 / count as f64;
                let r = 2.0 + 0.4 * (2.0 * t).sin();
                Point3::new(r * t.cos(), 0.7 * r * t.sin(), 0.0)
            })
            .collect();
        let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
        let foot = NurbsCurve::new(3, KnotVector::new(knots).unwrap(), around, None).unwrap();
        let foot = foot.clamped().unwrap();
        let top = foot.transformed(&Transform::translation(Vec3::Z * 2.0));
        let wall = NurbsSurface::skin(&[foot, top], None, 1)
            .unwrap()
            .with_periodic(true, false)
            .unwrap();
        let moved = wall.offset(0.1, 1e-7).unwrap();
        assert_eq!(moved.counts().1, 2);
        assert_eq!(moved.is_periodic(), (true, false));
        assert_eq!(moved.is_closed(), (true, false));
        // It has one normal across where it closes and across every
        // knot, as near as numbers go.
        let (ud, vd) = (moved.u_domain(), moved.v_domain());
        let (knots, repeats) = moved.u_knots().distinct();
        assert!(repeats[1..repeats.len() - 1]
            .iter()
            .all(|&m| m < moved.u_degree()));
        for (k, &knot) in knots[..knots.len() - 1].iter().enumerate() {
            let before = if k == 0 { ud.high } else { knot - 1e-13 };
            for j in 0..=4 {
                let v = vd.at(j as f64 / 4.0);
                let turn =
                    (moved.normal(before, v).unwrap()).distance(moved.normal(knot, v).unwrap());
                assert!(turn < 1e-10, "{knot}: {turn}");
            }
        }
        let (ud, vd) = (wall.u_domain(), wall.v_domain());
        for i in 0..=300 {
            for j in 0..=3 {
                let (u, v) = (ud.at(i as f64 / 300.0), vd.at(j as f64 / 3.0));
                let exact = wall.point(u, v) + wall.normal(u, v).unwrap() * 0.1;
                assert!(moved.point(u, v).distance(exact) <= 1.5e-7);
            }
        }
    }

    #[test]
    fn the_offset_of_a_wall_from_a_circle_to_an_ellipse_has_one_normal_everywhere() {
        // Quadratic round the sections, with the weights of a circle and
        // knots at the quarter turns repeated as often as the degree:
        // its weighted points turn their slope there, but it does not.
        let low = NurbsCurve::conic(Point3::ZERO, Vec3::X * 2.0, Vec3::Y * 2.0).unwrap();
        let high = NurbsCurve::conic(Point3::new(0.0, 0.0, 2.0), Vec3::X * 3.0, Vec3::Y * 1.5);
        let wall = NurbsSurface::skin(&[low, high.unwrap()], None, 1)
            .unwrap()
            .with_periodic(true, false)
            .unwrap();
        assert!(wall.is_rational());
        let tolerance = 1e-6;
        let moved = wall.offset(-0.2, tolerance).unwrap();
        // The offset needs no weights, and is written so that its slope
        // cannot turn at a knot or where it closes.
        assert!(!moved.is_rational());
        assert_eq!(moved.is_periodic(), (true, false));
        let (ud, vd) = (moved.u_domain(), moved.v_domain());
        assert_eq!((ud, vd), (wall.u_domain(), wall.v_domain()));
        for (knots, degree) in [
            (moved.u_knots(), moved.u_degree()),
            (moved.v_knots(), moved.v_degree()),
        ] {
            let (_, repeats) = knots.distinct();
            assert!(repeats[1..repeats.len() - 1].iter().all(|&m| m < degree));
        }
        let (knots, _) = moved.u_knots().distinct();
        for (k, &knot) in knots[..knots.len() - 1].iter().enumerate() {
            let before = if k == 0 { ud.high } else { knot - 1e-13 };
            for j in 0..=6 {
                let v = vd.at(j as f64 / 6.0);
                let turn =
                    (moved.normal(before, v).unwrap()).distance(moved.normal(knot, v).unwrap());
                assert!(turn < 1e-10, "{knot} {v}: {turn}");
            }
        }
        let mut worst: f64 = 0.0;
        for i in 0..=240 {
            for j in 0..=24 {
                let (u, v) = (ud.at(i as f64 / 240.0), vd.at(j as f64 / 24.0));
                let exact = wall.point(u, v) + wall.normal(u, v).unwrap() * -0.2;
                worst = worst.max(moved.point(u, v).distance(exact));
            }
        }
        assert!(worst <= 1.5 * tolerance, "{worst}");
    }

    #[test]
    fn a_surface_is_fitted_to_points_that_come_from_no_spline() {
        // A tube of circles whose radius swells and shrinks along it
        // and whose ends are waved: sines and cosines both ways, which
        // no spline without weights holds, so the fit has to refine
        // round it and along it.
        let point = |u: f64, v: f64| {
            let r = 1.0 + 0.2 * (2.0 * v).sin();
            Point3::new(r * u.cos(), r * u.sin(), v + 0.1 * (3.0 * u).sin())
        };
        let knots = |low: f64, high: f64| KnotVector::bezier(5, low, high).unwrap();
        let tolerance = 1e-8;
        let tube = NurbsSurface::approximating(
            (5, knots(0.0, std::f64::consts::TAU)),
            (5, knots(0.0, 3.0)),
            (true, false),
            (true, true),
            tolerance,
            &mut |u, v| Some((point(u, v), 1.0)),
        )
        .unwrap();
        assert_eq!(tube.is_periodic(), (true, false));
        assert_eq!(tube.is_closed(), (true, false));
        assert!(!tube.is_rational());
        let (ud, vd) = (tube.u_domain(), tube.v_domain());
        let mut worst: f64 = 0.0;
        for i in 0..=300 {
            for j in 0..=150 {
                let (u, v) = (ud.at(i as f64 / 300.0), vd.at(j as f64 / 150.0));
                worst = worst.max(tube.point(u, v).distance(point(u, v)));
            }
        }
        assert!(worst <= 1.5 * tolerance, "{worst}");
        // One normal across where it closes.
        for j in 0..=10 {
            let v = vd.at(j as f64 / 10.0);
            let turn = (tube.normal(ud.low, v).unwrap()).distance(tube.normal(ud.high, v).unwrap());
            assert!(turn < 1e-10, "{turn}");
        }
        // A direction that may not be refined and cannot hold the points
        // is an error, as is a point that cannot be given.
        let fixed = NurbsSurface::approximating(
            (5, knots(0.0, std::f64::consts::TAU)),
            (1, KnotVector::bezier(1, 0.0, 3.0).unwrap()),
            (true, false),
            (true, false),
            tolerance,
            &mut |u, v| Some((point(u, v), 1.0)),
        );
        assert!(fixed.is_err());
        let lost = NurbsSurface::approximating(
            (5, knots(0.0, 1.0)),
            (5, knots(0.0, 1.0)),
            (false, false),
            (true, true),
            tolerance,
            &mut |u, v| (u < 0.9).then(|| (point(u, v), 1.0)),
        );
        assert!(lost.is_err());
    }

    #[test]
    fn both_ways_of_evaluating_agree() {
        // A rational surface of mixed degree with uneven knots.
        let arc = Circle::new(Point3::new(3.0, 0.0, 0.0), Vec3::Y, Vec3::X, 1.0).unwrap();
        let turned = NurbsSurface::revolve(
            &NurbsCurve::arc(&arc, -1.0, 2.0).unwrap(),
            Point3::ZERO,
            Vec3::Z,
        )
        .unwrap();
        // A cubic by quartic patch with uneven knots, some of them double,
        // and uneven weights.
        let u = NurbsDirection {
            degree: 3,
            knots: KnotVector::new(vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.3, 1.1, 2.0, 2.0, 2.0, 2.0])
                .unwrap(),
            count: 7,
        };
        let v = NurbsDirection {
            degree: 4,
            knots: KnotVector::new(vec![
                -1.0, -1.0, -1.0, -1.0, -1.0, 0.2, 0.9, 3.0, 3.0, 3.0, 3.0, 3.0,
            ])
            .unwrap(),
            count: 7,
        };
        let net = |i: usize, j: usize| {
            let (x, y) = (i as f64, j as f64);
            Point3::new(
                x + 0.2 * (1.7 * y).sin(),
                y - 0.3 * (0.9 * x).cos(),
                (0.8 * x + 0.5 * y).sin(),
            )
        };
        let points: Vec<Point3> = (0..7)
            .flat_map(|i| (0..7).map(move |j| net(i, j)))
            .collect();
        let weights: Vec<f64> = (0..49).map(|k| 1.0 + 0.5 * (k as f64).sin()).collect();
        let patch = NurbsSurface::new(u, v, points, Some(weights)).unwrap();
        for surface in [turned, patch] {
            let (du, dv) = (surface.u_domain(), surface.v_domain());
            for i in 0..=40 {
                for j in 0..=40 {
                    let (u, v) = (du.at(i as f64 / 40.0), dv.at(j as f64 / 40.0));
                    let (uk, vk) = (surface.u_knots.as_slice(), surface.v_knots.as_slice());
                    let su = bspline::find_span(uk, surface.u_degree, surface.n_u, u);
                    let sv = bspline::find_span(vk, surface.v_degree, surface.n_v, v);
                    let fast = surface.homogeneous_derivs(u, v);
                    let slow = surface.homogeneous_derivs_by_rows(u, v, su, sv);
                    for (a, b) in fast.iter().flatten().zip(slow.iter().flatten()) {
                        assert!((a - b).abs() <= 1e-12 * (1.0 + b.abs()), "{u} {v}: {a} {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn iso_curves_lie_on_their_surface() {
        // A rational surface of revolution, closed round `u`.
        let arc = Circle::new(Point3::new(3.0, 0.0, 0.0), Vec3::Y, Vec3::X, 1.0).unwrap();
        let profile = NurbsCurve::arc(&arc, -1.0, 2.0).unwrap();
        let surface = NurbsSurface::revolve(&profile, Point3::ZERO, Vec3::Z).unwrap();
        let (du, dv) = (surface.u_domain(), surface.v_domain());
        for k in 0..=7 {
            let v = dv.low + dv.length() * k as f64 / 7.0;
            let ring = surface.iso_curve(true, v).unwrap();
            assert!(ring.is_periodic());
            assert_eq!(ring.domain(), du);
            let u = du.low + du.length() * k as f64 / 7.0;
            let meridian = surface.iso_curve(false, u).unwrap();
            assert!(!meridian.is_periodic());
            assert_eq!(meridian.domain(), dv);
            for i in 0..=40 {
                let s = i as f64 / 40.0;
                let (uu, vv) = (du.low + du.length() * s, dv.low + dv.length() * s);
                assert!(ring.point(uu).distance(surface.point(uu, v)) < 1e-13);
                assert!(meridian.point(vv).distance(surface.point(u, vv)) < 1e-13);
                let along = (ring.derivs(uu).d1 - surface.derivs(uu, v).du).norm();
                assert!(along < 1e-12, "{along}");
            }
        }
    }

    #[test]
    fn sections_with_different_weights_are_skinned_weights_and_all() {
        // A circle, a wavy cubic and an ellipse, made alike.
        let wave: Vec<Point3> = (0..=16)
            .map(|i| {
                let t = std::f64::consts::TAU * (i % 16) as f64 / 16.0;
                let r = 1.5 + 0.2 * (2.0 * t).cos();
                Point3::new(r * t.cos(), r * t.sin(), 1.0)
            })
            .collect();
        let given = [
            NurbsCurve::conic(Point3::ZERO, Vec3::X * 2.0, Vec3::Y * 2.0).unwrap(),
            (NurbsCurve::interpolate(&wave, 3).unwrap())
                .with_periodic(true)
                .unwrap(),
            NurbsCurve::conic(Point3::new(0.0, 0.0, 2.5), Vec3::X * 3.0, Vec3::Y).unwrap(),
        ];
        let sections = NurbsCurve::made_alike(&given).unwrap();
        assert!(sections[0].is_rational() && !sections[1].is_rational());
        let at = [0.0, 0.4, 1.0];
        let surface = NurbsSurface::skin(&sections, Some(&at), 2).unwrap();
        assert!(surface.is_rational());
        assert!(surface.weights().unwrap().iter().all(|&w| w > 0.0));
        let domain = surface.u_domain();
        for (section, &v) in given.iter().zip(&at) {
            let own = section.domain();
            for i in 0..=120 {
                let s = i as f64 / 120.0;
                let apart = surface
                    .point(domain.at(s), v)
                    .distance(section.point(own.at(s)));
                assert!(apart < 1e-11, "{v} {s} {apart}");
            }
        }
        // Weights that would pass through nothing are refused.
        let heavy = |w: f64| {
            let points = vec![
                Point3::ZERO,
                Point3::new(1.0, w, 0.0),
                Point3::new(2.0, 0.0, w),
            ];
            let knots = KnotVector::bezier(2, 0.0, 1.0).unwrap();
            NurbsCurve::new(2, knots, points, Some(vec![1.0, w, 1.0])).unwrap()
        };
        let swinging = [heavy(1.0), heavy(40.0), heavy(1.0), heavy(40.0), heavy(1.0)];
        assert!(NurbsSurface::skin(&swinging, None, 4).is_err());
    }

    #[test]
    fn skinned_surfaces_go_through_their_sections() {
        // Five rings whose centres and half-diameters wander.
        let ring = |k: usize| {
            let t = k as f64;
            let centre = Point3::new(0.3 * t * t, t.sin(), 2.0 * t);
            let a = Vec3::new(2.0 + 0.5 * t, 0.2 * t, 0.1 * t);
            let b = Vec3::new(-0.1 * t, 1.0 + 0.3 * t * t, 0.0);
            NurbsCurve::conic(centre, a, b).unwrap()
        };
        let rings: Vec<NurbsCurve> = (0..5).map(ring).collect();
        let given = [0.0, 0.5, 1.5, 2.0, 4.0];
        for degree in 1..=5 {
            for parameters in [None, Some(&given[..])] {
                let surface = NurbsSurface::skin(&rings, parameters, degree).unwrap();
                assert_eq!(surface.v_degree(), degree.min(4));
                assert_eq!(surface.counts(), (9, 5));
                assert_eq!(surface.is_periodic(), (true, false));
                let domain = surface.v_domain();
                let at: Vec<f64> = match parameters {
                    Some(given) => given.to_vec(),
                    // The first and the last are at the ends; those between
                    // are found by where the surface meets their centres.
                    None => vec![domain.low, domain.high],
                };
                let ends = [&rings[0], &rings[4]];
                for (k, &v) in at.iter().enumerate() {
                    let ring = if parameters.is_some() {
                        &rings[k]
                    } else {
                        ends[k]
                    };
                    for i in 0..40 {
                        let u = std::f64::consts::TAU * i as f64 / 40.0;
                        let apart = surface.point(u, v).distance(ring.point(u));
                        assert!(apart < 1e-12, "degree {degree}, section {k}: {apart}");
                    }
                }
            }
        }
        // Two sections make a ruled surface.
        let ruled = NurbsSurface::skin(&rings[..2], None, 3).unwrap();
        assert_eq!(ruled.v_degree(), 1);
        let middle = ruled.point(1.0, 0.5);
        let mean = rings[0].point(1.0) + (rings[1].point(1.0) - rings[0].point(1.0)) * 0.5;
        assert!(middle.distance(mean) < 1e-13);
    }

    #[test]
    fn sections_that_are_not_alike_are_not_skinned() {
        let ring = NurbsCurve::conic(Point3::ZERO, Vec3::X, Vec3::Y).unwrap();
        let above = NurbsCurve::conic(Point3::new(0.0, 0.0, 1.0), Vec3::X, Vec3::Y).unwrap();
        let line = NurbsCurve::segment(Point3::ZERO, Point3::new(1.0, 0.0, 0.0)).unwrap();
        assert!(NurbsSurface::skin(std::slice::from_ref(&ring), None, 3).is_err());
        assert!(NurbsSurface::skin(&[ring.clone(), line], None, 3).is_err());
        assert!(NurbsSurface::skin(&[ring.clone(), ring.clone()], None, 3).is_err());
        assert!(NurbsSurface::skin(&[ring.clone(), above.clone()], None, 0).is_err());
        assert!(NurbsSurface::skin(&[ring.clone(), above.clone()], Some(&[1.0, 1.0]), 1).is_err());
        assert!(NurbsSurface::skin(&[ring, above], Some(&[0.0, 1.0, 2.0]), 1).is_err());
    }
    use std::f64::consts::TAU;

    /// A bicubic-by-quadratic rational patch with nothing special about it.
    fn patch() -> NurbsSurface {
        let u = NurbsDirection {
            degree: 3,
            knots: KnotVector::from_distinct(&[0.0, 1.0, 3.0], &[4, 1, 4]).unwrap(),
            count: 5,
        };
        let v = NurbsDirection {
            degree: 2,
            knots: KnotVector::from_distinct(&[-1.0, 0.0, 2.0], &[3, 1, 3]).unwrap(),
            count: 4,
        };
        let mut points = Vec::new();
        let mut weights = Vec::new();
        for i in 0..5 {
            for j in 0..4 {
                let (x, y) = (i as f64, j as f64);
                points.push(Vec3::new(
                    x,
                    y,
                    (0.7 * x).sin() * (0.9 * y).cos() + 0.1 * x * y,
                ));
                weights.push(1.0 + 0.3 * ((i + 2 * j) % 3) as f64);
            }
        }
        NurbsSurface::new(u, v, points, Some(weights)).unwrap()
    }

    #[test]
    fn bilinear_patch_interpolates_its_corners() {
        let dir = || NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0.0, 1.0).unwrap(),
            count: 2,
        };
        let corners = vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::new(1.0, 1.0, 1.0)];
        let s = NurbsSurface::new(dir(), dir(), corners, None).unwrap();
        assert_eq!(s.point(0.0, 0.0), Vec3::ZERO);
        assert_eq!(s.point(0.0, 1.0), Vec3::Y);
        assert_eq!(s.point(1.0, 0.0), Vec3::X);
        assert_eq!(s.point(1.0, 1.0), Vec3::new(1.0, 1.0, 1.0));
        assert!(s.point(0.5, 0.5).distance(Vec3::new(0.5, 0.5, 0.25)) < 1e-15);
    }

    #[test]
    fn partial_derivatives_match_finite_differences() {
        let s = patch();
        let h = 1e-6;
        for &(u, v) in &[(0.2, -0.5), (0.99, 0.01), (1.5, 1.0), (2.9, 1.9)] {
            let d = s.derivs(u, v);
            let du = (s.point(u + h, v) - s.point(u - h, v)) / (2.0 * h);
            let dv = (s.point(u, v + h) - s.point(u, v - h)) / (2.0 * h);
            assert!(d.du.distance(du) < 1e-7, "du at {u},{v}");
            assert!(d.dv.distance(dv) < 1e-7, "dv at {u},{v}");
        }
    }

    #[test]
    fn rational_second_partials_agree_in_both_orders() {
        let s = patch();
        let h = 1e-6;
        for (u, v) in [(0.2, -0.5), (0.99, 0.01), (1.5, 1.), (2.9, 1.9)] {
            let d = s.derivs2(u, v);
            let (a, b) = (s.derivs(u - h, v), s.derivs(u + h, v));
            let (c, e) = (s.derivs(u, v - h), s.derivs(u, v + h));
            assert!(d.duu.distance((b.du - a.du) / (2. * h)) < 1e-7);
            assert!(d.duv.distance((b.dv - a.dv) / (2. * h)) < 1e-7);
            assert!(d.duv.distance((e.du - c.du) / (2. * h)) < 1e-7);
            assert!(d.dvv.distance((e.dv - c.dv) / (2. * h)) < 1e-7);
        }
    }

    #[test]
    fn inversion_recovers_points_on_the_patch() {
        let s = patch();
        for i in 0..=6 {
            for j in 0..=6 {
                let (u, v) = (3.0 * i as f64 / 6.0, -1.0 + 3.0 * j as f64 / 6.0);
                let target = s.point(u, v);
                let (fu, fv) = s.parameters_of(target);
                assert!(s.point(fu, fv).distance(target) < 1e-9, "at {u},{v}");
            }
        }
    }

    #[test]
    fn revolved_half_circle_is_a_sphere() {
        // A half circle in the XZ plane from the south pole to the north pole.
        let meridian = Circle::new(Vec3::new(1.0, 1.0, 1.0), -Vec3::Y, Vec3::X, 2.0).unwrap();
        let profile = NurbsCurve::arc(&meridian, -FRAC_PI_2, FRAC_PI_2).unwrap();
        assert!(
            profile
                .point(-FRAC_PI_2)
                .distance(Vec3::new(1.0, 1.0, -1.0))
                < 1e-15
        );
        let s = NurbsSurface::revolve(&profile, Vec3::new(1.0, 1.0, 1.0), Vec3::Z).unwrap();
        assert_eq!(s.is_periodic(), (true, false));
        assert_eq!(s.counts(), (9, 5));
        for i in 0..=24 {
            for j in 0..=12 {
                let (u, v) = (
                    TAU * i as f64 / 24.0,
                    -FRAC_PI_2 + std::f64::consts::PI * j as f64 / 12.0,
                );
                let p = s.point(u, v);
                assert!((p.distance(Vec3::new(1.0, 1.0, 1.0)) - 2.0).abs() < 1e-14);
                if let Some(n) = s.normal(u, v) {
                    let d = s.derivs2(u, v);
                    for (a, b) in [(1., 0.), (0., 1.), (-2., 3.)] {
                        assert!((d.normal_curvature(a, b).unwrap() + 0.5).abs() < 1e-12);
                    }
                    assert_eq!(d.normal_curvature(0., 0.), None);
                    // Outward, like the analytic sphere's natural normal.
                    assert!(n.distance((p - Vec3::new(1.0, 1.0, 1.0)) / 2.0) < 1e-9);
                }
            }
        }
        // Degenerate at the poles, where the parametrisation collapses.
        assert_eq!(s.normal(1.0, FRAC_PI_2), None);
        assert_eq!(s.derivs2(1., FRAC_PI_2).normal_curvature(0., 1.), None);
    }

    #[test]
    fn rectangular_grids_match_scalar_evaluation() {
        let circle = Circle::new(3. * Vec3::X, Vec3::Y, Vec3::X, 1.).unwrap();
        let arc = NurbsCurve::arc(&circle, -1., 2.).unwrap();
        let ring = NurbsSurface::revolve(&arc, Vec3::ZERO, Vec3::Z).unwrap();
        let dir = |degree| NurbsDirection {
            degree,
            count: degree + 1,
            knots: KnotVector::bezier(degree, 2., 5.).unwrap(),
        };
        let saddle = |degree| {
            NurbsSurface::new(
                dir(degree),
                dir(2),
                (0..=degree)
                    .flat_map(|i| {
                        (0..3).map(move |j| Vec3::new(i as f64, j as f64, (i * j) as f64))
                    })
                    .collect(),
                None,
            )
            .unwrap()
        };
        let us = [2.1, 2.3, 3., 4.9, 5., -0.5, TAU, 0., 0., TAU + 0.2];
        let vs: Vec<_> = (0..263).map(|j| j as f64 / 30. - 2.).collect();
        for surface in [ring, saddle(3), saddle(Row::INLINE)] {
            let grid = surface.points_on_grid(&us, &vs);
            assert_eq!(grid.len(), us.len() * vs.len());
            for (i, &u) in us.iter().enumerate() {
                for (j, &v) in vs.iter().enumerate() {
                    assert_eq!(grid[i * vs.len() + j], surface.point(u, v));
                }
            }
            assert!(surface.points_on_grid(&us, &[]).is_empty());
            assert!(surface.points_on_grid(&[], &vs).is_empty());
        }
    }

    #[test]
    fn inversion_crosses_the_seam_of_a_periodic_surface() {
        // Near the seam the nearest sample may be on the other side of
        // it, and the search has to step across.
        let meridian = Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, 2.0).unwrap();
        let profile = NurbsCurve::arc(&meridian, -1.0, 1.0).unwrap();
        let s = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
        for u in [TAU - 0.2, TAU - 0.05, TAU - 1e-4, 1e-4, 0.05, 0.2] {
            for v in [-0.7, 0.0, 0.4] {
                let on = s.point(u, v);
                // On the surface, and a little off it along the normal.
                for p in [on, on * 1.01, on * 0.99] {
                    let (fu, fv) = s.parameters_of(p);
                    let apart = s.point(fu, fv).distance(on);
                    assert!(apart < 1e-9, "({u}, {v}) found ({fu}, {fv}) {apart}");
                }
            }
        }
    }

    #[test]
    fn inversion_damps_steps_near_slow_rational_endpoints() {
        for weight in [0.0001, 0.001, 100., 10_000.] {
            let profile = NurbsCurve::new(
                2,
                KnotVector::bezier(2, 0., 1.).unwrap(),
                vec![Vec3::X, Vec3::new(1.25, 0., 1.), Vec3::new(1., 0., 2.)],
                Some(vec![1., weight, 1.]),
            )
            .unwrap();
            let s = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
            for u in [0.0001, 2., 5., TAU - 0.0001] {
                for v in [0.001, 0.01, 0.04, 0.96, 0.99, 0.999] {
                    let on = s.point(u, v);
                    for offset in [0., 1e-9, -1e-9] {
                        let p = on + s.normal(u, v).unwrap() * offset;
                        let (a, b) = s.parameters_of(p);
                        assert!(
                            s.point(a, b).distance(on) < 1e-8,
                            "weight {weight}, ({u}, {v}) found ({a}, {b})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn cap_inversion_preserves_normals_at_slow_endpoints() {
        for weight in [0.0001, 0.001, 0.01] {
            let profile = NurbsCurve::new(
                2,
                KnotVector::bezier(2, 0., 1.).unwrap(),
                vec![Vec3::X, Vec3::new(0.65, 0., 0.4), Vec3::new(1., 0., 2.)],
                Some(vec![1., weight, 1.]),
            )
            .unwrap();
            let s = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
            for v in [0., 1.] {
                let d = profile.derivs(v);
                for i in 0..16 {
                    let angle = TAU * (i as f64 + 0.37) / 16.;
                    let radial = Vec3::new(angle.cos(), angle.sin(), 0.);
                    let p = radial + Vec3::Z * (2. * v);
                    let expected = (radial * d.d1.z - Vec3::Z * d.d1.x).normalized().unwrap();
                    let (a, b) = s.parameters_of(p);
                    assert!(s.point(a, b).distance(p) < 1e-12);
                    let error = s.normal(a, b).unwrap().distance(expected);
                    assert!(error < 1e-6, "weight {weight}, v {v}, normal error {error}");
                    let guess = (a + 0.01, if v == 0. { 0.001 } else { 0.999 });
                    let (a, b) = s.parameters_near(p, guess).unwrap();
                    let error = s.normal(a, b).unwrap().distance(expected);
                    assert!(
                        error < 1e-6,
                        "near: weight {weight}, v {v}, normal error {error}"
                    );
                }
            }
        }
    }

    #[test]
    fn rejects_a_net_of_the_wrong_size() {
        let dir = || NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0.0, 1.0).unwrap(),
            count: 2,
        };
        assert!(NurbsSurface::new(dir(), dir(), vec![Vec3::ZERO; 3], None).is_err());
        let flat = NurbsSurface::new(
            dir(),
            dir(),
            vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::new(1.0, 1.0, 0.0)],
            None,
        )
        .unwrap();
        assert!(flat.with_periodic(true, false).is_err());
    }
}

#[cfg(test)]
mod projection_bounds_tests {
    use super::*;

    #[test]
    fn sparse_projection_seed_matches_exhaustive_folded_rational_grid() {
        let u = NurbsDirection {
            degree: 3,
            count: 7,
            knots: KnotVector::new(vec![-2., -2., -2., -2., -0.8, 0.1, 0.7, 3., 3., 3., 3.])
                .unwrap(),
        };
        let v = NurbsDirection {
            degree: 2,
            count: 5,
            knots: KnotVector::new(vec![1., 1., 1., 1.3, 2.9, 4., 4., 4.]).unwrap(),
        };
        for rational in [false, true] {
            let points = (0..7)
                .flat_map(|i| {
                    (0..5).map(move |j| {
                        Vec3::new(
                            (i as f64).sin(),
                            j as f64,
                            (i as f64).cos() + 0.2 * (j as f64).sin(),
                        )
                    })
                })
                .collect();
            let original = NurbsSurface::new(
                u.clone(),
                v.clone(),
                points,
                rational.then(|| (0..35).map(|i| 0.01 + ((i * 7) % 13) as f64).collect()),
            )
            .unwrap();
            for scale in [1e-4, 1., 1e4] {
                let pose = Transform::scaling(Vec3::ZERO, scale)
                    .unwrap()
                    .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., -3.), 0.63).unwrap())
                    .then(&Transform::translation(Vec3::new(-5., 4., 3.) * scale));
                // Warm before transformation so this also exercises cached hull movement.
                original.kept_sparse_projection().unwrap();
                let net = original.transformed(&pose);
                let patches = net.kept_sparse_projection().unwrap();
                for patch in patches {
                    let (a, b) = patch.sample_parameters(net.u_degree, net.v_degree);
                    let points = net.points_on_grid(&a, &b);
                    for (i, &u) in a.iter().enumerate() {
                        for (j, &v) in b.iter().enumerate() {
                            assert_eq!(points[i * b.len() + j], net.point(u, v));
                        }
                    }
                }
                let (us, vs) = net.grid();
                for k in 0..64 {
                    let p = pose.point(Vec3::new(
                        2. * (k as f64).sin(),
                        (k as f64 / 9.).cos() * 5.,
                        (k as f64 / 3.).sin() * 3.,
                    ));
                    let mut full = (f64::INFINITY, net.u_domain().low, net.v_domain().low);
                    for &a in &us {
                        for &b in &vs {
                            let distance = net.point(a, b).distance(p);
                            if distance < full.0 {
                                full = (distance, a, b);
                            }
                        }
                    }
                    assert_eq!(net.sparse_projection_seed(p, patches), full);
                }
            }
        }
        // Equal-distance duplicate points must retain the original row-major seed.
        let point = Vec3::new(1., 2., 3.);
        let net = NurbsSurface::new(u, v, vec![point; 35], None).unwrap();
        let patches = net.kept_sparse_projection().unwrap();
        let (us, vs) = net.grid();
        let mut expected = (f64::INFINITY, 0., 0.);
        for a in us {
            for &b in &vs {
                let d = net.point(a, b).distance(Vec3::ZERO);
                if d < expected.0 {
                    expected = (d, a, b);
                }
            }
        }
        assert_eq!(net.sparse_projection_seed(Vec3::ZERO, patches), expected);
    }

    #[test]
    fn sparse_projection_seed_covers_rounded_span_endpoints() {
        let low = 0.0439678194249864;
        let join: f64 = 1.6592824658911578;
        let end = f64::from_bits(join.to_bits() + 100);
        let sampled_join = low + (join - low) * 3. / 3.;
        assert!(sampled_join > join && sampled_join < end);
        let u = NurbsDirection {
            degree: 1,
            count: 3,
            knots: KnotVector::new(vec![low, low, join, end, end]).unwrap(),
        };
        let v = NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        };
        let net = NurbsSurface::new(
            u,
            v,
            vec![
                Vec3::new(0., -1., 0.),
                Vec3::new(0., 1., 0.),
                Vec3::new(0., -1., 0.),
                Vec3::new(0., 1., 0.),
                Vec3::new(1., -1., 0.),
                Vec3::new(1., 1., 0.),
            ],
            Some(vec![1., 1., 1., 1., 99., 99.]),
        )
        .unwrap();
        let p = net.point(sampled_join, 0.);
        let (us, vs) = net.grid();
        let mut full = (f64::INFINITY, 0., 0.);
        for a in us {
            for &b in &vs {
                let d = net.point(a, b).distance(p);
                if d < full.0 {
                    full = (d, a, b);
                }
            }
        }
        assert_eq!(full.0, 0.);
        assert_eq!(
            net.sparse_projection_seed(p, net.kept_sparse_projection().unwrap()),
            full
        );
    }

    #[test]
    fn sparse_projection_preserves_periodic_seam_seeds_and_grid_arithmetic() {
        let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
        let above = NurbsCurve::conic(Vec3::Z, Vec3::X, Vec3::Y).unwrap();
        let net = NurbsSurface::skin(&[ring, above], None, 1)
            .unwrap()
            .with_periodic(true, false)
            .unwrap();
        let patches = net.kept_sparse_projection().unwrap();
        let (us, vs) = net.grid();
        for patch in patches {
            let (a, b) = patch.sample_parameters(net.u_degree, net.v_degree);
            let batch = net.points_on_grid(&a, &b);
            let direct: Vec<_> = a
                .iter()
                .flat_map(|&u| {
                    let net = &net;
                    b.iter().map(move |&v| net.point(u, v))
                })
                .collect();
            assert_eq!(batch, direct);
        }
        for k in 0..64 {
            let p = Vec3::new(
                2. * (k as f64 / 10.).cos(),
                2. * (k as f64 / 10.).sin(),
                (k as f64 / 7.).cos(),
            );
            let mut full = (f64::INFINITY, 0., 0.);
            for &u in &us {
                for &v in &vs {
                    let d = net.point(u, v).distance(p);
                    if d < full.0 {
                        full = (d, u, v);
                    }
                }
            }
            assert_eq!(net.sparse_projection_seed(p, patches), full);
        }
    }

    #[test]
    fn dense_surface_keeps_projection_hulls_within_existing_point_budget() {
        let direction = |spans: usize| {
            let degree = 6;
            let mut knots = vec![0.; degree + 1];
            knots.extend((1..spans).map(|i| i as f64 / spans as f64));
            knots.extend(std::iter::repeat(1.).take(degree + 1));
            NurbsDirection {
                degree,
                count: spans + degree,
                knots: KnotVector::new(knots).unwrap(),
            }
        };
        let (u, v) = (direction(180), direction(120));
        let greville = |d: &NurbsDirection, i| {
            d.knots.as_slice()[i + 1..=i + d.degree].iter().sum::<f64>() / d.degree as f64
        };
        let mut points = Vec::new();
        for i in 0..u.count {
            for j in 0..v.count {
                points.push(Vec3::new(greville(&u, i), greville(&v, j), 0.));
            }
        }
        let net = NurbsSurface::new(u, v, points, None).unwrap();
        assert!(net.kept().is_none()); //4,233,600 grid points exceed the unchanged limit.
        let patches = net
            .kept_sparse_projection()
            .expect("smaller hull cache fits");
        assert_eq!(patches.len(), 21_600);
        assert!(patches.iter().map(|p| p.controls.len()).sum::<usize>() <= Cloud::MOST);
        assert!(std::ptr::eq(
            patches,
            net.clone().kept_sparse_projection().unwrap()
        ));
        for (u, v, h) in [(0.123, 0.789, 0.2), (0.6, 0.25, -0.1), (0., 1., 0.3)] {
            let (a, b) = net.parameters_of(Vec3::new(u, v, h));
            assert!((a - u).abs() < 2e-10 && (b - v).abs() < 2e-10, "{a} {b}");
        }
    }

    #[test]
    fn repeated_knot_strip_retains_bounded_projection_cache() {
        // A high-degree piecewise fit has many control vertices but only
        // 50 x 13 nonempty knot spans. The old vertex-based estimate rejected
        // this 127,400-point cache and repeated its construction per query.
        let direction = |spans: usize| {
            let degree = 6;
            let mut knots = vec![0.; degree + 1];
            for i in 1..spans {
                knots.extend(std::iter::repeat(i as f64 / spans as f64).take(degree));
            }
            knots.extend(std::iter::repeat(1.).take(degree + 1));
            NurbsDirection {
                degree,
                count: spans * degree + 1,
                knots: KnotVector::new(knots).unwrap(),
            }
        };
        let (u, v) = (direction(50), direction(13));
        let greville = |d: &NurbsDirection, i| {
            d.knots.as_slice()[i + 1..=i + d.degree].iter().sum::<f64>() / d.degree as f64
        };
        let mut points = Vec::new();
        for i in 0..u.count {
            for j in 0..v.count {
                points.push(Vec3::new(greville(&u, i), greville(&v, j), 0.));
            }
        }
        let surface = NurbsSurface::new(u, v, points, None).unwrap();
        let samples = surface
            .kept()
            .expect("actual span grid fits the cache budget");
        assert_eq!(samples.cloud.points().len(), 127_400);
        assert!(std::ptr::eq(samples, surface.kept().unwrap()));
        let clone = surface.clone();
        assert!(std::ptr::eq(samples, clone.kept().unwrap()));
        for scale in [1e-4, 1., 1e4] {
            let pose = Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., -3.), 0.63).unwrap())
                .then(&Transform::translation(Vec3::new(-5., 4., 3.) * scale));
            let moved = surface.transformed(&pose);
            for (a, b, h) in [(0.123, 0.789, 0.2), (0.6, 0.25, -0.1), (0., 1., 0.3)] {
                let p = pose.point(Vec3::new(a, b, h));
                let (s, t) = moved.parameters_of(p);
                assert!((s - a).abs() < 2e-10 && (t - b).abs() < 2e-10);
                assert!(
                    moved.point(s, t).distance(pose.point(Vec3::new(a, b, 0.))) < 2e-10 * scale
                );
            }
        }
    }

    #[test]
    fn restricted_control_hulls_enclose_nonuniform_rational_tensor_patches() {
        let u = NurbsDirection {
            degree: 3,
            count: 7,
            knots: KnotVector::new(vec![-2., -2., -2., -2., -0.8, 0.1, 0.7, 3., 3., 3., 3.])
                .unwrap(),
        };
        let v = NurbsDirection {
            degree: 2,
            count: 4,
            knots: KnotVector::new(vec![1., 1., 1., 1.3, 4., 4., 4.]).unwrap(),
        };
        let points: Vec<_> = (0..7)
            .flat_map(|i| {
                (0..4).map(move |j| {
                    Vec3::new(
                        i as f64,
                        j as f64,
                        ((i * i + 3 * j * j + i * j) % 11) as f64 * 0.2,
                    )
                })
            })
            .collect();
        for rational in [false, true] {
            let original = NurbsSurface::new(
                u.clone(),
                v.clone(),
                points.clone(),
                rational.then(|| (0..28).map(|i| 0.2 + ((7 * i) % 13) as f64).collect()),
            )
            .unwrap();
            for scale in [1e-4, 1., 1e4] {
                let pose = Transform::scaling(Vec3::ZERO, scale)
                    .unwrap()
                    .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., -3.), 0.63).unwrap())
                    .then(&Transform::translation(Vec3::new(-5., 4., 3.) * scale));
                let net = original.transformed(&pose);
                let patches = net.projection_patches(&net.points);
                for patch in &patches {
                    for i in 0..=8 {
                        for j in 0..=8 {
                            let q = net.point(patch.u.at(i as f64 / 8.), patch.v.at(j as f64 / 8.));
                            assert!(patch.distance_bound(q) < 2e-12 * scale);
                            for axis in [
                                Vec3::X,
                                Vec3::Y,
                                Vec3::Z,
                                Vec3::new(1., -2., 3.).normalized().unwrap(),
                            ] {
                                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                                for &p in &patch.controls {
                                    let d = (p - q).dot(axis);
                                    lo = lo.min(d);
                                    hi = hi.max(d);
                                }
                                assert!(lo.max(-hi) < 2e-12 * scale);
                            }
                        }
                    }
                }
            }
        }
    }
}
