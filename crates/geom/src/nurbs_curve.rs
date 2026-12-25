use crate::bspline::{self, homogeneous, xyz, Homogeneous, Row};
use crate::curve::{Circle, CurveDerivs};
use crate::error::{GeomError, Result};
use crate::knots::KnotVector;
use crate::param::ParamRange;
use crate::samples::{Cloud, Lazy};
use openkernel_math::{tol, Interval, Point3, Transform, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// A non-uniform B-spline curve, rational when it has weights.
///
/// The curve is defined on the valid range `[knots[degree], knots[n]]`, where
/// `n` is the number of control points. Knots outside that range are allowed
/// (the XT reference calls them imaginary knots).
#[derive(Clone, Debug, PartialEq)]
pub struct NurbsCurve {
    degree: usize,
    knots: KnotVector,
    points: Vec<Point3>,
    weights: Option<Vec<f64>>,
    periodic: bool,
    samples: Lazy<Samples>,
}

/// Points of a curve at parameters spread over every knot span.
#[derive(Clone)]
pub(crate) struct Samples {
    pub parameters: Vec<f64>,
    pub cloud: Cloud,
}

/// The parameters a curve is sampled at to start a search: several in
/// every knot span, the more the higher the degree.
pub(crate) fn span_samples(knots: &[f64], degree: usize, n: usize) -> Vec<f64> {
    let samples = 4 * degree + 1;
    bspline::spans(knots, degree, n)
        .flat_map(|(low, high)| {
            (0..=samples).map(move |i| low + (high - low) * i as f64 / samples as f64)
        })
        .collect()
}

impl NurbsCurve {
    /// A curve from its degree, expanded knot vector, control points and,
    /// for a rational curve, one positive weight per control point.
    pub fn new(
        degree: usize,
        knots: KnotVector,
        points: Vec<Point3>,
        weights: Option<Vec<f64>>,
    ) -> Result<NurbsCurve> {
        knots.check_for(degree, points.len())?;
        check_net(&points, weights.as_deref())?;
        Ok(NurbsCurve {
            degree,
            knots,
            points,
            weights,
            periodic: false,
            samples: Lazy::default(),
        })
    }

    /// A curve from control vertices in the flat form of the XT node
    /// `BSPLINE_VERTICES`: `vertex_dim` reals per vertex, where dimension 3
    /// is `x, y, z` and dimension 4 is `w·x, w·y, w·z, w`.
    pub fn from_homogeneous(
        degree: usize,
        knots: KnotVector,
        vertex_dim: usize,
        coords: &[f64],
    ) -> Result<NurbsCurve> {
        let (points, weights) = split_vertices(vertex_dim, coords)?;
        NurbsCurve::new(degree, knots, points, weights)
    }

    /// The control vertices in the flat XT form, with their dimension.
    pub fn to_homogeneous(&self) -> (usize, Vec<f64>) {
        join_vertices(&self.points, self.weights.as_deref())
    }

    /// Marks the curve as having periodic parametrisation.
    ///
    /// Fails unless the curve is closed: a periodic curve must be.
    pub fn with_periodic(mut self, periodic: bool) -> Result<NurbsCurve> {
        if periodic && !self.is_closed() {
            return Err(GeomError::OutOfRange("periodic curve is not closed"));
        }
        self.periodic = periodic;
        Ok(self)
    }

    /// The same curve run the other way over the same range: its point at
    /// `t` is this curve's point at `low + high − t`, using the active domain
    /// endpoints even when the stored knots extend beyond them.
    pub fn reversed(&self) -> NurbsCurve {
        let knots = self.knots.as_slice();
        let domain = self.domain();
        let (low, high) = (domain.low, domain.high);
        // The active ends change places exactly; external knots follow the same map.
        let turned = |k: f64| match k {
            k if k == low => high,
            k if k == high => low,
            k => low + high - k,
        };
        let knots: Vec<f64> = knots.iter().rev().map(|&k| turned(k)).collect();
        NurbsCurve {
            degree: self.degree,
            knots: KnotVector::new(knots).expect("knots turned about are still in order"),
            points: self.points.iter().rev().copied().collect(),
            weights: (self.weights.as_ref()).map(|w| w.iter().rev().copied().collect()),
            periodic: self.periodic,
            samples: Lazy::default(),
        }
    }

    /// The image of the curve, with the image of each point at the same parameter.
    pub fn transformed(&self, t: &Transform) -> NurbsCurve {
        NurbsCurve {
            points: self.points.iter().map(|&p| t.point(p)).collect(),
            samples: self.samples.map(|held| Samples {
                parameters: held.parameters.clone(),
                cloud: held.cloud.transformed(t),
            }),
            ..self.clone()
        }
    }

    pub fn degree(&self) -> usize {
        self.degree
    }

    pub fn knots(&self) -> &KnotVector {
        &self.knots
    }

    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    pub fn weights(&self) -> Option<&[f64]> {
        self.weights.as_deref()
    }

    pub fn is_rational(&self) -> bool {
        self.weights.is_some()
    }

    pub fn is_periodic(&self) -> bool {
        self.periodic
    }

    /// True when the start and end of the valid range are the same point.
    pub fn is_closed(&self) -> bool {
        let d = self.domain();
        self.point(d.low).distance(self.point(d.high)) <= tol::LINEAR
    }

    /// The valid parameter range.
    pub fn domain(&self) -> Interval {
        let k = self.knots.as_slice();
        Interval::new(k[self.degree], k[self.points.len()])
    }

    pub fn range(&self) -> ParamRange {
        ParamRange {
            interval: self.domain(),
            periodic: self.periodic,
        }
    }

    fn control(&self, i: usize) -> Homogeneous {
        homogeneous(self.points[i], self.weights.as_ref().map_or(1.0, |w| w[i]))
    }

    /// Homogeneous value and derivatives up to `order`, two at most, at
    /// `t`, which is wrapped into the domain of a periodic curve and
    /// clamped to it otherwise.
    /// The weight the curve gives its point at `t`: the sum of the
    /// weights of its control points times their basis functions there,
    /// and one for a curve without weights.
    pub fn weight(&self, t: f64) -> f64 {
        if self.weights.is_none() {
            return 1.0;
        }
        self.homogeneous_derivs(t, 0)[0][3]
    }

    fn homogeneous_derivs(&self, t: f64, order: usize) -> [Homogeneous; 3] {
        let domain = self.domain();
        let t = bspline::settle(t, domain.low, domain.high, self.periodic);
        let knots = self.knots.as_slice();
        let span = bspline::find_span(knots, self.degree, self.points.len(), t);
        let mut active = Row::new();
        for i in span - self.degree..=span {
            active.push(self.control(i));
        }
        let mut out = [[0.0; 4]; 3];
        bspline::derivs(
            knots,
            self.degree,
            span,
            t,
            active.as_slice(),
            &mut out[..=order],
        );
        out
    }

    /// The point at `t`. A `t` outside the domain is clamped to it, or on
    /// a periodic curve taken round to the same point inside it.
    pub fn point(&self, t: f64) -> Point3 {
        let a = self.homogeneous_derivs(t, 0)[0];
        xyz(a) / a[3]
    }

    /// The point and first derivative, without evaluating the second
    /// derivative spline. Uses the same clamping and wrapping as `derivs`.
    pub fn point_and_derivative(&self, t: f64) -> (Point3, Vec3) {
        let a = self.homogeneous_derivs(t, 1);
        let point = xyz(a[0]) / a[0][3];
        (point, (xyz(a[1]) - point * a[1][3]) / a[0][3])
    }

    /// The first derivative, using only the needed homogeneous orders.
    pub fn derivative(&self, t: f64) -> Vec3 {
        self.point_and_derivative(t).1
    }

    /// The point and first two derivatives at `t`.
    pub fn derivs(&self, t: f64) -> CurveDerivs {
        let a = self.homogeneous_derivs(t, 2);
        // Quotient rule for C = A / w.
        let (w, w1, w2) = (a[0][3], a[1][3], a[2][3]);
        let point = xyz(a[0]) / w;
        let d1 = (xyz(a[1]) - point * w1) / w;
        let d2 = (xyz(a[2]) - d1 * (2.0 * w1) - point * w2) / w;
        CurveDerivs { point, d1, d2 }
    }

    /// The parameter of a point on the curve nearest to `p`.
    ///
    /// The search samples every knot span and refines the best sample with
    /// Newton's method, so it finds the nearest point unless the curve comes
    /// almost as close somewhere else.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        let domain = self.domain();
        let held = self.samples.get_or_init(|| {
            let parameters = span_samples(self.knots.as_slice(), self.degree, self.points.len());
            let cloud = Cloud::line(parameters.iter().map(|&t| self.point(t)).collect());
            Samples { parameters, cloud }
        });
        let (index, distance) = held.cloud.nearest(p);
        let best = (distance, held.parameters[index]);
        let mut t = best.1;
        for _ in 0..50 {
            let c = self.derivs(t);
            let offset = c.point - p;
            // Stationary point of |C(t) - p|²: C'·(C - p) = 0.
            let f = c.d1.dot(offset);
            let df = c.d2.dot(offset) + c.d1.norm_squared();
            if df.abs() < f64::MIN_POSITIVE {
                break;
            }
            // A step past the end of a periodic curve carries on round.
            let next = bspline::settle(t - f / df, domain.low, domain.high, self.periodic);
            let step = if self.periodic {
                (f / df).abs()
            } else {
                (next - t).abs()
            };
            t = next;
            if step * c.d1.norm() <= 0.01 * tol::LINEAR {
                break;
            }
        }
        if self.point(t).distance(p) <= best.0 {
            t
        } else {
            best.1
        }
    }

    /// The curve of the given degree through `points` in order, not
    /// rational, with the points at parameters that grow with the distance
    /// between them, from zero to one.
    ///
    /// This is global interpolation with chord-length parameters and
    /// averaged knots (Piegl and Tiller, *The NURBS Book*, section 9.2.1).
    /// The degree is lowered to fit when there are too few points. Fails
    /// for fewer than two points or two successive points in one place.
    pub fn interpolate(points: &[Point3], degree: usize) -> Result<NurbsCurve> {
        let n = points.len();
        if n < 2 || degree == 0 {
            return Err(GeomError::CountMismatch("points to interpolate"));
        }
        let degree = degree.min(n - 1);
        let chords: Vec<f64> = points.windows(2).map(|p| p[0].distance(p[1])).collect();
        let total: f64 = chords.iter().sum();
        if chords.iter().any(|&c| c.is_nan() || c <= 0.0) || !total.is_finite() {
            return Err(GeomError::OutOfRange(
                "distance between points to interpolate",
            ));
        }
        let mut at = Vec::with_capacity(n);
        let mut run = 0.0;
        at.push(0.0);
        for chord in &chords[..n - 2] {
            run += chord;
            at.push(run / total);
        }
        at.push(1.0);
        // Each inner knot is the average of `degree` successive parameters.
        let mut knots = vec![0.0; degree + 1];
        for j in 1..n - degree {
            knots.push(at[j..j + degree].iter().sum::<f64>() / degree as f64);
        }
        knots.extend(std::iter::repeat(1.0).take(degree + 1));
        // One equation for each point: the curve at its parameter is the
        // point. Row `k` has entries only near the diagonal, so the system
        // is solved by elimination within the band, which needs no pivoting
        // for these matrices.
        let mut rows = vec![vec![0.0; n]; n];
        for (k, &t) in at.iter().enumerate() {
            let span = bspline::find_span(&knots, degree, n, t);
            let values = bspline::basis(&knots, degree, span, t);
            rows[k][span - degree..=span].copy_from_slice(&values);
        }
        let mut solved = points.to_vec();
        for k in 0..n {
            let end = (k + degree + 1).min(n);
            let (upper, lower) = rows.split_at_mut(k + 1);
            let above = &upper[k];
            let pivot = above[k];
            if pivot.abs() < 1e-14 {
                return Err(GeomError::OutOfRange("points to interpolate"));
            }
            let held = solved[k];
            for (row, value) in lower.iter_mut().zip(&mut solved[k + 1..end]) {
                let factor = row[k] / pivot;
                if factor == 0.0 {
                    continue;
                }
                for (x, &over) in row[k..end].iter_mut().zip(&above[k..end]) {
                    *x -= factor * over;
                }
                *value -= held * factor;
            }
        }
        for k in (0..n).rev() {
            let mut value = solved[k];
            for j in k + 1..(k + degree + 1).min(n) {
                value -= solved[j] * rows[k][j];
            }
            solved[k] = value / rows[k][k];
        }
        NurbsCurve::new(degree, KnotVector::new(knots)?, solved, None)
    }

    /// The same curve with `t` inserted once into its knot vector.
    ///
    /// Fails if `t` is outside the domain or already has full multiplicity.
    pub fn insert_knot(&self, t: f64) -> Result<NurbsCurve> {
        let domain = self.domain();
        if !(t >= domain.low && t <= domain.high) {
            return Err(GeomError::OutOfRange("inserted knot"));
        }
        let (p, n) = (self.degree, self.points.len());
        let knots = self.knots.as_slice();
        // The last index whose knot is not above t, kept inside the valid range.
        let k = (knots.partition_point(|&x| x <= t) - 1).min(n - 1);
        let old: Vec<Homogeneous> = (0..n).map(|i| self.control(i)).collect();
        let mut new = Vec::with_capacity(n + 1);
        for i in 0..=n {
            new.push(if i + p <= k {
                old[i]
            } else if i > k {
                old[i - 1]
            } else {
                let alpha = (t - knots[i]) / (knots[i + p] - knots[i]);
                std::array::from_fn(|c| old[i - 1][c] + (old[i][c] - old[i - 1][c]) * alpha)
            });
        }
        let mut new_knots = knots.to_vec();
        new_knots.insert(k + 1, t);
        let knots = KnotVector::new(new_knots)?;
        let points = new.iter().map(|h| xyz(*h) / h[3]).collect();
        let weights = self
            .weights
            .as_ref()
            .map(|_| new.iter().map(|h| h[3]).collect());
        let mut curve = NurbsCurve::new(p, knots, points, weights)?;
        curve.periodic = self.periodic;
        Ok(curve)
    }

    /// The same curve over its valid range with its first and last knots
    /// repeated once more than its degree, so that it starts at its first
    /// control point and ends at its last. A curve whose knots run on
    /// beyond its range, as those of a curve that closes smoothly on
    /// itself may, loses the knots and control points beyond.
    pub fn clamped(&self) -> Result<NurbsCurve> {
        let p = self.degree;
        let domain = self.domain();
        let repeats = |curve: &NurbsCurve, t: f64| {
            let knots = curve.knots.as_slice();
            knots.iter().filter(|&&k| k == t).count()
        };
        let knots = self.knots.as_slice();
        let n = self.points.len();
        if knots[0] == knots[p] && knots[n] == knots[n + p] {
            return Ok(self.clone());
        }
        let mut curve = self.clone();
        for end in [domain.low, domain.high] {
            for _ in repeats(&curve, end)..p {
                curve = curve.insert_knot(end)?;
            }
        }
        let knots = curve.knots.as_slice();
        // The span that starts at the low end, and the first knot at the
        // high end.
        let start = knots.partition_point(|&k| k <= domain.low) - 1;
        let end = knots.partition_point(|&k| k < domain.high);
        let mut kept = vec![domain.low; p + 1];
        kept.extend_from_slice(&knots[start + 1..end]);
        kept.extend(std::iter::repeat(domain.high).take(p + 1));
        let points = curve.points[start - p..end].to_vec();
        let weights = curve.weights.as_ref().map(|w| w[start - p..end].to_vec());
        let mut clamped = NurbsCurve::new(p, KnotVector::new(kept)?, points, weights)?;
        clamped.periodic = self.periodic;
        Ok(clamped)
    }

    /// The same curve as one of a higher degree, as smooth at each knot
    /// as it was.
    ///
    /// The curve is clamped first ([`NurbsCurve::clamped`]). Every knot
    /// then gains as many repeats as the degree rises by, which
    /// makes room for exactly the curves of the higher degree that are as
    /// smooth there. This curve is one of them, and its control points
    /// are found by asking that curve to agree with this one at as many
    /// places as it has control points: the means of successive knots,
    /// where the equations are well posed (Schoenberg and Whitney). Fails
    /// for a degree below the curve's own.
    pub fn elevated(&self, degree: usize) -> Result<NurbsCurve> {
        if degree < self.degree {
            return Err(GeomError::OutOfRange("degree to raise a curve to"));
        }
        if degree == self.degree {
            return Ok(self.clone());
        }
        let clamped = self.clamped()?;
        let raise = degree - self.degree;
        let (values, repeats) = clamped.knots.distinct();
        let repeats: Vec<usize> = repeats.iter().map(|m| m + raise).collect();
        let knots = KnotVector::from_distinct(&values, &repeats)?;
        let k = knots.as_slice();
        let n = k.len() - degree - 1;
        let mut rows = vec![vec![0.0; n]; n];
        let mut solved: Vec<Homogeneous> = Vec::with_capacity(n);
        for (i, row) in rows.iter_mut().enumerate() {
            let t = k[i + 1..=i + degree].iter().sum::<f64>() / degree as f64;
            let span = bspline::find_span(k, degree, n, t);
            let held = bspline::basis(k, degree, span, t);
            row[span - degree..=span].copy_from_slice(&held);
            solved.push(clamped.homogeneous_derivs(t, 0)[0]);
        }
        // Elimination within the band, which needs no pivoting: these
        // matrices are totally positive.
        for i in 0..n {
            let end = (i + degree + 1).min(n);
            let (upper, lower) = rows.split_at_mut(i + 1);
            let above = &upper[i];
            let pivot = above[i];
            if pivot.abs() < 1e-14 {
                return Err(GeomError::OutOfRange("knots of a curve to raise"));
            }
            let held = solved[i];
            for (row, value) in lower.iter_mut().zip(&mut solved[i + 1..end]) {
                let factor = row[i] / pivot;
                if factor == 0.0 {
                    continue;
                }
                for (x, &over) in row[i..end].iter_mut().zip(&above[i..end]) {
                    *x -= factor * over;
                }
                for c in 0..4 {
                    value[c] -= held[c] * factor;
                }
            }
        }
        for i in (0..n).rev() {
            let mut value = solved[i];
            for j in i + 1..(i + degree + 1).min(n) {
                for c in 0..4 {
                    value[c] -= solved[j][c] * rows[i][j];
                }
            }
            solved[i] = value.map(|x| x / rows[i][i]);
        }
        let points = solved.iter().map(|h| xyz(*h) / h[3]).collect();
        let weights = (self.weights.as_ref()).map(|_| solved.iter().map(|h| h[3]).collect());
        let mut curve = NurbsCurve::new(degree, knots, points, weights)?;
        curve.periodic = self.periodic;
        Ok(curve)
    }

    /// The same curve over another parameter range: its point at the
    /// fraction `s` of the way along `[low, high]` is this curve's point
    /// at the fraction `s` of the way along its active range. Knots outside
    /// that range are transformed by the same affine map, without clamping.
    pub fn over(&self, low: f64, high: f64) -> Result<NurbsCurve> {
        if !(high > low && low.is_finite() && high.is_finite()) {
            return Err(GeomError::OutOfRange("parameter range of a curve"));
        }
        let old = self.knots.as_slice();
        let domain = self.domain();
        let (from, to) = (domain.low, domain.high);
        let moved = |k: f64| match k {
            k if k == from => low,
            k if k == to => high,
            k => low + (high - low) * ((k - from) / (to - from)),
        };
        let knots = KnotVector::new(old.iter().map(|&k| moved(k)).collect())?;
        let mut curve = NurbsCurve::new(
            self.degree,
            knots,
            self.points.clone(),
            self.weights.clone(),
        )?;
        curve.periodic = self.periodic;
        Ok(curve)
    }

    /// Restrict the curve to a finite subinterval by knot insertion, retaining
    /// its parameter values and rational representation. No fitting is used.
    pub fn restricted(&self, low: f64, high: f64) -> Result<NurbsCurve> {
        let domain = self.domain();
        if !(low.is_finite()
            && high.is_finite()
            && domain.low <= low
            && low < high
            && high <= domain.high)
        {
            return Err(GeomError::OutOfRange("restricted curve interval"));
        }
        let mut curve = self.clamped()?;
        let p = curve.degree;
        for end in [low, high] {
            let count = curve.knots.as_slice().iter().filter(|&&t| t == end).count();
            for _ in count..p {
                curve = curve.insert_knot(end)?;
            }
        }
        let knots = curve.knots.as_slice();
        let start = knots.partition_point(|&t| t <= low) - 1;
        let end = knots.partition_point(|&t| t < high);
        let mut kept = vec![low; p + 1];
        kept.extend_from_slice(&knots[start + 1..end]);
        kept.extend(std::iter::repeat(high).take(p + 1));
        NurbsCurve::new(
            p,
            KnotVector::new(kept)?,
            curve.points[start - p..end].to_vec(),
            curve.weights.as_ref().map(|w| w[start - p..end].to_vec()),
        )
    }

    /// The same curve carried on beyond its ends to cover the range `to`,
    /// which must hold the range it has. Its first and last spans go on
    /// as the polynomials they are, so every point keeps its parameter. A
    /// periodic curve cannot be carried on, and a rational one no further
    /// than its weights stay positive.
    pub fn extended(&self, to: Interval) -> Result<NurbsCurve> {
        let curve = self.clamped()?;
        let domain = curve.domain();
        if to.low == domain.low && to.high == domain.high {
            return Ok(curve);
        }
        if curve.periodic || !(to.low <= domain.low && to.high >= domain.high) {
            return Err(GeomError::OutOfRange("range to carry a curve on over"));
        }
        let (p, n) = (curve.degree, curve.points.len());
        let held = curve.knots.as_slice();
        let moved = (held.iter().enumerate())
            .map(|(k, &knot)| match k {
                k if k <= p => to.low,
                k if k >= n => to.high,
                _ => knot,
            })
            .collect();
        let knots = KnotVector::new(moved)?;
        // The curve is one of those on the new knots: the one that agrees
        // with its own polynomials at as many places as it has control
        // points.
        let sites = bspline::sites(knots.as_slice(), p);
        let mut rows: Vec<Vec<Homogeneous>> = (sites.iter())
            .map(|&t| {
                let span = bspline::find_span(held, p, n, t);
                let mut sum = [0.0; 4];
                for (a, share) in bspline::basis(held, p, span, t).into_iter().enumerate() {
                    let control = curve.control(span - p + a);
                    for part in 0..4 {
                        sum[part] += share * control[part];
                    }
                }
                vec![sum]
            })
            .collect();
        if !bspline::fit_through(knots.as_slice(), p, &sites, &mut rows) {
            return Err(GeomError::OutOfRange("knots of a curve to carry on"));
        }
        if rows
            .iter()
            .any(|row| row[0][3].partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater))
        {
            return Err(GeomError::OutOfRange("weights of a curve carried on"));
        }
        let points = rows.iter().map(|row| xyz(row[0]) / row[0][3]).collect();
        let weights = (self.weights.as_ref()).map(|_| rows.iter().map(|row| row[0][3]).collect());
        NurbsCurve::new(p, knots, points, weights)
    }

    /// The same curves given one degree, one parameter range and one knot
    /// vector, so that a surface can be put through them: each is clamped,
    /// raised to the highest degree among them, laid over the range of
    /// the first, and given the knots of all the others. Knots of different
    /// curves that fall within a billionth of the range of each other
    /// are taken as one knot. The curves must all be periodic or none.
    pub fn made_alike(curves: &[NurbsCurve]) -> Result<Vec<NurbsCurve>> {
        let Some(first) = curves.first() else {
            return Ok(Vec::new());
        };
        if curves.iter().any(|c| c.periodic != first.periodic) {
            return Err(GeomError::CountMismatch(
                "curves to make alike, which must all be periodic or none",
            ));
        }
        let degree = curves
            .iter()
            .map(|c| c.degree)
            .max()
            .unwrap_or(first.degree);
        let (low, high) = (first.domain().low, first.domain().high);
        let near = 1e-9 * (high - low);
        let mut raised = Vec::with_capacity(curves.len());
        for curve in curves {
            raised.push(curve.clamped()?.elevated(degree)?.over(low, high)?);
        }
        // Every knot inside the range, with the most repeats it has in
        // any of the curves.
        let mut shared: Vec<(f64, usize)> = Vec::new();
        for curve in &raised {
            let (values, repeats) = curve.knots.distinct();
            for (&value, &count) in values.iter().zip(&repeats) {
                if value <= low || value >= high {
                    continue;
                }
                match shared
                    .iter_mut()
                    .find(|(held, _)| (*held - value).abs() <= near)
                {
                    Some((_, most)) => *most = (*most).max(count),
                    None => shared.push((value, count)),
                }
            }
        }
        shared.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut alike = Vec::with_capacity(raised.len());
        for curve in raised {
            // The curve's own knots moved onto the shared ones they stand for.
            let snapped: Vec<f64> = (curve.knots.as_slice().iter())
                .map(|&k| {
                    (shared.iter())
                        .find(|(held, _)| (*held - k).abs() <= near)
                        .map_or(k, |&(held, _)| held)
                })
                .collect();
            let mut curve = NurbsCurve {
                knots: KnotVector::new(snapped)?,
                samples: Lazy::default(),
                ..curve
            };
            for &(value, most) in &shared {
                let has = curve
                    .knots
                    .as_slice()
                    .iter()
                    .filter(|&&k| k == value)
                    .count();
                for _ in has..most {
                    curve = curve.insert_knot(value)?;
                }
            }
            alike.push(curve);
        }
        if alike.iter().any(|c| c.knots != alike[0].knots) {
            return Err(GeomError::CountMismatch("curves to make alike"));
        }
        Ok(alike)
    }

    /// The straight segment from `from` to `to` as a degree 1 curve on `[0, 1]`.
    pub fn segment(from: Point3, to: Point3) -> Result<NurbsCurve> {
        NurbsCurve::new(1, KnotVector::bezier(1, 0.0, 1.0)?, vec![from, to], None)
    }

    /// The arc of `circle` from parameter `start` to `end > start`, at most
    /// one full turn, as an exact rational quadratic curve.
    ///
    /// The curve is defined on `[start, end]`. Its parametrisation agrees
    /// with the circle's at the ends of each of its segments, not in between.
    pub fn arc(circle: &Circle, start: f64, end: f64) -> Result<NurbsCurve> {
        circle.validate()?;
        let sweep = end - start;
        if !(sweep > 0.0 && sweep <= TAU * (1.0 + 4.0 * f64::EPSILON)) {
            return Err(GeomError::OutOfRange("arc sweep"));
        }
        // Each segment spans at most a quarter turn.
        let segments = ((sweep / FRAC_PI_2) - 1.0e-9).ceil().max(1.0) as usize;
        let step = sweep / segments as f64;
        let mid_weight = (0.5 * step).cos();
        let mut points = vec![circle.point(start)];
        let mut weights = vec![1.0];
        let mut values = vec![start];
        let mut multiplicities = vec![3];
        for s in 0..segments {
            let (a, b) = (start + step * s as f64, start + step * (s + 1) as f64);
            // Where the tangents at the segment ends meet.
            let mid = circle.centre + (circle.point(0.5 * (a + b)) - circle.centre) / mid_weight;
            points.extend([mid, circle.point(b)]);
            weights.extend([mid_weight, 1.0]);
            values.push(if s + 1 == segments { end } else { b });
            multiplicities.push(if s + 1 == segments { 3 } else { 2 });
        }
        let knots = KnotVector::from_distinct(&values, &multiplicities)?;
        NurbsCurve::new(2, knots, points, Some(weights))
    }

    /// The whole of `circle` as an exact rational quadratic curve on `[0, 2π]`.
    pub fn circle(circle: &Circle) -> Result<NurbsCurve> {
        NurbsCurve::arc(circle, 0.0, TAU)?.with_periodic(true)
    }

    /// The closed curve `centre + a cos t + b sin t` on `[0, 2π]` as an
    /// exact rational quadratic curve: an ellipse with `a` and `b` as
    /// conjugate half-diameters, which need not be square to each other,
    /// or a circle when they are equal in length and are.
    ///
    /// Its parametrisation agrees with the formula at the quarter turns,
    /// not in between.
    pub fn conic(centre: Point3, a: Vec3, b: Vec3) -> Result<NurbsCurve> {
        let span = a.cross(b).norm();
        if span.is_nan() || span <= 0.0 {
            return Err(GeomError::OutOfRange("half-diameters of a conic"));
        }
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let corners = [
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (-1.0, 1.0),
            (-1.0, 0.0),
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (1.0, 0.0),
        ];
        let points = corners.map(|(x, y)| centre + a * x + b * y).to_vec();
        let weights = corners
            .map(|(x, y)| if x * y == 0.0 { 1.0 } else { half })
            .to_vec();
        let turns = [0.0, FRAC_PI_2, 2.0 * FRAC_PI_2, 3.0 * FRAC_PI_2, TAU];
        let knots = KnotVector::from_distinct(&turns, &[3, 2, 2, 2, 3])?;
        NurbsCurve::new(2, knots, points, Some(weights))?.with_periodic(true)
    }

    /// The same closed curve as [`NurbsCurve::conic`], point for point at
    /// every parameter, written with degree four so that its weighted
    /// points turn no corner at the quarter turns.
    ///
    /// The quadratic form is smooth as a curve but not in its weights:
    /// their slope jumps at each quarter turn, and the jump only cancels
    /// while the weights divide out alone. Blended with curves that have
    /// other weights, as across a skinned surface, it leaves a crease.
    /// Here every weighted point of each quarter is multiplied by one
    /// positive quadratic, `1, 2 − cos 45°, 1` in Bernstein form, which
    /// changes no point of the curve and brings the slope of the weights
    /// to nothing at both ends of the quarter. The quarters then join
    /// with one knot fewer than the degree.
    pub fn smooth_conic(centre: Point3, a: Vec3, b: Vec3) -> Result<NurbsCurve> {
        let plain = NurbsCurve::conic(centre, a, b)?;
        let weights = plain.weights.as_ref().expect("a conic is rational");
        let held = |k: usize| homogeneous(plain.points[k], weights[k]);
        let scaled = |h: Homogeneous, by: f64| h.map(|x| x * by);
        let sum =
            |p: Homogeneous, q: Homogeneous| [p[0] + q[0], p[1] + q[1], p[2] + q[2], p[3] + q[3]];
        let lift = 2.0 - std::f64::consts::FRAC_1_SQRT_2;
        let mut net: Vec<Homogeneous> = Vec::with_capacity(14);
        for quarter in 0..4 {
            // The product of two quadratics in Bernstein form.
            let (f0, f1, f2) = (
                held(2 * quarter),
                held(2 * quarter + 1),
                held(2 * quarter + 2),
            );
            if quarter == 0 {
                net.push(f0);
            }
            net.push(scaled(sum(scaled(f0, lift), f1), 0.5));
            net.push(scaled(sum(sum(f0, f2), scaled(f1, 4.0 * lift)), 1.0 / 6.0));
            net.push(scaled(sum(scaled(f2, lift), f1), 0.5));
            // Where two quarters meet, the point they share is half way
            // between its neighbours and is not needed.
            if quarter == 3 {
                net.push(f2);
            }
        }
        let points = net.iter().map(|&h| xyz(h) / h[3]).collect();
        let weights = net.iter().map(|h| h[3]).collect();
        let turns = [0.0, FRAC_PI_2, 2.0 * FRAC_PI_2, 3.0 * FRAC_PI_2, TAU];
        let knots = KnotVector::from_distinct(&turns, &[5, 3, 3, 3, 5])?;
        NurbsCurve::new(4, knots, points, Some(weights))?.with_periodic(true)
    }
}

/// Checks control points and weights: finite, one positive weight per point.
pub(crate) fn check_net(points: &[Point3], weights: Option<&[f64]>) -> Result<()> {
    if points.iter().any(|p| !p.is_finite()) {
        return Err(GeomError::NotFinite("control point"));
    }
    if let Some(weights) = weights {
        if weights.len() != points.len() {
            return Err(GeomError::CountMismatch("weights and control points"));
        }
        if weights.iter().any(|w| !w.is_finite()) {
            return Err(GeomError::NotFinite("weight"));
        }
        if weights.iter().any(|&w| w <= 0.0) {
            return Err(GeomError::OutOfRange("weight"));
        }
    }
    Ok(())
}

/// Splits flat XT control vertices into points and optional weights.
pub(crate) fn split_vertices(
    vertex_dim: usize,
    coords: &[f64],
) -> Result<(Vec<Point3>, Option<Vec<f64>>)> {
    if !(vertex_dim == 3 || vertex_dim == 4) {
        return Err(GeomError::OutOfRange("vertex_dim"));
    }
    if coords.len() % vertex_dim != 0 {
        return Err(GeomError::CountMismatch(
            "vertex coordinates and vertex_dim",
        ));
    }
    let vertices = coords.chunks_exact(vertex_dim);
    if vertex_dim == 3 {
        return Ok((
            vertices.map(|c| Vec3::new(c[0], c[1], c[2])).collect(),
            None,
        ));
    }
    // Written so that a NaN weight is rejected too.
    if !coords.chunks_exact(4).all(|c| c[3] > 0.0) {
        return Err(GeomError::OutOfRange("weight"));
    }
    let points = vertices
        .clone()
        .map(|c| Vec3::new(c[0], c[1], c[2]) / c[3])
        .collect();
    Ok((points, Some(vertices.map(|c| c[3]).collect())))
}

/// Joins points and optional weights into flat XT control vertices.
pub(crate) fn join_vertices(points: &[Point3], weights: Option<&[f64]>) -> (usize, Vec<f64>) {
    match weights {
        None => (3, points.iter().flat_map(|p| p.to_array()).collect()),
        Some(weights) => (
            4,
            points
                .iter()
                .zip(weights)
                .flat_map(|(p, &w)| homogeneous(*p, w))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed wavy outline in the plane z = `height`, as a cubic through
    /// points, and two arcs of a circle joined into one curve of degree 2
    /// with a double knot between them.
    fn wave(height: f64) -> NurbsCurve {
        let points: Vec<Point3> = (0..=24)
            .map(|i| {
                let t = std::f64::consts::TAU * (i % 24) as f64 / 24.0;
                let r = 2.0 + 0.3 * (3.0 * t).cos();
                Point3::new(r * t.cos(), r * t.sin(), height)
            })
            .collect();
        NurbsCurve::interpolate(&points, 3).unwrap()
    }

    /// A closed curve of evenly spaced knots that run on past its range,
    /// its first control points repeated at its end.
    fn wrapped(degree: usize, rational: bool) -> NurbsCurve {
        let count = 11;
        let around = |i: usize| {
            let t = std::f64::consts::TAU * (i % count) as f64 / count as f64;
            let r = 2.0 + 0.4 * (2.0 * t).sin();
            Point3::new(r * t.cos(), 0.7 * r * t.sin(), 1.0)
        };
        let points: Vec<Point3> = (0..count + degree).map(around).collect();
        let weights = rational.then(|| {
            (0..count + degree)
                .map(|i| 1.0 + 0.3 * ((i % count) % 3) as f64)
                .collect()
        });
        let knots = (0..count + 2 * degree + 1)
            .map(|i| i as f64 - degree as f64)
            .collect();
        NurbsCurve::new(degree, KnotVector::new(knots).unwrap(), points, weights).unwrap()
    }

    #[test]
    fn first_derivative_preserves_rational_knots_clamping_and_wrapping() {
        use crate::{Curve, TrimmedCurve};
        for degree in 1..=9 {
            for rational in [false, true] {
                let spline = wrapped(degree, rational).with_periodic(true).unwrap();
                let domain = spline.domain();
                let low = domain.at(0.23);
                let high = domain.at(0.81);
                let trim = TrimmedCurve::new(Curve::Nurbs(spline.clone()), low, high).unwrap();
                for curve in [Curve::Nurbs(spline), Curve::Trimmed(trim)] {
                    for i in -2..=102 {
                        let t = domain.at(i as f64 / 100.);
                        let d = curve.derivs(t);
                        assert_eq!(curve.derivative(t), d.d1);
                        assert_eq!(curve.point_and_derivative(t), (d.point, d.d1));
                    }
                }
            }
        }
        let open = wave(1.);
        for t in [-1., 0., 0.13, 0.5, 1., 100.] {
            assert_eq!(open.derivative(t), open.derivs(t).d1);
        }
    }

    #[test]
    fn a_smooth_conic_is_the_conic_with_weights_that_turn_no_corner() {
        let centre = Point3::new(1.0, -2.0, 0.5);
        for (a, b) in [
            (Vec3::X * 2.0, Vec3::Y * 2.0),
            (Vec3::new(3.0, 0.5, 0.0), Vec3::new(-0.4, 1.0, 0.7)),
        ] {
            let plain = NurbsCurve::conic(centre, a, b).unwrap();
            let smooth = NurbsCurve::smooth_conic(centre, a, b).unwrap();
            assert_eq!(smooth.degree(), 4);
            assert_eq!(smooth.points().len(), 14);
            assert!(smooth.is_periodic() && smooth.is_closed());
            assert_eq!(smooth.domain(), plain.domain());
            for i in 0..=400 {
                let t = TAU * i as f64 / 400.0;
                assert!(smooth.point(t).distance(plain.point(t)) < 1e-14);
                let (d, e) = (smooth.derivs(t), plain.derivs(t));
                assert!(d.d1.distance(e.d1) < 1e-12, "{t}");
            }
            // The weighted points have one slope from either side of
            // each quarter turn, and across the start: for the plain
            // conic the slope of the weight jumps there.
            let jump = |curve: &NurbsCurve, at: f64| {
                let step = 1e-7;
                let before = if at == 0.0 { TAU } else { at };
                let low = curve.homogeneous_derivs(before - step, 1)[1];
                let high = curve.homogeneous_derivs(at + step, 1)[1];
                (0..4).map(|k| (high[k] - low[k]).abs()).fold(0.0, f64::max)
            };
            for quarter in 0..4 {
                let at = FRAC_PI_2 * quarter as f64;
                assert!(jump(&smooth, at) < 1e-5, "{}", jump(&smooth, at));
                assert!(jump(&plain, at) > 0.1);
            }
        }
    }

    #[test]
    fn a_clamped_curve_is_the_same_curve_over_its_range() {
        for (degree, rational) in [(2, false), (3, false), (3, true), (5, true)] {
            let curve = wrapped(degree, rational);
            assert!(curve.is_closed());
            let clamped = curve.clamped().unwrap();
            let domain = curve.domain();
            assert_eq!(clamped.domain(), domain);
            let knots = clamped.knots().as_slice();
            assert_eq!(knots[0], knots[degree]);
            assert_eq!(knots[knots.len() - 1], knots[knots.len() - 1 - degree]);
            assert_eq!(clamped.points()[0], curve.point(domain.low));
            for i in 0..=220 {
                let t = domain.at(i as f64 / 220.0);
                let (a, b) = (curve.derivs(t), clamped.derivs(t));
                assert!(a.point.distance(b.point) < 1e-12, "{degree} {t}");
                assert!(a.d1.distance(b.d1) < 1e-10, "{degree} {t}");
            }
            // Clamped already, it comes back as it is, and it can be raised.
            assert_eq!(clamped.clamped().unwrap().points(), clamped.points());
            let raised = curve.elevated(degree + 1).unwrap();
            for i in 0..=220 {
                let t = domain.at(i as f64 / 220.0);
                assert!(
                    curve.point(t).distance(raised.point(t)) < 1e-12,
                    "{degree} {t}"
                );
            }
        }
    }

    #[test]
    fn a_raised_curve_is_the_same_curve() {
        let circle = Circle::new(Point3::new(1.0, 2.0, 3.0), Vec3::Z, Vec3::X, 2.0).unwrap();
        for curve in [
            wave(0.5),
            NurbsCurve::circle(&circle).unwrap(),
            NurbsCurve::arc(&circle, 0.3, 4.0).unwrap(),
            NurbsCurve::segment(Point3::ZERO, Point3::new(1.0, 2.0, 3.0)).unwrap(),
        ] {
            for raise in 0..=3 {
                let raised = curve.elevated(curve.degree() + raise).unwrap();
                assert_eq!(raised.degree(), curve.degree() + raise);
                assert_eq!(raised.domain(), curve.domain());
                assert_eq!(raised.is_periodic(), curve.is_periodic());
                assert_eq!(raised.is_rational(), curve.is_rational());
                // As smooth at each knot as it was: as many more repeats
                // as degrees.
                let (values, repeats) = curve.knots().distinct();
                let (new_values, new_repeats) = raised.knots().distinct();
                assert_eq!(new_values, values);
                assert!(repeats
                    .iter()
                    .zip(&new_repeats)
                    .all(|(m, n)| m + raise == *n));
                let domain = curve.domain();
                for i in 0..=200 {
                    let t = domain.at(i as f64 / 200.0);
                    let (a, b) = (curve.derivs(t), raised.derivs(t));
                    assert!(a.point.distance(b.point) < 1e-12, "{raise} {t}");
                    assert!(
                        a.d1.distance(b.d1) < 1e-10 * (1.0 + a.d1.norm()),
                        "{raise} {t}"
                    );
                }
            }
            assert!(curve.elevated(curve.degree() - 1).is_err());
        }
    }

    #[test]
    fn curves_made_alike_keep_their_shapes() {
        let circle = Circle::new(Point3::new(0.0, 0.0, 2.0), Vec3::Z, Vec3::X, 2.0).unwrap();
        let ring = NurbsCurve::circle(&circle).unwrap();
        let turning = |curve: NurbsCurve| curve.with_periodic(true).unwrap();
        let curves = [
            ring.clone(),
            turning(wave(0.0)),
            turning(wave(1.0).over(-3.0, 5.0).unwrap()),
        ];
        let alike = NurbsCurve::made_alike(&curves).unwrap();
        assert_eq!(alike.len(), 3);
        let domain = ring.domain();
        for (curve, given) in alike.iter().zip(&curves) {
            assert_eq!(curve.degree(), 3);
            assert_eq!(curve.knots(), alike[0].knots());
            assert_eq!(curve.points().len(), alike[0].points().len());
            assert_eq!(curve.domain(), domain);
            let own = given.domain();
            for i in 0..=300 {
                let s = i as f64 / 300.0;
                let apart = curve.point(domain.at(s)).distance(given.point(own.at(s)));
                assert!(apart < 1e-11, "{apart}");
            }
        }
        // The circle keeps its quarter knots, twice each and once more
        // for the degree it rose by, and gains the knots of the waves.
        let (values, repeats) = alike[0].knots().distinct();
        let quarter = values
            .iter()
            .position(|&k| (k - domain.at(0.25)).abs() < 1e-12);
        assert_eq!(quarter.map(|at| repeats[at]), Some(3));
        assert!(values.len() > 20);
        // Curves that are alike already come back as they are.
        let again = NurbsCurve::made_alike(&alike).unwrap();
        assert!(again
            .iter()
            .zip(&alike)
            .all(|(a, b)| a.points() == b.points()));
        // A periodic curve and one that is not cannot be made alike.
        assert!(ring.is_periodic());
        assert!(NurbsCurve::made_alike(&[ring, wave(0.0)]).is_err());
        assert!(wave(0.0).over(1.0, 1.0).is_err());
    }

    #[test]
    fn a_reversed_curve_runs_back_over_the_same_points() {
        let points: Vec<Point3> = (0..9)
            .map(|i| {
                let t = i as f64;
                Point3::new(t, (0.7 * t).sin() * 2.0, 0.1 * t * t)
            })
            .collect();
        let plain = NurbsCurve::interpolate(&points, 3).unwrap();
        let arc = Circle::new(Point3::ZERO, Vec3::Z, Vec3::X, 2.0).unwrap();
        let rational = NurbsCurve::arc(&arc, 0.3, 4.0).unwrap();
        let ring = NurbsCurve::conic(Point3::ZERO, Vec3::X * 2.0, Vec3::Y).unwrap();
        for curve in [plain, rational, ring] {
            let back = curve.reversed();
            assert_eq!(back.domain(), curve.domain());
            assert_eq!(back.is_periodic(), curve.is_periodic());
            let domain = curve.domain();
            for i in 0..=50 {
                let t = domain.low + domain.length() * i as f64 / 50.0;
                let mirrored = domain.low + domain.high - t;
                assert!(back.point(t).distance(curve.point(mirrored)) < 1e-13);
                let (there, here) = (back.derivs(t).d1, curve.derivs(mirrored).d1);
                assert!((there + here).norm() < 1e-12 * here.norm().max(1.0));
            }
            assert!(
                back.reversed()
                    .point(domain.low)
                    .distance(curve.point(domain.low))
                    < 1e-14
            );
        }
    }

    #[test]
    fn a_conic_is_the_ellipse_on_its_half_diameters() {
        // Half-diameters that are not square to each other.
        let centre = Point3::new(1.0, -2.0, 0.5);
        let (a, b) = (Vec3::new(3.0, 0.0, 1.0), Vec3::new(1.0, 2.0, 0.0));
        let ring = NurbsCurve::conic(centre, a, b).unwrap();
        assert!(ring.is_periodic());
        assert_eq!(ring.domain(), Interval::new(0.0, TAU));
        // Every point is `centre + a x + b y` with `x² + y² = 1`, and the
        // curve goes once round, forwards.
        let normal = a.cross(b);
        let mut turned = 0.0;
        let mut last = 0.0_f64;
        for i in 0..=400 {
            let offset = ring.point(TAU * i as f64 / 400.0) - centre;
            let x = offset.cross(b).dot(normal) / normal.norm_squared();
            let y = a.cross(offset).dot(normal) / normal.norm_squared();
            assert!((x * x + y * y - 1.0).abs() < 1e-13);
            assert!(offset.dot(normal).abs() < 1e-12);
            let angle = y.atan2(x);
            if i > 0 {
                let step = (angle - last).rem_euclid(TAU);
                assert!(step > 0.0 && step < 0.1);
                turned += step;
            }
            last = angle;
        }
        assert!((turned - TAU).abs() < 1e-12);
        for (quarter, expected) in [a, b, -a, -b].into_iter().enumerate() {
            let point = ring.point(FRAC_PI_2 * quarter as f64);
            assert!(point.distance(centre + expected) < 1e-14);
        }
        assert!(NurbsCurve::conic(centre, a, a * 2.0).is_err());
    }

    #[test]
    fn interpolation_passes_through_its_points_in_order() {
        let points: Vec<Point3> = (0..25)
            .map(|i| {
                let a = 0.3 * i as f64;
                Vec3::new(2.0 * a.cos(), 2.0 * a.sin(), 0.1 * a * a)
            })
            .collect();
        for degree in [1, 2, 3, 5] {
            let curve = NurbsCurve::interpolate(&points, degree).unwrap();
            assert_eq!(curve.degree(), degree);
            assert_eq!(curve.domain(), Interval::new(0.0, 1.0));
            let mut last = -1.0;
            for &p in &points {
                let t = curve.parameter_of(p);
                assert!(curve.point(t).distance(p) < 1e-10, "degree {degree}");
                assert!(t > last);
                last = t;
            }
        }
        // A cubic through points of a smooth curve stays close between them.
        let cubic = NurbsCurve::interpolate(&points, 3).unwrap();
        for i in 0..200 {
            let p = cubic.point(i as f64 / 199.0);
            let radial = p.x.hypot(p.y);
            assert!((radial - 2.0).abs() < 2e-3, "{radial}");
        }
        // Few points lower the degree, and bad input is refused.
        let two = NurbsCurve::interpolate(&points[..2], 3).unwrap();
        assert_eq!(two.degree(), 1);
        assert!(NurbsCurve::interpolate(&points[..1], 3).is_err());
        assert!(NurbsCurve::interpolate(&[points[0], points[0], points[1]], 3).is_err());
    }

    fn cubic() -> NurbsCurve {
        let knots = KnotVector::from_distinct(&[0.0, 1.0, 2.5, 4.0], &[4, 1, 2, 4]).unwrap();
        let points = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
            Vec3::new(2.0, -1.0, 1.0),
            Vec3::new(4.0, 0.5, 2.0),
            Vec3::new(5.0, 3.0, 0.0),
            Vec3::new(6.0, 0.0, -1.0),
            Vec3::new(7.0, 1.0, 0.0),
        ];
        let weights = vec![1.0, 0.5, 2.0, 1.0, 3.0, 0.7, 1.0];
        NurbsCurve::new(3, knots, points, Some(weights)).unwrap()
    }

    #[test]
    fn a_curve_carried_on_is_the_same_curve_and_its_end_spans_go_on() {
        // A cubic Bézier is one polynomial, which is known everywhere.
        let p = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
            Vec3::new(3.0, 2.0, 1.0),
            Vec3::new(4.0, 0.0, 0.0),
        ];
        let knots = KnotVector::bezier(3, 0.0, 1.0).unwrap();
        let single = NurbsCurve::new(3, knots, p.to_vec(), None).unwrap();
        let wider = single.extended(Interval::new(-0.5, 1.25)).unwrap();
        assert_eq!(wider.domain(), Interval::new(-0.5, 1.25));
        for i in 0..=70 {
            let t = -0.5 + 1.75 * f64::from(i) / 70.0;
            let s = 1.0 - t;
            let exact = p[0] * (s * s * s)
                + p[1] * (3.0 * t * s * s)
                + p[2] * (3.0 * t * t * s)
                + p[3] * (t * t * t);
            assert!(wider.point(t).distance(exact) < 1e-13, "{t}");
        }
        // Several spans, with and without weights: within its range the
        // curve is as it was, and beyond an end the end span goes on, so
        // nothing jumps there, up to the third derivative that a knot
        // would let jump.
        let plain =
            NurbsCurve::new(3, cubic().knots().clone(), cubic().points().to_vec(), None).unwrap();
        // A curve with weights goes on only while its weights stay positive.
        assert!(cubic().extended(Interval::new(-0.4, 4.7)).is_err());
        for (curve, before, after) in [(cubic(), 0.05, 0.08), (plain, 0.4, 0.7)] {
            let domain = curve.domain();
            let to = Interval::new(domain.low - before, domain.high + after);
            let wider = curve.extended(to).unwrap();
            assert_eq!(wider.domain(), to);
            assert_eq!(wider.is_rational(), curve.is_rational());
            for i in 0..=200 {
                let t = domain.at(f64::from(i) / 200.0);
                let (a, b) = (curve.derivs(t), wider.derivs(t));
                assert!(a.point.distance(b.point) < 1e-12, "{t}");
                assert!(a.d1.distance(b.d1) < 1e-11, "{t}");
                assert!(a.d2.distance(b.d2) < 1e-10, "{t}");
            }
            // Beyond an end the weighted points are the cubic of the end
            // span, which four of its values fix.
            for (from, to, at) in [
                (domain.low, 1.0, domain.low - 0.8 * before),
                (domain.high, 2.5, domain.high + 0.8 * after),
            ] {
                let nodes = [0.1, 0.4, 0.7, 0.9].map(|s| from + s * (to - from));
                let (mut weighted, mut weight) = (Vec3::ZERO, 0.0);
                for (k, &node) in nodes.iter().enumerate() {
                    let mut share = 1.0;
                    for (other, &elsewhere) in nodes.iter().enumerate() {
                        if other != k {
                            share *= (at - elsewhere) / (node - elsewhere);
                        }
                    }
                    weighted += curve.point(node) * (curve.weight(node) * share);
                    weight += curve.weight(node) * share;
                }
                let exact = weighted / weight;
                assert!(wider.point(at).distance(exact) < 1e-10, "{at}");
            }
            // The range asked for must hold the range there is.
            assert!(curve
                .extended(Interval::new(domain.low + 0.1, domain.high))
                .is_err());
            assert_eq!(curve.extended(domain).unwrap().points(), curve.points());
        }
        // A periodic curve has nowhere to be carried on to.
        let round = wrapped(3, false).with_periodic(true).unwrap();
        let domain = round.domain();
        assert!(round
            .extended(Interval::new(domain.low - 1.0, domain.high))
            .is_err());
    }

    #[test]
    fn bezier_matches_bernstein_form() {
        let p = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 2.0, 0.0),
            Vec3::new(3.0, 2.0, 1.0),
            Vec3::new(4.0, 0.0, 0.0),
        ];
        let c = NurbsCurve::new(
            3,
            KnotVector::bezier(3, 0.0, 1.0).unwrap(),
            p.to_vec(),
            None,
        )
        .unwrap();
        for i in 0..=10 {
            let t = i as f64 / 10.0;
            let s = 1.0 - t;
            let expected = p[0] * (s * s * s)
                + p[1] * (3.0 * s * s * t)
                + p[2] * (3.0 * s * t * t)
                + p[3] * (t * t * t);
            assert!(c.point(t).distance(expected) < 1e-14);
        }
        assert_eq!(c.point(0.0), p[0]);
        assert_eq!(c.point(1.0), p[3]);
    }

    #[test]
    fn derivatives_match_finite_differences() {
        let c = cubic();
        let h = 1e-5;
        for &t in &[0.3, 0.999, 1.7, 2.6, 3.9] {
            let d = c.derivs(t);
            let d1 = (c.point(t + h) - c.point(t - h)) / (2.0 * h);
            let d2 = (c.point(t + h) - c.point(t) * 2.0 + c.point(t - h)) / (h * h);
            assert!(d.d1.distance(d1) < 1e-7, "first derivative at {t}");
            assert!(d.d2.distance(d2) < 1e-4, "second derivative at {t}");
            assert_eq!(d.point, c.point(t));
        }
    }

    #[test]
    fn evaluation_clamps_to_the_domain() {
        let c = cubic();
        assert_eq!(c.domain(), Interval::new(0.0, 4.0));
        assert_eq!(c.point(-1.0), c.point(0.0));
        assert_eq!(c.point(9.0), Vec3::new(7.0, 1.0, 0.0));
    }

    #[test]
    fn knot_insertion_keeps_the_shape() {
        let c = cubic();
        for &k in &[0.5, 1.0, 2.5 - 1e-3, 3.999] {
            let finer = c.insert_knot(k).unwrap();
            assert_eq!(finer.points().len(), c.points().len() + 1);
            for i in 0..=80 {
                let t = 4.0 * i as f64 / 80.0;
                assert!(
                    finer.point(t).distance(c.point(t)) < 1e-13,
                    "knot {k} t {t}"
                );
            }
        }
        assert!(c.insert_knot(5.0).is_err());
        // 2.5 already has multiplicity 2; one more reaches the degree, a fourth is too many.
        let thrice = c.insert_knot(2.5).unwrap();
        assert!(thrice.insert_knot(2.5).is_err());
    }

    #[test]
    fn nurbs_circle_lies_on_the_circle() {
        let circle = Circle::new(Vec3::new(1.0, 2.0, 3.0), Vec3::Z, Vec3::X, 2.5).unwrap();
        let c = NurbsCurve::circle(&circle).unwrap();
        assert!(c.is_periodic() && c.is_closed() && c.is_rational());
        assert_eq!(c.points().len(), 9);
        for i in 0..=200 {
            let t = TAU * i as f64 / 200.0;
            let p = c.point(t);
            assert!(((p - circle.centre).norm() - 2.5).abs() < 1e-14);
            assert!((p - circle.centre).dot(circle.normal).abs() < 1e-14);
        }
        for quarter in 0..=4 {
            let t = FRAC_PI_2 * quarter as f64;
            assert!(c.point(t).distance(circle.point(t)) < 1e-14);
        }
    }

    #[test]
    fn arc_ends_where_asked() {
        let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.0).unwrap();
        let arc = NurbsCurve::arc(&circle, 0.3, 2.9).unwrap();
        assert_eq!(arc.domain(), Interval::new(0.3, 2.9));
        assert!(arc.point(0.3).distance(circle.point(0.3)) < 1e-15);
        assert!(arc.point(2.9).distance(circle.point(2.9)) < 1e-15);
        assert!(!arc.is_closed());
        assert!(arc.clone().with_periodic(true).is_err());
        assert!(NurbsCurve::arc(&circle, 1.0, 1.0).is_err());
        assert!(NurbsCurve::arc(&circle, 0.0, 7.0).is_err());
    }

    #[test]
    fn inversion_recovers_the_parameter() {
        let c = cubic();
        for i in 0..=40 {
            let t = 4.0 * i as f64 / 40.0;
            let found = c.parameter_of(c.point(t));
            assert!(
                c.point(found).distance(c.point(t)) < 1e-10,
                "t {t} found {found}"
            );
        }
        // A point off the curve projects to a foot whose offset is normal to the curve.
        let p = Vec3::new(3.0, 3.0, 3.0);
        let d = c.derivs(c.parameter_of(p));
        assert!(d.d1.dot(d.point - p).abs() < 1e-7);
    }

    #[test]
    fn inversion_crosses_the_seam_of_a_periodic_curve() {
        let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.0).unwrap();
        let c = NurbsCurve::circle(&circle).unwrap();
        for t in [TAU - 0.2, TAU - 0.05, TAU - 1e-4, 1e-4, 0.05, 0.2] {
            let on = c.point(t);
            for p in [on, on * 1.01, on * 0.99] {
                let found = c.parameter_of(p);
                assert!(c.point(found).distance(on) < 1e-9, "t {t} found {found}");
            }
        }
    }

    #[test]
    fn homogeneous_form_round_trips() {
        let c = cubic();
        let (dim, coords) = c.to_homogeneous();
        assert_eq!((dim, coords.len()), (4, 28));
        // The second vertex has weight 0.5, so its stored coordinates are halved.
        assert_eq!(&coords[4..8], &[0.5, 1.0, 0.0, 0.5]);
        let back = NurbsCurve::from_homogeneous(3, c.knots().clone(), dim, &coords).unwrap();
        for i in 0..=20 {
            let t = 4.0 * i as f64 / 20.0;
            assert!(back.point(t).distance(c.point(t)) < 1e-14);
        }
        assert!(NurbsCurve::from_homogeneous(3, c.knots().clone(), 2, &coords).is_err());
        assert!(NurbsCurve::from_homogeneous(3, c.knots().clone(), 4, &coords[1..]).is_err());
    }

    #[test]
    fn rejects_inconsistent_definitions() {
        let knots = KnotVector::bezier(2, 0.0, 1.0).unwrap();
        let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y];
        assert!(NurbsCurve::new(2, knots.clone(), points[..2].to_vec(), None).is_err());
        assert!(NurbsCurve::new(2, knots.clone(), points.clone(), Some(vec![1.0, 1.0])).is_err());
        assert!(
            NurbsCurve::new(2, knots.clone(), points.clone(), Some(vec![1.0, 0.0, 1.0])).is_err()
        );
        assert!(NurbsCurve::new(2, knots, points, Some(vec![1.0, 2.0, 1.0])).is_ok());
    }
}
