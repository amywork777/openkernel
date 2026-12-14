//! Comparing two bodies entity by entity, for round-trip tests.

use crate::attribute::{AttributeDef, Owner, OwnerKind};
use crate::body::Body;
use crate::entity::*;
use crate::id::NodeId;
use openkernel_geom::{Curve, Surface};
use openkernel_math::{tol, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The first difference [`compare`] found between two bodies.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    /// The class of the entity that differs, for example `"face"`, or
    /// `"body"` for a property of the body itself.
    pub class: &'static str,
    /// The node-id of the entity that differs, when there is one.
    pub node_id: Option<NodeId>,
    /// What differs, for people.
    pub detail: String,
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.node_id {
            Some(node_id) => write!(f, "{} {node_id}: {}", self.class, self.detail),
            None => write!(f, "{}: {}", self.class, self.detail),
        }
    }
}

impl std::error::Error for Difference {}

/// Checks that two bodies are the same model, to the linear resolution.
///
/// See [`compare_with`].
pub fn compare(a: &Body, b: &Body) -> Result<(), Difference> {
    compare_with(a, b, tol::LINEAR)
}

/// Checks that two bodies are the same model.
///
/// Entities are matched by node-id, so this suits a body and its copy after
/// transmission. Topology must match exactly, where the start of a ring of
/// fins and the order of unordered sets (the shells of a region, the faces
/// of a shell, the loops of a face) do not count. Every real number (a
/// coordinate, a radius, a component of a direction, a knot, a weight, a
/// tolerance, the resolution) must match to within `tolerance`.
///
/// Attribute definitions are matched by name and must be equal. Attributes
/// and groups are matched by node-id and must have the same owners, field
/// values and members.
///
/// Both bodies must have unique node-ids and no dangling references, which
/// [`check`](crate::check) establishes.
pub fn compare_with(a: &Body, b: &Body, tolerance: f64) -> Result<(), Difference> {
    let body = |detail: String| Difference {
        class: "body",
        node_id: None,
        detail,
    };
    if a.kind() != b.kind() {
        return Err(body(format!(
            "kinds differ: {:?} and {:?}",
            a.kind(),
            b.kind()
        )));
    }
    if !close(a.res_size(), b.res_size(), tolerance)
        || !close(a.res_linear(), b.res_linear(), tolerance)
    {
        return Err(body("size box or linear resolution differ".into()));
    }
    let (va, vb) = (View { body: a }, View { body: b });
    if va.region(a.exterior()).0 != vb.region(b.exterior()).0 {
        return Err(body("exterior regions have different node-ids".into()));
    }
    same("region", va.regions()?, vb.regions()?, |x, y| x == y)?;
    same("shell", va.shells()?, vb.shells()?, |x, y| x == y)?;
    same("face", va.faces()?, vb.faces()?, |x, y| x == y)?;
    same("loop", va.loops()?, vb.loops()?, |x, y| x == y)?;
    same("edge", va.edges()?, vb.edges()?, |x, y| {
        x.0 == y.0 && close_option(x.1, y.1, tolerance)
    })?;
    same("vertex", va.vertices()?, vb.vertices()?, |x, y| {
        x.0 == y.0 && close_option(x.1, y.1, tolerance)
    })?;
    let near = |x: &Numbers, y: &Numbers| x.near(y, tolerance);
    same("point", va.points()?, vb.points()?, near)?;
    same("curve", va.curves()?, vb.curves()?, near)?;
    same("surface", va.surfaces()?, vb.surfaces()?, near)?;
    notes(a, b, tolerance)
}

/// Where an attribute hangs or what a group holds, in terms that survive
/// transmission: the class and node-id, and for a fin its edge, loop and sense.
type NoteKey = (OwnerKind, u32, u32, bool);

fn note_key(body: &Body, owner: Owner) -> NoteKey {
    let id = |entity: EntityRef| body.node_id(entity).map_or(0, NodeId::get);
    match owner {
        Owner::Body => (owner.kind(), 0, 0, false),
        Owner::Group(group) => (owner.kind(), body.group(group).node_id.get(), 0, false),
        Owner::Entity(EntityRef::Fin(fin)) => {
            let fin = body.fin(fin);
            (
                owner.kind(),
                id(fin.edge.into()),
                id(fin.loop_id.into()),
                fin.sense.is_positive(),
            )
        }
        Owner::Entity(entity) => (owner.kind(), id(entity), 0, false),
    }
}

/// Compares attribute definitions, attributes and groups.
fn notes(a: &Body, b: &Body, tolerance: f64) -> Result<(), Difference> {
    let defs = |body: &Body| -> BTreeMap<String, AttributeDef> {
        (body.attribute_defs())
            .map(|id| body.attribute_def(id).clone())
            .map(|def| (def.name.clone(), def))
            .collect()
    };
    let (da, db) = (defs(a), defs(b));
    if let Some(name) = (da.iter().find(|&(name, def)| db.get(name) != Some(def)))
        .or_else(|| db.iter().find(|&(name, _)| !da.contains_key(name)))
        .map(|(name, _)| name)
    {
        return Err(Difference {
            class: "attribute definition",
            node_id: None,
            detail: format!("{name} is missing from one body or differs"),
        });
    }
    let attributes = |body: &Body| {
        table(
            "attribute",
            body.attributes().map(|id| {
                let attribute = body.attribute(id);
                let name = body.attribute_def(attribute.def).name.clone();
                let entry = (
                    name,
                    note_key(body, attribute.owner),
                    attribute.fields.clone(),
                );
                (attribute.node_id, entry)
            }),
        )
    };
    same("attribute", attributes(a)?, attributes(b)?, |x, y| {
        x.0 == y.0
            && x.1 == y.1
            && x.2.len() == y.2.len()
            && x.2.iter().zip(&y.2).all(|(p, q)| p.near(q, tolerance))
    })?;
    let groups = |body: &Body| {
        table(
            "group",
            body.groups().map(|id| {
                let group = body.group(id);
                let members: BTreeSet<NoteKey> = (group.members.iter())
                    .map(|&member| note_key(body, Owner::Entity(member)))
                    .collect();
                (group.node_id, (group.kind, members))
            }),
        )
    };
    same("group", groups(a)?, groups(b)?, |x, y| x == y)
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn close_option(a: Option<f64>, b: Option<f64>, tolerance: f64) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => close(a, b, tolerance),
        _ => false,
    }
}

type Table<S> = BTreeMap<NodeId, S>;

/// Requires two tables to have the same node-ids and matching entries.
fn same<S: fmt::Debug>(
    class: &'static str,
    a: Table<S>,
    b: Table<S>,
    matches: impl Fn(&S, &S) -> bool,
) -> Result<(), Difference> {
    for (&node_id, in_a) in &a {
        let Some(in_b) = b.get(&node_id) else {
            return Err(Difference {
                class,
                node_id: Some(node_id),
                detail: "is only in the first body".into(),
            });
        };
        if !matches(in_a, in_b) {
            let detail = format!("differs: {in_a:?} in the first body, {in_b:?} in the second");
            return Err(Difference {
                class,
                node_id: Some(node_id),
                detail,
            });
        }
    }
    match b.keys().find(|node_id| !a.contains_key(node_id)) {
        Some(&node_id) => Err(Difference {
            class,
            node_id: Some(node_id),
            detail: "is only in the second body".into(),
        }),
        None => Ok(()),
    }
}

fn table<S>(
    class: &'static str,
    entries: impl Iterator<Item = (NodeId, S)>,
) -> Result<Table<S>, Difference> {
    let mut out = Table::new();
    for (node_id, entry) in entries {
        if out.insert(node_id, entry).is_some() {
            return Err(Difference {
                class,
                node_id: Some(node_id),
                detail: "node-id is used twice in one body".into(),
            });
        }
    }
    Ok(out)
}

/// A ring of items written starting from its smallest rotation, so that two
/// rings that differ only in where they start compare equal.
fn canonical_ring<T: Ord + Clone>(ring: &[T]) -> Vec<T> {
    let rotations = (0..ring.len()).map(|k| {
        ring[k..]
            .iter()
            .chain(&ring[..k])
            .cloned()
            .collect::<Vec<T>>()
    });
    rotations.min().unwrap_or_default()
}

/// The real numbers of a piece of geometry, with the discrete facts that
/// must match exactly.
#[derive(Debug, PartialEq)]
struct Numbers {
    exact: (Option<Sense>, &'static str, Vec<i64>),
    reals: Vec<f64>,
}

impl Numbers {
    fn near(&self, other: &Numbers, tolerance: f64) -> bool {
        self.exact == other.exact
            && self.reals.len() == other.reals.len()
            && self
                .reals
                .iter()
                .zip(&other.reals)
                .all(|(&a, &b)| close(a, b, tolerance))
    }
}

fn reals<const N: usize>(vectors: [Vec3; N], scalars: &[f64]) -> Vec<f64> {
    vectors
        .iter()
        .flat_map(|v| v.to_array())
        .chain(scalars.iter().copied())
        .collect()
}

fn curve_numbers(sense: Sense, def: &CurveDef) -> Numbers {
    let (kind, exact, reals) = match def.as_basic() {
        Some(curve) => curve_parts(curve),
        None => ("unknown curve", vec![], vec![]),
    };
    Numbers {
        exact: (Some(sense), kind, exact),
        reals,
    }
}

/// The kind of a curve, its discrete facts and its real numbers, with
/// those of the geometry it is built on after its own.
fn curve_parts(curve: &Curve) -> (&'static str, Vec<i64>, Vec<f64>) {
    match Some(curve) {
        Some(Curve::Line(c)) => ("line", vec![], reals([c.point, c.direction], &[])),
        Some(Curve::Circle(c)) => (
            "circle",
            vec![],
            reals([c.centre, c.normal, c.x_axis], &[c.radius]),
        ),
        Some(Curve::Ellipse(c)) => (
            "ellipse",
            vec![],
            reals(
                [c.centre, c.normal, c.x_axis],
                &[c.major_radius, c.minor_radius],
            ),
        ),
        Some(Curve::Nurbs(c)) => {
            let (dim, vertices) = c.to_homogeneous();
            let exact = vec![
                c.degree() as i64,
                dim as i64,
                c.points().len() as i64,
                c.is_periodic() as i64,
            ];
            (
                "nurbs curve",
                exact,
                [c.knots().as_slice(), &vertices].concat(),
            )
        }
        Some(Curve::Trimmed(c)) => {
            let (_, mut exact, mut reals) = curve_parts(c.basis());
            exact.push(c.basis().range().periodic as i64);
            reals.extend([c.interval().low, c.interval().high]);
            ("trimmed curve", exact, reals)
        }
        Some(Curve::Sp(c)) => {
            let (_, mut exact, mut reals) = curve_parts(&Curve::Nurbs(c.uv_curve().clone()));
            let (_, more, numbers) = surface_parts(c.surface());
            exact.extend(more);
            reals.extend(numbers);
            ("sp-curve", exact, reals)
        }
        _ => ("unknown curve", vec![], vec![]),
    }
}

fn surface_numbers(sense: Sense, def: &SurfaceDef) -> Numbers {
    let (kind, exact, reals) = match def.as_basic() {
        Some(surface) => surface_parts(surface),
        None => ("unknown surface", vec![], vec![]),
    };
    Numbers {
        exact: (Some(sense), kind, exact),
        reals,
    }
}

/// The kind of a surface, its discrete facts and its real numbers.
fn surface_parts(surface: &Surface) -> (&'static str, Vec<i64>, Vec<f64>) {
    match Some(surface) {
        Some(Surface::Plane(s)) => ("plane", vec![], reals([s.point, s.normal, s.x_axis], &[])),
        Some(Surface::Cylinder(s)) => (
            "cylinder",
            vec![],
            reals([s.point, s.axis, s.x_axis], &[s.radius]),
        ),
        Some(Surface::Cone(s)) => (
            "cone",
            vec![],
            reals(
                [s.point, s.axis, s.x_axis],
                &[s.radius, s.sin_half_angle, s.cos_half_angle],
            ),
        ),
        Some(Surface::Sphere(s)) => (
            "sphere",
            vec![],
            reals([s.centre, s.axis, s.x_axis], &[s.radius]),
        ),
        Some(Surface::Torus(s)) => (
            "torus",
            vec![],
            reals(
                [s.centre, s.axis, s.x_axis],
                &[s.major_radius, s.minor_radius],
            ),
        ),
        Some(Surface::Nurbs(s)) => {
            let (dim, vertices) = s.to_homogeneous();
            let ((nu, nv), (pu, pv)) = (s.counts(), s.is_periodic());
            let exact = vec![
                s.u_degree() as i64,
                s.v_degree() as i64,
                dim as i64,
                nu as i64,
                nv as i64,
                pu as i64,
                pv as i64,
            ];
            (
                "nurbs surface",
                exact,
                [s.u_knots().as_slice(), s.v_knots().as_slice(), &vertices].concat(),
            )
        }
        _ => ("unknown surface", vec![], vec![]),
    }
}

/// A fin as its edge's node-id, its sense and its curve's node-id.
type FinUse = (NodeId, bool, Option<NodeId>);

#[derive(Debug, PartialEq)]
enum LoopSignature {
    Vertex(NodeId),
    Fins(Vec<FinUse>),
}

type RegionSignature = (bool, BTreeSet<NodeId>);
type ShellSignature = (
    NodeId,
    BTreeSet<(NodeId, Side)>,
    BTreeSet<NodeId>,
    Option<NodeId>,
);
type FaceSignature = (BTreeSet<NodeId>, Option<NodeId>, Sense, NodeId, NodeId);
/// Ends, curve, and the ring of fins as (loop node-id, sense).
type EdgeSignature = (
    (Option<[NodeId; 2]>, Option<NodeId>, Vec<(NodeId, bool)>),
    Option<f64>,
);

/// A body seen through node-ids instead of ids.
struct View<'a> {
    body: &'a Body,
}

impl View<'_> {
    fn region(&self, id: RegionId) -> (NodeId, RegionSignature) {
        let region = self.body.region(id);
        (
            region.node_id,
            (
                region.solid,
                region
                    .shells
                    .iter()
                    .map(|&s| self.body.shell(s).node_id)
                    .collect(),
            ),
        )
    }

    fn regions(&self) -> Result<Table<RegionSignature>, Difference> {
        table("region", self.body.region_ids().map(|id| self.region(id)))
    }

    fn shells(&self) -> Result<Table<ShellSignature>, Difference> {
        let body = self.body;
        table(
            "shell",
            body.shells().map(|id| {
                let shell = body.shell(id);
                let faces = shell
                    .faces
                    .iter()
                    .map(|u| (body.face(u.face).node_id, u.side))
                    .collect();
                let wire_edges = shell
                    .wire_edges
                    .iter()
                    .map(|&e| body.edge(e).node_id)
                    .collect();
                let vertex = shell.vertex.map(|v| body.vertex(v).node_id);
                (
                    shell.node_id,
                    (body.region(shell.region).node_id, faces, wire_edges, vertex),
                )
            }),
        )
    }

    fn faces(&self) -> Result<Table<FaceSignature>, Difference> {
        let body = self.body;
        table(
            "face",
            body.faces().map(|id| {
                let face = body.face(id);
                let loops = face.loops.iter().map(|&l| body.loop_(l).node_id).collect();
                let surface = face.surface.map(|s| body.surface(s).node_id);
                let (front, back) = (
                    body.shell(face.front_shell).node_id,
                    body.shell(face.back_shell).node_id,
                );
                (face.node_id, (loops, surface, face.sense, front, back))
            }),
        )
    }

    fn loops(&self) -> Result<Table<(NodeId, LoopSignature)>, Difference> {
        let body = self.body;
        table(
            "loop",
            body.loops().map(|id| {
                let loop_ = body.loop_(id);
                let boundary = match &loop_.boundary {
                    LoopBoundary::Vertex(v) => LoopSignature::Vertex(body.vertex(*v).node_id),
                    LoopBoundary::Fins(fins) => {
                        let uses: Vec<FinUse> = fins
                            .iter()
                            .map(|&f| {
                                let fin = body.fin(f);
                                let curve = fin.curve.map(|c| body.curve(c).node_id);
                                (body.edge(fin.edge).node_id, fin.sense.is_positive(), curve)
                            })
                            .collect();
                        LoopSignature::Fins(canonical_ring(&uses))
                    }
                };
                (loop_.node_id, (body.face(loop_.face).node_id, boundary))
            }),
        )
    }

    fn edges(&self) -> Result<Table<EdgeSignature>, Difference> {
        let body = self.body;
        table(
            "edge",
            body.edges().map(|id| {
                let edge = body.edge(id);
                let ends = edge.ends.map(|ends| ends.map(|v| body.vertex(v).node_id));
                let curve = edge.curve.map(|c| body.curve(c).node_id);
                let ring: Vec<(NodeId, bool)> = edge
                    .fins
                    .iter()
                    .map(|&f| {
                        (
                            body.loop_(body.fin(f).loop_id).node_id,
                            body.fin(f).sense.is_positive(),
                        )
                    })
                    .collect();
                (
                    edge.node_id,
                    ((ends, curve, canonical_ring(&ring)), edge.tolerance),
                )
            }),
        )
    }

    fn vertices(&self) -> Result<Table<(NodeId, Option<f64>)>, Difference> {
        let body = self.body;
        table(
            "vertex",
            body.vertices().map(|id| {
                let vertex = body.vertex(id);
                (
                    vertex.node_id,
                    (body.point(vertex.point).node_id, vertex.tolerance),
                )
            }),
        )
    }

    fn points(&self) -> Result<Table<Numbers>, Difference> {
        table(
            "point",
            self.body.points().map(|id| {
                let point = self.body.point(id);
                (
                    point.node_id,
                    Numbers {
                        exact: (None, "point", vec![]),
                        reals: point.position.to_array().to_vec(),
                    },
                )
            }),
        )
    }

    fn curves(&self) -> Result<Table<Numbers>, Difference> {
        table(
            "curve",
            self.body.curves().map(|id| {
                let curve = self.body.curve(id);
                (curve.node_id, curve_numbers(curve.sense, &curve.def))
            }),
        )
    }

    fn surfaces(&self) -> Result<Table<Numbers>, Difference> {
        table(
            "surface",
            self.body.surfaces().map(|id| {
                let surface = self.body.surface(id);
                (
                    surface.node_id,
                    surface_numbers(surface.sense, &surface.def),
                )
            }),
        )
    }
}
