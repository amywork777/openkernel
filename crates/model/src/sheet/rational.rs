use super::{bad, Body, ModelError, NurbsSurface, SheetJet};
use openkernel_geom::NurbsDirection;
use openkernel_math::{Transform, Vec3};

/// Polynomial homogeneous boundary jets: numerator is (w*x,w*y,w*z),
/// weight uses the x coordinate of each vector, with y=z=0. Derivatives
/// differentiate those homogeneous fields, not Euclidean positions.
#[derive(Clone, Debug)]
pub struct RationalSheetJet {
    pub numerator: SheetJet,
    pub weight: SheetJet,
}

/// Rational N-sided fill with compatible homogeneous C1/C2 boundary jets.
/// Numerator and denominator identities are solved independently in the same
/// Bernstein space. Positive denominator control coefficients bound it away
/// from zero everywhere. Euclidean derivatives follow the quotient rule.
/// Unconstrained denominator selection and global injectivity are not solved.
pub fn rational_fill_sheet(
    polygon: &[[f64; 2]],
    jets: &[RationalSheetJet],
    degree: usize,
) -> Result<Body, ModelError> {
    for jet in jets {
        if jet.numerator.curvature.is_some() != jet.weight.curvature.is_some() {
            return Err(bad("homogeneous jet orders differ"));
        }
        for c in [&jet.weight.position, &jet.weight.tangent]
            .into_iter()
            .chain(jet.weight.curvature.iter())
        {
            if c.points().iter().any(|p| p.y != 0. || p.z != 0.) {
                return Err(bad("weight fields must use only x"));
            }
        }
    }
    // Homogeneous coordinates are invariant under a common positive scale.
    // Normalize before testing residuals so tiny weights cannot hide an
    // incompatible boundary field behind the absolute solver tolerance.
    let scale = jets
        .iter()
        .flat_map(|j| j.weight.position.points())
        .map(|p| p.x.abs())
        .fold(0., f64::max);
    if scale == 0. || !scale.is_finite() {
        return Err(bad("invalid homogeneous scale"));
    }
    let transform =
        Transform::scaling(Vec3::ZERO, scale.recip()).ok_or(bad("invalid homogeneous scale"))?;
    let normalize = |j: &SheetJet| SheetJet {
        position: j.position.transformed(&transform),
        tangent: j.tangent.transformed(&transform),
        curvature: j.curvature.as_ref().map(|c| c.transformed(&transform)),
    };
    let jets: Vec<_> = jets
        .iter()
        .map(|j| RationalSheetJet {
            numerator: normalize(&j.numerator),
            weight: normalize(&j.weight),
        })
        .collect();
    let numerator = super::filling::solve(
        polygon,
        &jets.iter().map(|j| j.numerator.clone()).collect::<Vec<_>>(),
        degree,
    )?;
    let denominator = super::filling::solve(
        polygon,
        &jets.iter().map(|j| j.weight.clone()).collect::<Vec<_>>(),
        degree,
    )?;
    let weights: Vec<_> = denominator.points().iter().map(|p| p.x).collect();
    if weights.iter().any(|w| !w.is_finite() || *w <= 0.) {
        return Err(bad("fill denominator is not certified positive"));
    }
    let points = numerator
        .points()
        .iter()
        .zip(&weights)
        .map(|(p, w)| *p / *w)
        .collect();
    let (nu, nv) = numerator.counts();
    let surface = NurbsSurface::new(
        NurbsDirection {
            degree: numerator.u_degree(),
            knots: numerator.u_knots().clone(),
            count: nu,
        },
        NurbsDirection {
            degree: numerator.v_degree(),
            knots: numerator.v_knots().clone(),
            count: nv,
        },
        points,
        Some(weights),
    )?;
    super::filling::bounded(surface, polygon)
}
