//! Law-driven open sheet sweeps with a fixed rational section space.
use super::{bad, patches, Body, Curve, ModelError, NurbsCurve, NurbsSurface};
use openkernel_geom::KnotVector;
use openkernel_math::Vec3;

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
/// rational geometry and produce two physical rims without a seam edge. Closed
/// paths, unmarked closed sections and singular/cornered paths are unsupported;
/// no caps are produced and global intersections are not checked.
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
    let section = section.clamped()?.over(0., 1.)?;
    let twist = law(&options.twist)?;
    let scale = law(&options.scale)?;
    let frame = crate::along::sheet_frame(path, from, to, options.x_axis)?;
    let placed = |t: f64| -> Option<_> {
        let (p, x, y) = frame(t)?;
        let (sn, cs) = twist.point(t).x.sin_cos();
        let s = scale.point(t).x;
        Some((p, (x * cs + y * sn) * s, (y * cs - x * sn) * s))
    };
    let weight = NurbsCurve::new(
        section.degree(),
        section.knots().clone(),
        section.weights().map_or_else(
            || vec![Vec3::X; section.points().len()],
            |w| w.iter().map(|w| Vec3::X * *w).collect(),
        ),
        None,
    )?;
    // Bound initial angular sampling by the Bernstein control-polygon total
    // variation so a many-turn law cannot alias to a stationary section.
    let variation = options
        .twist
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .sum::<f64>();
    let count = ((variation / (std::f64::consts::PI / 8.)).ceil() as usize)
        .max(4 * options.twist.len().max(options.scale.len()))
        .max(8);
    if count > 4096 {
        return Err(bad("sweep twist exceeds the fitting budget"));
    }
    let mut values: Vec<_> = (0..=count).map(|i| i as f64 / count as f64).collect();
    for t in path.breaks().0 {
        let t = (t - from) / (to - from);
        if t > 0. && t < 1. {
            values.push(t);
        }
    }
    values.sort_by(f64::total_cmp);
    values.dedup();
    let last = values.len() - 1;
    let knots = KnotVector::from_distinct(
        &values,
        &(0..values.len())
            .map(|i| if i == 0 || i == last { 4 } else { 1 })
            .collect::<Vec<_>>(),
    )?;
    let surface = NurbsSurface::approximating(
        (section.degree(), section.knots().clone()),
        (3, knots),
        (section.is_periodic(), false),
        (false, true),
        options.tolerance * 0.1,
        &mut |u, v| {
            let (p, x, y) = placed(v)?;
            let q = section.point(u);
            Some((p + x * q.x + y * q.y, weight.point(u).x))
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
            if relative >= 1. || bound + 2. * reach * relative / (1. - relative) > options.tolerance
            {
                return Err(bad("sweep whole-section residual exceeds tolerance"));
            }
        }
    }
    patches::sheet(surface)
}
