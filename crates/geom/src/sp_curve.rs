//! A curve drawn in the parameter space of a surface.

use crate::nurbs_curve::{span_samples, Samples};
use crate::samples::{Cloud, Lazy};
use crate::{Curve, CurveDerivs, GeomError, KnotVector, NurbsCurve, ParamRange, Surface};
use openkernel_math::{tol, Point3, Transform, Vec3};
use std::sync::Arc;

type Result<T> = std::result::Result<T, GeomError>;

/// The curve in space made by a 2D B-curve in the parameter space of a
/// surface: the SP-curve of the XT format.
///
/// The 2D curve is held as a NURBS curve whose control points are
/// `(u, v, 0)`. The point at `t` is the surface's point at the parameters
/// the 2D curve gives there, so the curve lies exactly in the surface.
/// Fins of tolerant edges carry these, one in the surface of each face.
#[derive(Clone, Debug, PartialEq)]
pub struct SpCurve {
    surface: Arc<Surface>,
    uv: NurbsCurve,
    /// Whether the curve in space ends where it starts and runs on smoothly.
    closed: bool,
    samples: Lazy<Samples>,
}

impl SpCurve {
    /// The curve in `surface` along the 2D curve `uv`, whose control
    /// points must all have a third coordinate of zero.
    pub fn new(surface: Surface, uv: NurbsCurve) -> Result<SpCurve> {
        if uv.points().iter().any(|p| p.z != 0.0) {
            return Err(GeomError::OutOfRange("third coordinate of a 2D curve"));
        }
        let mut curve = SpCurve {
            surface: Arc::new(surface),
            uv,
            closed: false,
            samples: Lazy::default(),
        };
        let domain = curve.uv.domain();
        let (start, end) = (curve.derivs(domain.low), curve.derivs(domain.high));
        let apart = start.point.distance(end.point);
        let runs_on = match (start.d1.normalized(), end.d1.normalized()) {
            (Some(a), Some(b)) => a.dot(b) > 1.0 - 1e-9,
            _ => false,
        };
        curve.closed =
            curve.uv.is_periodic() || (apart <= 1e-10 * (1.0 + start.point.norm()) && runs_on);
        Ok(curve)
    }

    /// The SP-curve in `surface` that follows `curve` from parameter
    /// `start` to parameter `end`, which may be the lower of the two: the
    /// result runs from zero to one in the direction given.
    ///
    /// Points of the curve are dropped onto the surface and a cubic is put
    /// through their parameters, with more points until the result is
    /// within `tolerance` of the curve as dropped onto the surface. The
    /// curve should lie in the surface or close to it. A surface parameter
    /// that is periodic is followed across its seam, so the 2D curve may
    /// leave the base range. Fails when the curve cannot be followed, for
    /// instance through a pole, where the surface parameters jump.
    pub fn project(
        surface: &Surface,
        curve: &Curve,
        start: f64,
        end: f64,
        tolerance: f64,
    ) -> Result<SpCurve> {
        if !(start.is_finite() && end.is_finite() && start != end && tolerance > 0.0) {
            return Err(GeomError::OutOfRange("interval of a curve to project"));
        }
        let periods = [surface.u_range().period(), surface.v_range().period()];
        let drop = |t: f64, near: Option<Vec3>| {
            let (u, v) = surface.parameters_of(curve.point(t));
            let mut uv = [u, v];
            if let Some(near) = near {
                for (k, x) in uv.iter_mut().enumerate() {
                    if let Some(period) = periods[k] {
                        let before = [near.x, near.y][k];
                        *x -= period * ((*x - before) / period).round();
                    }
                }
            }
            Vec3::new(uv[0], uv[1], 0.0)
        };
        let mut count = 8;
        loop {
            let mut points: Vec<Vec3> = Vec::with_capacity(count + 1);
            for i in 0..=count {
                let t = start + (end - start) * i as f64 / count as f64;
                points.push(drop(t, points.last().copied()));
            }
            // A curve that stands still in the parameters is too short to fit.
            let fitted = NurbsCurve::interpolate(&points, 3)
                .or_else(|_| NurbsCurve::interpolate(&[points[0], points[count]], 1))
                .and_then(|uv| SpCurve::new(surface.clone(), uv))?;
            // Between the points the fit should still follow the curve.
            // The fit's parameter grows with distance in the surface's
            // parameters, as the interpolation set it.
            let total: f64 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
            let mut run = 0.0;
            let mut worst: f64 = 0.0;
            for pair in points.windows(2) {
                let step = pair[0].distance(pair[1]);
                let between = fitted.derivs((run + 0.5 * step) / total).point;
                worst = worst.max(curve.distance_to(between));
                run += step;
            }
            if worst <= tolerance {
                return Ok(fitted);
            }
            if count >= 1024 {
                return Err(GeomError::OutOfRange(
                    "curve to project, which will not fit",
                ));
            }
            count *= 2;
        }
    }

    pub fn surface(&self) -> &Surface {
        &self.surface
    }

    /// The 2D curve, with control points `(u, v, 0)`.
    pub fn uv_curve(&self) -> &NurbsCurve {
        &self.uv
    }

    /// Geometric endpoint closure, including a corner at the join. This does
    /// not imply periodic continuation or matching endpoint tangents.
    pub fn is_closed(&self) -> bool {
        let d = self.uv.domain();
        self.point(d.low).distance(self.point(d.high)) <= tol::LINEAR
    }

    /// The surface parameters at `t`.
    pub fn uv(&self, t: f64) -> (f64, f64) {
        let p = self.uv.point(self.wrapped(t));
        (p.x, p.y)
    }

    /// Parameter-space jets at the same wrapped parameter as the spatial
    /// curve. UV values can jump by a surface period across a spatial seam.
    pub fn uv_derivs(&self, t: f64) -> CurveDerivs {
        self.uv.derivs(self.wrapped(t))
    }

    pub fn point(&self, t: f64) -> Point3 {
        let uv = self.uv.point(self.wrapped(t));
        self.surface.point(uv.x, uv.y)
    }

    fn velocity(&self, t: f64) -> (Point3, Vec3) {
        // A closed curve carries on round: its 2D curve need not.
        let c = self.uv.derivs(self.wrapped(t));
        let s = self.surface.derivs(c.point.x, c.point.y);
        (s.point, s.du * c.d1.x + s.dv * c.d1.y)
    }

    pub fn derivs(&self, t: f64) -> CurveDerivs {
        if let Surface::Nurbs(patch) = self.surface.as_ref() {
            // Differentiate S(u(t), v(t)) on the active spans. A finite
            // difference can cross a knot or run off the end of a span.
            let c = self.uv.derivs(self.wrapped(t));
            let s = patch.derivs2(c.point.x, c.point.y);
            let (u, v) = (c.d1.x, c.d1.y);
            let along = |d: Vec3| s.first.du * d.x + s.first.dv * d.y;
            return CurveDerivs {
                point: s.first.point,
                d1: along(c.d1),
                d2: along(c.d2) + s.duu * (u * u) + s.duv * (2. * u * v) + s.dvv * (v * v),
            };
        }
        let (point, d1) = self.velocity(t);
        // The second derivative by differences of the first.
        let domain = self.uv.domain();
        let h = 1e-5 * domain.length();
        let inside = |s: f64| self.closed || (domain.low..=domain.high).contains(&s);
        let at = |s: f64| self.velocity(s).1;
        let d2 = match (inside(t - h), inside(t + h)) {
            (true, true) => (at(t + h) - at(t - h)) / (2.0 * h),
            (false, true) => (at(t + h) - d1) / h,
            (true, false) => (d1 - at(t - h)) / h,
            (false, false) => Vec3::ZERO,
        };
        CurveDerivs { point, d1, d2 }
    }

    /// A parameter of a closed curve brought into the domain.
    fn wrapped(&self, t: f64) -> f64 {
        let domain = self.uv.domain();
        if self.closed && !(domain.low..=domain.high).contains(&t) {
            domain.low + (t - domain.low).rem_euclid(domain.length())
        } else {
            t
        }
    }

    /// The domain of the 2D curve, periodic when the curve in space is closed.
    pub fn range(&self) -> ParamRange {
        ParamRange {
            interval: self.uv.domain(),
            periodic: self.closed,
        }
    }

    /// The parameter of the point of the curve nearest to `p`: a search
    /// from the best of several samples in every knot span.
    pub fn parameter_of(&self, p: Point3) -> f64 {
        let domain = self.uv.domain();
        let held = self.samples.get_or_init(|| {
            let parameters = span_samples(
                self.uv.knots().as_slice(),
                self.uv.degree(),
                self.uv.points().len(),
            );
            let cloud = Cloud::line(parameters.iter().map(|&t| self.point(t)).collect());
            Samples { parameters, cloud }
        });
        let (index, distance) = held.cloud.nearest(p);
        let best = (distance, held.parameters[index]);
        let mut t = best.1;
        for _ in 0..50 {
            let c = self.derivs(t);
            let offset = c.point - p;
            let f = c.d1.dot(offset);
            let df = c.d2.dot(offset) + c.d1.norm_squared();
            if df.abs() < f64::MIN_POSITIVE {
                break;
            }
            // A step past the end of a closed curve carries on round.
            let (next, step) = if self.closed {
                (self.wrapped(t - f / df), (f / df).abs())
            } else {
                let next = domain.clamp(t - f / df);
                (next, (next - t).abs())
            };
            t = next;
            if step * c.d1.norm() <= 0.01 * tol::LINEAR {
                break;
            }
        }
        if self.velocity(t).0.distance(p) <= best.0 {
            t
        } else {
            best.1
        }
    }

    /// The image under a similarity transformation, with the image of
    /// each point at the same parameter. The 2D curve follows the way the
    /// surface's parameters change: see [`Surface::parameter_factors`].
    pub fn transformed(&self, t: &Transform) -> SpCurve {
        let [fu, fv] = self.surface.parameter_factors(t);
        let points = (self.uv.points().iter())
            .map(|p| Vec3::new(p.x * fu, p.y * fv, 0.0))
            .collect();
        let knots = KnotVector::new(self.uv.knots().as_slice().to_vec());
        let uv = knots
            .and_then(|knots| {
                NurbsCurve::new(
                    self.uv.degree(),
                    knots,
                    points,
                    self.uv.weights().map(<[f64]>::to_vec),
                )
            })
            .and_then(|uv| uv.with_periodic(self.uv.is_periodic()))
            .expect("scaling a valid 2D curve keeps it valid");
        SpCurve {
            surface: Arc::new(self.surface.transformed(t)),
            uv,
            closed: self.closed,
            samples: self.samples.map(|held| Samples {
                parameters: held.parameters.clone(),
                cloud: held.cloud.transformed(t),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cone, Curve, Cylinder, Plane, Sphere, Torus};
    use std::f64::consts::TAU;

    fn uv_line(from: (f64, f64), to: (f64, f64)) -> NurbsCurve {
        NurbsCurve::segment(Vec3::new(from.0, from.1, 0.0), Vec3::new(to.0, to.1, 0.0)).unwrap()
    }

    #[test]
    fn a_parabola_on_a_bilinear_saddle_has_cubic_height() {
        use crate::{NurbsDirection, NurbsSurface};
        let side = NurbsDirection {
            degree: 1,
            count: 2,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        };
        let patch = NurbsSurface::new(
            side.clone(),
            side,
            vec![Vec3::ZERO, Vec3::Y, Vec3::X, Vec3::new(1., 1., 1.)],
            None,
        )
        .unwrap();
        let uv = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::ZERO, 0.5 * Vec3::X, Vec3::X + Vec3::Y],
            None,
        )
        .unwrap();
        let curve = SpCurve::new(patch.into(), uv).unwrap();
        for t in [0., 0.125, 0.75, 1.] {
            let d = curve.derivs(t);
            assert!(d.d1.distance(Vec3::new(1., 2. * t, 3. * t * t)) < 1e-13);
            assert!(
                d.d2.distance(Vec3::new(0., 2., 6. * t)) < 1e-13,
                "{t} {d:?}"
            );
        }
    }

    #[test]
    fn a_line_in_the_parameters_of_a_cylinder_is_a_helix() {
        let cylinder: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 2.0, Vec3::X)
            .unwrap()
            .into();
        let helix = SpCurve::new(cylinder.clone(), uv_line((0.0, 0.0), (3.0, 1.5))).unwrap();
        assert!(!helix.range().periodic);
        let domain = helix.range().interval;
        for i in 0..=20 {
            let t = domain.at(i as f64 / 20.0);
            let c = helix.derivs(t);
            let (u, v) = helix.uv(t);
            assert!(c.point.distance(cylinder.point(u, v)) < 1e-14);
            assert!(cylinder.signed_distance(c.point).abs() < 1e-14);
            // Derivatives agree with differences of the points.
            let h = 1e-6 * domain.length();
            let (a, b) = (domain.clamp(t - h), domain.clamp(t + h));
            let slope = (helix.derivs(b).point - helix.derivs(a).point) / (b - a);
            assert!(c.d1.distance(slope) < 1e-5 * c.d1.norm(), "{t}");
            let bend = (helix.derivs(b).d1 - helix.derivs(a).d1) / (b - a);
            assert!(c.d2.distance(bend) < 1e-3 * (1.0 + c.d2.norm()), "{t}");
            assert!((helix.parameter_of(c.point) - t).abs() < 1e-9);
        }
        // A point off the curve goes to the nearest point of it.
        let t = domain.at(0.3);
        let c = helix.derivs(t);
        let normal = cylinder.normal_near(c.point).unwrap();
        assert!((helix.parameter_of(c.point + normal * 0.2) - t).abs() < 1e-7);
        // The 2D curve must be flat.
        let lifted = NurbsCurve::segment(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.5)).unwrap();
        assert!(SpCurve::new(cylinder, lifted).is_err());
    }

    #[test]
    fn a_curve_in_a_surface_projects_onto_itself() {
        use crate::{intersect_surfaces, Circle, Line, SurfaceMeeting};
        use openkernel_math::Interval;
        let cylinder: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 2.0, Vec3::X)
            .unwrap()
            .into();
        // A ruling, a circle across the seam, and the saddle where a
        // thinner cylinder goes through.
        let ruling: Curve = Line::new(Vec3::new(0.0, 2.0, 0.0), Vec3::Z).unwrap().into();
        let circle: Curve = Circle::new(Vec3::new(0.0, 0.0, 1.0), Vec3::Z, Vec3::X, 2.0)
            .unwrap()
            .into();
        let thin: Surface = Cylinder::new(Vec3::ZERO, Vec3::X, 1.0, Vec3::Y)
            .unwrap()
            .into();
        let window = [Interval::new(0.0, TAU), Interval::new(-3.0, 3.0)];
        let SurfaceMeeting::Curves(saddles) =
            intersect_surfaces(&cylinder, &thin, window, 1e-8).unwrap()
        else {
            panic!("the cylinders cross");
        };
        let saddle = saddles[0].clone();
        let whole = saddle.range().interval;
        let cases = [
            (&ruling, -1.0, 2.0),
            (&ruling, 2.0, -1.0),
            (&circle, 5.0, 8.0),
            (&circle, 1.0, -1.0),
            (&saddle, whole.low, whole.at(0.7)),
        ];
        for (curve, start, end) in cases {
            let sp = SpCurve::project(&cylinder, curve, start, end, 1e-9).unwrap();
            assert_eq!(sp.range().interval, Interval::new(0.0, 1.0));
            assert!(sp.derivs(0.0).point.distance(curve.point(start)) < 1e-9);
            assert!(sp.derivs(1.0).point.distance(curve.point(end)) < 1e-9);
            for i in 0..=64 {
                let p = sp.derivs(i as f64 / 64.0).point;
                assert!(curve.distance_to(p) < 1e-8, "{curve:?}");
                assert!(cylinder.signed_distance(p).abs() < 1e-13);
            }
            // It runs the way asked.
            let way = curve.derivs(start).d1 * (end - start).signum();
            assert!(sp.derivs(0.0).d1.dot(way) > 0.0);
        }
        assert!(SpCurve::project(&cylinder, &ruling, 1.0, 1.0, 1e-9).is_err());
    }

    #[test]
    fn once_round_a_cylinder_is_a_closed_curve() {
        let cylinder: Surface = Cylinder::new(Vec3::ZERO, Vec3::Z, 2.0, Vec3::X)
            .unwrap()
            .into();
        let ring = SpCurve::new(cylinder.clone(), uv_line((0.0, 0.7), (TAU, 0.7))).unwrap();
        assert!(ring.range().periodic);
        // The second derivative at the seam looks across it.
        let end = ring.derivs(ring.range().interval.high);
        assert!((end.d2.norm() - 2.0 * TAU * TAU).abs() < 1e-3);
        // Half way round is open.
        let half = SpCurve::new(cylinder, uv_line((0.0, 0.7), (TAU / 2.0, 0.7))).unwrap();
        assert!(!half.range().periodic);
    }

    #[test]
    fn images_keep_each_point_at_its_parameter() {
        let (z, x, o) = (Vec3::Z, Vec3::X, Vec3::new(0.5, -1.0, 2.0));
        let surfaces: Vec<Surface> = vec![
            Plane::new(o, z, x).unwrap().into(),
            Cylinder::new(o, z, 1.5, x).unwrap().into(),
            Cone::new(o, z, 2.0, 0.4, x).unwrap().into(),
            Sphere::new(o, 1.25, z, x).unwrap().into(),
            Torus::new(o, z, 3.0, 0.75, x).unwrap().into(),
        ];
        let moves = [
            Transform::translation(Vec3::new(1.0, 2.0, 3.0)),
            Transform::scaling(Vec3::new(1.0, 0.0, 0.0), 3.0).unwrap(),
            Transform::rotation(o, Vec3::new(1.0, 1.0, 0.0).normalized().unwrap(), 0.7).unwrap(),
            Transform::reflection(Vec3::new(0.5, 0.0, 0.0), Vec3::new(0.6, 0.0, 0.8)).unwrap(),
        ];
        let all = moves[1].then(&moves[2]).then(&moves[3]).then(&moves[0]);
        for surface in &surfaces {
            let curve = SpCurve::new(surface.clone(), uv_line((0.2, -0.3), (1.4, 0.6))).unwrap();
            for t in moves.iter().chain([&all]) {
                let image = curve.transformed(t);
                let again = Curve::Sp(curve.clone()).transformed(t);
                assert_eq!(again, Curve::Sp(image.clone()));
                let domain = curve.range().interval;
                for i in 0..=10 {
                    let s = domain.at(i as f64 / 10.0);
                    let expected = t.point(curve.derivs(s).point);
                    let found = image.derivs(s).point;
                    assert!(found.distance(expected) < 1e-12, "{surface:?} {t:?}");
                }
            }
        }
    }
}
