//! Public XT reference pp. 35–43 and 67–70. Separate variable arrays
//! from fixed nodes so traversing the topology never copies a control net.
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
        Ok(match tag {
            45 => Self::Poles((0..len).map(|_| f64::read(r)).collect::<Result<_>>()?),
            128 => Self::Knots((0..len).map(|_| f64::read(r)).collect::<Result<_>>()?),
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
    fn knots(&mut self, k: &KnotVector) -> Result<(Index, Index, u32)> {
        let (v, m) = k.distinct();
        let n = count(v.len())?;
        Ok((
            self.array(Array::Knots(v))?,
            self.array(Array::Multiplicities(m))?,
            n,
        ))
    }
    pub fn curve(&mut self, c: &NurbsCurve) -> Result<Index> {
        let id = self.index()?;
        let (dim, values) = c.to_homogeneous();
        let coords = self.array(Array::Poles(values))?;
        let (knots, mult, len) = self.knots(c.knots())?;
        self.nodes.insert(
            id,
            Node::CurveNet {
                degree: count(c.degree())?,
                count: count(c.points().len())?,
                dim: count(dim)?,
                len,
                kind: 1,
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
        let (u, mu, lu) = self.knots(s.u_knots())?;
        let (v, mv, lv) = self.knots(s.v_knots())?;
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
                ku: 1,
                kv: 1,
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
    pub fn check_nets(&self, linked: &mut crate::Seen) -> Result<()> {
        let mut used = BTreeSet::new();
        for (&i, &node) in &self.nodes {
            match node {
                Node::BCurve { nurbs, data, .. } => {
                    if data != 0
                        && (!matches!(
                            self.nodes.get(&data),
                            Some(Node::CurveData {
                                check: 1..=4,
                                analytic: 0
                            })
                        ) || !linked.insert(data))
                    {
                        return Err(Error::InvalidNode(i, "invalid or unsupported curve data"));
                    }
                    if !matches!(self.nodes.get(&nurbs), Some(Node::CurveNet { .. })) {
                        return Err(Error::InvalidNode(i, "missing curve net"));
                    }
                    linked.insert(nurbs);
                }
                Node::BSurface { nurbs, data, .. } => {
                    if data != 0
                        && (!matches!(
                            self.nodes.get(&data),
                            Some(Node::SurfaceData {
                                check: 1..=4,
                                analytic: 0,
                                swept: 0,
                                spun: 0,
                                blend: 0,
                                ..
                            })
                        ) || !linked.insert(data))
                    {
                        return Err(Error::InvalidNode(i, "invalid or unsupported surface data"));
                    }
                    if !matches!(self.nodes.get(&nurbs), Some(Node::SurfaceNet { .. })) {
                        return Err(Error::InvalidNode(i, "missing surface net"));
                    }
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
            || mult.iter().any(|&x| x > degree as usize + 1)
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
            if bounds.0 != [u.low, u.high, v.low, v.high]
                || !axis(&boundaries.0[..2], pu, cu)
                || !axis(&boundaries.0[2..], pv, cv)
            {
                return Err(Error::InvalidNode(data, "B-surface domain mismatch"));
            }
        }
        Ok(s)
    }
}
