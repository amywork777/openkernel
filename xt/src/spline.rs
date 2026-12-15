//! Public XT reference pp. 35–43 and 67–70. Separate variable arrays
//! from fixed nodes so traversing the topology never copies a control net.
mod extend;
use super::{text::Reader, Error, Field, Index, Logical, Node, Part, Result};
use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

impl From<bool> for Logical {
    fn from(value: bool) -> Self {
        if value {
            Self::True
        } else {
            Self::False
        }
    }
}
impl From<Logical> for bool {
    fn from(value: Logical) -> Self {
        value == Logical::True
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Array {
    Poles(Vec<f64>),
    Knots(Vec<f64>),
    Multiplicities(Vec<usize>),
}
impl Array {
    pub fn read(tag: u32, len: usize, r: &mut Reader<'_>) -> Result<Self> {
        if len == 0 || len > r.0.len() / 2 {
            return Err(Error::Syntax("invalid array size"));
        }
        let reals = |r: &mut Reader<'_>| {
            #[cfg(feature = "rayon")]
            if let Some(values) = crate::parallel::reals(r, len) {
                return Ok(values);
            }
            (0..len).map(|_| f64::read(r)).collect::<Result<Vec<_>>>()
        };
        Ok(match tag {
            45 => Self::Poles(reals(r)?),
            128 => Self::Knots(reals(r)?),
            127 => Self::Multiplicities(
                (0..len)
                    .map(|_| r.number::<u16>().map(usize::from))
                    .collect::<Result<_>>()?,
            ),
            _ => return Err(Error::Unsupported("array type")),
        })
    }
    pub fn emit(&self, i: Index, out: &mut String) -> Result<()> {
        match self {
            Self::Poles(v) | Self::Knots(v) => {
                let tag = if matches!(self, Self::Poles(_)) {
                    45
                } else {
                    128
                };
                write!(out, "{tag} {} {i} ", v.len()).unwrap();
                for x in v {
                    x.emit(out)?;
                }
            }
            Self::Multiplicities(v) => {
                write!(out, "127 {} {i} ", v.len()).unwrap();
                for x in v {
                    write!(out, "{x} ").unwrap();
                }
            }
        }
        Ok(())
    }
}

pub struct Builder {
    next: usize,
    pub nodes: BTreeMap<Index, Node>,
    pub arrays: BTreeMap<Index, Array>,
}
fn count(n: usize) -> Result<u32> {
    u32::try_from(n).map_err(|_| Error::Unsupported("spline size"))
}
// Printed pp. 40–41. Uniformity is tested on the stored values. Never
// round or redistribute knots to manufacture a regular spacing.
fn knot_kind(values: &[f64], mult: &[usize], degree: usize) -> u32 {
    if values.len() < 2 {
        return 1;
    }
    let spacing = values[1] - values[0];
    let even = spacing.is_finite() && values.windows(2).all(|p| p[1] - p[0] == spacing);
    let simple = |v: &[usize]| v.iter().all(|&m| m == 1);
    if even && simple(mult) {
        return 3;
    }
    let inner = &mult[1..mult.len() - 1];
    if mult[0] == degree + 1 && mult[mult.len() - 1] == degree + 1 {
        if even && simple(inner) {
            4
        } else if inner.iter().all(|&m| m == degree) {
            5
        } else {
            6
        }
    } else {
        2
    }
}

impl Builder {
    pub fn new(entities: usize) -> Self {
        Self {
            next: entities + 4,
            nodes: BTreeMap::new(),
            arrays: BTreeMap::new(),
        }
    }
    pub fn index(&mut self) -> Result<Index> {
        let n = count(self.next)?;
        self.next += 1;
        Ok(n)
    }
    fn array(&mut self, v: Array) -> Result<Index> {
        let n = self.index()?;
        self.arrays.insert(n, v);
        Ok(n)
    }
    fn knots(&mut self, k: &KnotVector, degree: usize) -> Result<(Index, Index, u32, u32)> {
        let (v, m) = k.distinct();
        let n = count(v.len())?;
        let kind = knot_kind(&v, &m, degree);
        Ok((
            self.array(Array::Knots(v))?,
            self.array(Array::Multiplicities(m))?,
            n,
            kind,
        ))
    }
    pub fn curve(&mut self, c: &NurbsCurve, uv: bool) -> Result<Index> {
        let id = self.index()?;
        let (mut dim, mut values) = c.to_homogeneous();
        if uv {
            // SpCurve validates that z is zero. Strip it in homogeneous
            // coordinates so rational weights retain their exact values.
            let mut pos = 0;
            values.retain(|_| {
                let keep = pos % dim != 2;
                pos += 1;
                keep
            });
            dim -= 1;
        }
        let coords = self.array(Array::Poles(values))?;
        let (knots, mult, len, kind) = self.knots(c.knots(), c.degree())?;
        self.nodes.insert(
            id,
            Node::CurveNet {
                degree: count(c.degree())?,
                count: count(c.points().len())?,
                dim: count(dim)?,
                len,
                kind,
                periodic: c.is_periodic().into(),
                closed: c.is_closed().into(),
                rational: c.is_rational().into(),
                form: 1,
                coords,
                mult,
                knots,
            },
        );
        Ok(id)
    }
    pub fn surface(&mut self, s: &NurbsSurface) -> Result<Index> {
        let id = self.index()?;
        let (dim, values) = s.to_homogeneous();
        let coords = self.array(Array::Poles(values))?;
        let (u, mu, lu, ku) = self.knots(s.u_knots(), s.u_degree())?;
        let (v, mv, lv, kv) = self.knots(s.v_knots(), s.v_degree())?;
        let (nu, nv) = s.counts();
        let (pu, pv) = s.is_periodic();
        let (cu, cv) = s.is_closed();
        self.nodes.insert(
            id,
            Node::SurfaceNet {
                pu: pu.into(),
                pv: pv.into(),
                du: count(s.u_degree())?,
                dv: count(s.v_degree())?,
                nu: count(nu)?,
                nv: count(nv)?,
                ku,
                kv,
                lu,
                lv,
                rational: s.is_rational().into(),
                cu: cu.into(),
                cv: cv.into(),
                form: 1,
                dim: count(dim)?,
                coords,
                mu,
                mv,
                u,
                v,
            },
        );
        Ok(id)
    }
}

impl Part {
    fn check_helix(&self, i: Index, surface: bool, linked: &mut crate::Seen) -> Result<()> {
        let (axis, low, high, pitch, tolerance) = match self.node(i)? {
            Node::HelixCurve {
                axis,
                low,
                high,
                pitch,
                tolerance,
                ..
            } if !surface => (axis, low, high, pitch, tolerance),
            Node::HelixSurface {
                axis,
                low,
                high,
                pitch,
                tolerance,
                gap: 0.,
                ..
            } if surface => (axis, low, high, pitch, tolerance),
            _ => return Err(Error::InvalidNode(i, "helix form or gap")),
        };
        if !linked.insert(i)
            || !openkernel_math::Vec3::from(axis).is_unit(openkernel_math::tol::UNIT)
            || low >= high
            || pitch <= 0.
            || tolerance < 0.
        {
            return Err(Error::InvalidNode(
                i,
                "helix bounds, axis, pitch or tolerance",
            ));
        }
        Ok(())
    }

    pub fn check_nets(&self, linked: &mut crate::Seen) -> Result<()> {
        let mut used = BTreeSet::new();
        for (&i, &node) in self.nodes.iter() {
            match node {
                Node::BCurve {
                    nurbs, data, owner, ..
                } => {
                    if data != 0 {
                        let Node::CurveData {
                            check: 1..=4,
                            analytic,
                        } = self.node(data)?
                        else {
                            return Err(Error::InvalidNode(i, "invalid curve data"));
                        };
                        if !linked.insert(data) {
                            return Err(Error::InvalidNode(data, "shared curve data"));
                        }
                        if analytic != 0 {
                            self.check_helix(analytic, false, linked)?
                        }
                    }
                    let c = self.curve_net(nurbs, owner == 0)?;
                    if owner > 1 && c.is_closed() && !c.is_periodic() {
                        return Err(Error::InvalidNode(
                            i,
                            "closed non-periodic curve on topology",
                        ));
                    }
                    if c.is_periodic() {
                        let d = c.domain();
                        let tangents = c
                            .derivs(d.low)
                            .d1
                            .normalized()
                            .zip(c.derivs(d.high).d1.normalized());
                        if !tangents
                            .is_some_and(|(a, b)| a.distance(b) <= openkernel_math::tol::UNIT)
                        {
                            return Err(Error::InvalidNode(i, "periodic B-curve seam tangent"));
                        }
                    }
                    linked.insert(nurbs);
                }
                Node::BSurface {
                    nurbs, data, owner, ..
                } => {
                    if data != 0 {
                        let Node::SurfaceData {
                            check: 1..=4,
                            analytic,
                            swept: 0,
                            spun: 0,
                            blend: 0,
                            boundaries,
                            ..
                        } = self.node(data)?
                        else {
                            return Err(Error::InvalidNode(i, "invalid surface data"));
                        };
                        if !linked.insert(data) || boundaries.helical != (analytic != 0) {
                            return Err(Error::InvalidNode(
                                data,
                                "surface data owner or form mismatch",
                            ));
                        }
                        if analytic != 0 {
                            self.check_helix(analytic, true, linked)?
                        }
                    }
                    let surface = self.surface_net(nurbs, data, true)?;
                    check_normals(&surface, i, owner > 1)?;
                    linked.insert(nurbs);
                }
                Node::CurveNet {
                    coords,
                    mult,
                    knots,
                    ..
                } => used.extend([coords, mult, knots]),
                Node::SurfaceNet {
                    coords,
                    mu,
                    mv,
                    u,
                    v,
                    ..
                } => used.extend([coords, mu, mv, u, v]),
                _ => {}
            }
        }
        if !used.iter().eq(self.arrays.keys()) {
            return Err(Error::Syntax("unreferenced or missing spline array"));
        }
        Ok(())
    }
    fn poles(&self, i: Index, dim: u32, rational: Logical, n: u64, spatial: u32) -> Result<&[f64]> {
        let Some(Array::Poles(v)) = self.arrays.get(&i) else {
            return Err(Error::InvalidNode(i, "expected poles"));
        };
        if dim != spatial + u32::from(bool::from(rational))
            || n.checked_mul(dim as u64) != Some(v.len() as u64)
        {
            return Err(Error::InvalidNode(i, "invalid control net dimensions"));
        }
        Ok(v)
    }
    fn direction(
        &self,
        k: Index,
        m: Index,
        len: u32,
        degree: u32,
        n: u32,
    ) -> Result<NurbsDirection> {
        let (Some(Array::Knots(knots)), Some(Array::Multiplicities(mult))) =
            (self.arrays.get(&k), self.arrays.get(&m))
        else {
            return Err(Error::InvalidNode(k, "missing knots"));
        };
        if degree == 0
            || degree >= n
            || degree > i16::MAX as u32
            || knots.len() != len as usize
            || mult.len() != knots.len()
            || mult.iter().enumerate().any(|(i, &x)| {
                x == 0 || x > degree as usize + usize::from(i == 0 || i + 1 == mult.len())
            })
            || mult.iter().sum::<usize>() != n as usize + degree as usize + 1
        {
            return Err(Error::InvalidNode(k, "inconsistent knot counts"));
        }
        let knots = KnotVector::from_distinct(knots, mult)
            .map_err(|_| Error::InvalidNode(k, "invalid knot vector"))?;
        Ok(NurbsDirection {
            degree: degree as usize,
            count: n as usize,
            knots,
        })
    }
    pub fn nurbs_curve(&self, i: Index) -> Result<NurbsCurve> {
        self.curve_net(i, false)
    }
    pub(crate) fn curve_net(&self, i: Index, uv: bool) -> Result<NurbsCurve> {
        let Some(&Node::CurveNet {
            degree,
            count,
            dim,
            len,
            kind: 1..=6,
            periodic,
            closed,
            rational,
            form: 1..=7,
            coords,
            mult,
            knots,
        }) = self.nodes.get(&i)
        else {
            return Err(Error::InvalidNode(i, "invalid NURBS curve"));
        };
        let values = self.poles(coords, dim, rational, count.into(), if uv { 2 } else { 3 })?;
        // Lift (u,v[,w]) to (u,v,0[,w]) for the core spline evaluator.
        // Keep the original 2D array intact for serialization.
        let mut lifted = Vec::new();
        let (dim, values) = if uv {
            for p in values.chunks_exact(dim as usize) {
                lifted.extend_from_slice(&[p[0], p[1], 0.]);
                lifted.extend_from_slice(&p[2..]);
            }
            (dim + 1, lifted.as_slice())
        } else {
            (dim, values)
        };
        let d = self.direction(knots, mult, len, degree, count)?;
        let c = NurbsCurve::from_homogeneous(d.degree, d.knots, dim as usize, values)
            .and_then(|c| c.with_periodic(periodic.into()))
            .map_err(|_| Error::InvalidNode(i, "invalid B-curve"))?;
        if c.is_closed() != bool::from(closed) {
            return Err(Error::InvalidNode(i, "curve closure mismatch"));
        }
        Ok(c)
    }
    pub fn nurbs_surface(&self, i: Index, data: Index) -> Result<NurbsSurface> {
        self.surface_net(i, data, false)
    }
    fn surface_net(&self, i: Index, data: Index, record_only: bool) -> Result<NurbsSurface> {
        let Some(&Node::SurfaceNet {
            pu,
            pv,
            du,
            dv,
            nu,
            nv,
            ku: 1..=6,
            kv: 1..=6,
            lu,
            lv,
            rational,
            cu,
            cv,
            form: 1..=11,
            dim,
            coords,
            mu,
            mv,
            u,
            v,
        }) = self.nodes.get(&i)
        else {
            return Err(Error::InvalidNode(i, "invalid NURBS surface"));
        };
        let values = self.poles(coords, dim, rational, nu as u64 * nv as u64, 3)?;
        let u = self.direction(u, mu, lu, du, nu)?;
        let v = self.direction(v, mv, lv, dv, nv)?;
        let s = NurbsSurface::from_homogeneous(u, v, dim as usize, values)
            .and_then(|s| s.with_periodic(pu.into(), pv.into()))
            .map_err(|_| Error::InvalidNode(i, "invalid B-surface"))?;
        if s.is_closed() != (cu.into(), cv.into()) {
            return Err(Error::InvalidNode(i, "surface closure mismatch"));
        }
        if let Some(Node::SurfaceData {
            bounds, boundaries, ..
        }) = self.nodes.get(&data)
        {
            let (u, v) = (s.u_domain(), s.v_domain());
            let axis = |flags: &[u8], periodic: Logical, closed: Logical| {
                if periodic.into() {
                    flags == b"PP"
                } else if closed.into() {
                    flags == b"CC"
                } else {
                    flags.iter().all(|c| b"BD".contains(c))
                }
            };
            let net = [u.low, u.high, v.low, v.high];
            let original = bounds.original;
            let consistent =
                |flags: &[u8; 4]| axis(&flags[..2], pu, cu) && axis(&flags[2..], pv, cv);
            if !consistent(&boundaries.original)
                || original[0] >= original[1]
                || original[2] >= original[3]
            {
                return Err(Error::InvalidNode(
                    data,
                    "B-surface original bounds or flags",
                ));
            }
            match (bounds.extended, boundaries.extended) {
                (None, None) if original == net => {}
                // Some 12006 exports repeat the original domain and boundary
                // classifications even when no extension has taken place.
                (Some(e), Some(flags))
                    if e == original && e == net && flags == boundaries.original => {}
                (Some(e), Some(flags))
                    if e != original
                        && consistent(&flags)
                        && e[0] <= original[0]
                        && original[1] <= e[1]
                        && e[2] <= original[2]
                        && original[3] <= e[3] =>
                {
                    if e != net {
                        if net != original {
                            return Err(Error::Unsupported("mismatched B-surface extension"));
                        }
                        if !record_only {
                            let enlarged = extend::materialize(&s, e)?;
                            check_normals(&enlarged, i, false)?;
                            return Ok(enlarged);
                        }
                    }
                }
                _ => return Err(Error::InvalidNode(data, "B-surface domain mismatch")),
            }
        }
        Ok(s)
    }
}

// Periodic seams and interior knots of full degree multiplicity can
// have distinct one-sided normals. Lower multiplicities give C1 or
// better at regular points. Probe each non-empty transverse span.
fn check_normals(s: &NurbsSurface, i: Index, attached: bool) -> Result<()> {
    let (pu, pv) = s.is_periodic();
    let (cu, cv) = s.is_closed();
    if attached && ((cu && !pu) || (cv && !pv)) {
        return Err(Error::InvalidNode(
            i,
            "closed non-periodic surface on topology",
        ));
    }
    for swap in [false, true] {
        let (knots, degree, d, transverse, other, periodic) = if swap {
            (
                s.v_knots(),
                s.v_degree(),
                s.v_domain(),
                s.u_knots(),
                s.u_domain(),
                pv,
            )
        } else {
            (
                s.u_knots(),
                s.u_degree(),
                s.u_domain(),
                s.v_knots(),
                s.v_domain(),
                pu,
            )
        };
        let mut joins = Vec::new();
        if periodic {
            joins.push((d.high, d.low))
        }
        if attached {
            let (values, mult) = knots.distinct();
            for (j, &t) in values.iter().enumerate() {
                if mult[j] == degree && d.low < t && t < d.high {
                    // Evaluate just inside the preceding span. At the
                    // knot itself the core uses the right derivative.
                    let left = if t == 0. {
                        -f64::from_bits(1)
                    } else if t > 0. {
                        f64::from_bits(t.to_bits() - 1)
                    } else {
                        f64::from_bits(t.to_bits() + 1)
                    };
                    joins.push((left, t));
                }
            }
        }
        for (a, b) in joins {
            for w in transverse.as_slice().windows(2) {
                if w[0] < other.low || w[1] > other.high || w[0] == w[1] {
                    continue;
                }
                for fraction in [0.25, 0.5, 0.75] {
                    let t = w[0] + fraction * (w[1] - w[0]);
                    let normal = |u| if swap { s.normal(t, u) } else { s.normal(u, t) };
                    if !normal(a)
                        .zip(normal(b))
                        .is_some_and(|(x, y)| x.distance(y) <= openkernel_math::tol::UNIT)
                    {
                        return Err(Error::InvalidNode(i, "discontinuous B-surface normal"));
                    }
                }
            }
        }
    }
    Ok(())
}
