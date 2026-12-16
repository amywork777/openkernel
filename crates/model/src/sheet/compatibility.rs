use openkernel_geom::{GeomError, NurbsCurve};

/// Exact common spline spaces. Unlike fitting-oriented alignment, this does
/// not snap nearby knots: doing so can move a boundary or its derivative jet.
pub(super) fn compatible_curves(curves: &[NurbsCurve]) -> Result<Vec<NurbsCurve>, GeomError> {
    let Some(first) = curves.first() else {
        return Ok(Vec::new());
    };
    if curves
        .iter()
        .any(|c| c.is_periodic() != first.is_periodic())
    {
        return Err(GeomError::CountMismatch("periodicity of compatible curves"));
    }
    let degree = curves.iter().map(NurbsCurve::degree).max().unwrap();
    let domain = first.domain();
    let mut raised = curves
        .iter()
        .map(|c| c.clamped()?.elevated(degree)?.over(domain.low, domain.high))
        .collect::<Result<Vec<_>, _>>()?;
    let mut knots: Vec<(f64, usize)> = Vec::new();
    for curve in &raised {
        let (values, counts) = curve.knots().distinct();
        for (value, count) in values.into_iter().zip(counts) {
            if value <= domain.low || value >= domain.high {
                continue;
            }
            if let Some((_, held)) = knots.iter_mut().find(|(k, _)| *k == value) {
                *held = (*held).max(count);
            } else {
                knots.push((value, count));
            }
        }
    }
    knots.sort_by(|a, b| a.0.total_cmp(&b.0));
    for curve in &mut raised {
        for &(value, count) in &knots {
            let held = curve
                .knots()
                .as_slice()
                .iter()
                .filter(|&&k| k == value)
                .count();
            for _ in held..count {
                *curve = curve.insert_knot(value)?;
            }
        }
    }
    Ok(raised)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openkernel_geom::KnotVector;
    use openkernel_math::Vec3;
    #[test]
    fn nearby_distinct_knots_do_not_move_boundary_curves() {
        let curve = |k| {
            NurbsCurve::new(
                2,
                KnotVector::new(vec![0., 0., 0., k, 1., 1., 1.]).unwrap(),
                vec![
                    Vec3::ZERO,
                    Vec3::new(0.2, 200., 0.),
                    Vec3::new(0.8, -100., 0.),
                    Vec3::X,
                ],
                None,
            )
            .unwrap()
        };
        let original = [curve(0.5), curve(0.5 + 2e-10)];
        let aligned = compatible_curves(&original).unwrap();
        assert_eq!(aligned[0].knots(), aligned[1].knots());
        for (a, b) in original.iter().zip(aligned) {
            for t in [
                0.,
                0.25,
                0.5 - 1e-10,
                0.5,
                0.5 + 1e-10,
                0.5 + 2e-10,
                0.75,
                1.,
            ] {
                assert!(a.point(t).distance(b.point(t)) < 1e-12);
            }
        }
    }
}
