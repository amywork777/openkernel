//! STEP Part 21 interchange for B-reps.
#![forbid(unsafe_code)]
pub mod part21;
#[derive(Debug)]
pub enum Error {
    Syntax(usize),
    Invalid(u32, &'static str),
    Unsupported(String),
    Topology(Vec<openkernel_topo::Fault>),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(i) => write!(f, "STEP syntax error at byte {i}"),
            Self::Invalid(i, msg) => write!(f, "STEP entity #{i} ({msg})"),
            Self::Unsupported(msg) => write!(f, "unsupported STEP feature ({msg})"),
            Self::Topology(faults) => write!(f, "invalid STEP body ({faults:?})"),
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

mod hyperbola;
mod write;
pub use write::{
    write_assembly, write_general_boundary, write_graph, write_graph_with_options, write_parts,
    write_parts_with_options, write_plane_cut, write_text, write_text_with_options,
    write_with_datums, write_with_pmi, write_with_tessellation, write_with_traces, Schema,
    WriteOptions,
};
/// Flat product structure. Definitions are shared by occurrences.
pub struct Assembly {
    pub parts: Vec<openkernel_topo::Body>,
    pub instances: Vec<Instance>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<P = usize> {
    /// A body index in a flat assembly or a typed reference in a graph.
    pub part: P,
    pub transform: openkernel_math::Transform,
}
fn check(body: &openkernel_topo::Body) -> Result<()> {
    let faults = openkernel_topo::check(body);
    if faults.is_empty() {
        Ok(())
    } else {
        Err(Error::Topology(faults))
    }
}
mod read;
pub use read::{
    read_assembly, read_for_healing, read_general_boundary, read_graph, read_graph_for_healing,
    read_plane_cut, read_tessellated, read_text, read_with_datums, read_with_pmi,
    read_with_tolerance, read_with_traces, TessellatedMesh,
};

/// Local occurrences by assembly. Index zero is the root.
pub struct AssemblyGraph {
    pub parts: Vec<openkernel_topo::Body>,
    pub assemblies: Vec<Vec<Instance<Component>>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Body(usize),
    Assembly(usize),
}

fn validate_graph(assemblies: &[Vec<Instance<Component>>], parts: usize) -> Result<()> {
    let invalid = || Error::Unsupported("invalid assembly graph".into());
    if parts == 0 {
        return Err(invalid());
    }
    let mut incoming = vec![0usize; assemblies.len()];
    let mut used = vec![false; parts];
    for occurrences in assemblies {
        for instance in occurrences {
            let t = instance.transform;
            if t.scale() != 1. || t.is_reflection() || !t.offset().is_finite() {
                return Err(Error::Unsupported("expected rigid placement".into()));
            }
            match instance.part {
                Component::Body(i) => *used.get_mut(i).ok_or_else(invalid)? = true,
                Component::Assembly(i) => *incoming.get_mut(i).ok_or_else(invalid)? += 1,
            }
        }
    }
    if incoming.first() != Some(&0) || used.contains(&false) {
        return Err(invalid());
    }
    // A child enters the queue only after all parents have been visited.
    let mut stack = vec![0];
    let mut seen = 0;
    while let Some(i) = stack.pop() {
        seen += 1;
        for instance in &assemblies[i] {
            if let Component::Assembly(j) = instance.part {
                incoming[j] -= 1;
                if incoming[j] == 0 {
                    stack.push(j);
                }
            }
        }
    }
    if seen != assemblies.len() {
        return Err(invalid());
    }
    Ok(())
}

// For positive rational weights containment of the control hull proves
// containment of the whole UV curve. Do not silently clamp a definition
// outside the bounds of a non-periodic patch.
fn check_uv(s: &openkernel_geom::Surface, c: &openkernel_geom::NurbsCurve) -> Result<()> {
    let inside = |x: f64, r: openkernel_geom::ParamRange| {
        r.periodic || (r.interval.low..=r.interval.high).contains(&x)
    };
    if c.points()
        .iter()
        .any(|p| !inside(p.x, s.u_range()) || !inside(p.y, s.v_range()))
    {
        return Err(Error::Unsupported("UV hull outside surface domain".into()));
    }
    Ok(())
}

/// A semantic AP242 form tolerance attached to one face. Values are in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormTolerance {
    pub face: openkernel_topo::FaceId,
    pub kind: FormKind,
    pub magnitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind {
    Flatness,
    Cylindricity,
    /// Circular sections of a cylindrical, conical or spherical face.
    Roundness,
    /// Profile of a single surface without a datum reference.
    SurfaceProfile,
}

impl FormKind {
    fn entity(self) -> &'static str {
        match self {
            Self::Flatness => "FLATNESS_TOLERANCE",
            Self::Cylindricity => "CYLINDRICITY_TOLERANCE",
            Self::Roundness => "ROUNDNESS_TOLERANCE",
            Self::SurfaceProfile => "SURFACE_PROFILE_TOLERANCE",
        }
    }

    fn from_entity(name: &str) -> Option<Self> {
        [
            Self::Flatness,
            Self::Cylindricity,
            Self::Roundness,
            Self::SurfaceProfile,
        ]
        .into_iter()
        .find(|kind| kind.entity() == name)
    }
}

impl FormTolerance {
    fn validate(self, body: &openkernel_topo::Body, id: u32) -> Result<()> {
        use openkernel_geom::Surface;
        if !(body.contains(self.face) && self.magnitude.is_finite() && self.magnitude > 0.) {
            return Err(Error::Invalid(id, "invalid form tolerance"));
        }
        if self.kind == FormKind::SurfaceProfile && body.face(self.face).surface.is_some() {
            return Ok(());
        }
        match (
            self.kind,
            body.face(self.face)
                .surface
                .and_then(|s| body.surface(s).def.as_basic()),
        ) {
            (FormKind::Flatness, Some(Surface::Plane(_)))
            | (FormKind::Cylindricity, Some(Surface::Cylinder(_)))
            | (
                FormKind::Roundness,
                Some(Surface::Cylinder(_) | Surface::Cone(_) | Surface::Sphere(_)),
            ) => Ok(()),
            _ => Err(Error::Invalid(id, "form tolerance does not match face")),
        }
    }
}

/// A planar orientation tolerance in metres, relative to one planar datum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatumTolerance {
    pub face: openkernel_topo::FaceId,
    pub kind: DatumKind,
    pub magnitude: f64,
    pub datum_face: openkernel_topo::FaceId,
    pub datum: char,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatumKind {
    Parallelism,
    Perpendicularity,
}

impl DatumKind {
    fn entity(self) -> &'static str {
        match self {
            Self::Parallelism => "PARALLELISM_TOLERANCE",
            Self::Perpendicularity => "PERPENDICULARITY_TOLERANCE",
        }
    }
    fn from_entity(name: &str) -> Option<Self> {
        [Self::Parallelism, Self::Perpendicularity]
            .into_iter()
            .find(|k| k.entity() == name)
    }
}

fn validate_datums(body: &openkernel_topo::Body, specs: &[DatumTolerance]) -> Result<()> {
    let mut labels = std::collections::BTreeMap::new();
    for spec in specs {
        if !spec.datum.is_ascii_uppercase()
            || spec.face == spec.datum_face
            || labels
                .insert(spec.datum, spec.datum_face)
                .is_some_and(|f| f != spec.datum_face)
        {
            return Err(Error::Invalid(0, "invalid or ambiguous datum"));
        }
        for face in [spec.face, spec.datum_face] {
            if !body.contains(face)
                || !matches!(
                    body.face(face)
                        .surface
                        .and_then(|s| body.surface(s).def.as_basic()),
                    Some(openkernel_geom::Surface::Plane(_))
                )
            {
                return Err(Error::Invalid(
                    0,
                    "orientation tolerance requires planar faces",
                ));
            }
        }
        if !(spec.magnitude.is_finite() && spec.magnitude > 0.) {
            return Err(Error::Invalid(0, "invalid orientation tolerance"));
        }
    }
    Ok(())
}
