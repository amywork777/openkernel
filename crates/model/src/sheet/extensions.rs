//! Quadratic homogeneous continuation preserves the complete boundary 2-jet.
use super::{bad, Body, ModelError, NurbsCurve, NurbsSurface, Surface};
use openkernel_geom::{KnotVector, NurbsDirection};
use openkernel_math::{Interval, Vec3};

/// Continue the nonperiodic directions with quadratic homogeneous end jets.
/// Periodic directions keep their support unchanged and cannot be extended.
/// The original surface is retained exactly. New spans match position, first
/// and second derivatives, hence G2 at regular boundaries. Positive weights
/// are required throughout the extended control net; folds are not certified.
pub fn extend_sheet_g2(sheet: &Body, u: Interval, v: Interval) -> Result<Body, ModelError> {
    let source = super::editing::support(sheet)?;
    let Surface::Nurbs(n) = source else {
        return super::extend_sheet(sheet, u, v);
    };
    if !super::interval(u) || !super::interval(v) {
        return Err(bad("G2 extension requires finite bounds"));
    }
    let periodic = n.is_periodic();
    for (closed, requested, domain) in
        [(periodic.0, u, n.u_domain()), (periodic.1, v, n.v_domain())]
    {
        if closed && (requested.low < domain.low || requested.high > domain.high) {
            return Err(bad("G2 extension cannot grow a periodic direction"));
        }
    }
    let requested = (u, v);
    let hull = |a: Interval, b: Interval| Interval::new(a.low.min(b.low), a.high.max(b.high));
    let (u, v) = (hull(u, n.u_domain()), hull(v, n.v_domain()));
    let n = n.clamped()?;
    let (nu, nv) = n.counts();
    let column = |j| {
        NurbsCurve::new(
            n.u_degree(),
            n.u_knots().clone(),
            (0..nu).map(|i| n.points()[i * nv + j]).collect(),
            n.weights()
                .map(|w| (0..nu).map(|i| w[i * nv + j]).collect()),
        )
    };
    let columns = (0..nv)
        .map(|j| {
            let c = column(j)?;
            if periodic.0 {
                Ok(c)
            } else {
                extend(&c, u)
            }
        })
        .collect::<Result<Vec<_>, ModelError>>()?;
    let nu = columns[0].points().len();
    let rows = (0..nu)
        .map(|i| {
            let c = NurbsCurve::new(
                n.v_degree(),
                n.v_knots().clone(),
                columns.iter().map(|c| c.points()[i]).collect(),
                n.weights()
                    .map(|_| columns.iter().map(|c| c.weights().unwrap()[i]).collect()),
            )?;
            if periodic.1 {
                Ok(c)
            } else {
                extend(&c, v)
            }
        })
        .collect::<Result<Vec<_>, ModelError>>()?;
    let udir = NurbsDirection {
        degree: columns[0].degree(),
        knots: columns[0].knots().clone(),
        count: nu,
    };
    let vdir = NurbsDirection {
        degree: rows[0].degree(),
        knots: rows[0].knots().clone(),
        count: rows[0].points().len(),
    };
    let s = NurbsSurface::new(
        udir,
        vdir,
        rows.iter()
            .flat_map(|c| c.points().iter().copied())
            .collect(),
        n.weights().map(|_| {
            rows.iter()
                .flat_map(|c| c.weights().unwrap().iter().copied())
                .collect()
        }),
    )?
    .with_periodic(periodic.0, periodic.1)?;
    super::editing::rebound(sheet, &s.into(), requested.0, requested.1)
}
fn extend(c: &NurbsCurve, to: Interval) -> Result<NurbsCurve, ModelError> {
    let c = c.clamped()?.elevated(c.degree().max(2))?;
    let d = c.domain();
    let p = c.degree();
    let weight = NurbsCurve::new(
        p,
        c.knots().clone(),
        c.weights().map_or_else(
            || vec![Vec3::X; c.points().len()],
            |w| w.iter().map(|w| Vec3::X * *w).collect(),
        ),
        None,
    )?;
    let end = |at: f64, lo: f64, hi: f64| -> Result<NurbsCurve, ModelError> {
        let a = c.derivs(at);
        let w = weight.derivs(at);
        let h0 = [
            a.point.x * w.point.x,
            a.point.y * w.point.x,
            a.point.z * w.point.x,
            w.point.x,
        ];
        let first = a.d1 * w.point.x + a.point * w.d1.x;
        let second = a.d2 * w.point.x + a.d1 * (2. * w.d1.x) + a.point * w.d2.x;
        let h1 = [first.x, first.y, first.z, w.d1.x];
        let h2 = [second.x, second.y, second.z, w.d2.x];
        let value =
            |t: f64| std::array::from_fn::<_, 4, _>(|i| h0[i] + h1[i] * t + h2[i] * (0.5 * t * t));
        let a = value(lo - at);
        let b = value(hi - at);
        let m = std::array::from_fn::<_, 4, _>(|i| {
            a[i] + 0.5 * (hi - lo) * (h1[i] + h2[i] * (lo - at))
        });
        let coords: Vec<_> = [a, m, b].into_iter().flatten().collect();
        Ok(
            NurbsCurve::from_homogeneous(2, KnotVector::bezier(2, lo, hi)?, 4, &coords)?
                .elevated(p)?,
        )
    };
    let mut pieces = Vec::new();
    if to.low < d.low {
        pieces.push(end(d.low, to.low, d.low)?);
    }
    pieces.push(c.clone());
    if to.high > d.high {
        pieces.push(end(d.high, d.high, to.high)?);
    }
    let mut out = pieces.remove(0);
    for right in pieces {
        let mut points = out.points().to_vec();
        points.extend_from_slice(&right.points()[1..]);
        let mut weights = out
            .weights()
            .map_or_else(|| vec![1.; out.points().len()], <[f64]>::to_vec);
        weights.extend(
            right
                .weights()
                .map_or_else(|| vec![1.; right.points().len() - 1], |w| w[1..].to_vec()),
        );
        let mut knots = out.knots().as_slice().to_vec();
        knots.pop();
        knots.extend_from_slice(&right.knots().as_slice()[p + 1..]);
        out = NurbsCurve::new(
            p,
            KnotVector::new(knots)?,
            points,
            c.is_rational().then_some(weights),
        )?;
    }
    Ok(out)
}
