//! Sufficient continuous injectivity proof, independent of tessellation.
use super::{bad, Body, BodyKind, ModelError, NurbsSurface, Surface};
use openkernel_math::Vec3;
mod contact;
mod focal;
mod global;
mod jets;
pub use focal::{certify_sheet_offset, SheetOffsetRegularity};
mod pairs;

/// `Unresolved` is neither a collision nor a clearance claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetInjectivity {
    Certified,
    Unresolved,
}

/// Prove each support injective and exclude intersections between all faces,
/// allowing only exactly owned shared seams. Inconclusive pairs, unsupported
/// carriers and trim configurations return `Unresolved`, never mesh clearance.
/// This does not certify trim topology or regularity of an offset.
pub fn certify_sheet_injective(sheet: &Body) -> Result<SheetInjectivity, ModelError> {
    certify_sheets_injective(&[sheet])
}

/// Certify a collection as well as each sheet internally. Separate sheet
/// entities may not touch, even if their boundaries are geometrically equal.
pub fn certify_sheets_injective(sheets: &[&Body]) -> Result<SheetInjectivity, ModelError> {
    let mut faces = Vec::new();
    for &sheet in sheets {
        if sheet.kind() != BodyKind::Sheet || !openkernel_topo::check(sheet).is_empty() {
            return Err(bad("injectivity proof needs valid sheets"));
        }
        for f in sheet.faces() {
            let s = sheet
                .face(f)
                .surface
                .and_then(|id| sheet.surface(id).def.as_basic());
            if !match s {
                Some(Surface::Plane(_)) => true,
                Some(Surface::Nurbs(n)) => monotone(n) || global::injective(n),
                _ => false,
            } {
                return Ok(SheetInjectivity::Unresolved);
            }
            faces.push((sheet, f));
        }
    }
    if faces.is_empty() {
        return Ok(SheetInjectivity::Unresolved);
    }
    for i in 0..faces.len() {
        for j in i + 1..faces.len() {
            if !pairs::separate(faces[i].0, faces[i].1, faces[j].0, faces[j].1) {
                return Ok(SheetInjectivity::Unresolved);
            }
        }
    }
    Ok(SheetInjectivity::Certified)
}

// Each arithmetic operation encloses the exact real operation on the stored
// binary64 inputs. No tolerance is used to turn a nonpositive bound positive.
#[derive(Clone, Copy, Debug)]
struct I {
    lo: f64,
    hi: f64,
}
fn up(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == 0. {
        return f64::from_bits(1);
    }
    f64::from_bits(if x > 0. {
        x.to_bits() + 1
    } else {
        x.to_bits() - 1
    })
}
fn down(x: f64) -> f64 {
    -up(-x)
}
impl I {
    fn exact(x: f64) -> Self {
        Self { lo: x, hi: x }
    }
    fn add(self, b: Self) -> Self {
        Self {
            lo: down(self.lo + b.lo),
            hi: up(self.hi + b.hi),
        }
    }
    fn sub(self, b: Self) -> Self {
        Self {
            lo: down(self.lo - b.hi),
            hi: up(self.hi - b.lo),
        }
    }
    fn mul(self, b: Self) -> Self {
        let p = [
            self.lo * b.lo,
            self.lo * b.hi,
            self.hi * b.lo,
            self.hi * b.hi,
        ];
        if p.iter().any(|x| x.is_nan()) {
            return Self {
                lo: f64::NEG_INFINITY,
                hi: f64::INFINITY,
            };
        }
        Self {
            lo: down(p.into_iter().fold(f64::INFINITY, f64::min)),
            hi: up(p.into_iter().fold(f64::NEG_INFINITY, f64::max)),
        }
    }
    fn div_positive(self, b: Self) -> Self {
        if b.lo <= 0. {
            return Self {
                lo: f64::NEG_INFINITY,
                hi: f64::INFINITY,
            };
        }
        self.mul(Self {
            lo: down(1. / b.hi),
            hi: up(1. / b.lo),
        })
    }
    fn hull(a: impl Iterator<Item = Self>) -> Self {
        a.fold(
            Self {
                lo: f64::INFINITY,
                hi: f64::NEG_INFINITY,
            },
            |a, b| Self {
                lo: a.lo.min(b.lo),
                hi: a.hi.max(b.hi),
            },
        )
    }
    fn finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite()
    }
}
fn project(p: Vec3, origin: Vec3, axis: Vec3) -> I {
    [
        (p.x, origin.x, axis.x),
        (p.y, origin.y, axis.y),
        (p.z, origin.z, axis.z),
    ]
    .into_iter()
    .fold(I::exact(0.), |s, (p, o, a)| {
        s.add(I::exact(p).sub(I::exact(o)).mul(I::exact(a)))
    })
}
fn monotone(s: &NurbsSurface) -> bool {
    if s.is_periodic() != (false, false) {
        return false;
    }
    let (nu, nv) = s.counts();
    // Continuity is essential for integration across span boundaries.
    for (degree, knots, domain) in [
        (s.u_degree(), s.u_knots(), s.u_domain()),
        (s.v_degree(), s.v_knots(), s.v_domain()),
    ] {
        if degree == 0 {
            return false;
        }
        let k = knots.as_slice();
        for &t in k {
            if t > domain.low && t < domain.high && k.iter().filter(|&&q| q == t).count() > degree {
                return false;
            }
        }
    }
    let jet = s.derivs(s.u_domain().at(0.5), s.v_domain().at(0.5));
    let Some(x) = jet.du.normalized() else {
        return false;
    };
    let Some(y) = (jet.dv - x * jet.dv.dot(x)).normalized() else {
        return false;
    };
    let weights: Vec<_> = (0..nu * nv)
        .map(|i| I::exact(s.weights().map_or(1., |w| w[i])))
        .collect();
    let w = I::hull(weights.iter().copied());
    if !w.finite() || w.lo <= 0. {
        return false;
    }
    let derivative = |values: &[I], along_u: bool| {
        let (degree, k, n, stride, outer) = if along_u {
            (s.u_degree(), s.u_knots().as_slice(), nu, nv, nv)
        } else {
            (s.v_degree(), s.v_knots().as_slice(), nv, 1, nu)
        };
        let mut controls = Vec::new();
        for j in 0..outer {
            for i in 0..n - 1 {
                let at = if along_u { i * nv + j } else { j * nv + i };
                let den = I::exact(k[i + degree + 1]).sub(I::exact(k[i + 1]));
                controls.push(
                    values[at + stride]
                        .sub(values[at])
                        .mul(I::exact(degree as f64))
                        .div_positive(den),
                );
            }
        }
        I::hull(controls.into_iter())
    };
    let mut jac = [[I::exact(0.); 2]; 2];
    for (row, axis) in [x, y].into_iter().enumerate() {
        let controls: Vec<_> = s
            .points()
            .iter()
            .enumerate()
            .map(|(i, &p)| project(p, jet.point, axis).mul(weights[i]))
            .collect();
        let h = I::hull(controls.iter().copied());
        for (col, along) in [true, false].into_iter().enumerate() {
            jac[row][col] = derivative(&controls, along)
                .mul(w)
                .sub(h.mul(derivative(&weights, along)))
                .div_positive(w.mul(w));
        }
    }
    // A uniformly positive symmetric Jacobian makes the fixed planar
    // projection strongly monotone on the convex domain, hence injective.
    let off = jac[0][1].add(jac[1][0]).mul(I::exact(0.5));
    let bound = off.lo.abs().max(off.hi.abs());
    jac.iter().flatten().all(|v| v.finite()) && jac[0][0].lo > bound && jac[1][1].lo > bound
}

pub(super) fn injective_chart(
    surface: &NurbsSurface,
    domain: [openkernel_math::Interval; 2],
) -> bool {
    global::injective_in(surface, domain)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positive_piecewise_derivatives_do_not_certify_a_discontinuous_fold() {
        use openkernel_geom::{KnotVector, NurbsDirection};
        let u = NurbsDirection {
            degree: 1,
            knots: KnotVector::new(vec![0., 0., 0.5, 0.5, 1., 1.]).unwrap(),
            count: 4,
        };
        let v = NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        };
        let points = [0., 1., 0., 1.]
            .into_iter()
            .flat_map(|x| [Vec3::new(x, 0., 0.), Vec3::new(x, 1., 0.)])
            .collect();
        assert!(NurbsSurface::new(u, v, points, None).is_err());
    }
    #[test]
    fn rounded_operations_enclose_cancellation_underflow_and_overflow() {
        assert!(I::exact(1.).add(I::exact(f64::EPSILON / 2.)).hi > 1.);
        let z = I::exact(1.).sub(I::exact(1.));
        assert!(z.lo < 0. && z.hi > 0.);
        assert!(
            I::exact(f64::MIN_POSITIVE)
                .mul(I::exact(f64::MIN_POSITIVE))
                .hi
                > 0.
        );
        assert!(!I::exact(f64::MAX).mul(I::exact(2.)).finite());
    }
}
