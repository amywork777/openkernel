//! Modelling operations for openkernel.
//!
//! The primitive solids are each positioned by a [`Frame`]
//! and returned as a valid solid [`Body`]: an exterior void region and one
//! solid region, whose shells share the faces, with face normals pointing
//! away from the material.
#![forbid(unsafe_code)]

mod along;
mod blend;
mod boolean;
mod cdt;
mod chamfer;
mod draft;
mod facet;
mod heal;
mod loft;
mod mass;
mod offset;
mod pattern;
mod primitives;
mod query;
mod rolled;
mod sheet;
mod split;
mod sweep;
mod validity;

pub use along::{sweep_along, SweepOptions};
pub use blend::section::BlendSection;
pub use blend::{
    blend_corner, blend_edges, blend_edges_ordered, blend_setback_network, blend_tapered_chain,
    blend_variable, blend_variable_chain, blend_variable_network, blend_vertex, BlendError,
    MixedOrder,
};
pub use boolean::{
    boolean, boolean_many, imprint, intersect, subtract, unite, BooleanError, BooleanMode,
    BooleanOp, BooleanOptions, MeasurementError, Measurements, MeshMeasurementModel,
};
pub use chamfer::{
    blend_edges_with_section, blend_edges_with_tapered_section, blend_tapered, chamfer_edges,
    chamfer_edges_at_angle, chamfer_edges_by,
};
pub use draft::{draft_faces, DraftError};
pub use facet::{tessellate, FacetError, FacetOptions, Mesh};
pub use heal::{heal_body, HealOptions, HealReport, HealedBody};
pub use loft::{loft, LoftOptions};
pub use mass::{
    mass_properties, weighted_mass, Densities, MassError, MassProperties, WeightedMass,
};
pub use offset::{hollow, hollow_by, offset_body, offset_faces, OffsetError};
pub use pattern::{circular_pattern, copy_under, linear_pattern, mirror, mirror_image, pattern};
pub use primitives::{block, cone, cylinder, sphere, torus, ModelError};
pub use query::{
    clash, contains_point, distance_between, nearest_point, ray_hits, Clash, Enclosure, Nearest,
    Probe, QueryError, RayHit, Separation,
};
pub use split::{split_by_plane, Halves};
pub use sweep::{extrude, revolve, revolve_through, taper, Profile, ProfileCurve, ProfileSide};
pub use validity::solid_faults;

#[doc(no_inline)]
pub use openkernel_math::Frame;
#[doc(no_inline)]
pub use openkernel_topo::Body;

pub use sheet::{
    blend_sheet, boundary_sheet, draft_sheet, extend_sheet, extend_sheet_g2, extract_sheet,
    fill_sheet, network_sheet, offset_sheet, rational_fill_sheet, revolved_sheet, ruled_sheet,
    sew_sheets, surface_sheet, thicken_sheet, tolerant_sheet, trim_sheet, trim_sheet_wires,
    untrim_sheet, variable_offset_sheet, RationalSheetJet, SheetJet,
};

pub use sheet::{
    sheet_self_intersections, thicken_sheet_checked, SurfaceIntersection, SurfaceIntersectionReport,
};

pub use sheet::{
    arrange_sheet_self_intersections, arrange_sheets, blend_sheet_edges, canonicalize_sheet_charts,
    certify_sheet_injective, certify_sheet_offset, certify_sheets_injective, fillet_sheet_edge,
    fillet_sheets, imprint_sheet, SheetInjectivity, SheetOffsetRegularity,
};

pub use sheet::{loft_sheet, SheetGuide, SheetLoftOptions};
pub use sheet::{sweep_sheet, SheetSweepOptions};

pub use sheet::fill_sheet_edges;
