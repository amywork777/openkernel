//! Optional helical classifications from XT pp. 43–44 and 70–73.
//! The B-spline is authoritative. Keep the source geometry alongside
//! each annotation so that edits cannot reattach stale fit claims.
use crate::{export, import, multipart, Error, Node, Part, Result};
use openkernel_geom::{NurbsCurve, NurbsSurface};
use openkernel_math::Vec3;
use openkernel_topo::{Body, Sense};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
enum Basis {
    Curve(NurbsCurve),
    Surface(NurbsSurface),
}

/// Descriptive data from the file, in model units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelixDescription {
    pub axis_origin: Vec3,
    pub axis: Vec3,
    pub right_handed: bool,
    /// Point at turn zero on a curve. On a surface the reference
    /// is its generating profile and this field is absent.
    pub reference: Option<Vec3>,
    pub turns: [f64; 2],
    pub pitch: f64,
    pub tolerance: f64,
}

/// An auxiliary form supplied by the source file. The fit accuracy is
/// the file's claim. The reader checks its structure, not the fit.
#[derive(Clone, Debug, PartialEq)]
pub struct HelixForm {
    id: u32,
    basis: Basis,
    data: Node,
    form: Node,
}
impl HelixForm {
    /// Body-local ID of the owning B-curve or B-surface.
    pub fn owner(&self) -> u32 {
        self.id
    }

    pub fn description(&self) -> HelixDescription {
        let reference = match self.form {
            Node::HelixCurve { point, .. } => Some(point.into()),
            _ => None,
        };
        match self.form {
            Node::HelixCurve {
                origin,
                axis,
                hand,
                low,
                high,
                pitch,
                tolerance,
                ..
            }
            | Node::HelixSurface {
                origin,
                axis,
                hand,
                low,
                high,
                pitch,
                tolerance,
                ..
            } => HelixDescription {
                axis_origin: origin.into(),
                axis: axis.into(),
                right_handed: hand == Sense::Positive,
                reference,
                turns: [low, high],
                pitch,
                tolerance,
            },
            _ => unreachable!(),
        }
    }
}

fn owners(p: &Part) -> BTreeMap<u32, (u32, u32)> {
    p.nodes
        .iter()
        .filter_map(|(&i, &node)| match node {
            Node::BCurve {
                id, data, owner, ..
            } if owner != 0 => Some((id, (i, data))),
            Node::BSurface { id, data, .. } => Some((id, (i, data))),
            _ => None,
        })
        .collect()
}

fn basis(p: &Part, i: u32) -> Result<Basis> {
    match p.node(i)? {
        Node::BCurve { nurbs, .. } => Ok(Basis::Curve(p.nurbs_curve(nurbs)?)),
        Node::BSurface { nurbs, data, .. } => Ok(Basis::Surface(p.nurbs_surface(nurbs, data)?)),
        _ => Err(Error::InvalidNode(
            i,
            "helix requires a B-curve or B-surface",
        )),
    }
}

/// Read each body with its optional helical classifications, ordered by
/// body-local owner ID. Private parameter curves have no body entity.
pub fn read_with_helices(input: &str) -> Result<Vec<(Body, Vec<HelixForm>)>> {
    Part::read_all(input)?
        .iter()
        .map(|p| {
            let b = import::plain(p)?;
            let mut forms = Vec::new();
            for (id, (i, d)) in owners(p) {
                if d == 0 {
                    continue;
                }
                let mut data = p.node(d)?;
                let index = match &mut data {
                    Node::CurveData { analytic, .. } | Node::SurfaceData { analytic, .. } => {
                        std::mem::take(analytic)
                    }
                    _ => return Err(Error::InvalidNode(d, "invalid spline data")),
                };
                if index != 0 {
                    forms.push(HelixForm {
                        id,
                        basis: basis(p, i)?,
                        data,
                        form: p.node(index)?,
                    });
                }
            }
            if forms.len()
                != p.nodes
                    .values()
                    .filter(|n| matches!(n, Node::HelixCurve { .. } | Node::HelixSurface { .. }))
                    .count()
            {
                return Err(Error::Unsupported(
                    "private helical form requires rewrite_text",
                ));
            }
            Ok((b, forms))
        })
        .collect()
}

fn attach(body: &Body, forms: &[HelixForm]) -> Result<Part> {
    let mut p = export::checked_part(body)?;
    let mut ids = owners(&p);
    let mut last = *p.nodes.keys().chain(p.arrays.keys()).max().unwrap();
    for h in forms {
        let Some((i, 0)) = ids.remove(&h.id) else {
            return Err(Error::Unsupported("missing or repeated helix owner"));
        };
        if basis(&p, i)? != h.basis {
            return Err(Error::Unsupported("helical spline changed"));
        }
        last = last
            .checked_add(2)
            .ok_or(Error::Unsupported("too many helix records"))?;
        let mut data = h.data;
        match &mut data {
            Node::CurveData { analytic, .. } | Node::SurfaceData { analytic, .. } => {
                *analytic = last
            }
            _ => unreachable!(),
        }
        match p.nodes.get_mut(&i) {
            Some(Node::BCurve { data, .. } | Node::BSurface { data, .. }) => *data = last - 1,
            _ => unreachable!(),
        }
        p.nodes.insert(last - 1, data);
        p.nodes.insert(last, h.form);
    }
    Ok(p)
}

/// Reattach previously read forms to unchanged splines. Omit a form
/// after editing its geometry, even if the node ID did not change.
pub fn write_with_helices(bodies: &[(&Body, &[HelixForm])]) -> Result<String> {
    match bodies {
        [] => Err(Error::Unsupported("empty part array")),
        [(body, forms)] => attach(body, forms)?.write(),
        _ => multipart::write(bodies.iter().map(|(b, h)| attach(b, h))),
    }
}
