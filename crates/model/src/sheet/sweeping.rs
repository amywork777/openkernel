//! Law-driven sheet sweeps with a fixed rational section space.
use super::{bad, patches, Body, Curve, ModelError, NurbsCurve, NurbsSurface};
use crate::along::SheetRound;
use openkernel_geom::KnotVector;
use openkernel_math::{Point3, Vec3};
use std::f64::consts::{PI, TAU};

/// A point of the path and the section's x and y directions there, scaled.
type Placed = (Point3, Vec3, Vec3);

/// Laws are scalar Bernstein control values on normalized path parameter,
/// not arc length. Twist uses radians; all scale controls must be positive.
#[derive(Clone, Debug)]
pub struct SheetSweepOptions {
    pub twist: Vec<f64>,
    pub scale: Vec<f64>,
    pub x_axis: Vec3,
    pub tolerance: f64,
}
impl Default for SheetSweepOptions {
    fn default() -> Self {
        Self {
            twist: vec![0.],
            scale: vec![1.],
            x_axis: Vec3::X,
            tolerance: 1e-6,
        }
    }
}
fn law(values: &[f64]) -> Result<NurbsCurve, ModelError> {
    if values.is_empty() || values.len() > 17 || values.iter().any(|x| !x.is_finite()) {
        return Err(bad(
            "sweep laws need one to seventeen finite Bernstein controls",
        ));
    }
    let points = if values.len() == 1 {
        vec![Vec3::X * values[0]; 2]
    } else {
        values.iter().map(|x| Vec3::X * *x).collect()
    };
    let degree = points.len() - 1;
    Ok(NurbsCurve::new(
        degree,
        KnotVector::bezier(degree, 0., 1.)?,
        points,
        None,
    )?)
}

/// Sweep an open or periodic spline section in the local XY plane. Its origin
/// follows the path and its X axis starts along the projected `x_axis`.
/// Rotation-minimizing transport supplies the untwisted frame; explicit twist
/// and uniform scale laws act in that frame. Rational section geometry is
/// retained. Longitudinal fitting is adaptive, with additional whole-section
/// control-net checks at quarter spans. Transport and longitudinal error checks
/// are numerical, not continuous certificates. Periodic sections retain their
/// rational geometry and produce two physical rims without a seam edge.
/// Unmarked closed sections and singular/cornered paths are unsupported; no
/// caps are produced and global intersections are not checked.
///
/// A path that comes back to its start in the direction it left closes the
/// sheet into a band with two rims. The transported frame does not in general
/// come back as it left: the angle it is out by, the least one, is taken out in
/// proportion to the path parameter, as [`crate::sweep_along`] does. Where the
/// curvature of the path is continuous the band is one face, periodic along
/// the path. Where it jumps, as between a line and an arc, the band is split
/// into one face for each smooth part, sewn, with an edge at the start too.
/// Round a closed path the section must be open, both laws must return to
/// their first value and slope, and no part of the section may reach the
/// centre of a bend. Whole-turn twists are unsupported there.
///
/// A closed path that crosses itself, or comes back within reach of its own
/// section, is accepted and gives a sheet that passes through itself. Callers
/// who cannot rule that out must look for it, with
/// [`sheet_self_intersections`](super::sheet_self_intersections). The sweep
/// does not refuse on that screen's word: on narrow bands it also reports thin
/// neighbouring triangles of a sound sheet, more or fewer with the pose, and
/// [`certify_sheet_injective`](super::certify_sheet_injective) leaves closed
/// bands unresolved, so neither can tell the two apart.
pub fn sweep_sheet(
    section: &NurbsCurve,
    path: &Curve,
    from: f64,
    to: f64,
    options: &SheetSweepOptions,
) -> Result<Body, ModelError> {
    if !options.tolerance.is_finite()
        || options.tolerance <= 0.
        || (section.is_closed() && !section.is_periodic())
        || section.points().iter().any(|p| p.z.abs() > 1e-12)
        || options.scale.iter().any(|s| *s <= 0.)
    {
        return Err(bad(
            "sweep needs an open or periodic XY section, positive scales and tolerance",
        ));
    }
    let marked = section.is_periodic();
    let section = Section::new(&section.clamped()?.over(0., 1.)?)?;
    let twist = law(&options.twist)?;
    let scale = law(&options.scale)?;
    let place = |t: f64, (p, x, y): Placed, angle: f64| {
        let (sn, cs) = angle.sin_cos();
        let s = scale.point(t).x;
        (p, (x * cs + y * sn) * s, (y * cs - x * sn) * s)
    };
    // Bound initial angular sampling by the Bernstein control-polygon total
    // variation so a many-turn law cannot alias to a stationary section.
    let variation = options
        .twist
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .sum::<f64>();
    let count = |variation: f64| {
        let count = ((variation / (PI / 8.)).ceil() as usize)
            .max(4 * options.twist.len().max(options.scale.len()))
            .max(8);
        if count > 4096 {
            return Err(bad("sweep twist exceeds the fitting budget"));
        }
        Ok(count)
    };
    let frame = crate::along::sheet_frame(path, from, to, options.x_axis)?;
    if !frame.closed {
        let count = count(variation)?;
        let mut values: Vec<_> = (0..=count).map(|i| i as f64 / count as f64).collect();
        for t in path.breaks().0 {
            let t = (t - from) / (to - from);
            if t > 0. && t < 1. {
                values.push(t);
            }
        }
        values.sort_by(f64::total_cmp);
        values.dedup();
        let placed = |t: f64| Some(place(t, frame.at(t)?, twist.point(t).x));
        return patches::sheet(section.fit(&values, false, options.tolerance, &placed)?);
    }

    if marked {
        return Err(ModelError::Unsupported(
            "sheet sweeps of closed sections round closed paths",
        ));
    }
    closing(&options.twist, true)?;
    closing(&options.scale, false)?;
    let reach = section.reach() * options.scale.iter().fold(0., |a: f64, b| a.max(*b));
    let settled = 0.01 * options.tolerance / reach.max(f64::MIN_POSITIVE);
    let round = frame.round(settled.max(1e-13))?;
    let turn = round.closing;
    let placed = |t: f64| Some(place(t, round.carried(t)?, twist.point(t).x - turn * t));
    forwards(&section, &round, &placed)?;
    let count = count(variation + turn.abs())?;
    let breaks: Vec<_> = path
        .breaks_within(from.min(to), from.max(to))
        .into_iter()
        .map(|t| (t - from) / (to - from))
        .collect();
    // A jump of curvature at the start alone still needs two faces: a face
    // is not sewn to itself.
    let mut ends = round.smooth.clone();
    let one = ends.len() == 2 && round.smooth_start;
    if ends.len() == 2 && !one {
        ends.insert(1, 0.5);
    }
    let faces = (ends.windows(2))
        .map(|part| {
            // The breaks of the path, and even samples that leave no sliver
            // of a span beside one.
            let mut values = part.to_vec();
            let near = |values: &[f64], t: f64, by: f64| values.iter().any(|v| (v - t).abs() < by);
            for &t in &breaks {
                if t > part[0] && t < part[1] && !near(&values, t, 1e-9) {
                    values.push(t);
                }
            }
            let length = part[1] - part[0];
            let count = ((count as f64 * length).ceil() as usize).max(4);
            for i in 1..count {
                let t = part[0] + length * i as f64 / count as f64;
                if !near(&values, t, 0.25 * length / count as f64) {
                    values.push(t);
                }
            }
            values.sort_by(f64::total_cmp);
            patches::sheet(section.fit(&values, one, options.tolerance, &placed)?)
        })
        .collect::<Result<Vec<_>, _>>()?;
    match &faces[..] {
        [_] => Ok(faces.into_iter().next().expect("one face")),
        _ => super::sew_sheets(&faces.iter().collect::<Vec<_>>()),
    }
}

/// Whether a law round a closed path comes back to its first value and slope.
fn closing(controls: &[f64], angle: bool) -> Result<(), ModelError> {
    let (Some(first), Some(last)) = (controls.first(), controls.last()) else {
        return Err(bad("sweep laws need controls"));
    };
    let size = controls.iter().fold(1., |a: f64, b| a.max(b.abs()));
    let (degree, n) = ((controls.len() - 1) as f64, controls.len());
    let gap = last - first;
    if gap.abs() > 1e-12 * size {
        let turns = (gap / TAU).round();
        if angle && turns != 0. && (gap - turns * TAU).abs() <= 1e-9 {
            return Err(ModelError::Unsupported(
                "whole-turn twists of a sheet round a closed path",
            ));
        }
        return Err(bad("sweep laws must close round a closed path"));
    }
    if n > 1 {
        let slopes = [controls[1] - first, last - controls[n - 2]];
        if (slopes[1] - slopes[0]).abs() * degree > 1e-9 * size {
            return Err(bad(
                "sweep laws must close with one slope round a closed path",
            ));
        }
    }
    Ok(())
}

/// Refuse bends whose centre the section reaches. A point of the band moves
/// forwards at the speed of the path times one less curvature times offset,
/// whatever the laws do across the path. The hull of a finely divided section
/// bounds the offset of all its points at every tried parameter.
fn forwards(
    section: &Section,
    round: &SheetRound,
    placed: &impl Fn(f64) -> Option<Placed>,
) -> Result<(), ModelError> {
    let mut hull = section.curve.clone();
    let (knots, _) = section.curve.knots().distinct();
    for span in knots.windows(2) {
        for i in 1..16 {
            hull = hull.insert_knot(span[0] + (span[1] - span[0]) * i as f64 / 16.)?;
        }
    }
    for tried in round.bends() {
        let singular = bad("singular sweep frame");
        let (t, bend) = tried.ok_or(singular)?;
        let (_, x, y) = placed(t).ok_or(bad("singular sweep frame"))?;
        let (x, y) = (x.dot(bend), y.dot(bend));
        if (hull.points().iter()).any(|q| 1. - (x * q.x + y * q.y) <= 1e-6) {
            return Err(ModelError::BadProfile(
                "the path of a sweep bends more tightly than its section reaches",
            ));
        }
    }
    Ok(())
}

/// A section over `[0, 1]` with its weights as a function.
struct Section {
    curve: NurbsCurve,
    weight: NurbsCurve,
}
impl Section {
    fn new(curve: &NurbsCurve) -> Result<Section, ModelError> {
        let weight = NurbsCurve::new(
            curve.degree(),
            curve.knots().clone(),
            curve.weights().map_or_else(
                || vec![Vec3::X; curve.points().len()],
                |w| w.iter().map(|w| Vec3::X * *w).collect(),
            ),
            None,
        )?;
        Ok(Section {
            curve: curve.clone(),
            weight,
        })
    }
    fn reach(&self) -> f64 {
        (self.curve.points().iter()).fold(0., |far, p| far.max(p.norm()))
    }

    /// The surface of the section carried by `placed`, cubic along the path
    /// from the knots given, `closed` with one slope or not.
    fn fit(
        &self,
        values: &[f64],
        closed: bool,
        tolerance: f64,
        placed: &impl Fn(f64) -> Option<Placed>,
    ) -> Result<NurbsSurface, ModelError> {
        let section = &self.curve;
        let last = values.len() - 1;
        let knots = KnotVector::from_distinct(
            values,
            &(0..values.len())
                .map(|i| if i == 0 || i == last { 4 } else { 1 })
                .collect::<Vec<_>>(),
        )?;
        let surface = NurbsSurface::approximating(
            (section.degree(), section.knots().clone()),
            (3, knots),
            (section.is_periodic(), closed),
            (false, true),
            tolerance * 0.1,
            &mut |u, v| {
                let (p, x, y) = placed(v)?;
                let q = section.point(u);
                Some((p + x * q.x + y * q.y, self.weight.point(u).x))
            },
        )?;
        let (knots, _) = surface.v_knots().distinct();
        for pair in knots.windows(2) {
            for j in 0..=4 {
                let at = pair[0] + (pair[1] - pair[0]) * j as f64 / 4.;
                let (p, x, y) = placed(at).ok_or(bad("singular sweep frame"))?;
                let actual = surface.iso_curve(true, at)?;
                let centre = p;
                let mut bound: f64 = 0.;
                let mut relative: f64 = 0.;
                let mut reach: f64 = 0.;
                let normalization =
                    actual.weights().map_or(1., |w| w[0]) / section.weights().map_or(1., |w| w[0]);
                for (i, q) in section.points().iter().enumerate() {
                    let expected = p + x * q.x + y * q.y;
                    bound = bound.max(expected.distance(actual.points()[i]));
                    reach = reach.max(expected.distance(centre));
                    let w = section.weights().map_or(1., |w| w[i]) * normalization;
                    relative = relative.max((actual.weights().map_or(1., |w| w[i]) / w - 1.).abs());
                }
                if relative >= 1. || bound + 2. * reach * relative / (1. - relative) > tolerance {
                    return Err(bad("sweep whole-section residual exceeds tolerance"));
                }
            }
        }
        Ok(surface)
    }
}
