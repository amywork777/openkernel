//! The entities of a body: the logical model of the XT format reference.

use crate::id::{Id, NodeId};
use openkernel_geom::{Curve, Surface};
use openkernel_math::Point3;
use std::ops::Mul;

pub type RegionId = Id<Region>;
pub type ShellId = Id<Shell>;
pub type FaceId = Id<Face>;
pub type LoopId = Id<Loop>;
pub type FinId = Id<Fin>;
pub type EdgeId = Id<Edge>;
pub type VertexId = Id<Vertex>;
pub type PointId = Id<PointEntity>;
pub type CurveId = Id<CurveEntity>;
pub type SurfaceId = Id<SurfaceEntity>;

/// The type of a body. The XT `body_type` values are 1, 3, 2 and 6.
///
/// An acorn body, a single point, is a wire body whose only shell is one vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyKind {
    /// Independently bounded manifold material regions, possibly with internal
    /// voids. Regions need not be connected and may touch geometrically without
    /// sharing a non-manifold edge or vertex.
    Solid,
    /// A surface, manifold or manifold with boundary. Need not be connected.
    Sheet,
    /// A curve network, manifold or manifold with boundary, or a single point.
    Wire,
    /// Anything else: non-manifold, cellular or of mixed dimension.
    General,
}

/// An orientation relative to something else: the same way, or reversed.
///
/// The XT format writes these as `+` and `-`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sense {
    Positive,
    Negative,
}

impl Sense {
    pub fn is_positive(self) -> bool {
        self == Sense::Positive
    }

    pub fn flipped(self) -> Sense {
        match self {
            Sense::Positive => Sense::Negative,
            Sense::Negative => Sense::Positive,
        }
    }

    /// `1.0` for positive and `-1.0` for negative.
    pub fn sign(self) -> f64 {
        match self {
            Sense::Positive => 1.0,
            Sense::Negative => -1.0,
        }
    }

    /// The character the XT format uses: `+` or `-`.
    pub fn as_char(self) -> char {
        match self {
            Sense::Positive => '+',
            Sense::Negative => '-',
        }
    }

    /// The sense written as `+` or `-`, or `None` for any other character.
    pub fn from_char(c: char) -> Option<Sense> {
        match c {
            '+' => Some(Sense::Positive),
            '-' => Some(Sense::Negative),
            _ => None,
        }
    }
}

impl Mul for Sense {
    type Output = Sense;

    /// Composition: two reversals cancel.
    fn mul(self, other: Sense) -> Sense {
        if self == other {
            Sense::Positive
        } else {
            Sense::Negative
        }
    }
}

/// A side of a face. The front is the side the face normal points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Front,
    Back,
}

impl Side {
    pub fn opposite(self) -> Side {
        match self {
            Side::Front => Side::Back,
            Side::Back => Side::Front,
        }
    }
}

/// An open connected subset of 3-space, solid or void, bounded by shells.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub node_id: NodeId,
    /// True when the region is material.
    pub solid: bool,
    pub shells: Vec<ShellId>,
}

/// One side of a face, as used by a shell: the shell's region lies on that side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaceUse {
    pub face: FaceId,
    pub side: Side,
}

/// A connected component of the boundary of a region.
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    pub node_id: NodeId,
    pub region: RegionId,
    /// The face sides that bound the region. A face appears twice, once per
    /// side, when it is a cut inside the region.
    pub faces: Vec<FaceUse>,
    /// Edges that bound no face.
    pub wire_edges: Vec<EdgeId>,
    /// The single vertex of an acorn shell, which has no faces or edges.
    pub vertex: Option<VertexId>,
}

/// An open connected subset of a surface, bounded by loops.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub node_id: NodeId,
    /// The loops of the face. A face may have none, like a whole sphere.
    pub loops: Vec<LoopId>,
    pub surface: Option<SurfaceId>,
    /// The face normal relative to the oriented normal of the surface entity.
    pub sense: Sense,
    /// The shell whose region lies in front of the face.
    pub front_shell: ShellId,
    /// The shell whose region lies behind the face.
    pub back_shell: ShellId,
}

impl Face {
    /// The shell on the given side of the face.
    pub fn shell(&self, side: Side) -> ShellId {
        match side {
            Side::Front => self.front_shell,
            Side::Back => self.back_shell,
        }
    }
}

/// What a loop consists of.
#[derive(Clone, Debug, PartialEq)]
pub enum LoopBoundary {
    /// A ring of fins, nose to tail. The last fin leads back to the first.
    Fins(Vec<FinId>),
    /// An isolated loop: a single vertex, a point hole in the face.
    Vertex(VertexId),
}

/// A connected component of the boundary of a face.
///
/// Seen from above the face and looking along the loop, the face is on the left.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub node_id: NodeId,
    pub face: FaceId,
    pub boundary: LoopBoundary,
}

impl Loop {
    /// The fins of the loop in ring order. Empty for an isolated loop.
    pub fn fins(&self) -> &[FinId] {
        match &self.boundary {
            LoopBoundary::Fins(fins) => fins,
            LoopBoundary::Vertex(_) => &[],
        }
    }

    /// The vertex of an isolated loop.
    pub fn isolated_vertex(&self) -> Option<VertexId> {
        match self.boundary {
            LoopBoundary::Fins(_) => None,
            LoopBoundary::Vertex(v) => Some(v),
        }
    }
}

/// The oriented use of an edge by a loop. Fins have no node-id.
#[derive(Clone, Debug, PartialEq)]
pub struct Fin {
    pub loop_id: LoopId,
    pub edge: EdgeId,
    /// Positive when the fin, and so its loop, runs in the edge direction.
    pub sense: Sense,
    /// On a tolerant edge, the fin's own curve in the surface of its face.
    pub curve: Option<CurveId>,
}

/// An open connected subset of a curve, bounded by two vertices or none.
///
/// The edge runs from its start vertex to its end vertex in the direction of
/// its oriented curve.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub node_id: NodeId,
    /// The start and end vertices, which may be the same vertex. `None` for
    /// a ring edge, which is a whole closed curve.
    pub ends: Option<[VertexId; 2]>,
    /// The fins of the edge, in clockwise order about it when looking along
    /// its direction. Empty for a wireframe edge.
    pub fins: Vec<FinId>,
    /// `None` on a tolerant edge, whose fins carry curves instead.
    pub curve: Option<CurveId>,
    /// `None` for an accurate edge, whose tolerance is half the linear resolution.
    pub tolerance: Option<f64>,
}

/// A point in space, the boundary of edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Vertex {
    pub node_id: NodeId,
    pub point: PointId,
    /// `None` for an accurate vertex, whose tolerance is half the linear resolution.
    pub tolerance: Option<f64>,
}

/// A geometric point owned by a body.
#[derive(Clone, Debug, PartialEq)]
pub struct PointEntity {
    pub node_id: NodeId,
    pub position: Point3,
}

/// The definition of a curve entity.
///
/// Curves that depend on other geometry in the body (trimmed curves,
/// SP-curves, intersection curves) will be further variants.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum CurveDef {
    /// A curve that stands on its own.
    Basic(Curve),
}

/// The definition of a surface entity.
///
/// Surfaces that depend on other geometry in the body (offset, swept, spun
/// and blend surfaces) will be further variants.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SurfaceDef {
    /// A surface that stands on its own.
    Basic(Surface),
}

impl CurveDef {
    /// The curve, when it stands on its own.
    pub fn as_basic(&self) -> Option<&Curve> {
        match self {
            CurveDef::Basic(curve) => Some(curve),
        }
    }
}

impl SurfaceDef {
    /// The surface, when it stands on its own.
    pub fn as_basic(&self) -> Option<&Surface> {
        match self {
            SurfaceDef::Basic(surface) => Some(surface),
        }
    }
}

macro_rules! def_from {
    ($def:ident, $geom:ident: $($ty:ident),+) => {
        impl From<$geom> for $def {
            fn from(geom: $geom) -> $def {
                $def::Basic(geom)
            }
        }
        $(impl From<openkernel_geom::$ty> for $def {
            fn from(geom: openkernel_geom::$ty) -> $def {
                $def::Basic(geom.into())
            }
        })+
    };
}

def_from!(CurveDef, Curve: Line, Circle, Ellipse, NurbsCurve, IntersectionCurve, TrimmedCurve, SpCurve);
def_from!(SurfaceDef, Surface: Plane, Cylinder, Cone, Sphere, Torus, NurbsSurface);

/// A curve owned by a body, with the sense the XT format stores on the curve.
///
/// The oriented tangent is the natural tangent when the sense is positive and
/// its opposite otherwise. Edges run in the oriented direction.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveEntity {
    pub node_id: NodeId,
    pub sense: Sense,
    pub def: CurveDef,
}

/// A surface owned by a body, with the sense the XT format stores on the surface.
///
/// The oriented normal is the natural normal when the sense is positive and
/// its opposite otherwise. A face's sense is relative to the oriented normal.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceEntity {
    pub node_id: NodeId,
    pub sense: Sense,
    pub def: SurfaceDef,
}

/// A reference to any entity of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityRef {
    Region(RegionId),
    Shell(ShellId),
    Face(FaceId),
    Loop(LoopId),
    Fin(FinId),
    Edge(EdgeId),
    Vertex(VertexId),
    Point(PointId),
    Curve(CurveId),
    Surface(SurfaceId),
}

macro_rules! entity_ref_from {
    ($($variant:ident($id:ty)),+) => {
        $(impl From<$id> for EntityRef {
            fn from(id: $id) -> EntityRef {
                EntityRef::$variant(id)
            }
        })+
    };
}

entity_ref_from!(
    Region(RegionId),
    Shell(ShellId),
    Face(FaceId),
    Loop(LoopId),
    Fin(FinId),
    Edge(EdgeId),
    Vertex(VertexId),
    Point(PointId),
    Curve(CurveId),
    Surface(SurfaceId)
);
