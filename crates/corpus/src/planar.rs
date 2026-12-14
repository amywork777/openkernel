use crate::{Error, Result};
use openkernel_geom::{Curve, Line, Plane, Surface};
use openkernel_math::{tol, Vec3};
use openkernel_topo::{check, Body, BodyKind, Sense, ShellId};
use std::collections::{BTreeMap, BTreeSet};

/// Oriented, indexed polygon loops for one closed shell. Operations rebuild
/// into a fresh body so a failed edit never leaves half an edge in the input.
pub(crate) struct Shell {
    pub points: Vec<Vec3>,
    pub faces: Vec<Vec<usize>>,
    pub size: f64,
    pub linear: f64,
}
impl Default for Shell {
    fn default() -> Self {
        Self {
            points: vec![],
            faces: vec![],
            size: tol::SIZE_BOX,
            linear: tol::LINEAR,
        }
    }
}

pub(crate) fn checked(b: &Body) -> Result<()> {
    let faults = check(b);
    if !faults.is_empty() {
        return Err(Error::Topology(faults));
    }
    if b.kind() != BodyKind::Solid {
        return Err(Error::Unsupported("expected solid"));
    }
    Ok(())
}

impl Shell {
    pub fn read(b: &Body) -> Result<Self> {
        if b.census().shells != 2 || b.regions().count() != 2 {
            return Err(Error::Unsupported("one solid shell required"));
        }
        Self::read_boundaries(b)
    }
    fn read_boundaries(b: &Body) -> Result<Self> {
        checked(b)?;
        let mut shell = Self {
            size: b.res_size(),
            linear: b.res_linear(),
            ..Default::default()
        };
        for v in b.vertices() {
            if v.index() != shell.points.len() || b.vertex(v).tolerance.is_some() {
                return Err(Error::Unsupported("sparse or tolerant vertices"));
            }
            shell.points.push(b.position(v));
        }
        for f in b.faces() {
            let face = b.face(f);
            if face.loops.len() != 1
                || !matches!(
                    face.surface.and_then(|s| b.surface(s).def.as_basic()),
                    Some(Surface::Plane(_))
                )
            {
                return Err(Error::Unsupported("expected single-loop planar faces"));
            }
            let mut ring = Vec::new();
            for &fin in b.loop_(face.loops[0]).fins() {
                if !matches!(b.edge_curve(b.fin(fin).edge), Some((Curve::Line(_), _))) {
                    return Err(Error::Unsupported("expected straight edges"));
                }
                ring.push(
                    b.fin_start_vertex(fin)
                        .ok_or(Error::Invalid("missing vertex"))?
                        .index(),
                );
            }
            if ring.len() < 3 {
                return Err(Error::Invalid("degenerate face"));
            }
            shell.faces.push(ring);
        }
        Ok(shell)
    }
    pub fn volume(&self) -> f64 {
        let o = self.points[0];
        self.faces
            .iter()
            .map(|f| {
                let a = self.points[f[0]] - o;
                f[1..]
                    .windows(2)
                    .map(|w| a.dot((self.points[w[0]] - o).cross(self.points[w[1]] - o)))
                    .sum::<f64>()
            })
            .sum::<f64>()
            / 6.
    }
    pub fn build(&self) -> Result<Body> {
        self.build_with_void(None)
    }
    pub fn build_with_void(&self, cavity: Option<Self>) -> Result<Body> {
        let mut b = Body::new(BodyKind::Solid);
        b.set_resolution(self.size, self.linear)
            .map_err(|_| Error::Invalid("resolution"))?;
        let outside = b.add_shell(b.exterior());
        let r = b.add_region(true);
        let inside = b.add_shell(r);
        self.append(&mut b, outside, inside)?;
        let mut volume = self.volume();
        if let Some(mut inner) = cavity {
            volume -= inner.volume();
            let void = b.add_region(false);
            let air = b.add_shell(void);
            let material = b.add_shell(r);
            for ring in &mut inner.faces {
                ring.reverse();
            }
            inner.append(&mut b, air, material)?;
        }
        checked(&b)?;
        if volume <= self.linear.powi(3) {
            return Err(Error::Invalid("inverted or collapsed shell"));
        }
        Ok(b)
    }
    fn append(&self, b: &mut Body, outside: ShellId, inside: ShellId) -> Result<()> {
        let mut vertices = BTreeMap::new();
        let mut edges = BTreeMap::new();
        for face in &self.faces {
            if face.len() < 3 || face.iter().copied().collect::<BTreeSet<_>>().len() != face.len() {
                return Err(Error::Invalid("non-simple face"));
            }
            let origin = self.points[face[0]];
            let pairs = || {
                face.iter()
                    .copied()
                    .zip(face.iter().cycle().skip(1).copied())
            };
            let area = pairs().fold(Vec3::ZERO, |sum, (i, j)| {
                sum + (self.points[i] - origin).cross(self.points[j] - origin)
            });
            let n = area.normalized().ok_or(Error::Invalid("zero area"))?;
            let x = n.any_perpendicular().ok_or(Error::Invalid("plane frame"))?;
            let plane = Plane::new(origin, n, x).map_err(|_| Error::Invalid("face plane"))?;
            let s = b.add_surface(Surface::Plane(plane), Sense::Positive);
            let f = b.add_face(Some(s), Sense::Positive, outside, inside);
            let mut uses = Vec::new();
            for (i, j) in pairs() {
                let (a, z) = (self.points[i], self.points[j]);
                if !a.is_finite()
                    || (a - origin).dot(n).abs() > self.linear
                    || a.distance(z) <= self.linear
                {
                    return Err(Error::Invalid("nonplanar or short edge"));
                }
                for id in [i, j] {
                    vertices.entry(id).or_insert_with(|| {
                        let p = b.add_point(self.points[id]);
                        b.add_vertex(p)
                    });
                }
                let key = (i.min(j), i.max(j));
                let (edge, start) = if let Some(&entry) = edges.get(&key) {
                    entry
                } else {
                    let line = Line::through(a, z).ok_or(Error::Invalid("line"))?;
                    let c = b.add_curve(Curve::Line(line), Sense::Positive);
                    let e = b.add_edge(Some([vertices[&i], vertices[&j]]), Some(c));
                    edges.insert(key, (e, i));
                    (e, i)
                };
                uses.push((
                    edge,
                    if start == i {
                        Sense::Positive
                    } else {
                        Sense::Negative
                    },
                ));
            }
            b.add_loop(f, &uses).map_err(|_| Error::Invalid("loop"))?;
        }
        Ok(())
    }
}

pub fn signed_volume(body: &Body) -> Result<f64> {
    Ok(Shell::read_boundaries(body)?.volume())
}
