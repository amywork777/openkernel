//! Boolean operations on solids: union, intersection and subtraction.
//!
//! The two bodies are arranged against each other: their faces are cut
//! along the curves where the bodies' boundaries meet. Each part of a face
//! is then wholly inside the other body, wholly outside it or on its
//! boundary, and the operation is a choice of parts:
//!
//! | | parts of the first body | parts of the second |
//! |---|---|---|
//! | unite | outside, or shared with normals agreeing | outside |
//! | intersect | inside, or shared with normals agreeing | inside |
//! | subtract | outside, or shared with normals opposed | inside, reversed |
//!
//! The chosen parts are sewn into a new body along the pieces of edge
//! they share. Neither input is changed.

mod arrange;
mod compat;
mod general;
pub use compat::{BooleanMode, MeasurementError, Measurements, MeshMeasurementModel};
pub(crate) mod prepare;
mod sheets;
mod spherical;
pub(crate) use sheets::imprint_sheet;
mod table;
mod trace;

use arrange::{arrange, Arrangement, Use};
use openkernel_geom::{Curve, IntersectError, Line, SpCurve, Surface, TrimmedCurve};
use openkernel_math::{tol, Interval, Point3, Vec3};
use openkernel_topo::{
    check, Action, AttributeDefId, AttributeId, Body, BodyKind, EdgeId, EntityRef, Event, FaceId,
    Owner, Sense, VertexId,
};
use prepare::{Containment, Prepared, Where};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use trace::{group_loops, trace_loops};

/// Which boolean operation to perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BooleanOp {
    /// Everything in either body.
    Unite,
    /// Everything in both bodies.
    Intersect,
    /// Everything in the first body and not in the second.
    Subtract,
}

/// Settings for a boolean operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BooleanOptions {
    /// Points closer together than this are the same point.
    pub tolerance: f64,
    /// Whether to run the checker over the result and refuse it if any
    /// fault is found. On unless turned off.
    pub check: bool,
}

impl Default for BooleanOptions {
    fn default() -> BooleanOptions {
        BooleanOptions {
            tolerance: tol::LINEAR,
            check: true,
        }
    }
}

/// Why a boolean operation failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BooleanError {
    /// A body is not an outward-oriented volume boundary with faces.
    NotSolid,
    /// A face has no surface or an edge no curve of its own.
    MissingGeometry,
    /// A face runs off to infinity.
    Unbounded,
    /// Two surfaces could not be intersected.
    Intersection(IntersectError),
    /// A part of a face could not be placed inside or outside the other body.
    Unclassified,
    /// The pieces of edge on a face do not close into loops.
    Tangled,
    /// The bodies meet in a way that is not handled yet.
    Unsupported(&'static str),
    /// The result has no volume: nothing is left.
    Empty,
    /// The result failed the checker, with this many faults. This happens
    /// when the bodies overlap by only a few times the tolerance.
    Invalid(usize),
}

impl fmt::Display for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BooleanError::NotSolid => write!(f, "a body is not a solid with faces"),
            BooleanError::MissingGeometry => write!(f, "a face or edge has no geometry of its own"),
            BooleanError::Unbounded => write!(f, "a face is unbounded"),
            BooleanError::Intersection(e) => write!(f, "surfaces could not be intersected: {e}"),
            BooleanError::Unclassified => {
                write!(
                    f,
                    "part of a face is neither inside nor outside the other body"
                )
            }
            BooleanError::Tangled => write!(f, "the cut edges of a face do not close into loops"),
            BooleanError::Unsupported(what) => write!(f, "not handled yet: {what}"),
            BooleanError::Empty => write!(f, "the result is empty"),
            BooleanError::Invalid(faults) => {
                write!(f, "the result has {faults} faults and was not returned")
            }
        }
    }
}

impl std::error::Error for BooleanError {}

/// Where a part of a face is relative to the other body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Inside,
    Outside,
    /// On a face of the other body whose normal agrees.
    OnSame,
    /// On a face of the other body whose normal is opposed.
    OnOpposite,
}

/// A part of a face of one of the bodies.
struct Part {
    body: usize,
    face: usize,
    loops: Vec<Vec<Use>>,
    isolated: Vec<usize>,
    /// A point strictly inside and how far it is from the boundary.
    sample: Option<(Point3, f64)>,
    class: Option<Class>,
}

/// A face of the result.
struct NewFace {
    body: usize,
    face: usize,
    /// Whether it faces the other way from the face it came from.
    flip: bool,
    loops: Vec<Vec<Use>>,
    isolated: Vec<usize>,
}

/// The entities [`build`] made, by what they were made from.
struct Built {
    /// The face made for each new face, in order.
    faces: Vec<FaceId>,
    /// The edge made for each piece used.
    edges: Vec<Option<EdgeId>>,
    /// The vertex made for each vertex of the arrangement used.
    vertices: Vec<Option<VertexId>>,
}

/// Which regions the two sides of each connected set of faces look into.
struct Plan {
    /// Whether each region is solid. The first is the exterior.
    regions: Vec<bool>,
    general: Option<general::Shells>,
    /// For each set, the region in front of its faces and the one behind.
    sides: Vec<(usize, usize)>,
}

/// Everything in either body. Exact zero-volume contacts may return several
/// independently closed material regions in one body. Their boundaries touch
/// geometrically without a shared edge. A contact that pinches one material
/// region is represented by a General body with shared non-manifold topology.
pub fn unite(a: &Body, b: &Body) -> Result<Body, BooleanError> {
    boolean(a, b, BooleanOp::Unite, &BooleanOptions::default())
}

/// Everything in both bodies.
pub fn intersect(a: &Body, b: &Body) -> Result<Body, BooleanError> {
    boolean(a, b, BooleanOp::Intersect, &BooleanOptions::default())
}

/// Everything in `a` and not in `b`.
pub fn subtract(a: &Body, b: &Body) -> Result<Body, BooleanError> {
    boolean(a, b, BooleanOp::Subtract, &BooleanOptions::default())
}

/// Apply the same operation to a sequence of tools. The stock is used
/// once, after combining the tools in a balanced tree. Subtract removes
/// the union of all tools, so an overlap is removed only once. Intersect
/// retains the common material of all inputs. An empty list is a no-op.
///
/// Intermediate results must be representable solids. Changing grouping
/// can change tolerance decisions and the order of attribute transfers.
pub fn boolean_many(
    stock: &Body,
    tools: &[Body],
    op: BooleanOp,
    options: &BooleanOptions,
) -> Result<Body, BooleanError> {
    BooleanMode::Exact.apply_many(stock, tools, op, options)
}

impl BooleanMode {
    /// Balanced multi-tool operation with one policy for the full tree.
    pub fn apply_many(
        self,
        stock: &Body,
        tools: &[Body],
        op: BooleanOp,
        options: &BooleanOptions,
    ) -> Result<Body, BooleanError> {
        use std::borrow::Cow;
        fn reduce<'a>(
            mode: BooleanMode,
            tools: &'a [Body],
            op: BooleanOp,
            options: &BooleanOptions,
        ) -> Result<Cow<'a, Body>, BooleanError> {
            if let [one] = tools {
                return Ok(Cow::Borrowed(one));
            }
            let (left, right) = tools.split_at(tools.len() / 2);
            let a = reduce(mode, left, op, options)?;
            let b = reduce(mode, right, op, options)?;
            mode.apply(&a, &b, op, options).map(Cow::Owned)
        }
        if tools.is_empty() {
            if !stock.is_volume_boundary() || stock.faces().next().is_none() {
                return Err(BooleanError::NotSolid);
            }
            return Ok(stock.clone());
        }
        if self == Self::ParasolidCompat && op == BooleanOp::Subtract {
            if let Some(body) = compat::slots(stock, tools, options) {
                return Ok(body);
            }
        }
        let combine = match op {
            BooleanOp::Subtract => BooleanOp::Unite,
            other => other,
        };
        let tool = reduce(self, tools, combine, options)?;
        self.apply(stock, &tool, op, options)
    }
}

/// Combines two solids into a new one.
pub fn boolean(
    a: &Body,
    b: &Body,
    op: BooleanOp,
    options: &BooleanOptions,
) -> Result<Body, BooleanError> {
    let tolerance = options.tolerance;
    if !(tolerance.is_finite() && tolerance > 0.0) {
        return Err(BooleanError::Unsupported(
            "a tolerance that is not positive",
        ));
    }
    if !a.is_volume_boundary() || !b.is_volume_boundary() {
        return Err(BooleanError::NotSolid);
    }
    // Exact operand identity needs no intersection classification, including
    // at a non-manifold contact where a generic interior probe is singular.
    if openkernel_topo::compare(a, b).is_ok() {
        if options.check {
            let faults = check(a).len();
            if faults != 0 {
                return Err(BooleanError::Invalid(faults));
            }
        }
        return if op == BooleanOp::Subtract {
            Err(BooleanError::Empty)
        } else {
            Ok(a.clone())
        };
    }
    let prepared = Prepared::pair(a, b, tolerance)?;
    let bodies = [&prepared[0], &prepared[1]];
    let ordinary = boolean_prepared(bodies, tolerance, op, options.check, false);
    match ordinary {
        Err(BooleanError::Unsupported("tangent union pinches a single material region"))
        | Err(BooleanError::Unsupported("four sheets meeting along a contact curve")) => {
            boolean_prepared(bodies, tolerance, op, options.check, true)
        }
        other => other,
    }
}

fn boolean_prepared(
    bodies: [&Prepared; 2],
    tolerance: f64,
    op: BooleanOp,
    checked: bool,
    general: bool,
) -> Result<Body, BooleanError> {
    let arrangement = arrange(bodies, tolerance, Some(op), general)?;

    let mut parts = split(&arrangement, bodies, tolerance)?;
    classify(&arrangement, bodies, &mut parts, tolerance)?;
    let faces = choose(&arrangement, bodies, &parts, op, tolerance)?;
    if faces.is_empty() {
        return Err(BooleanError::Empty);
    }
    assemble(&arrangement, bodies, &faces, tolerance, checked)
}

/// A copy of the first solid with its faces cut along the curves in which
/// the faces of the second cross them, and along the edges of the second
/// that lie in them. The shape does not change: a face that the second
/// body passes through becomes two or more faces on the same surface,
/// and one it only reaches the edge of, or misses, stays as it was.
///
/// The second body is a tool and nothing of it is in the result. Where
/// one of its faces lies on a face of the first, the outline of the one
/// is drawn on the other.
pub fn imprint(a: &Body, b: &Body) -> Result<Body, BooleanError> {
    let options = BooleanOptions::default();
    let tolerance = options.tolerance;
    if !a.is_volume_boundary() || !b.is_volume_boundary() {
        return Err(BooleanError::NotSolid);
    }
    let prepared = Prepared::pair(a, b, tolerance)?;
    let bodies = [&prepared[0], &prepared[1]];
    let arrangement = arrange(bodies, tolerance, None, false)?;
    // Every part of every face of the first body, as it faces now.
    let faces: Vec<NewFace> = split(&arrangement, bodies, tolerance)?
        .into_iter()
        .filter(|part| part.body == 0)
        .map(|part| NewFace {
            body: 0,
            face: part.face,
            flip: false,
            loops: part.loops,
            isolated: part.isolated,
        })
        .collect();
    assemble(&arrangement, bodies, &faces, tolerance, options.check)
}

/// Makes a body of chosen faces: builds it, puts each connected set of
/// faces round the right region, carries attributes over and checks it.
fn assemble(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    faces: &[NewFace],
    tolerance: f64,
    checked: bool,
) -> Result<Body, BooleanError> {
    // Faces that share a piece of edge bound the same lump or hollow.
    let mut sets = Sets::new(faces.len());
    let mut owner = vec![usize::MAX; arrangement.pieces.len()];
    for (i, face) in faces.iter().enumerate() {
        for used in face.loops.iter().flatten() {
            match owner[used.piece] {
                usize::MAX => owner[used.piece] = i,
                j => sets.join(i, j),
            }
        }
    }
    let (set_of, count) = sets.numbered();
    let mut plan = Plan {
        regions: vec![false, true],
        general: None,
        sides: vec![(0, 1); count],
    };
    let (mut body, mut built) = build(arrangement, bodies, faces, &set_of, &plan)?;
    let faults = check(&body);
    let nonmanifold = faults.iter().any(|f| {
        matches!(
            f.code,
            openkernel_topo::FaultCode::EdgeNotManifold
                | openkernel_topo::FaultCode::VertexNotManifold
        )
    });
    if nonmanifold {
        plan = general::plan(&mut body, arrangement, bodies, faces, tolerance)?;
        (body, built) = build(arrangement, bodies, faces, &set_of, &plan)?;
        general::order_edges(&mut body)?;
    } else if count > 1 {
        plan = nest(arrangement, bodies, faces, &set_of, count, &body, tolerance)?;
        (body, built) = build(arrangement, bodies, faces, &set_of, &plan)?;
    }
    if !arrangement.contacts.is_empty() {
        // Coalescing coincident faces can choose either operand as the
        // representative. Follow that provenance when checking which
        // material regions retain the two sides of a contact.
        let offset = bodies[0].faces.len();
        let mut sources = Sets::new(offset + bodies[1].faces.len());
        for (a, partners) in arrangement.coincident[0].iter().enumerate() {
            for &(b, _) in partners {
                sources.join(a, offset + b);
            }
        }
        let mut regions: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (i, face) in faces.iter().enumerate() {
            let source = sources.root(face.face + if face.body == 0 { 0 } else { offset });
            regions.entry(source).or_default().insert(
                plan.general
                    .as_ref()
                    .map_or_else(|| plan.sides[set_of[i]].1, |g| g.regions[g.faces[i].1]),
            );
        }
        for &[a, b] in &arrangement.contacts {
            if let (Some(left), Some(right)) = (
                regions.get(&sources.root(a)),
                regions.get(&sources.root(offset + b)),
            ) {
                if !left.is_disjoint(right) {
                    return Err(BooleanError::Unsupported(
                        "tangent union pinches a single material region",
                    ));
                }
            }
        }
    }
    keep_carriers(&mut body);
    annotate(&mut body, arrangement, bodies, faces, &built);
    if checked {
        let faults = check(&body).len();
        if faults > 0 {
            return Err(BooleanError::Invalid(faults));
        }
    }
    Ok(body)
}

/// Keeps the surfaces the implicit curves of a body were found with. None
/// of its faces need lie on them: a sheet is cut by a tool it takes no face
/// of, and a later cut can remove every face on one side of an edge. Such a
/// surface stays in the body as construction geometry.
fn keep_carriers(body: &mut Body) {
    fn carriers<'a>(curve: &'a Curve, out: &mut Vec<&'a Surface>) {
        match curve {
            Curve::Trimmed(t) => carriers(t.basis(), out),
            Curve::Sp(s) => out.push(s.surface()),
            Curve::Intersection(i) => out.extend(i.surfaces()),
            _ => (),
        }
    }
    let mut needed = Vec::new();
    for id in body.curves() {
        if let Some(c) = body.curve(id).def.as_basic() {
            carriers(c, &mut needed);
        }
    }
    let mut missing: Vec<Surface> = Vec::new();
    for support in needed {
        if !missing.contains(support)
            && !body
                .surfaces()
                .any(|id| body.surface(id).def.as_basic() == Some(support))
        {
            missing.push(support.clone());
        }
    }
    for support in missing {
        body.add_surface(support, Sense::Positive);
    }
}

/// Disjoint sets of indices.
struct Sets {
    parent: Vec<usize>,
}

impl Sets {
    fn new(n: usize) -> Sets {
        Sets {
            parent: (0..n).collect(),
        }
    }

    fn root(&mut self, mut i: usize) -> usize {
        while self.parent[i] != i {
            self.parent[i] = self.parent[self.parent[i]];
            i = self.parent[i];
        }
        i
    }

    fn join(&mut self, i: usize, j: usize) {
        let (a, b) = (self.root(i), self.root(j));
        self.parent[a.max(b)] = a.min(b);
    }

    /// The number of each index's set, counting from zero in order of
    /// first member, and how many sets there are.
    fn numbered(&mut self) -> (Vec<usize>, usize) {
        let mut number: BTreeMap<usize, usize> = BTreeMap::new();
        let of = (0..self.parent.len())
            .map(|i| {
                let root = self.root(i);
                let next = number.len();
                *number.entry(root).or_insert(next)
            })
            .collect();
        (of, number.len())
    }
}

/// Cuts every face into the parts the arrangement divides it into.
fn split(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    tolerance: f64,
) -> Result<Vec<Part>, BooleanError> {
    let mut parts = Vec::new();
    for (k, body) in bodies.iter().enumerate() {
        for (face, data) in body.faces.iter().enumerate() {
            let boundary = &arrangement.loops[k][face];
            let isolated = &arrangement.isolated[k][face];
            let across = &arrangement.interior[k][face];
            if across.is_empty() {
                parts.push(Part {
                    body: k,
                    face,
                    loops: boundary.clone(),
                    isolated: isolated.clone(),
                    sample: None,
                    class: None,
                });
                continue;
            }
            let mut uses: Vec<Use> = boundary.iter().flatten().copied().collect();
            for &piece in across {
                uses.extend([true, false].map(|forward| Use { piece, forward }));
            }
            let loops = trace_loops(arrangement, data.surface, data.orientation, &uses)?;
            let groups = group_loops(
                arrangement,
                data.surface,
                data.orientation,
                &loops,
                isolated,
                tolerance,
            )?;
            for group in groups {
                parts.push(Part {
                    body: k,
                    face,
                    loops: group.loops.iter().map(|&i| loops[i].clone()).collect(),
                    isolated: group.isolated,
                    sample: group.sample,
                    class: None,
                });
            }
        }
    }
    Ok(parts)
}

/// A point strictly inside a part, found on first use.
fn sample(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    part: &mut Part,
    tolerance: f64,
) -> Result<Option<Point3>, BooleanError> {
    if part.sample.is_none() {
        let data = &bodies[part.body].faces[part.face];
        let groups = group_loops(
            arrangement,
            data.surface,
            data.orientation,
            &part.loops,
            &[],
            tolerance,
        )?;
        part.sample = groups
            .into_iter()
            .filter_map(|g| g.sample)
            .max_by(|a, b| a.1.total_cmp(&b.1));
    }
    Ok(part.sample.map(|(point, _)| point))
}

/// Places every part inside, outside or on the other body.
fn classify(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    parts: &mut [Part],
    tolerance: f64,
) -> Result<(), BooleanError> {
    // Parts on a face of the other body.
    for part in parts.iter_mut() {
        let (k, face) = (part.body, part.face);
        let partners = &arrangement.coincident[k][face];
        if partners.is_empty() {
            continue;
        }
        let Some(point) = sample(arrangement, bodies, part, tolerance)? else {
            return Err(BooleanError::Unclassified);
        };
        for &(other, same_normal) in partners {
            if bodies[1 - k].locate(other, point) != Where::Outside {
                let agree = (bodies[k].faces[face].orientation
                    == bodies[1 - k].faces[other].orientation)
                    == same_normal;
                part.class = Some(if agree {
                    Class::OnSame
                } else {
                    Class::OnOpposite
                });
                break;
            }
        }
    }
    // Parts joined by an edge that the other body's boundary does not
    // pass through are on the same side of it.
    let mut sets = Sets::new(parts.len());
    let mut owner = [0, 1].map(|_| vec![usize::MAX; arrangement.pieces.len()]);
    for (i, part) in parts.iter().enumerate() {
        if part.class.is_some() {
            continue;
        }
        for used in part.loops.iter().flatten() {
            if arrangement.pieces[used.piece].cut {
                continue;
            }
            match owner[part.body][used.piece] {
                usize::MAX => owner[part.body][used.piece] = i,
                j => sets.join(i, j),
            }
        }
    }
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, part) in parts.iter().enumerate() {
        if part.class.is_none() {
            members.entry(sets.root(i)).or_default().push(i);
        }
    }
    for group in members.values() {
        // The roomiest point already known, or the first that can be found.
        let known = group
            .iter()
            .filter_map(|&i| parts[i].sample)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(point, _)| point);
        let mut point = known;
        for &i in group {
            if point.is_some() {
                break;
            }
            point = sample(arrangement, bodies, &mut parts[i], tolerance)?;
        }
        let point = point.ok_or(BooleanError::Unclassified)?;
        let other = bodies[1 - parts[group[0]].body];
        let mut location = other.contains(point)?;
        // A shallow cut may leave even the widest sample near the
        // other surface. Try the axis of a circular disk or cap in
        // this connected component before refusing ambiguous contact.
        if matches!(location, Containment::On(_)) {
            for &i in group {
                let part = &parts[i];
                let [ring] = part.loops.as_slice() else {
                    continue;
                };
                let data = &bodies[part.body].faces[part.face];
                if let Some((p, _)) = trace::circular_sample(
                    arrangement,
                    data.surface,
                    data.orientation,
                    &[ring],
                    tolerance,
                ) {
                    location = other.contains(p)?;
                    if !matches!(location, Containment::On(_)) {
                        break;
                    }
                }
            }
        }
        // Almost parallel planes can leave the centre of a long
        // wedge within the other solid's boundary tolerance. Seek a
        // second witness towards the wide end, still strictly inside
        // every directed edge of the planar part.
        if matches!(location,Containment::On(f) if matches!(other.faces[f].surface,Surface::Plane(_)))
        {
            'witness: for &i in group {
                let part = &parts[i];
                let data = &bodies[part.body].faces[part.face];
                let (Surface::Plane(plane), [ring], Some((centre, _))) =
                    (data.surface, part.loops.as_slice(), part.sample)
                else {
                    continue;
                };
                let normal = plane.normal * data.orientation.sign();
                let sides: Option<Vec<_>> = ring
                    .iter()
                    .map(|used| {
                        let piece = &arrangement.pieces[used.piece];
                        if !matches!(piece.curve.as_ref(), Curve::Line(_)) {
                            return None;
                        }
                        let mut ends = piece.ends?;
                        if !used.forward {
                            ends.reverse();
                        }
                        let [a, b] = ends.map(|v| arrangement.vertices[v]);
                        Some((a, normal.cross(b - a).normalized()?))
                    })
                    .collect();
                let Some(sides) = sides else {
                    continue;
                };
                for &(vertex, _) in &sides {
                    for fraction in [0.5, 0.9, 0.99, 0.999] {
                        let p = centre.lerp(vertex, fraction);
                        if !sides.iter().all(|&(a, left)| (p - a).dot(left) > tolerance) {
                            continue;
                        }
                        location = other.contains(p)?;
                        if !matches!(location, Containment::On(_)) {
                            break 'witness;
                        }
                    }
                }
            }
        }
        let class = match location {
            Containment::Inside => Class::Inside,
            Containment::Outside => Class::Outside,
            Containment::On(_) => {
                return Err(BooleanError::Unsupported(
                    "faces that touch without sharing a surface",
                ))
            }
        };
        for &i in group {
            parts[i].class = Some(class);
        }
    }
    Ok(())
}

/// Picks the parts the operation keeps, and joins kept parts of one face
/// that an unneeded cut divides.
fn choose(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    parts: &[Part],
    op: BooleanOp,
    tolerance: f64,
) -> Result<Vec<NewFace>, BooleanError> {
    use Class::*;
    // Whether a part is kept, and if so whether it is reversed.
    let kept = |part: &Part| -> Option<bool> {
        let class = part.class.expect("every part has been classified");
        match (op, part.body, class) {
            (BooleanOp::Unite, 0, Outside | OnSame) | (BooleanOp::Unite, 1, Outside) => Some(false),
            (BooleanOp::Intersect, 0, Inside | OnSame) | (BooleanOp::Intersect, 1, Inside) => {
                Some(false)
            }
            (BooleanOp::Subtract, 0, Outside | OnOpposite) => Some(false),
            (BooleanOp::Subtract, 1, Inside) => Some(true),
            _ => None,
        }
    };
    let mut faces = Vec::new();
    let mut from = 0;
    while from < parts.len() {
        let (k, face) = (parts[from].body, parts[from].face);
        let to = from
            + parts[from..]
                .iter()
                .take_while(|p| p.body == k && p.face == face)
                .count();
        let chosen: Vec<(&Part, bool)> = parts[from..to]
            .iter()
            .filter_map(|p| kept(p).map(|flip| (p, flip)))
            .collect();
        from = to;
        let Some(&(_, flip)) = chosen.first() else {
            continue;
        };
        // A cut with a kept part on both sides is not needed.
        let across = &arrangement.interior[k][face];
        if across.is_empty() {
            faces.extend(chosen.into_iter().map(|(p, flip)| NewFace {
                body: k,
                face,
                flip,
                loops: p.loops.clone(),
                isolated: p.isolated.clone(),
            }));
            continue;
        }
        let uses: BTreeSet<Use> = chosen
            .iter()
            .flat_map(|(p, _)| p.loops.iter().flatten().copied())
            .collect();
        let unneeded = |used: &Use| {
            across.contains(&used.piece)
                && !arrangement.contact_pieces.contains(&used.piece)
                && uses.contains(&used.reversed())
        };
        if !uses.iter().any(unneeded) {
            faces.extend(chosen.into_iter().map(|(p, flip)| NewFace {
                body: k,
                face,
                flip,
                loops: p.loops.clone(),
                isolated: p.isolated.clone(),
            }));
            continue;
        }
        let left: Vec<Use> = uses.iter().copied().filter(|u| !unneeded(u)).collect();
        let isolated: Vec<usize> = chosen
            .iter()
            .flat_map(|(p, _)| p.isolated.iter().copied())
            .collect();
        let data = &bodies[k].faces[face];
        let loops = trace_loops(arrangement, data.surface, data.orientation, &left)?;
        let groups = group_loops(
            arrangement,
            data.surface,
            data.orientation,
            &loops,
            &isolated,
            tolerance,
        )?;
        faces.extend(groups.into_iter().map(|group| NewFace {
            body: k,
            face,
            flip,
            loops: group.loops.iter().map(|&i| loops[i].clone()).collect(),
            isolated: group.isolated,
        }));
    }
    merge_shared(arrangement, bodies, faces, tolerance)
}

/// Joins faces that came from the two bodies, lie on one surface, face
/// the same way and share an edge: where one body's face carries on from
/// the other's, the result has one face and no edge between them.
fn merge_shared(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    faces: Vec<NewFace>,
    tolerance: f64,
) -> Result<Vec<NewFace>, BooleanError> {
    if arrangement.coincident[0].iter().all(Vec::is_empty) {
        return Ok(faces);
    }
    // Only the second body's faces can be looked up, and only on
    // surfaces shared with the first.
    let mut of_face: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, face) in faces.iter().enumerate() {
        if face.body == 1 && !arrangement.coincident[1][face.face].is_empty() {
            of_face.entry(face.face).or_default().push(i);
        }
    }
    // Whether the uses of a face of the second body run the same way
    // round as those of a face of the first that it shares a surface with.
    let agree = |fa: usize, fb: usize, same_normal: bool| {
        (bodies[0].faces[fa].orientation == bodies[1].faces[fb].orientation) == same_normal
    };
    let uses_of = |face: &NewFace, reversed: bool| -> BTreeSet<Use> {
        (face.loops.iter().flatten())
            .map(|&u| if reversed { u.reversed() } else { u })
            .collect()
    };
    let mut sets = Sets::new(faces.len());
    // For each face of the second body that joins one of the first,
    // whether its uses are turned round.
    let mut turned: BTreeMap<usize, bool> = BTreeMap::new();
    let mut any = false;
    for (i, face) in faces.iter().enumerate().filter(|(_, f)| f.body == 0) {
        if arrangement.coincident[0][face.face].is_empty() {
            continue;
        }
        let own = uses_of(face, false);
        for &(fb, same_normal) in &arrangement.coincident[0][face.face] {
            let runs_with = agree(face.face, fb, same_normal);
            for &j in of_face.get(&fb).into_iter().flatten() {
                // Facing the same way in the result.
                if runs_with != (face.flip == faces[j].flip) {
                    continue;
                }
                let theirs = uses_of(&faces[j], !runs_with);
                if own.iter().any(|u| theirs.contains(&u.reversed())) {
                    sets.join(i, j);
                    turned.insert(j, !runs_with);
                    any = true;
                }
            }
        }
    }
    if !any {
        return Ok(faces);
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..faces.len() {
        groups.entry(sets.root(i)).or_default().push(i);
    }
    let mut merged = Vec::with_capacity(faces.len());
    let mut done = vec![false; faces.len()];
    for i in 0..faces.len() {
        if done[i] {
            continue;
        }
        let members = &groups[&sets.root(i)];
        if members.len() == 1 {
            done[i] = true;
            let face = &faces[i];
            merged.push(NewFace {
                body: face.body,
                face: face.face,
                flip: face.flip,
                loops: face.loops.clone(),
                isolated: face.isolated.clone(),
            });
            continue;
        }
        // Faces are joined only across the two bodies, so a group holds
        // a face of the first, and the merged face is made on its surface.
        let lead = (members.iter().map(|&m| &faces[m]))
            .find(|face| face.body == 0)
            .expect("a joined group holds a face of the first body");
        let mut uses: BTreeSet<Use> = BTreeSet::new();
        let mut isolated = Vec::new();
        for &m in members {
            done[m] = true;
            // Two faces of the first body are joined only through a face
            // of the second, so every face of the first runs as the lead.
            let reversed = turned.get(&m).copied().unwrap_or(false);
            uses.extend(uses_of(&faces[m], reversed));
            isolated.extend(faces[m].isolated.iter().copied());
        }
        let left: Vec<Use> = (uses.iter().copied())
            .filter(|u| !uses.contains(&u.reversed()))
            .collect();
        let data = &bodies[0].faces[lead.face];
        if let Surface::Cone(cone) = data.surface {
            // The faces may have met at the apex, along edges that are
            // now inside the one face. Nothing passes through the apex
            // any more, and it is a loop by itself again.
            let apex = cone.point + cone.axis * cone.apex_parameter();
            let ends = |used: &Use| arrangement.pieces[used.piece].ends.into_iter().flatten();
            let still: BTreeSet<usize> = left.iter().flat_map(ends).collect();
            let gone: BTreeSet<usize> = uses.iter().flat_map(ends).collect();
            for v in gone {
                let here = arrangement.vertices[v].distance(apex) <= tolerance;
                if here && !still.contains(&v) && !isolated.contains(&v) {
                    isolated.push(v);
                }
            }
        }
        let loops = trace_loops(arrangement, data.surface, data.orientation, &left)?;
        let found = group_loops(
            arrangement,
            data.surface,
            data.orientation,
            &loops,
            &isolated,
            tolerance,
        )?;
        merged.extend(found.into_iter().map(|group| NewFace {
            body: 0,
            face: lead.face,
            flip: lead.flip,
            loops: group.loops.iter().map(|&i| loops[i].clone()).collect(),
            isolated: group.isolated,
        }));
    }
    Ok(merged)
}

/// Builds the body of the result from its faces.
fn build(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    faces: &[NewFace],
    set_of: &[usize],
    plan: &Plan,
) -> Result<(Body, Built), BooleanError> {
    let mut body = Body::new(BodyKind::Solid);
    let source = bodies[0].body;
    body.set_resolution(source.res_size(), source.res_linear())
        .map_err(|_| BooleanError::MissingGeometry)?;
    let mut regions = vec![body.exterior()];
    for &solid in &plan.regions[1..] {
        regions.push(body.add_region(solid));
    }
    let shells: Vec<_> = if let Some(general) = &plan.general {
        body.set_kind(BodyKind::General);
        let made: Vec<_> = general
            .regions
            .iter()
            .map(|&r| body.add_shell(regions[r]))
            .collect();
        general
            .faces
            .iter()
            .map(|&(a, b)| (made[a], made[b]))
            .collect()
    } else {
        plan.sides
            .iter()
            .map(|&(front, back)| {
                (
                    body.add_shell(regions[front]),
                    body.add_shell(regions[back]),
                )
            })
            .collect()
    };
    // The vertex made for each vertex of the arrangement and the edge
    // made for each piece, for those that are used.
    let mut vertices: Vec<Option<VertexId>> = vec![None; arrangement.vertices.len()];
    let mut edges: Vec<Option<EdgeId>> = vec![None; arrangement.pieces.len()];
    let mut made = Vec::with_capacity(faces.len());
    let mut vertex = |body: &mut Body, v: usize| -> VertexId {
        *vertices[v].get_or_insert_with(|| {
            let point = body.add_point(arrangement.vertices[v]);
            body.add_vertex(point)
        })
    };
    for (i, face) in faces.iter().enumerate() {
        let data = &bodies[face.body].faces[face.face];
        let basis = trace::ring_frame(arrangement, data.surface, &face.loops)
            .unwrap_or_else(|| data.surface.clone());
        let surface = body.add_surface(basis, Sense::Positive);
        let sense = if face.flip {
            data.orientation.flipped()
        } else {
            data.orientation
        };
        let (front, back) = shells[if plan.general.is_some() { i } else { set_of[i] }];
        let id = body.add_face(Some(surface), sense, front, back);
        made.push(id);
        for ring in &face.loops {
            let mut uses = Vec::with_capacity(ring.len());
            for used in ring {
                let piece = &arrangement.pieces[used.piece];
                let edge = match edges[used.piece] {
                    Some(edge) => edge,
                    None => {
                        // The edge gets its curve once it is known how
                        // far it runs: see below.
                        let ends = piece.ends.map(|ends| ends.map(|v| vertex(&mut body, v)));
                        let edge = body.add_edge(ends, None);
                        edges[used.piece] = Some(edge);
                        edge
                    }
                };
                let along = if used.forward {
                    Sense::Positive
                } else {
                    Sense::Negative
                };
                uses.push((edge, along));
            }
            if face.flip {
                uses.reverse();
                for used in &mut uses {
                    used.1 = used.1.flipped();
                }
            }
            body.add_loop(id, &uses)
                .map_err(|_| BooleanError::Tangled)?;
        }
        for &v in &face.isolated {
            let v = vertex(&mut body, v);
            body.add_vertex_loop(id, v);
        }
    }
    // A vertex made by a cut that now only joins two pieces of one curve
    // is not needed.
    let used: Vec<usize> = (0..edges.len()).filter(|&p| edges[p].is_some()).collect();
    let edge_of = |piece: usize| edges[piece].expect("an edge was made for the piece");
    // How many pieces meet at each vertex, and the first two of them.
    let mut meeting: Vec<(usize, [usize; 2])> = vec![(0, [usize::MAX; 2]); vertices.len()];
    for &piece in &used {
        for v in arrangement.pieces[piece].ends.into_iter().flatten() {
            let (count, held) = &mut meeting[v];
            if *count > 0 && held[(*count - 1).min(1)] == piece {
                // A closed piece, here at both its ends.
                continue;
            }
            if *count < 2 {
                held[*count] = piece;
            }
            *count += 1;
        }
    }
    let loose: BTreeSet<usize> = faces
        .iter()
        .flat_map(|f| f.isolated.iter().copied())
        .collect();
    // The pieces each edge is made of: more than one after a join.
    let mut runs = Sets::new(arrangement.pieces.len());
    // The vertices that were vertices of each body.
    let own = [0, 1].map(|k| {
        let mut own = vec![false; vertices.len()];
        for (_, &v) in arrangement.vertex_of[k].iter() {
            own[v] = true;
        }
        own
    });
    // The edges that run against the piece they were made for.
    let mut turned: BTreeSet<EdgeId> = BTreeSet::new();
    for (v, &(count, held)) in meeting.iter().enumerate() {
        if count == 0 || count > 2 || loose.contains(&v) {
            continue;
        }
        let pieces = &held[..count];
        let (same_curve, turn) = match pieces[..] {
            [p, q] => {
                let (first, second) = (&arrangement.pieces[p], &arrangement.pieces[q]);
                // A vertex of a body between two pieces of its own edges
                // stays. One that is only where an edge of the other body
                // ended, on an edge that runs on through it, is of no use
                // to the result.
                let kept = (0..2).any(|k| {
                    own[k][v]
                        && first.sources.iter().any(|s| s.0 == k)
                        && second.sources.iter().any(|s| s.0 == k)
                });
                if kept {
                    (false, false)
                } else if std::sync::Arc::ptr_eq(&first.curve, &second.curve) {
                    (true, false)
                } else {
                    // An edge of one body that carries on as an edge of
                    // the other: along one line, or round one circle or
                    // ellipse, or consecutive spans of one spline.
                    let carries_on = one_line(&first.curve, &second.curve, body.res_linear())
                        || one_conic(&first.curve, &second.curve, body.res_linear())
                        || one_spline(first, second, v);
                    (carries_on, carries_on)
                }
            }
            // One closed piece that starts and ends here.
            [p] => (
                !arrangement.original[v] && arrangement.pieces[p].ends == Some([v, v]),
                false,
            ),
            _ => (false, false),
        };
        if !same_curve {
            continue;
        }
        let at = vertices[v].expect("a vertex was made where pieces meet");
        if turn {
            // Edges of different bodies may run opposite ways. The edges
            // are those here now: an earlier join may have made one edge
            // of several pieces.
            if let [p, q] = body.edges_at(at)[..] {
                let ends = |body: &Body, e: EdgeId| body.edge(e).ends;
                if let (Some([s, e]), Some([t, f])) = (ends(&body, p), ends(&body, q)) {
                    // Two arcs that close a ring meet at both their ends,
                    // and run on when one ends where the other starts.
                    let ring = s != e && ((s == t && e == f) || (s == f && e == t));
                    let against = if ring {
                        s == t
                    } else {
                        (e == at && f == at && s != at && t != at)
                            || (s == at && t == at && e != at && f != at)
                    };
                    if against {
                        body.reverse_edge(q);
                        if !turned.remove(&q) {
                            turned.insert(q);
                        }
                    }
                }
            }
        }
        // Refused when the pieces do not run on from each other.
        if body.join_edges(at).is_ok() {
            if let [p, q] = pieces[..] {
                runs.join(p, q);
            }
        }
    }
    // Most edges are made of one piece. The others are listed.
    let mut size = vec![0_u32; arrangement.pieces.len()];
    for &piece in &used {
        size[runs.root(piece)] += 1;
    }
    let mut joined: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &piece in &used {
        let root = runs.root(piece);
        if size[root] > 1 {
            joined.entry(root).or_default().push(piece);
        }
    }
    for (root, &count) in size.iter().enumerate() {
        // Borrow the run in place. An unjoined edge needs no allocation.
        let mut single = [root];
        let pieces: &mut [usize] = match count {
            0 => continue,
            1 => &mut single,
            _ => joined.get_mut(&root).expect("multi-piece run"),
        };
        // The piece whose edge the others were joined to comes first.
        let Some(lead) = pieces.iter().position(|&p| body.contains(edge_of(p))) else {
            continue;
        };
        pieces.swap(0, lead);
        let edge = edge_of(pieces[0]);
        shape_edge(
            &mut body,
            arrangement,
            bodies,
            edge,
            pieces,
            turned.contains(&edge),
        )?;
    }
    // A vertex is as loose as the loosest thing that meets there.
    let mut inherited: BTreeMap<usize, f64> = BTreeMap::new();
    for (k, prepared) in bodies.iter().enumerate() {
        for (source, &v) in arrangement.vertex_of[k].iter() {
            if let Some(tolerance) = prepared.body.vertex(source).tolerance {
                let held = inherited.entry(v).or_insert(tolerance);
                *held = held.max(tolerance);
            }
        }
    }
    let mut loosest: BTreeMap<VertexId, f64> = BTreeMap::new();
    for edge in body.edges() {
        let held = body.edge(edge);
        if let (Some(tolerance), Some(ends)) = (held.tolerance, held.ends) {
            for end in ends {
                let most = loosest.entry(end).or_insert(tolerance);
                *most = most.max(tolerance);
            }
        }
    }
    for (v, id) in vertices.iter().enumerate() {
        let Some(id) = id.filter(|&id| body.contains(id)) else {
            continue;
        };
        let mut tolerance: f64 = 0.0;
        let spread = arrangement.spread[v];
        if spread > body.res_linear() {
            // Curves that miss each other by more than the body's
            // precision meet at a tolerant vertex.
            tolerance = 2.0 * spread;
        }
        tolerance = tolerance.max(inherited.get(&v).copied().unwrap_or(0.0));
        tolerance = tolerance.max(loosest.get(&id).copied().unwrap_or(0.0));
        if tolerance > 0.0 {
            let _ = body.set_vertex_tolerance(id, Some(tolerance));
        }
    }
    // Keep the slot tables for attribute transfer without rebuilding
    // them as ordered maps (even bodies with no attributes pass here).
    let built = Built {
        faces: made,
        edges,
        vertices,
    };
    Ok((body, built))
}

/// The line a curve runs along, if it is straight.
fn straight(curve: &Curve) -> Option<&Line> {
    match curve {
        Curve::Line(line) => Some(line),
        Curve::Trimmed(trimmed) => straight(trimmed.basis()),
        _ => None,
    }
}

/// Whether two curves run along one straight line.
fn one_line(a: &Curve, b: &Curve, tolerance: f64) -> bool {
    let (Some(a), Some(b)) = (straight(a), straight(b)) else {
        return false;
    };
    let between = b.point - a.point;
    a.direction.cross(b.direction).norm() <= 1e-11
        && (between - a.direction * between.dot(a.direction)).norm() <= tolerance
}

/// The circle or ellipse a curve runs round, if it is one.
fn conic(curve: &Curve) -> Option<&Curve> {
    match curve {
        Curve::Circle(_) | Curve::Ellipse(_) => Some(curve),
        Curve::Trimmed(trimmed) => conic(trimmed.basis()),
        _ => None,
    }
}

/// Whether two curves run round one circle or one ellipse, either way.
fn one_conic(a: &Curve, b: &Curve, tolerance: f64) -> bool {
    let parallel = |a: Vec3, b: Vec3| a.cross(b).norm() <= 1e-11;
    match (conic(a), conic(b)) {
        (Some(Curve::Circle(a)), Some(Curve::Circle(b))) => {
            a.centre.distance(b.centre) <= tolerance
                && (a.radius - b.radius).abs() <= tolerance
                && parallel(a.normal, b.normal)
        }
        (Some(Curve::Ellipse(a)), Some(Curve::Ellipse(b))) => {
            a.centre.distance(b.centre) <= tolerance
                && (a.major_radius - b.major_radius).abs() <= tolerance
                && (a.minor_radius - b.minor_radius).abs() <= tolerance
                && parallel(a.normal, b.normal)
                && parallel(a.x_axis, b.x_axis)
        }
        _ => false,
    }
}

/// A cut retains the original spline and its knot parameters on each
/// side. Only join matching bases at adjacent parameters. Coincidence in
/// space alone would also match unrelated branches at a self-intersection.
fn one_spline(a: &arrange::Piece, b: &arrange::Piece, vertex: usize) -> bool {
    fn basis(curve: &Curve) -> Option<&openkernel_geom::NurbsCurve> {
        match curve {
            Curve::Nurbs(n) => Some(n),
            Curve::Trimmed(t) => basis(t.basis()),
            _ => None,
        }
    }
    let (Some(x), Some(y)) = (basis(&a.curve), basis(&b.curve)) else {
        return false;
    };
    let at = |piece: &arrange::Piece| {
        let [start, end] = piece.ends?;
        match (start == vertex, end == vertex) {
            (true, false) => Some(piece.span),
            (false, true) => Some((piece.span.1, piece.span.0)),
            _ => None,
        }
    };
    let (Some((s, p)), Some((t, q))) = (at(a), at(b)) else {
        return false;
    };
    (p > s) != (q > t)
        && (s - t).abs() <= 64. * f64::EPSILON * (p - s).abs().max((q - t).abs())
        && x == y
}

/// The parameters of `curve`, which closes with `period`, that a piece of
/// another curve round the same path covers. The piece is followed in
/// quarters, each to the turn of the curve nearest the last, so that it
/// is measured the way it runs and not the short way between its ends.
fn span_round(curve: &Curve, period: f64, piece: &arrange::Piece) -> Interval {
    const STEPS: usize = 4;
    let at = |i: usize| {
        let t = piece.span.0 + (piece.span.1 - piece.span.0) * i as f64 / STEPS as f64;
        curve.parameter_of(piece.curve.point(t))
    };
    let start = at(0);
    let mut end = start;
    for i in 1..=STEPS {
        let t = at(i);
        end = t + period * ((end - t) / period).round();
    }
    Interval::new(start.min(end), start.max(end))
}

/// Preserve the distinct traces on both sides of an intact tolerant edge.
/// Match by support and orientation before copying anything. A merged
/// vertex or a different support needs reprojection. Repeated seam uses
/// retain their distinct charts when their directions identify them uniquely.
fn reuse_traces(
    out: &mut Body,
    edge: EdgeId,
    piece: &arrange::Piece,
    bodies: [&Prepared; 2],
    turned: bool,
) -> Option<()> {
    let mut sources = piece.sources.iter();
    let &(k, source) = sources.next()?;
    let input = bodies[k].body;
    let tolerance = input.edge(source).tolerance?;
    if sources.next().is_some() || piece.span != bodies[k].edges[&source].span {
        return None;
    }
    let ends = input.edge_ends(source).map(|mut vs| {
        if turned {
            vs.reverse();
        }
        vs.map(|v| input.position(v))
    });
    if ends != out.edge_ends(edge).map(|vs| vs.map(|v| out.position(v))) {
        return None;
    }
    let support = |body: &Body, fin| {
        let face = body.loop_(body.fin(fin).loop_id).face;
        body.face(face).surface
    };
    let trace = |&fin| {
        let surface = out.surface(support(out, fin)?).def.as_basic()?;
        let same_support = |old: &openkernel_topo::FinId| {
            support(input, *old).is_some_and(|id| input.surface(id).def.as_basic() == Some(surface))
        };
        let mut matches = input.edge(source).fins.iter().copied().filter(same_support);
        let first = matches.next()?;
        let old = if matches.next().is_none() {
            first
        } else {
            // The two uses of a periodic seam share one support but keep
            // distinct parameter traces. Their directed edge uses identify
            // those traces without projecting either onto the other chart.
            let direction = if turned {
                out.fin(fin).sense.flipped()
            } else {
                out.fin(fin).sense
            };
            let mut directed = input
                .edge(source)
                .fins
                .iter()
                .copied()
                .filter(same_support)
                .filter(|&old| input.fin(old).sense == direction);
            let old = directed.next()?;
            if directed.next().is_some() {
                return None;
            }
            old
        };
        let (curve, way) = input.fin_curve(old)?;
        let reverse = (input.fin(old).sense != out.fin(fin).sense) != turned;
        Some((fin, curve, if reverse { way.flipped() } else { way }))
    };
    let traces = out
        .edge(edge)
        .fins
        .iter()
        .map(trace)
        .collect::<Option<Vec<_>>>()?;
    out.set_edge_tolerance(edge, Some(tolerance)).ok()?;
    for (fin, curve, sense) in traces {
        let id = out.add_curve(curve.clone(), sense);
        out.set_fin_curve(fin, Some(id));
    }
    Some(())
}

/// Gives an edge of the result its geometry, from the pieces it is made of.
///
/// An accurate edge gets the pieces' curve, trimmed again if it was a
/// trimmed curve. An edge that comes from a tolerant edge stays tolerant:
/// it has no curve of its own. Unless the old traces still fit, each fin
/// gets the curve dropped
/// into the surface of the fin's face, as a trimmed SP-curve that runs the
/// way the fin does.
fn shape_edge(
    body: &mut Body,
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    edge: EdgeId,
    pieces: &[usize],
    turned: bool,
) -> Result<(), BooleanError> {
    let first = &arrangement.pieces[pieces[0]];
    let rising = (first.span.1 >= first.span.0) != turned;
    let sense = if rising {
        Sense::Positive
    } else {
        Sense::Negative
    };
    // Pieces joined end to end cover from the lowest parameter to the highest.
    let period = first.curve.range().period();
    let mut spans: Vec<Interval> = pieces[1..]
        .iter()
        .map(|&p| {
            let piece = &arrangement.pieces[p];
            let other = !std::sync::Arc::ptr_eq(&piece.curve, &first.curve);
            match (straight(&first.curve), piece.ends, period) {
                // A piece of another line that carries this one on is
                // measured along this one.
                (Some(line), Some(ends), _) if other => {
                    let [a, b] = ends.map(|v| line.parameter_of(arrangement.vertices[v]));
                    Interval::new(a.min(b), a.max(b))
                }
                // And one of another circle or ellipse round this one.
                (None, _, Some(period)) if other => span_round(&first.curve, period, piece),
                _ => piece.interval(),
            }
        })
        .collect();
    let initial = first.interval();
    let (mut low, mut high) = (initial.low, initial.high);
    match period {
        // Round a closed curve the pieces may be whole turns apart: each
        // is put on at the end of what is covered that it carries on from.
        Some(period) if pieces.len() > 1 => {
            let slack = 1e-6 * period;
            let turns = |from: f64, to: f64| ((to - from) / period).round() * period;
            while !spans.is_empty() {
                let above =
                    (spans.iter()).position(|s| (s.low + turns(s.low, high) - high).abs() <= slack);
                let below =
                    (spans.iter()).position(|s| (s.high + turns(s.high, low) - low).abs() <= slack);
                match (above, below) {
                    (Some(i), _) => high += spans.remove(i).length(),
                    (None, Some(i)) => low -= spans.remove(i).length(),
                    (None, None) => return Err(BooleanError::Tangled),
                }
            }
            high = high.min(low + period);
        }
        _ => {
            for span in spans {
                (low, high) = (low.min(span.low), high.max(span.high));
            }
        }
    }
    if body.edge(edge).ends.is_none() {
        // Joined all the way round.
        if let Some(period) = first.curve.range().period() {
            high = low + period;
        } else if let Curve::Trimmed(trimmed) = &*first.curve {
            (low, high) = (trimmed.interval().low, trimmed.interval().high);
        }
    }
    let curve = arrange::bounded(&first.curve, low, high);
    let loosest = pieces
        .iter()
        .flat_map(|&p| arrangement.pieces[p].sources.iter())
        .filter_map(|&(k, source)| bodies[k].body.edge(source).tolerance)
        .fold(None, |held: Option<f64>, t| {
            Some(held.map_or(t, |h| h.max(t)))
        });
    let Some(mut tolerance) = loosest else {
        let curve = body.add_curve(curve, sense);
        body.set_edge_curve(edge, Some(curve));
        return Ok(());
    };
    if pieces.len() == 1 && reuse_traces(body, edge, first, bodies, turned).is_some() {
        return Ok(());
    }
    let (from, to) = if rising { (low, high) } else { (high, low) };
    let fins = body.edge(edge).fins.clone();
    let mut reference: Option<Curve> = None;
    for fin in fins {
        let held = body.fin(fin).clone();
        let face = body.loop_(held.loop_id).face;
        let surface = (body.face(face).surface)
            .and_then(|s| body.surface(s).def.as_basic())
            .ok_or(BooleanError::MissingGeometry)?;
        let (start, end) = if held.sense.is_positive() {
            (from, to)
        } else {
            (to, from)
        };
        let fit = SpCurve::project(surface, &curve, start, end, 2.0 * tolerance)
            .and_then(|sp| TrimmedCurve::new(Curve::Sp(sp), 0.0, 1.0))
            .map_err(|_| BooleanError::Unsupported("a tolerant edge that cannot be followed"))?;
        let fit = Curve::Trimmed(fit);
        // The fins' curves may be no further apart than the tolerance.
        match &reference {
            None => reference = Some(fit.clone()),
            Some(reference) => {
                let apart = (0..=16)
                    .map(|i| reference.distance_to(fit.point(i as f64 / 16.0)))
                    .fold(0.0, f64::max);
                tolerance = tolerance.max(1.25 * apart);
            }
        }
        let id = body.add_curve(fit, Sense::Positive);
        body.set_fin_curve(fin, Some(id));
    }
    body.set_edge_tolerance(edge, Some(tolerance))
        .map_err(|_| BooleanError::Tangled)?;
    Ok(())
}

/// Copies attributes and groups onto the result.
///
/// The result stands for the first body after the operation, so that body's
/// own attributes and its groups come across as they are. Faces, edges and
/// vertices bring their attributes with them: those of the second body
/// count as transferred, and an entity that ends up as several counts as
/// split, with each definition's action deciding what its attributes do.
/// Where an edge or vertex of both bodies became one, the first body's
/// attributes are the ones kept.
fn annotate(
    body: &mut Body,
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    faces: &[NewFace],
    built: &Built,
) {
    let sources = [bodies[0].body, bodies[1].body];
    if sources
        .iter()
        .all(|s| s.attributes().next().is_none() && s.groups().next().is_none())
    {
        return;
    }
    // What each entity of the two bodies became.
    let mut images: [BTreeMap<EntityRef, Vec<EntityRef>>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for (face, &id) in faces.iter().zip(&built.faces) {
        let from = bodies[face.body].faces[face.face].id;
        images[face.body]
            .entry(from.into())
            .or_default()
            .push(id.into());
    }
    for (piece, &edge) in built.edges.iter().enumerate() {
        let Some(edge) = edge else { continue };
        // Joining the pieces of one curve removed some edges again.
        if !body.contains(edge) {
            continue;
        }
        let from = &arrangement.pieces[piece].sources;
        let chosen = from.iter().find(|s| s.0 == 0).or(from.first());
        if let Some(&(k, source)) = chosen {
            let list = images[k].entry(source.into()).or_default();
            if !list.contains(&edge.into()) {
                list.push(edge.into());
            }
        }
    }
    let first: BTreeSet<usize> = arrangement.vertex_of[0].iter().map(|(_, &v)| v).collect();
    for (k, images) in images.iter_mut().enumerate() {
        for (source, v) in arrangement.vertex_of[k].iter() {
            let Some(vertex) = built.vertices[*v] else {
                continue;
            };
            let shared = k == 1 && first.contains(v);
            if body.contains(vertex) && !shared {
                images.entry(source.into()).or_default().push(vertex.into());
            }
        }
    }

    let mut defs: [BTreeMap<AttributeDefId, Option<AttributeDefId>>; 2] =
        [BTreeMap::new(), BTreeMap::new()];
    let mut copy = |body: &mut Body, k: usize, id: AttributeId, owners: &[Owner]| {
        let source = sources[k];
        let attribute = source.attribute(id);
        let def = source.attribute_def(attribute.def);
        if k == 1 && def.action(Event::Transfer) == Action::Delete {
            return;
        }
        let owners = match (owners.len() > 1, def.action(Event::Split)) {
            (true, Action::Delete) => return,
            (true, Action::Propagate) | (false, _) => owners,
            (true, _) => &owners[..1],
        };
        // A definition that clashes with one of the same name is left out.
        let Some(def) = *defs[k]
            .entry(attribute.def)
            .or_insert_with(|| body.add_attribute_def(def.clone()).ok())
        else {
            return;
        };
        for &owner in owners {
            let _ = body.add_attribute(def, owner, attribute.fields.clone());
        }
    };
    for &id in sources[0].attributes_of(Owner::Body) {
        copy(body, 0, id, &[Owner::Body]);
    }
    for (k, images) in images.iter().enumerate() {
        for (&from, to) in images {
            let owners: Vec<Owner> = to.iter().map(|&e| Owner::Entity(e)).collect();
            for &id in sources[k].attributes_of(from) {
                copy(body, k, id, &owners);
            }
        }
    }
    for group in sources[0].groups() {
        let held = sources[0].group(group);
        let new = body.add_group(held.kind);
        for member in &held.members {
            for &image in images[0].get(member).into_iter().flatten() {
                let _ = body.add_to_group(new, image);
            }
        }
        for &id in sources[0].attributes_of(group) {
            copy(body, 0, id, &[Owner::Group(new)]);
        }
    }
}

/// Works out which lump or hollow each connected set of faces bounds, and
/// so which regions lie on either side of it.
fn nest(
    arrangement: &Arrangement,
    bodies: [&Prepared; 2],
    faces: &[NewFace],
    set_of: &[usize],
    count: usize,
    body: &Body,
    tolerance: f64,
) -> Result<Plan, BooleanError> {
    let prepared = Prepared::new(body, tolerance)?;
    if prepared.faces.len() != faces.len() {
        return Err(BooleanError::Tangled);
    }
    let size = prepared.bounds.min.distance(prepared.bounds.max);
    let lift = (1e-6 * size).max(100.0 * tolerance);
    // A point on each set and the way its face looks there.
    let mut probes = Vec::with_capacity(count);
    for set in 0..count {
        let mut probe = None;
        for (i, face) in faces.iter().enumerate().filter(|(i, _)| set_of[*i] == set) {
            let data = &bodies[face.body].faces[face.face];
            let groups = group_loops(
                arrangement,
                data.surface,
                data.orientation,
                &face.loops,
                &[],
                tolerance,
            )?;
            let found = groups
                .into_iter()
                .filter_map(|g| g.sample)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((point, _)) = found {
                let held = &prepared.faces[i];
                if let Some(normal) = held.surface.normal_near(point) {
                    probe = Some((point, normal * held.orientation.sign()));
                    break;
                }
            }
        }
        probes.push(probe.ok_or(BooleanError::Unclassified)?);
    }
    let within = |point: Point3, set: usize| -> Result<bool, BooleanError> {
        match prepared.contains_among(point, &|i| set_of[i] == set)? {
            Containment::Inside => Ok(true),
            Containment::Outside => Ok(false),
            Containment::On(_) => Err(BooleanError::Unclassified),
        }
    };
    // A set whose faces look into what it encloses bounds a hollow.
    let mut hollow = Vec::with_capacity(count);
    let mut holders: Vec<Vec<usize>> = Vec::with_capacity(count);
    for (set, &(point, normal)) in probes.iter().enumerate() {
        hollow.push(within(point + normal * lift, set)?);
        let mut around = Vec::new();
        for other in (0..count).filter(|&other| other != set) {
            if within(point, other)? {
                around.push(other);
            }
        }
        holders.push(around);
    }
    // The innermost set around each one is the one deepest inside others.
    let innermost = |set: usize| {
        holders[set]
            .iter()
            .copied()
            .max_by_key(|&other| holders[other].len())
    };
    let mut plan = Plan {
        regions: vec![false],
        general: None,
        sides: Vec::with_capacity(count),
    };
    // Each set makes one region: the lump it bounds or the hollow.
    let region_of: Vec<usize> = (0..count)
        .map(|set| {
            plan.regions.push(!hollow[set]);
            plan.regions.len() - 1
        })
        .collect();
    for set in 0..count {
        let outside = match innermost(set) {
            Some(around) if hollow[around] != hollow[set] => region_of[around],
            Some(_) => return Err(BooleanError::Tangled),
            None if hollow[set] => return Err(BooleanError::Tangled),
            None => 0,
        };
        plan.sides.push(if hollow[set] {
            (region_of[set], outside)
        } else {
            (outside, region_of[set])
        });
    }
    Ok(plan)
}

#[cfg(test)]
mod reuse_tests {
    use super::*;
    use openkernel_geom::{Circle, Cone, Cylinder, NurbsCurve, Plane};
    use openkernel_math::Frame;
    use std::sync::Arc;
    fn seamed(conical: bool, scale: f64, frame: &Frame) -> Body {
        let (r, h) = (2. * scale, 3. * scale);
        let top = r + if conical { 0.2 * h } else { 0. };
        let support: Surface = if conical {
            Cone::new(frame.origin(), frame.z(), r, 0.2_f64.atan(), frame.x())
                .unwrap()
                .into()
        } else {
            Cylinder::new(frame.origin(), frame.z(), r, frame.x())
                .unwrap()
                .into()
        };
        let mut s = crate::primitives::Solid::new();
        let wall = s.outward_face(support.clone());
        let lower = s.outward_face(Plane::new(frame.origin(), -frame.z(), frame.x()).unwrap());
        let upper =
            s.outward_face(Plane::new(frame.point(0., 0., h), frame.z(), frame.x()).unwrap());
        let vertices = [frame.point(r, 0., 0.), frame.point(top, 0., h)].map(|p| {
            let p = s.body.add_point(p);
            s.body.add_vertex(p)
        });
        let low = s.body.add_curve(
            Circle::new(frame.origin(), frame.z(), frame.x(), r).unwrap(),
            Sense::Positive,
        );
        let high = s.body.add_curve(
            Circle::new(frame.point(0., 0., h), frame.z(), frame.x(), top).unwrap(),
            Sense::Positive,
        );
        let line = s.body.add_curve(
            Line::through(s.body.position(vertices[0]), s.body.position(vertices[1])).unwrap(),
            Sense::Positive,
        );
        let low = s.body.add_edge(Some([vertices[0]; 2]), Some(low));
        let high = s.body.add_edge(Some([vertices[1]; 2]), Some(high));
        let seam = s.body.add_edge(Some(vertices), Some(line));
        s.add_loop(
            wall,
            &[
                (low, Sense::Positive),
                (seam, Sense::Positive),
                (high, Sense::Negative),
                (seam, Sense::Negative),
            ],
        )
        .unwrap();
        s.add_loop(lower, &[(low, Sense::Negative)]).unwrap();
        s.add_loop(upper, &[(high, Sense::Positive)]).unwrap();
        let mut body = s.finish(&[]).unwrap();
        for fin in body.edge(seam).fins.clone() {
            let points = if body.fin(fin).sense.is_positive() {
                [
                    Vec3::new(std::f64::consts::TAU, 0., 0.),
                    Vec3::new(std::f64::consts::TAU, h, 0.),
                ]
            } else {
                [Vec3::new(0., h, 0.), Vec3::ZERO]
            };
            let sp = SpCurve::new(
                support.clone(),
                NurbsCurve::segment(points[0], points[1]).unwrap(),
            )
            .unwrap();
            let c = body.add_curve(sp, Sense::Positive);
            body.set_fin_curve(fin, Some(c));
        }
        body.set_edge_curve(seam, None);
        body.set_edge_tolerance(seam, Some(1e-5 * scale)).unwrap();
        assert_eq!(check(&body), []);
        body
    }
    #[test]
    fn intact_tolerant_seams_reuse_their_directed_fin_charts() {
        for scale in [0.01, 1., 10.] {
            for tilted in [false, true] {
                let frame = if tilted {
                    Frame::from_z(Vec3::new(3., -2., 1.) * scale, Vec3::new(1., 2., 3.)).unwrap()
                } else {
                    Frame::world()
                };
                for conical in [false, true] {
                    let input = seamed(conical, scale, &frame);
                    let edge = input
                        .edges()
                        .find(|&e| input.edge(e).tolerance.is_some())
                        .unwrap();
                    let prepared = Prepared::new(&input, input.res_linear()).unwrap();
                    let data = &prepared.edges[&edge];
                    let mut sources = arrange::Sources::default();
                    sources.push((0, edge));
                    let piece = arrange::Piece {
                        curve: Arc::new(data.curve.clone()),
                        span: data.span,
                        ends: Some([0, 1]),
                        cut: false,
                        sources,
                    };
                    let mut out = input.clone();
                    for fin in out.edge(edge).fins.clone() {
                        out.set_fin_curve(fin, None);
                    }
                    assert!(
                        reuse_traces(&mut out, edge, &piece, [&prepared, &prepared], false)
                            .is_some()
                    );
                    assert_eq!(check(&out), []);
                    for fin in input.edge(edge).fins.clone() {
                        assert_eq!(input.fin_curve(fin), out.fin_curve(fin));
                    }
                }
            }
        }
    }
}
