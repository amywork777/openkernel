//! Section lofts with exact additive guide corrections.
use super::{bad, compatible_curves, patches, Body, ModelError, NurbsCurve, NurbsSurface};
use openkernel_geom::NurbsDirection;
use openkernel_math::{Interval, Vec3};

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
/// Guided sections with different denominators are first rewritten, unmoved,
/// over one exact common denominator; guides then correct their Cartesian
/// interpolant. This raises the section degree and multiplicity, and sections
/// beyond a fixed size limit are refused. Unguided lofts are unaffected. Open
/// sections support multiple open guides. Rational guide families require
/// proportional aligned weights; the two families may have unrelated
/// denominators. Exact products may raise degree/multiplicity in both
/// directions. Interior guides use transverse polynomial continuation over the
/// full section chart, retaining the chosen section-interpolant degree. Periodic
/// sections support open polynomial guides. One guide translates each
/// interpolated section; multiple guides must prescribe that same complete
/// additive correction, even when the section shapes change. Rational or mixed
/// guides use exact denominator products for that same common correction.
/// Independent rail deformations remain unsupported. One open rational guide
/// also supports changing section shapes. Exact polynomial products represent
/// its additive correction to the section interpolant; V degree and multiplicity
/// may increase. Translated sections retain the smaller exact tensor sum and the
/// guide's degree and knots in V.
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
    // Sections rewritten over a common denominator already carry its whole
    // degree, so their rail corrections must not double it. Sections that share
    // a denominator as supplied keep the established product and its output.
    let (sections, product): (_, patches::Product) =
        if options.guides.is_empty() || share_denominator(&sections) {
            (sections, patches::product)
        } else {
            (common_denominator(sections)?, patches::minimal_product)
        };
    // Periodic rails must prescribe one common correction, not an open Gordon
    // network. Reuse exact rational correction and complete-curve certificates.
    if options.guides.len() > 1
        && sections.iter().any(NurbsCurve::is_periodic)
        && options.guides.iter().any(|g| g.curve.is_rational())
    {
        return guided_translation(&sections, &parameters, options);
    }
    if options.guides.len() > 1 && options.guides.iter().any(|g| g.curve.is_rational()) {
        let mut guides = options.guides.clone();
        guides.sort_by(|a, b| a.parameter.total_cmp(&b.parameter));
        if guides
            .iter()
            .any(|g| !g.parameter.is_finite() || !(0. ..=1.).contains(&g.parameter))
            || guides.windows(2).any(|g| g[0].parameter >= g[1].parameter)
        {
            return Err(bad(
                "guide section parameters must be distinct and in [0,1]",
            ));
        }
        let at: Vec<_> = guides.iter().map(|g| g.parameter).collect();
        let curves: Vec<_> = guides.into_iter().map(|g| g.curve).collect();
        return patches::rational_network(
            &sections,
            &parameters,
            &curves,
            &at,
            options.degree,
            product,
        );
    }
    if options.guides.len() == 1 && options.guides[0].curve.is_rational() {
        return rational_guided(&sections, &parameters, options);
    }
    if !options.guides.is_empty()
        && (sections.iter().any(NurbsCurve::is_periodic)
            || (options.guides.len() == 1 && sections.iter().any(NurbsCurve::is_rational)))
    {
        return guided_translation(&sections, &parameters, options);
    }
    let rational_correction =
        !options.guides.is_empty() && sections.iter().any(NurbsCurve::is_rational);
    let sections = if rational_correction {
        if sections.iter().any(NurbsCurve::is_closed) {
            return Err(bad("multiple-guide rational sections must be open"));
        }
        if sections[1..].iter().any(|c| !same_weights(&sections[0], c)) {
            return Err(ModelError::Unsupported(
                "guided rational sections require proportional aligned weights",
            ));
        }
        let weights = normalized_weights(&sections[0]);
        sections
            .iter()
            .map(|c| {
                NurbsCurve::new(
                    c.degree(),
                    c.knots().clone(),
                    c.points().to_vec(),
                    Some(weights.clone()),
                )
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        sections
    };
    let base = NurbsSurface::skin(&sections, Some(&parameters), options.degree)?;
    if options.guides.is_empty() {
        return patches::sheet(base);
    }
    if options.guides.iter().any(|g| {
        g.curve.is_rational()
            || g.curve.is_periodic()
            || (rational_correction && g.curve.is_closed())
    }) {
        return Err(ModelError::Unsupported(
            "multiple-guide lofts require open polynomial guides",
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
    let surface = if rational_correction {
        add_polynomial_correction(
            &base,
            &correction,
            &normalized_weights(&sections[0]),
            product,
        )?
    } else {
        let aligned = patches::align(&[base, correction])?;
        let a = &aligned[0];
        NurbsSurface::new(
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
        )?
    };
    for (section, &at) in sections.iter().zip(&parameters) {
        agree(section, &surface.iso_curve(true, at)?)?;
    }
    for guide in guides {
        agree(&guide.curve, &surface.iso_curve(false, guide.parameter)?)?;
    }
    patches::sheet(surface)
}

// Every distinct denominator adds its own degree, and later guide corrections
// add theirs. Refuse sections beyond these sizes before any product
// allocates.
const MAX_COMMON_DEGREE: usize = 16;
const MAX_COMMON_CONTROLS: usize = 2048;

// Degree of the common product and its control count: full multiplicity at
// every interior break. None when either exceeds its limit or overflows.
fn common_size(factors: usize, degree: usize, spans: usize) -> Option<(usize, usize)> {
    let degree = factors.checked_mul(degree)?;
    let controls = degree.checked_mul(spans)?.checked_add(1)?;
    (degree <= MAX_COMMON_DEGREE && controls <= MAX_COMMON_CONTROLS).then_some((degree, controls))
}

// Balanced exact product of a leading vector field and scalar denominators.
// Its degree is the sum of the factors' degrees, whatever their order.
fn product_tree(factors: &[NurbsCurve]) -> Result<NurbsCurve, ModelError> {
    if let [factor] = factors {
        return Ok(factor.clone());
    }
    let (left, right) = factors.split_at(factors.len().div_ceil(2));
    patches::minimal_product(&product_tree(left)?, &product_tree(right)?)
}

fn share_denominator(sections: &[NurbsCurve]) -> bool {
    sections[1..].iter().all(|c| same_weights(&sections[0], c))
}

// Rewrite compatible sections Ni/Wi over one positive denominator, unmoved:
// Ni*product(Wj, j != i) / product(Wj), over the distinct denominators only.
// Cartesian section interpolation and guide corrections then stay exact.
fn common_denominator(sections: Vec<NurbsCurve>) -> Result<Vec<NurbsCurve>, ModelError> {
    let mut distinct: Vec<&NurbsCurve> = Vec::new();
    let mut families = Vec::new();
    for section in &sections {
        let held = distinct.iter().position(|c| same_weights(c, section));
        families.push(held.unwrap_or(distinct.len()));
        if held.is_none() {
            distinct.push(section);
        }
    }
    let spans = sections[0].knots().distinct().0.len() - 1;
    if common_size(distinct.len(), sections[0].degree(), spans).is_none() {
        return Err(ModelError::Unsupported(
            "guided rational sections exceed the common denominator size limit",
        ));
    }
    let denominators = distinct
        .iter()
        .map(|c| Ok(patches::homogeneous(c)?[1].clone()))
        .collect::<Result<Vec<_>, ModelError>>()?;
    let weights: Vec<_> = product_tree(&denominators)?
        .points()
        .iter()
        .map(|p| p.x)
        .collect();
    sections
        .iter()
        .zip(families)
        .map(|(section, family)| {
            let mut factors = denominators.clone();
            factors.remove(family);
            factors.insert(0, patches::homogeneous(section)?[0].clone());
            let numerator = product_tree(&factors)?;
            let common = NurbsCurve::new(
                numerator.degree(),
                numerator.knots().clone(),
                numerator
                    .points()
                    .iter()
                    .zip(&weights)
                    .map(|(n, w)| *n / *w)
                    .collect(),
                Some(weights.clone()),
            )?
            .with_periodic(section.is_periodic())?;
            agree(section, &common)?;
            Ok(common)
        })
        .collect()
}

// B=N/W with W depending only on U. The polynomial Gordon correction H
// gives (N+W*H)/W. Multiply each U column exactly, then align the numerator
// fields; Cartesian control addition alone would lose W*H.
fn add_polynomial_correction(
    base: &NurbsSurface,
    correction: &NurbsSurface,
    weights: &[f64],
    product: patches::Product,
) -> Result<NurbsSurface, ModelError> {
    let direction = |degree, knots, count| NurbsDirection {
        degree,
        knots,
        count,
    };
    let scalar = NurbsCurve::new(
        base.u_degree(),
        base.u_knots().clone(),
        weights.iter().map(|w| Vec3::X * *w).collect(),
        None,
    )?;
    let (nu, nv) = correction.counts();
    let columns = (0..nv)
        .map(|j| {
            let column = NurbsCurve::new(
                correction.u_degree(),
                correction.u_knots().clone(),
                (0..nu).map(|i| correction.points()[i * nv + j]).collect(),
                None,
            )?;
            product(&column, &scalar)
        })
        .collect::<Result<Vec<_>, ModelError>>()?;
    // Elevate homogeneous base columns together. Independently elevating a
    // polynomial denominator would divide by its computed unit weight while
    // rational elevation retains that weight, introducing avoidable drift.
    let base_nv = base.counts().1;
    let mut fields = (0..base_nv)
        .map(|j| {
            NurbsCurve::new(
                base.u_degree(),
                base.u_knots().clone(),
                (0..base.counts().0)
                    .map(|i| base.points()[i * base_nv + j])
                    .collect(),
                Some(weights.to_vec()),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    fields.extend(columns);
    let fields = compatible_curves(&fields)?;
    let first = &fields[0];
    let weights = first.weights().expect("rational base columns");
    let u = direction(first.degree(), first.knots().clone(), first.points().len());
    let numerator = NurbsSurface::new(
        u.clone(),
        direction(base.v_degree(), base.v_knots().clone(), base_nv),
        (0..first.points().len())
            .flat_map(|i| {
                fields[..base_nv]
                    .iter()
                    .map(move |c| c.points()[i] * weights[i])
            })
            .collect(),
        None,
    )?;
    let product = NurbsSurface::new(
        u,
        direction(correction.v_degree(), correction.v_knots().clone(), nv),
        (0..first.points().len())
            .flat_map(|i| fields[base_nv..].iter().map(move |c| c.points()[i]))
            .collect(),
        None,
    )?;
    let aligned = patches::align(&[numerator, product])?;
    let numerator = &aligned[0];
    let weights: Vec<_> = weights
        .iter()
        .flat_map(|w| (0..numerator.counts().1).map(move |_| *w))
        .collect();
    Ok(NurbsSurface::new(
        direction(
            numerator.u_degree(),
            numerator.u_knots().clone(),
            numerator.counts().0,
        ),
        direction(
            numerator.v_degree(),
            numerator.v_knots().clone(),
            numerator.counts().1,
        ),
        numerator
            .points()
            .iter()
            .zip(aligned[1].points())
            .zip(&weights)
            .map(|((n, h), w)| (*n + *h) / *w)
            .collect(),
        Some(weights),
    )?)
}

pub(super) fn agree(a: &NurbsCurve, b: &NurbsCurve) -> Result<(), ModelError> {
    let pair = compatible_curves(&[a.clone(), b.clone()])?;
    if !same_weights(&pair[0], &pair[1]) {
        // Unlike aligned Cartesian controls, rational denominators are not a
        // geometric identity. Degree elevation may also perturb them by a few
        // ulps. Reuse the existing whole-boundary cross-product certificate:
        // positive denominator lower bounds and the unchanged 1e-8 residual.
        return patches::check_boundary(&pair[0], pair[1].clone())
            .map_err(|_| bad("guided loft exceeds its complete-curve interpolation tolerance"));
    }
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

// Normalize homogeneous scale before deciding whether Cartesian control
// addition is valid. Equal positive denominators make it exact; unrelated
// weights would require spline products, not a pointwise control-net sum.
pub(super) fn normalized_weights(curve: &NurbsCurve) -> Vec<f64> {
    let mut weights = curve
        .weights()
        .map_or_else(|| vec![1.; curve.points().len()], <[f64]>::to_vec);
    let maximum = weights.iter().copied().fold(0., f64::max);
    for weight in &mut weights {
        *weight /= maximum;
    }
    weights
}
pub(super) fn same_weights(a: &NurbsCurve, b: &NurbsCurve) -> bool {
    normalized_weights(a)
        .iter()
        .zip(normalized_weights(b))
        .all(|(a, b)| (a - b).abs() <= 64. * f64::EPSILON * a.max(b))
}

// For translated sections the complete surface is P(u)+G(v)-P(at).
// Positive tensor-product weights represent that Cartesian sum exactly;
// no fitting or rational control-point subtraction is needed.
fn rational_guided(
    sections: &[NurbsCurve],
    parameters: &[f64],
    options: &SheetLoftOptions,
) -> Result<Body, ModelError> {
    let guide = &options.guides[0];
    if guide.curve.is_periodic() || guide.curve.is_closed() {
        return Err(bad("rational translation guide must be open"));
    }
    if !guide.parameter.is_finite() || !(0. ..=1.).contains(&guide.parameter) {
        return Err(bad("guide section parameter must be in [0,1]"));
    }
    if sections.iter().any(|c| c.is_closed() && !c.is_periodic()) {
        return Err(bad("closed guided sections must be marked periodic"));
    }
    let section = &sections[0];
    let curve = guide.curve.over(0., 1.)?.clamped()?;
    let anchor = section.point(guide.parameter);
    let mut translated = true;
    for (supplied, &v) in sections.iter().zip(parameters) {
        let target = curve.point(v);
        if supplied.point(guide.parameter).distance(target) > 1e-9 {
            return Err(bad(
                "guide does not intersect its prescribed section station",
            ));
        }
        if !same_weights(section, supplied) {
            return Err(ModelError::Unsupported(
                "guided rational sections require proportional aligned weights",
            ));
        }
        // Keep the smaller tensor sum only when the entire section translates.
        // Otherwise retain the changing section interpolant in the correction.
        translated &= supplied
            .points()
            .iter()
            .zip(section.points())
            .all(|(a, b)| a.distance(*b + (target - anchor)) <= 1e-8);
    }
    if !translated {
        return guided_translation(sections, parameters, options);
    }
    let surface = translated_surface(section, &curve, anchor)?;
    for (section, &v) in sections.iter().zip(parameters) {
        agree(section, &surface.iso_curve(true, v)?)?;
    }
    agree(&curve, &surface.iso_curve(false, guide.parameter)?)?;
    patches::sheet(surface)
}

// Exact tensor sum for translated sections. Keeping the guide's native
// denominator avoids unnecessary polynomial products and degree elevation.
fn translated_surface(
    section: &NurbsCurve,
    curve: &NurbsCurve,
    anchor: Vec3,
) -> Result<NurbsSurface, ModelError> {
    let wu = normalized_weights(section);
    let wv = normalized_weights(curve);
    Ok(NurbsSurface::new(
        openkernel_geom::NurbsDirection {
            degree: section.degree(),
            knots: section.knots().clone(),
            count: section.points().len(),
        },
        openkernel_geom::NurbsDirection {
            degree: curve.degree(),
            knots: curve.knots().clone(),
            count: curve.points().len(),
        },
        section
            .points()
            .iter()
            .flat_map(|p| curve.points().iter().map(move |g| *p + (*g - anchor)))
            .collect(),
        Some(
            wu.iter()
                .flat_map(|u| wv.iter().map(move |v| u * v))
                .collect(),
        ),
    )?
    .with_periodic(section.is_periodic(), false)?)
}

fn guided_translation(
    sections: &[NurbsCurve],
    parameters: &[f64],
    options: &SheetLoftOptions,
) -> Result<Body, ModelError> {
    let mut guides: Vec<_> = options.guides.iter().collect();
    guides.sort_by(|a, b| a.parameter.total_cmp(&b.parameter));
    if guides
        .iter()
        .any(|g| !g.parameter.is_finite() || !(0. ..=1.).contains(&g.parameter))
        || guides.windows(2).any(|g| g[0].parameter >= g[1].parameter)
    {
        return Err(bad(
            "guide section parameters must be distinct and in [0,1]",
        ));
    }
    if guides
        .iter()
        .any(|g| g.curve.is_periodic() || g.curve.is_closed())
    {
        return Err(ModelError::Unsupported(
            "guided section lofts require open guides",
        ));
    }
    let guide = guides[0];
    if sections.iter().any(|c| c.is_closed() && !c.is_periodic()) {
        return Err(bad("closed guided sections must be marked periodic"));
    }
    if sections[1..].iter().any(|c| !same_weights(&sections[0], c)) {
        return Err(ModelError::Unsupported(
            "guided rational sections require proportional aligned weights",
        ));
    }
    // Keep the smaller rational tensor sum only for actual translations.
    // Changing sections use the same exact row correction as one rational rail;
    // every supplied rail still has to certify that complete correction below.
    let first = &sections[0];
    let translated = sections[1..].iter().all(|section| {
        let delta = section.points()[0] - first.points()[0];
        section
            .points()
            .iter()
            .zip(first.points())
            .all(|(p, q)| p.distance(*q + delta) <= 1e-8)
    });
    let weights = normalized_weights(&sections[0]);
    let common = sections
        .iter()
        .map(|c| {
            NurbsCurve::new(
                c.degree(),
                c.knots().clone(),
                c.points().to_vec(),
                Some(weights.clone()),
            )?
            .with_periodic(c.is_periodic())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let base = NurbsSurface::skin(&common, Some(parameters), options.degree)?;
    let guide_curve = guide.curve.over(0., 1.)?;
    for guide in &guides {
        let curve = guide.curve.over(0., 1.)?;
        for (section, &v) in sections.iter().zip(parameters) {
            if section.point(guide.parameter).distance(curve.point(v)) > 1e-9 {
                return Err(bad(
                    "guide does not intersect its prescribed section station",
                ));
            }
        }
    }
    let surface = if guides.len() > 1 && guide_curve.is_rational() && translated {
        // Multiple periodic guides have already certified translated sections.
        // Preserve the smaller exact tensor sum used by a single rational rail.
        translated_surface(
            &sections[0],
            &guide_curve.clamped()?,
            sections[0].point(guide.parameter),
        )?
    } else {
        // The denominator depends only on U, so every longitudinal control row
        // and the held-U rail are polynomial in V. Add the same guide-minus-rail
        // correction to every row. A rational guide needs denominator products.
        let (_, nv) = base.counts();
        let mut rows = base
            .points()
            .chunks(nv)
            .map(|row| NurbsCurve::new(base.v_degree(), base.v_knots().clone(), row.to_vec(), None))
            .collect::<Result<Vec<_>, _>>()?;
        let rail = base.iso_curve(false, guide.parameter)?;
        rows.push(NurbsCurve::new(
            rail.degree(),
            rail.knots().clone(),
            rail.points().to_vec(),
            None,
        )?);
        let nu = base.counts().0;
        let rows = if guide_curve.is_rational() {
            rational_rows(&rows, &guide_curve)?
        } else {
            rows.push(guide_curve.clone());
            let rows = compatible_curves(&rows)?;
            rows[..nu]
                .iter()
                .map(|row| {
                    NurbsCurve::new(
                        row.degree(),
                        row.knots().clone(),
                        row.points()
                            .iter()
                            .zip(rows[nu].points())
                            .zip(rows[nu + 1].points())
                            .map(|((point, held), target)| *point + (*target - *held))
                            .collect(),
                        None,
                    )
                })
                .collect::<Result<Vec<_>, _>>()?
        };
        let v = &rows[0];
        NurbsSurface::new(
            openkernel_geom::NurbsDirection {
                degree: base.u_degree(),
                knots: base.u_knots().clone(),
                count: nu,
            },
            openkernel_geom::NurbsDirection {
                degree: v.degree(),
                knots: v.knots().clone(),
                count: v.points().len(),
            },
            rows.iter()
                .flat_map(|row| row.points().iter().copied())
                .collect(),
            Some(
                weights
                    .iter()
                    .flat_map(|w| {
                        (0..v.points().len()).map(move |j| *w * v.weights().map_or(1., |wv| wv[j]))
                    })
                    .collect(),
            ),
        )?
        .with_periodic(sections[0].is_periodic(), false)?
    };
    for (section, &v) in sections.iter().zip(parameters) {
        agree(section, &surface.iso_curve(true, v)?)?;
    }
    // A station-only check misses guides that disagree between sections.
    // Compatible complete control nets certify every supplied rail, including
    // a redundant pair at both ends of the periodic seam.
    for guide in guides {
        agree(
            &guide.curve.over(0., 1.)?,
            &surface.iso_curve(false, guide.parameter)?,
        )?;
    }
    patches::sheet(surface)
}

// Each row Q and the final held-U rail A are polynomial in V. The corrected
// row Q + G - A has numerator (Q-A)*Wg + Ng and positive denominator Wg.
// Reuse the exact span-wise Bernstein product used by rational Coons patches.
fn rational_rows(rows: &[NurbsCurve], guide: &NurbsCurve) -> Result<Vec<NurbsCurve>, ModelError> {
    let [numerator, denominator] = patches::homogeneous(&guide.clamped()?)?;
    let rail = &rows[rows.len() - 1];
    let mut fields = vec![numerator, denominator.clone()];
    for row in &rows[..rows.len() - 1] {
        let delta = NurbsCurve::new(
            row.degree(),
            row.knots().clone(),
            row.points()
                .iter()
                .zip(rail.points())
                .map(|(p, a)| *p - *a)
                .collect(),
            None,
        )?;
        fields.push(patches::product(&delta, &denominator)?);
    }
    let fields = compatible_curves(&fields)?;
    let numerator = &fields[0];
    let weights: Vec<_> = fields[1].points().iter().map(|p| p.x).collect();
    fields[2..]
        .iter()
        .map(|field| {
            Ok(NurbsCurve::new(
                field.degree(),
                field.knots().clone(),
                field
                    .points()
                    .iter()
                    .zip(numerator.points())
                    .zip(&weights)
                    .map(|((p, n), w)| (*p + *n) / *w)
                    .collect(),
                Some(weights.clone()),
            )?)
        })
        .collect()
}

#[cfg(test)]
mod agreement_tests {
    use super::*;
    use openkernel_geom::KnotVector;

    #[test]
    fn common_size_is_the_actual_product_within_fixed_limits() {
        assert_eq!(common_size(5, 2, 3), Some((10, 31)));
        assert_eq!(common_size(8, 2, 1), Some((16, 17)));
        assert_eq!(common_size(9, 2, 1), None);
        assert_eq!(common_size(5, 3, 1), Some((15, 16)));
        assert_eq!(common_size(2, 2, 511), Some((4, 2045)));
        assert_eq!(common_size(2, 2, 512), None);
        assert_eq!(common_size(usize::MAX, 2, 1), None);
        assert_eq!(common_size(2, 2, usize::MAX), None);
        let factor = |w: f64| {
            let points = vec![Vec3::X, Vec3::X * w, Vec3::X];
            NurbsCurve::new(2, KnotVector::bezier(2, 0., 1.).unwrap(), points, None).unwrap()
        };
        for count in 2..=8 {
            let factors: Vec<_> = (0..count).map(|i| factor(1. + 0.1 * i as f64)).collect();
            let c = product_tree(&factors).unwrap();
            assert_eq!(
                common_size(count, 2, 1),
                Some((c.degree(), c.points().len()))
            );
        }
    }

    fn factored_line(y: f64) -> NurbsCurve {
        // N=t*(1+t), W=1+t is the same parametrized line as t.
        NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::ZERO, Vec3::new(1. / 3., y, 0.), Vec3::X],
            Some(vec![1., 1.5, 2.]),
        )
        .unwrap()
    }

    #[test]
    fn rational_agreement_certifies_nonconstant_homogeneous_factors() {
        let line = NurbsCurve::segment(Vec3::ZERO, Vec3::X).unwrap();
        agree(&line, &factored_line(0.)).unwrap();
        agree(&factored_line(0.), &line).unwrap();
    }

    #[test]
    fn rational_agreement_still_rejects_interior_geometric_error() {
        let line = NurbsCurve::segment(Vec3::ZERO, Vec3::X).unwrap();
        let changed = factored_line(1e-4);
        assert_eq!(changed.point(0.), line.point(0.));
        assert_eq!(changed.point(1.), line.point(1.));
        assert!(agree(&line, &changed).is_err());
        assert!(agree(&changed, &line).is_err());
    }
}
