//! Section lofts, with exact additive guide corrections for open sections.
use super::{bad, compatible_curves, patches, Body, ModelError, NurbsCurve, NurbsSurface};
use openkernel_math::Interval;

/// A longitudinal guide at a normalized section parameter. Its own parameter
/// is normalized to [0,1] and must meet every section at its loft station.
#[derive(Clone, Debug)]
pub struct SheetGuide {
    pub curve: NurbsCurve,
    pub parameter: f64,
}

/// Section directions are preserved. Parameters, when supplied, increase from
/// zero to one; otherwise mean control-point chord distances choose stations.
#[derive(Clone, Debug)]
pub struct SheetLoftOptions {
    pub degree: usize,
    pub parameters: Option<Vec<f64>>,
    pub guides: Vec<SheetGuide>,
}
impl Default for SheetLoftOptions {
    fn default() -> Self {
        Self {
            degree: 3,
            parameters: None,
            guides: Vec::new(),
        }
    }
}

/// Loft consistently open or periodic sections of differing degrees/knots.
/// Unguided lofts retain rational sections and periodic seams. A periodic loft
/// is an uncapped sheet bounded only by its first and last section rings.
/// Guided lofts currently require open polynomial curves.
/// Guides may include boundary or interior rails, including a single rail.
/// An additive interpolated correction retains all sections and guides, checked
/// by complete compatible control nets. No automatic rail matching, fairness
/// optimization, or global self-intersection certificate is implied.
pub fn loft_sheet(sections: &[NurbsCurve], options: &SheetLoftOptions) -> Result<Body, ModelError> {
    if sections.len() < 2 || options.degree == 0 {
        return Err(bad(
            "sheet loft needs at least two sections and positive degree",
        ));
    }
    if sections.iter().any(NurbsCurve::is_periodic) && !options.guides.is_empty() {
        return Err(ModelError::Unsupported(
            "guided lofts require open sections",
        ));
    }
    let sections = sections
        .iter()
        .map(|c| c.over(0., 1.))
        .collect::<Result<Vec<_>, _>>()?;
    let sections = compatible_curves(&sections)?;
    let parameters = match &options.parameters {
        Some(p) => p.clone(),
        None => {
            let mut p = vec![0.];
            for pair in sections.windows(2) {
                let distance = pair[0]
                    .points()
                    .iter()
                    .zip(pair[1].points())
                    .map(|(a, b)| a.distance(*b))
                    .sum::<f64>()
                    / pair[0].points().len() as f64;
                p.push(p.last().unwrap() + distance);
            }
            let total = *p.last().unwrap();
            for value in &mut p {
                *value /= total;
            }
            p
        }
    };
    if parameters.len() != sections.len()
        || parameters.first() != Some(&0.)
        || parameters.last() != Some(&1.)
        || parameters.iter().any(|t| !t.is_finite())
        || parameters.windows(2).any(|p| p[0] >= p[1])
    {
        return Err(bad("loft stations must increase from zero to one"));
    }
    let base = NurbsSurface::skin(&sections, Some(&parameters), options.degree)?;
    if options.guides.is_empty() {
        return patches::sheet(base);
    }
    if sections.iter().any(NurbsCurve::is_rational)
        || options
            .guides
            .iter()
            .any(|g| g.curve.is_rational() || g.curve.is_periodic())
    {
        return Err(ModelError::Unsupported(
            "guided lofts require polynomial sections and guides",
        ));
    }
    let mut guides = options.guides.clone();
    guides.sort_by(|a, b| a.parameter.total_cmp(&b.parameter));
    if guides
        .iter()
        .any(|g| !g.parameter.is_finite() || !(0. ..=1.).contains(&g.parameter))
        || guides.windows(2).any(|p| p[0].parameter >= p[1].parameter)
    {
        return Err(bad(
            "guide section parameters must be distinct and in [0,1]",
        ));
    }
    let mut residuals = Vec::new();
    for guide in &mut guides {
        guide.curve = guide.curve.over(0., 1.)?;
        for (section, &v) in sections.iter().zip(&parameters) {
            if section
                .point(guide.parameter)
                .distance(guide.curve.point(v))
                > 1e-9
            {
                return Err(bad(
                    "guide does not intersect its prescribed section station",
                ));
            }
        }
        let curves =
            compatible_curves(&[guide.curve.clone(), base.iso_curve(false, guide.parameter)?])?;
        residuals.push(NurbsCurve::new(
            curves[0].degree(),
            curves[0].knots().clone(),
            curves[0]
                .points()
                .iter()
                .zip(curves[1].points())
                .map(|(a, b)| *a - *b)
                .collect(),
            None,
        )?);
    }
    let mut at: Vec<_> = guides.iter().map(|g| g.parameter).collect();
    if residuals.len() == 1 {
        residuals.push(residuals[0].clone());
        at = vec![0., 1.];
    }
    let residuals = compatible_curves(&residuals)?;
    let correction = patches::transpose(&NurbsSurface::skin(&residuals, Some(&at), 3)?)?
        .extended(Interval::new(0., 1.), Interval::new(0., 1.))?;
    let aligned = patches::align(&[base, correction])?;
    let a = &aligned[0];
    let surface = NurbsSurface::new(
        openkernel_geom::NurbsDirection {
            degree: a.u_degree(),
            knots: a.u_knots().clone(),
            count: a.counts().0,
        },
        openkernel_geom::NurbsDirection {
            degree: a.v_degree(),
            knots: a.v_knots().clone(),
            count: a.counts().1,
        },
        a.points()
            .iter()
            .zip(aligned[1].points())
            .map(|(p, q)| *p + *q)
            .collect(),
        None,
    )?;
    for (section, &at) in sections.iter().zip(&parameters) {
        agree(section, &surface.iso_curve(true, at)?)?;
    }
    for guide in guides {
        agree(&guide.curve, &surface.iso_curve(false, guide.parameter)?)?;
    }
    patches::sheet(surface)
}
fn agree(a: &NurbsCurve, b: &NurbsCurve) -> Result<(), ModelError> {
    let pair = compatible_curves(&[a.clone(), b.clone()])?;
    if pair[0]
        .points()
        .iter()
        .zip(pair[1].points())
        .any(|(a, b)| a.distance(*b) > 1e-8)
    {
        return Err(bad(
            "guided loft exceeds its complete-curve interpolation tolerance",
        ));
    }
    Ok(())
}
