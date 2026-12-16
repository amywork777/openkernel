//! The B-rep model of openkernel.
//!
//! A [`Body`] owns its topology (regions, shells, faces, loops, fins, edges
//! and vertices) and the geometry attached to it. The model is the logical
//! one described in the public XT format reference, without the chains,
//! back-pointers and dummy fins a file uses to store it. See
//! `ARCHITECTURE.md` for the orientation rules.
#![forbid(unsafe_code)]

mod attribute;
mod body;
mod check;
mod compare;
mod entity;
mod euler;
mod healing;
mod id;
mod outline;

pub use attribute::{
    Action, Attribute, AttributeDef, AttributeDefId, AttributeError, AttributeId, Event, FieldKind,
    FieldValue, Group, GroupId, GroupKind, Owner, OwnerKind,
};
pub use body::{Body, BuildError, Census, EdgeInterval};
pub use check::{check, Fault, FaultCode};
pub use compare::{compare, compare_with, Difference};
pub use entity::{
    BodyKind, CurveDef, CurveEntity, CurveId, Edge, EdgeId, EntityRef, Face, FaceId, FaceUse, Fin,
    FinId, Loop, LoopBoundary, LoopId, PointEntity, PointId, Region, RegionId, Sense, Shell,
    ShellId, Side, SurfaceDef, SurfaceEntity, SurfaceId, Vertex, VertexId,
};
pub use euler::EulerError;
pub use id::{Id, NodeId};
pub use outline::{EdgePolyline, FaceOutline, OutlineFault, OutlineLoop, OutlinePoint};
