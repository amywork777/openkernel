use openkernel_geom::{Circle, Cylinder, GeomError, Line, Plane, Sphere};
use openkernel_math::{Aabb, Frame, Point3, Vec3};
use openkernel_topo::{Body, BodyKind, EdgeId, FaceId, Sense, ShellId, VertexId};
use std::fmt;

/// Why a modelling operation was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelError {
    /// A dimension is zero, negative or not finite.
    BadDimension(&'static str),
    /// The result would reach outside the size box.
    OutsideSizeBox,
    /// The geometry of the result is not well formed.
    Geometry(GeomError),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::BadDimension(what) => write!(f, "{what} must be positive and finite"),
            ModelError::OutsideSizeBox => write!(f, "the body would reach outside the size box"),
            ModelError::Geometry(e) => write!(f, "bad geometry: {e}"),
        }
    }
}

impl std::error::Error for ModelError {}

impl From<GeomError> for ModelError {
    fn from(e: GeomError) -> ModelError {
        ModelError::Geometry(e)
    }
}

fn check_dimension(value: f64, what: &'static str) -> Result<(), ModelError> {
    (value.is_finite() && value > 0.0)
        .then_some(())
        .ok_or(ModelError::BadDimension(what))
}

/// The start of every primitive: an empty solid body with a void shell on
/// the exterior region and a solid region with one shell.
struct Solid {
    body: Body,
    void_shell: ShellId,
    solid_shell: ShellId,
}

impl Solid {
    fn new() -> Solid {
        let mut body = Body::new(BodyKind::Solid);
        let void_shell = body.add_shell(body.exterior());
        let solid_region = body.add_region(true);
        let solid_shell = body.add_shell(solid_region);
        Solid {
            body,
            void_shell,
            solid_shell,
        }
    }

    /// Adds a face on a surface whose natural normal points out of the material.
    fn outward_face(&mut self, surface: impl Into<openkernel_topo::SurfaceDef>) -> FaceId {
        let surface = self.body.add_surface(surface, Sense::Positive);
        self.body.add_face(
            Some(surface),
            Sense::Positive,
            self.void_shell,
            self.solid_shell,
        )
    }

    /// Fails unless every one of `extremes` is inside the body's size box.
    fn finish(self, extremes: &[Point3]) -> Result<Body, ModelError> {
        let size_box = Aabb::size_box(self.body.res_size());
        if extremes
            .iter()
            .all(|&p| p.is_finite() && size_box.contains(p, 0.0))
        {
            Ok(self.body)
        } else {
            Err(ModelError::OutsideSizeBox)
        }
    }
}

/// The corners of the box that bounds a shape symmetric about the frame's z
/// axis, reaching `half_x` and `half_y` to each side and from `z0` to `z1`.
fn bounding_corners(frame: &Frame, half_x: f64, half_y: f64, z0: f64, z1: f64) -> Vec<Point3> {
    let mut corners = Vec::with_capacity(8);
    for x in [-half_x, half_x] {
        for y in [-half_y, half_y] {
            for z in [z0, z1] {
                corners.push(frame.point(x, y, z));
            }
        }
    }
    corners
}

/// A solid sphere of the given radius centred on the frame's origin.
///
/// The body has one face, a whole sphere with no loops, and no edges or
/// vertices. The sphere's poles are on the frame's z axis.
pub fn sphere(frame: &Frame, radius: f64) -> Result<Body, ModelError> {
    check_dimension(radius, "sphere radius")?;
    let mut solid = Solid::new();
    solid.outward_face(Sphere::new(frame.origin(), radius, frame.z(), frame.x())?);
    solid.finish(&bounding_corners(frame, radius, radius, -radius, radius))
}

/// A solid cylinder: a base circle of the given radius centred on the
/// frame's origin in its xy plane, extruded `height` along its z axis.
///
/// The body has three faces (the base, the top and the side), two circular
/// ring edges and no vertices.
pub fn cylinder(frame: &Frame, radius: f64, height: f64) -> Result<Body, ModelError> {
    check_dimension(radius, "cylinder radius")?;
    check_dimension(height, "cylinder height")?;
    let (origin, x, z) = (frame.origin(), frame.x(), frame.z());
    let top_centre = frame.point(0.0, 0.0, height);
    let mut solid = Solid::new();

    // Both circles run anticlockwise about the axis, seen from above.
    let base_circle = solid
        .body
        .add_curve(Circle::new(origin, z, x, radius)?, Sense::Positive);
    let top_circle = solid
        .body
        .add_curve(Circle::new(top_centre, z, x, radius)?, Sense::Positive);
    let base_edge = solid.body.add_edge(None, Some(base_circle));
    let top_edge = solid.body.add_edge(None, Some(top_circle));

    let base = solid.outward_face(Plane::new(origin, -z, x)?);
    let top = solid.outward_face(Plane::new(top_centre, z, x)?);
    let side = solid.outward_face(Cylinder::new(origin, z, radius, x)?);

    // Each loop keeps its face on the left, seen from outside the solid. Seen
    // from below, the base circle runs clockwise, so the base uses it reversed.
    let loops = [
        (base, base_edge, Sense::Negative),
        (top, top_edge, Sense::Positive),
        (side, base_edge, Sense::Positive),
        (side, top_edge, Sense::Negative),
    ];
    for (face, edge, sense) in loops {
        solid
            .body
            .add_loop(face, &[(edge, sense)])
            .expect("one edge use is a non-empty loop");
    }
    solid.finish(&bounding_corners(frame, radius, radius, 0.0, height))
}

/// A solid block: a base rectangle `x` by `y` centred on the frame's origin
/// in its xy plane, extruded `z` along its z axis.
///
/// The body has six planar faces, twelve straight edges and eight vertices.
pub fn block(frame: &Frame, x: f64, y: f64, z: f64) -> Result<Body, ModelError> {
    check_dimension(x, "block x extent")?;
    check_dimension(y, "block y extent")?;
    check_dimension(z, "block z extent")?;
    let axes = [frame.x(), frame.y(), frame.z()];
    let low = [-0.5 * x, -0.5 * y, 0.0];
    let high = [0.5 * x, 0.5 * y, z];
    let mut solid = Solid::new();

    // A corner is three bits: bit d says whether it is at the high end of axis d.
    let corner_position = |corner: usize| {
        let pick = |d: usize| {
            if corner >> d & 1 == 1 {
                high[d]
            } else {
                low[d]
            }
        };
        frame.point(pick(0), pick(1), pick(2))
    };
    let vertices: Vec<VertexId> = (0..8)
        .map(|corner| {
            let point = solid.body.add_point(corner_position(corner));
            solid.body.add_vertex(point)
        })
        .collect();

    // One edge per axis d and per corner at the low end of d, running to the high end.
    let mut edges = [[None::<EdgeId>; 8]; 3];
    for d in 0..3 {
        for corner in (0..8).filter(|corner| corner >> d & 1 == 0) {
            let far = corner | 1 << d;
            let line = Line::new(corner_position(corner), axes[d])?;
            let curve = solid.body.add_curve(line, Sense::Positive);
            edges[d][corner] = Some(
                solid
                    .body
                    .add_edge(Some([vertices[corner], vertices[far]]), Some(curve)),
            );
        }
    }
    // The use of the edge from corner `from` to the adjacent corner `to`.
    let edge_use = |from: usize, to: usize| {
        let d = (from ^ to).trailing_zeros() as usize;
        let edge = edges[d][from.min(to)].expect("adjacent corners share an edge");
        (
            edge,
            if from < to {
                Sense::Positive
            } else {
                Sense::Negative
            },
        )
    };

    for a in 0..3 {
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        for at_high in [false, true] {
            let fixed = if at_high { 1 << a } else { 0 };
            // Anticlockwise about +a, since b × c = a. The low face looks the other way.
            let mut ring = [
                fixed,
                fixed | 1 << b,
                fixed | 1 << b | 1 << c,
                fixed | 1 << c,
            ];
            let normal = if at_high {
                axes[a]
            } else {
                ring.reverse();
                -axes[a]
            };
            let face = solid.outward_face(Plane::new(corner_position(fixed), normal, axes[b])?);
            let uses: Vec<(EdgeId, Sense)> = (0..4)
                .map(|i| edge_use(ring[i], ring[(i + 1) % 4]))
                .collect();
            solid
                .body
                .add_loop(face, &uses)
                .expect("four edge uses are a non-empty loop");
        }
    }
    let extremes: Vec<Vec3> = (0..8).map(corner_position).collect();
    solid.finish(&extremes)
}
