use crate::error::{GeomError, Result};

/// An expanded knot vector: a non-decreasing sequence of finite reals in
/// which a knot of multiplicity `m` appears `m` times.
///
/// The XT format stores the distinct knot values and their multiplicities
/// separately. [`KnotVector::from_distinct`] and [`KnotVector::distinct`]
/// convert between the two forms.
#[derive(Clone, Debug, PartialEq)]
pub struct KnotVector(Vec<f64>);

impl KnotVector {
    pub fn new(knots: Vec<f64>) -> Result<KnotVector> {
        if knots.iter().any(|k| !k.is_finite()) {
            return Err(GeomError::NotFinite("knot"));
        }
        if knots.windows(2).any(|w| w[1] < w[0]) {
            return Err(GeomError::BadKnots("knots decrease"));
        }
        Ok(KnotVector(knots))
    }

    /// Builds the expanded vector from strictly increasing distinct values
    /// and the multiplicity of each.
    pub fn from_distinct(values: &[f64], multiplicities: &[usize]) -> Result<KnotVector> {
        if values.len() != multiplicities.len() {
            return Err(GeomError::CountMismatch("knot values and multiplicities"));
        }
        if values.windows(2).any(|w| w[1] <= w[0]) {
            return Err(GeomError::BadKnots("distinct knots do not increase"));
        }
        if multiplicities.contains(&0) {
            return Err(GeomError::BadKnots("zero multiplicity"));
        }
        let expanded = values
            .iter()
            .zip(multiplicities)
            .flat_map(|(&k, &m)| std::iter::repeat(k).take(m))
            .collect();
        KnotVector::new(expanded)
    }

    /// The knots repeated `degree + 1` times at each end of `[low, high]`,
    /// with no interior knots: a single Bézier segment.
    pub fn bezier(degree: usize, low: f64, high: f64) -> Result<KnotVector> {
        KnotVector::from_distinct(&[low, high], &[degree + 1, degree + 1])
    }

    /// The distinct knot values and the multiplicity of each.
    pub fn distinct(&self) -> (Vec<f64>, Vec<usize>) {
        let mut values: Vec<f64> = Vec::new();
        let mut multiplicities: Vec<usize> = Vec::new();
        for &k in &self.0 {
            match (values.last(), multiplicities.last_mut()) {
                (Some(&last), Some(m)) if last == k => *m += 1,
                _ => {
                    values.push(k);
                    multiplicities.push(1);
                }
            }
        }
        (values, multiplicities)
    }

    pub fn as_slice(&self) -> &[f64] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Checks this vector against a degree and a control point count, as the
    /// XT reference requires: `n_knots = n_vertices + degree + 1`, a
    /// non-empty valid range, at most `degree + 1` coincident knots anywhere
    /// and at most `degree` strictly inside the valid range.
    pub(crate) fn check_for(&self, degree: usize, n_points: usize) -> Result<()> {
        if degree == 0 {
            return Err(GeomError::OutOfRange("degree"));
        }
        if n_points <= degree {
            return Err(GeomError::CountMismatch("control points and degree"));
        }
        if self.0.len() != n_points + degree + 1 {
            return Err(GeomError::CountMismatch("knots, control points and degree"));
        }
        let (low, high) = (self.0[degree], self.0[n_points]);
        if high <= low {
            return Err(GeomError::BadKnots("empty valid range"));
        }
        let (values, multiplicities) = self.distinct();
        for (&k, &m) in values.iter().zip(&multiplicities) {
            let interior = k > low && k < high;
            if m > degree + 1 || (interior && m > degree) {
                return Err(GeomError::BadKnots("multiplicity too high"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_form_round_trips() {
        let k = KnotVector::from_distinct(&[0.0, 0.5, 2.0], &[3, 1, 3]).unwrap();
        assert_eq!(k.as_slice(), &[0.0, 0.0, 0.0, 0.5, 2.0, 2.0, 2.0]);
        assert_eq!(k.distinct(), (vec![0.0, 0.5, 2.0], vec![3, 1, 3]));
    }

    #[test]
    fn rejects_malformed_knots() {
        assert_eq!(
            KnotVector::new(vec![0.0, 1.0, 0.5]),
            Err(GeomError::BadKnots("knots decrease"))
        );
        assert!(KnotVector::new(vec![0.0, f64::NAN]).is_err());
        assert!(KnotVector::from_distinct(&[0.0, 0.0], &[1, 1]).is_err());
        assert!(KnotVector::from_distinct(&[0.0, 1.0], &[1, 0]).is_err());
        assert!(KnotVector::from_distinct(&[0.0, 1.0], &[1]).is_err());
    }

    #[test]
    fn checks_counts_and_multiplicity() {
        let k = KnotVector::bezier(2, 0.0, 1.0).unwrap();
        assert!(k.check_for(2, 3).is_ok());
        assert!(k.check_for(2, 4).is_err());
        let interior_triple = KnotVector::from_distinct(&[0.0, 0.5, 1.0], &[3, 3, 3]).unwrap();
        assert_eq!(
            interior_triple.check_for(2, 6),
            Err(GeomError::BadKnots("multiplicity too high"))
        );
    }
}
