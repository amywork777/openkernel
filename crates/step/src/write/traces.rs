//! Pair two bounded surface curves with the exact lift of a planar one.
use super::{trim, Curve, Error, File, HashMap, Result, Surface};
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, SpCurve};
use openkernel_math::Vec3;
use openkernel_topo::{Body, EdgeId, SurfaceId};
use std::f64::consts::TAU;

fn unsupported() -> Error {
    Error::Unsupported("bounded fin curves on one or two adjacent supports required".into())
}

// Use the same sense as the edge for both associated curves. Reversal
// reflects knots as well as the homogeneous control polygon.
fn reversed(c: &NurbsCurve) -> Result<NurbsCurve> {
    let d = c.domain();
    let knots = c
        .knots()
        .as_slice()
        .iter()
        .rev()
        .map(|&t| d.low + (d.high - t))
        .collect();
    NurbsCurve::new(
        c.degree(),
        KnotVector::new(knots).map_err(|_| unsupported())?,
        c.points().iter().rev().copied().collect(),
        c.weights().map(|w| w.iter().rev().copied().collect()),
    )
    .map_err(|_| unsupported())
}

impl File {
    pub(super) fn parameter_curve(
        &mut self,
        basis: usize,
        c: &NurbsCurve,
        support: &Surface,
    ) -> usize {
        let def = self.spline_curve(c, Some(support));
        let uv = self.add(def);
        self.parameter_definition(basis, uv)
    }

    pub(super) fn bounded_parameter_curve(
        &mut self,
        basis: usize,
        c: &NurbsCurve,
        support: &Surface,
    ) -> usize {
        let def = self.spline_curve(c, Some(support));
        let raw = self.add(def);
        let d = c.domain();
        // Keep explicit bounds in the UV definition, where other readers can
        // attach them to the face even when spatial endpoints coincide.
        let uv = self.add(format!(
            "TRIMMED_CURVE('',#{raw},(PARAMETER_VALUE({})),(PARAMETER_VALUE({})),.T.,.PARAMETER.)",
            super::number(d.low),
            super::number(d.high)
        ));
        self.parameter_definition(basis, uv)
    }

    fn parameter_definition(&mut self, basis: usize, uv: usize) -> usize {
        let context=self.add("(GEOMETRIC_REPRESENTATION_CONTEXT(2) PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('',''))".into());
        let repr = self.add(format!(
            "DEFINITIONAL_REPRESENTATION('',(#{uv}),#{context})"
        ));
        self.add(format!("PCURVE('',#{basis},#{repr})"))
    }

    pub(super) fn pair(
        &mut self,
        b: &Body,
        e: EdgeId,
        surfaces: &mut HashMap<SurfaceId, usize>,
    ) -> Result<(usize, openkernel_math::Vec3)> {
        if b.edge(e).fins.is_empty() || b.edge(e).fins.len() > 2 {
            return Err(unsupported());
        }
        let mut pcs = Vec::new();
        let mut master = None;
        let mut ids = Vec::new();
        let mut fallback = None;
        for &fin in &b.edge(e).fins {
            let (curve, sense) = b.fin_curve(fin).ok_or_else(unsupported)?;
            let sid = b.face(b.fin_face(fin)).surface.ok_or_else(unsupported)?;
            let support = b.surface(sid).def.as_basic().ok_or_else(unsupported)?;
            let extracted = match curve {
                Curve::Trimmed(t) => trim::extract(t).ok(),
                _ => Some(curve.clone()),
            };
            let (sp, sense) = if let Some(Curve::Sp(sp)) =
                extracted.filter(|c| matches!(c,Curve::Sp(sp) if sp.surface()==support))
            {
                (sp, sense)
            } else {
                let interval = b.fin_interval(fin).ok_or_else(unsupported)?;
                (
                    SpCurve::project(
                        support,
                        curve,
                        interval.start,
                        interval.end,
                        b.res_linear() * 0.125,
                    )
                    .map_err(|_| unsupported())?,
                    openkernel_topo::Sense::Positive,
                )
            };
            let s = sp.surface();
            if ids.contains(&sid) || b.surface(sid).def.as_basic() != Some(s) {
                return Err(unsupported());
            }
            ids.push(sid);
            let basis = match surfaces.entry(sid) {
                std::collections::hash_map::Entry::Occupied(h) => *h.get(),
                std::collections::hash_map::Entry::Vacant(h) => *h.insert(self.surface(s)?),
            };
            let flipped;
            let uv = if sense == b.fin(fin).sense {
                sp.uv_curve()
            } else {
                flipped = reversed(sp.uv_curve())?;
                &flipped
            };
            let uv = uv.over(0., 1.).map_err(|_| unsupported())?;
            crate::check_uv(s, &uv)?;
            let pc = self.parameter_curve(basis, &uv, s);
            if fallback.is_none() {
                fallback = Some(SpCurve::new(s.clone(), uv.clone()).map_err(|_| unsupported())?);
            }
            if let Surface::Plane(p) = s {
                if master.is_none() {
                    let poles = uv
                        .points()
                        .iter()
                        .map(|a| p.point + p.x_axis * a.x + p.y_axis() * a.y)
                        .collect();
                    let lift = NurbsCurve::new(
                        uv.degree(),
                        uv.knots().clone(),
                        poles,
                        uv.weights().map(|w| w.to_vec()),
                    )
                    .map_err(|_| unsupported())?;
                    let point = lift.point(lift.domain().low);
                    master = Some((self.curve(&Curve::Nurbs(lift))?, point));
                    pcs.insert(0, pc);
                    continue;
                }
            }
            pcs.push(pc);
        }
        let (g, point) = if let Some(master) = master {
            master
        } else {
            let sp = fallback.ok_or_else(unsupported)?;
            let fit = NurbsSurface::approximating(
                (5, KnotVector::bezier(5, 0., 1.).map_err(|_| unsupported())?),
                (1, KnotVector::bezier(1, 0., 1.).map_err(|_| unsupported())?),
                (false, false),
                (true, false),
                b.res_linear() * 0.125,
                &mut |u, _| Some((sp.point(u), 1.)),
            )
            .map_err(|_| unsupported())?;
            let c = fit.iso_curve(true, 0.).map_err(|_| unsupported())?;
            let point = c.point(0.);
            (self.curve(&Curve::Nurbs(c))?, point)
        };
        let wrapper = self.add(format!(
            "SURFACE_CURVE('',#{g},{},.PCURVE_S1.)",
            super::refs(&pcs)
        ));
        Ok((wrapper, point))
    }
}

// A full ellipse on a cylinder is a sinusoid in the unwrapped chart.
// Keep the ellipse as the exact 3D master. Supply the UV trace so
// readers do not have to approximate the projection across the seam.
pub(super) fn ellipse_trace(
    e: &openkernel_geom::Ellipse,
    cyl: &openkernel_geom::Cylinder,
    tol: f64,
) -> Option<NurbsCurve> {
    let direction = e.normal.dot(cyl.axis).signum();
    let (mut start, _) = cyl.parameters_of(e.point(0.));
    if direction < 0. && start < TAU * 0.5 {
        start += TAU;
    }
    let height = (e.centre - cyl.point).dot(cyl.axis);
    let x = e.x_axis.dot(cyl.axis) * e.major_radius;
    let y = e.y_axis().dot(cyl.axis) * e.minor_radius;
    for t in [0., TAU / 4., TAU / 2., 3. * TAU / 4.] {
        let v = height + x * t.cos() + y * t.sin();
        if cyl
            .derivs(start + direction * t, v)
            .point
            .distance(e.point(t))
            > tol * 0.1
        {
            return None;
        }
    }
    // Match value, slope and curvature at each end. The Hermite
    // error is at most amplitude * step^6 / (2^6 * 6!).
    let mut n = 8;
    while x.hypot(y) * (TAU / n as f64).powi(6) / 46080. > tol * 0.1 {
        n *= 2;
        if n > 256 {
            return None;
        }
    }
    quintic(n, |t| {
        let v = x * t.cos() + y * t.sin();
        Some([
            Vec3::new(start + direction * t, height + v, 0.),
            Vec3::new(direction, y * t.cos() - x * t.sin(), 0.),
            Vec3::Y * -v,
        ])
    })
}

// In a conical chart the angle no longer advances uniformly around
// the ellipse. Differentiate atan2 in the normal plane and keep one
// continuous turn. Reject near-apex or poorly approximated traces.
pub(super) fn cone_trace(
    e: &openkernel_geom::Ellipse,
    cone: &openkernel_geom::Cone,
    tol: f64,
) -> Option<NurbsCurve> {
    let axis = cone.axis;
    let direction = e.normal.dot(axis).signum();
    let (mut start, _) = cone.parameters_of(e.point(0.));
    if direction < 0. && start < TAU * 0.5 {
        start += TAU;
    }
    let jet = |t| {
        let d = e.derivs(t);
        let (angle, v) = cone.parameters_of(d.point);
        let u = angle + TAU * ((start + direction * t - angle) / TAU).round();
        let radial = d.point - cone.point - axis * v;
        let r2 = radial.norm_squared();
        if r2 <= tol * tol || v <= cone.apex_parameter() {
            return None;
        }
        let du = axis.dot(radial.cross(d.d1)) / r2;
        let ddu = (axis.dot(radial.cross(d.d2)) - 2. * du * radial.dot(d.d1)) / r2;
        Some([
            Vec3::new(u, v, 0.),
            Vec3::new(du, axis.dot(d.d1), 0.),
            Vec3::new(ddu, axis.dot(d.d2), 0.),
        ])
    };
    for n in [8, 16, 32, 64, 128, 256] {
        let trace = quintic(n, jet)?;
        if trace.points().iter().all(|p| p.y > cone.apex_parameter())
            && (0..=4 * n).all(|i| {
                let t = TAU * i as f64 / (4 * n) as f64;
                let uv = trace.point(t);
                cone.derivs(uv.x, uv.y).point.distance(e.point(t)) <= tol * 0.05
            })
        {
            return Some(trace);
        }
    }
    None
}

// A tilted ring winds once when its smaller cap contains a pole, otherwise
// its longitude returns to the same value. The projected circle is convex:
// when it does not enclose the axis, its angular extent is less than pi.
// Unwrap that case about its projected centre, rather than inventing a turn.
// Differentiate longitude via atan2, and latitude via z = R sin(v).
// Keep the circle as master. Leave constant latitudes and curves
// near a pole to the exact 3D representation alone.
pub(super) fn sphere_trace(
    rim: &openkernel_geom::Circle,
    sphere: &openkernel_geom::Sphere,
    tol: f64,
) -> Option<NurbsCurve> {
    let axis = sphere.axis;
    let cosine = rim.normal.dot(axis);
    let offset = (rim.centre - sphere.centre).dot(rim.normal).abs();
    let clearance = sphere.radius * cosine.abs() - offset;
    if rim.normal.cross(axis).norm() <= 1e-12 || clearance.abs() <= tol {
        return None;
    }
    let winding = clearance > 0.;
    let direction = if winding { cosine.signum() } else { 0. };
    let (mut start, _) = sphere.parameters_of(if winding { rim.point(0.) } else { rim.centre });
    if direction < 0. && start < TAU * 0.5 {
        start += TAU;
    }
    let jet = |t| {
        let d = rim.derivs(t);
        let (angle, v) = sphere.parameters_of(d.point);
        let u = angle + TAU * ((start + direction * t - angle) / TAU).round();
        let p = d.point - sphere.centre;
        let z = axis.dot(p);
        let radial = p - axis * z;
        let r2 = radial.norm_squared();
        if r2 <= tol * tol {
            return None;
        }
        let du = axis.dot(radial.cross(d.d1)) / r2;
        let ddu = (axis.dot(radial.cross(d.d2)) - 2. * du * radial.dot(d.d1)) / r2;
        let dv = axis.dot(d.d1) / r2.sqrt();
        let ddv = (axis.dot(d.d2) + z * dv * dv) / r2.sqrt();
        Some([
            Vec3::new(u, v, 0.),
            Vec3::new(du, dv, 0.),
            Vec3::new(ddu, ddv, 0.),
        ])
    };
    // Near a pole, longitude can vary rapidly without the circle crossing it.
    // Continue refining the checked trace while bounding its control polygon.
    for n in [8, 16, 32, 64, 128, 256, 512, 1024, 2048] {
        let trace = quintic(n, jet)?;
        if trace.points().iter().all(|p| p.y.abs() < TAU / 4.)
            && (0..=4 * n).all(|i| {
                let t = TAU * i as f64 / (4 * n) as f64;
                let uv = trace.point(t);
                sphere.derivs(uv.x, uv.y).point.distance(rim.point(t)) <= tol * 0.05
            })
        {
            return Some(trace);
        }
    }
    None
}

fn quintic(n: usize, jet: impl Fn(f64) -> Option<[Vec3; 3]>) -> Option<NurbsCurve> {
    let h = TAU / n as f64;
    let mut points = Vec::with_capacity(5 * n + 1);
    let mut knots = vec![];
    let mut mult = vec![];
    for i in 0..=n {
        let t = h * i as f64;
        let [p, first, second] = jet(t)?;
        let delta = first * (h / 5.);
        let bend = second * (h * h / 20.);
        if i > 0 {
            points.extend([p - delta * 2. + bend, p - delta]);
        }
        points.push(p);
        if i < n {
            points.extend([p + delta, p + delta * 2. + bend]);
        }
        knots.push(t);
        mult.push(if i == 0 || i == n { 6 } else { 5 });
    }
    NurbsCurve::new(
        5,
        KnotVector::from_distinct(&knots, &mult).ok()?,
        points,
        None,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::{Cylinder, Ellipse};

    #[test]
    fn spherical_hole_traces_preserve_zero_and_single_winding() {
        use openkernel_geom::{Circle, Sphere};
        for radius in [0.03, 18.] {
            let sphere = Sphere::new(Vec3::ZERO, radius, Vec3::Z, Vec3::X).unwrap();
            for cosine in [0.2_f64, 0.8] {
                let normal = Vec3::new((1. - cosine * cosine).sqrt(), 0., cosine);
                for fraction in [0.2_f64, 0.5, 0.8] {
                    let height = radius * (1. - fraction * fraction).sqrt();
                    for side in [-1., 1.] {
                        for direction in [-1., 1.] {
                            let circle = Circle::new(
                                normal * (side * height),
                                normal * direction,
                                Vec3::Y,
                                radius * fraction,
                            )
                            .unwrap();
                            let trace = sphere_trace(&circle, &sphere, 1e-8).unwrap_or_else(|| panic!("r={radius} cos={cosine} fraction={fraction} side={side} direction={direction}"));
                            let turn = if radius * cosine > height {
                                direction * TAU
                            } else {
                                0.
                            };
                            assert!((trace.point(TAU).x - trace.point(0.).x - turn).abs() < 1e-12);
                            for i in 0..=2048 {
                                let t = TAU * i as f64 / 2048.;
                                let uv = trace.point(t);
                                assert!(
                                    sphere.derivs(uv.x, uv.y).point.distance(circle.point(t))
                                        < 1e-9
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tilted_cone_section_retains_the_space_curve_parameter() {
        use openkernel_geom::Cone;
        // x² + y² = (r + slope*z)² on z = k*x.
        for slope in [0.04_f64, 0.35, 0.8] {
            let r = 0.032;
            let cone = Cone::new(Vec3::ZERO, Vec3::Z, r, slope.atan(), Vec3::Y).unwrap();
            let k = 0.75;
            let beta = k * slope;
            let scale = 1. - beta * beta;
            let along = Vec3::new(1., 0., k);
            let a = along.normalized().unwrap();
            let centre = along * (r * beta / scale);
            for sign in [-1., 1.] {
                let e = Ellipse::new(
                    centre,
                    a.cross(Vec3::Y) * sign,
                    a,
                    r * along.norm() / scale,
                    r / scale.sqrt(),
                )
                .unwrap();
                let trace = cone_trace(&e, &cone, 1e-8).unwrap();
                for i in 0..=2048 {
                    let t = TAU * i as f64 / 2048.;
                    let uv = trace.point(t);
                    assert!(cone.derivs(uv.x, uv.y).point.distance(e.point(t)) < 1e-9);
                }
                let mut wrong = cone;
                wrong.radius += 1e-5;
                assert!(cone_trace(&e, &wrong, 1e-8).is_none());
            }
        }
    }

    #[test]
    fn oblique_ring_lifts_from_both_directions_across_the_seam() {
        let centre = Vec3::new(0.01, 0.02, 0.05);
        let axis = Vec3::new(0.8, 0., 0.6);
        let cylinder = Cylinder::new(centre - Vec3::Z * 0.025, Vec3::Z, 0.04, Vec3::Y).unwrap();
        for sign in [-1., 1.] {
            let ellipse =
                Ellipse::new(centre, axis.cross(Vec3::Y) * sign, axis, 0.05, 0.04).unwrap();
            let trace = ellipse_trace(&ellipse, &cylinder, 1e-8).unwrap();
            for i in 0..=1024 {
                let t = TAU * i as f64 / 1024.;
                let uv = trace.point(t);
                let p = cylinder.derivs(uv.x, uv.y).point;
                assert!(p.distance(ellipse.point(t)) <= 1e-9);
            }
            let mut wrong = cylinder;
            wrong.radius += 1e-5;
            assert!(ellipse_trace(&ellipse, &wrong, 1e-8).is_none());
        }
    }
}

// A boundary iso-curve already uses the surface parameter. Preserve that
// exact linear UV relation instead of asking an importer to project it.
pub(super) fn iso_trace(curve: &NurbsCurve, surface: &Surface) -> Option<NurbsCurve> {
    let Surface::Nurbs(net) = surface else {
        return None;
    };
    for along_u in [true, false] {
        let fixed = if along_u {
            net.v_domain()
        } else {
            net.u_domain()
        };
        for at in [fixed.low, fixed.high] {
            if net.iso_curve(along_u, at).ok().as_ref() != Some(curve) {
                continue;
            }
            let d = curve.domain();
            let point = |t| {
                if along_u {
                    Vec3::new(t, at, 0.)
                } else {
                    Vec3::new(at, t, 0.)
                }
            };
            return NurbsCurve::new(
                1,
                KnotVector::bezier(1, d.low, d.high).ok()?,
                vec![point(d.low), point(d.high)],
                None,
            )
            .ok();
        }
    }
    None
}

#[cfg(test)]
mod iso_tests {
    use super::*;
    use openkernel_geom::{Circle, NurbsSurface};
    use openkernel_math::Transform;
    #[test]
    fn rational_iso_boundaries_have_exact_linear_uv_traces() {
        let circle = Circle::new(3. * Vec3::X, Vec3::Y, Vec3::X, 1.).unwrap();
        let arc = NurbsCurve::arc(&circle, -1., 1.).unwrap();
        let net = NurbsSurface::revolve(&arc, Vec3::ZERO, Vec3::Z).unwrap();
        let support = Surface::Nurbs(net.clone());
        for along_u in [true, false] {
            let fixed = if along_u {
                net.v_domain()
            } else {
                net.u_domain()
            };
            for at in [fixed.low, fixed.high] {
                let curve = net.iso_curve(along_u, at).unwrap();
                let uv = iso_trace(&curve, &support).unwrap();
                assert_eq!(uv.degree(), 1);
                for i in 0..=128 {
                    let t = curve.domain().at(i as f64 / 128.);
                    let p = uv.point(t);
                    assert!(net.point(p.x, p.y).distance(curve.point(t)) < 1e-12);
                }
                let moved = curve.transformed(&Transform::translation(Vec3::Z * 0.1));
                assert!(iso_trace(&moved, &support).is_none());
            }
        }
    }
}
