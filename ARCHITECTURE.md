# openkernel architecture

openkernel is a clean-room, open source boundary-representation (B-rep) CAD
kernel in Rust, licensed Apache-2.0. Its long-term goal is full `.x_t`
compatibility: read and write the Parasolid XT transmit format and behave the
way the public XT reference says a model behaves.

It is written only from public material. Every source is logged in
`SOURCES.md`. See "Clean-room rules" at the end.

Owner of this document: Fable. Astra proposes changes in `COORDINATION.md`.

## 1. Design principles

1. **The logical model is the one in the public XT reference.** The reference
   describes the model twice: a logical view ("Entity definitions": body,
   region, shell, face, loop, fin, edge, vertex) and a schema view (the nodes
   in a file, with chains, back-pointers and dummy fins). The kernel stores the
   logical view. The XT crate converts to and from the schema view. Nothing in
   the core knows about chains, node indices or dummy fins.
2. **One owner per fact.** A relationship is stored once and derived
   everywhere else. For example a fin's forward vertex is derived from its
   edge and sense, and is never stored.
3. **Invalid states are hard to build.** Typed ids, enums instead of flag
   pairs, and all mutation through `Body` methods that keep back-references in
   step. A checker reports what the types cannot rule out.
4. **No dependencies in the core.** `openkernel-math`, `openkernel-geom`, `openkernel-topo` and
   `openkernel-model` use only `std`.
5. **Names are ours.** Entity class names (body, region, shell, face, loop,
   fin, edge, vertex) come from the public XT reference. Function names are
   plain Rust names chosen here. No vendor API names.

## 2. Workspace

```
openkernel/
  Cargo.toml              workspace: crates/* and xt                  Fable
  LICENSE  NOTICE                                                     Fable
  ARCHITECTURE.md                                                     Fable
  COORDINATION.md  SOURCES.md                                         both, append only
  crates/
    math/     openkernel-math    vectors, frames, transforms, tolerances   Fable
    geom/     openkernel-geom    curves and surfaces, analytic and NURBS   Fable
    topo/     openkernel-topo    B-rep model, build API, checker, compare  Fable
    model/    openkernel-model   modelling operations: primitives now      Fable
    openkernel/                  facade crate that re-exports the others   Fable
  xt/         openkernel-xt      XT text reader and writer, notes, corpus  Astra
  .github/                       CI                                        Astra
```

Dependency direction, each crate depending only on those to its left:

```
math  <-  geom  <-  topo  <-  model
                          <-  xt
                                     <-  openkernel
```

`openkernel-xt` does not depend on `openkernel-model`, except as a
dev-dependency so its tests can round-trip primitives. CI runs `cargo fmt
--check`, `cargo clippy -D warnings` and `cargo test` on the whole workspace.

## 3. Units, tolerances and size

From the XT reference (BODY fields `res_size`, `res_linear`; edge and vertex
tolerance):

| Quantity | Value | Where |
| --- | --- | --- |
| Linear resolution | `1.0e-8` | `openkernel_math::tol::LINEAR`, also stored per body |
| Size box | `1000` (so coordinates lie in ±500) | `openkernel_math::tol::SIZE_BOX`, also per body |
| Accurate edge or vertex | tolerance is unset, treated as half the linear resolution | `Option<f64>`, `None` = accurate |
| Tolerant edge or vertex | explicit tolerance | `Some(t)` |
| Angular resolution | `1.0e-11` rad | `openkernel_math::tol::ANGULAR`, kernel choice, not in the file |

The kernel is unitless like the format. By convention one unit is one metre
and angles are radians.

## 4. Geometry (`openkernel-geom`, `crates/geom`)

Every curve and surface has the parametrisation given in the XT reference, so
a parameter value means the same thing in a file and in the kernel.

Curves, `enum Curve`:

| Variant | Parametrisation | Fields |
| --- | --- | --- |
| `Line` | `R(t) = P + tD` | `point`, `direction` (unit) |
| `Circle` | `R(t) = C + rX cos t + rY sin t` | `centre`, `normal`, `x_axis`, `radius`; `Y = normal × x_axis` |
| `Ellipse` | `R(t) = C + aX cos t + bY sin t` | `centre`, `normal`, `x_axis`, `major_radius`, `minor_radius` |
| `Nurbs` | rational or polynomial B-spline | see below |

Surfaces, `enum Surface`:

| Variant | Parametrisation | Fields |
| --- | --- | --- |
| `Plane` | `R(u,v) = P + uX + vY` | `point`, `normal`, `x_axis`; `Y = normal × x_axis` |
| `Cylinder` | `R(u,v) = P + rX cos u + rY sin u + vA` | `point`, `axis`, `radius`, `x_axis`; `Y = axis × x_axis` |
| `Cone` | `R(u,v) = P − vA + (X cos u + Y sin u)(r + v tan a)` | `point`, `axis`, `radius`, `sin_half_angle`, `cos_half_angle`, `x_axis` |
| `Sphere` | `R(u,v) = C + (X cos u + Y sin u) r cos v + rA sin v` | `centre`, `radius`, `axis`, `x_axis` |
| `Torus` | `R(u,v) = C + (X cos u + Y sin u)(a + b cos v) + bA sin v` | `centre`, `axis`, `major_radius`, `minor_radius`, `x_axis` |
| `Nurbs` | rational or polynomial tensor-product B-spline | see below |

The natural tangent of a curve is the direction of increasing parameter. The
natural normal of a surface is `dR/du × dR/dv`. With the formulas above the
natural normal of a cylinder, sphere and torus points away from the axis or
centre, and the natural normal of a plane is its `normal` field.

NURBS (`NurbsCurve`, `NurbsSurface`) store the expanded knot vector
(`n_knots = n_vertices + degree + 1`), control points in 3-space and optional
weights. `KnotVector::from_distinct(knots, multiplicities)` and
`KnotVector::distinct()` convert to and from the distinct-knots plus
multiplicities form used by the XT nodes `KNOT_SET` and `KNOT_MULT`.
`periodic` and `closed` flags are carried. Homogeneous control vertices
(`x·w, y·w, z·w, w`, `vertex_dim = 4`) are converted by
`from_homogeneous` / `to_homogeneous`.

Not in milestone 1, planned as later variants: intersection curves, trimmed
curves, SP-curves, foreign geometry, offset, swept, spun and blend surfaces.
Several of these refer to other geometry. They will be added to the
entity-level enums in `openkernel-topo` (`CurveDef`, `SurfaceDef`), which are
`#[non_exhaustive]` for that reason, and will refer to their dependants by id.

## 5. Topology (`openkernel-topo`, `crates/topo`)

### 5.1 Entities

A `Body` owns all of its topology and geometry in typed arenas. Ids
(`RegionId`, `ShellId`, `FaceId`, `LoopId`, `FinId`, `EdgeId`, `VertexId`,
`PointId`, `CurveId`, `SurfaceId`) are small copyable indices valid only in
the body that issued them. A body is a self-contained value: it can be cloned,
sent between threads and dropped without a session.

| Entity | Stored fields | Meaning (XT reference, "Entity definitions") |
| --- | --- | --- |
| `Body` | `kind`, `regions` (first is the exterior), `res_size`, `res_linear`, arenas | Faces, edges and vertices plus the regions they divide space into |
| `Region` | `solid: bool`, `shells` | Open connected subset of space, solid or void. The exterior region is infinite and void |
| `Shell` | `region`, `faces: Vec<FaceUse>`, `wire_edges`, `vertex` | Connected component of a region's boundary. `FaceUse = (face, Side)`. `vertex` only for an acorn shell |
| `Face` | `loops`, `surface: Option<SurfaceId>`, `sense`, `front_shell`, `back_shell` | Open connected subset of a surface. May have zero loops |
| `Loop` | `face`, `boundary: LoopBoundary` | Connected component of a face's boundary. `LoopBoundary::Fins(ring)` or `LoopBoundary::Vertex(v)` for an isolated loop |
| `Fin` | `loop_id`, `edge`, `sense`, `curve: Option<CurveId>` | Oriented use of an edge by a loop. `curve` only on tolerant edges |
| `Edge` | `ends: Option<[VertexId; 2]>` (start, end), `fins` (ordered ring), `curve: Option<CurveId>`, `tolerance: Option<f64>` | Open connected subset of a curve. `ends == None` is a ring edge. No fins means a wireframe edge |
| `Vertex` | `point: PointId`, `tolerance: Option<f64>` | A point in space |

Geometry entities carry the geometric definition plus the sense that the XT
format stores on the geometry node:

```rust
pub struct PointEntity   { pub node_id: NodeId, pub position: Point3 }
pub struct CurveEntity   { pub node_id: NodeId, pub sense: Sense, pub def: CurveDef }
pub struct SurfaceEntity { pub node_id: NodeId, pub sense: Sense, pub def: SurfaceDef }
```

Every entity except a fin has a `NodeId`, a non-zero integer unique in its
body. The body hands them out and tracks the highest one. A reader may set
them explicitly so that ids in a file survive a round trip.

### 5.2 Orientation rules

These are the rules of the XT reference, stated once.

- **Oriented surface.** A `SurfaceEntity` has normal `natural normal × sense`.
- **Face normal.** `face.sense` is relative to the oriented surface, so the
  face normal is parallel to the natural surface normal exactly when
  `face.sense == surface.sense`. This is the rule in "Curve and Surface
  Senses", and it means the reader and writer copy both sense fields
  unchanged.
- **Front and back.** The front of a face is the side its normal points to.
  A shell that uses a face with `Side::Front` belongs to the region on the
  front side. In XT terms a shell's back-faces (`SHELL.face`) are its
  `Side::Back` uses and its front-faces (`SHELL.front_face`) are its
  `Side::Front` uses.
- **Solid bodies.** Every face has a solid region behind it and a void region
  in front of it. Face normals point away from material.
- **Oriented curve and edge direction.** A `CurveEntity` has tangent
  `natural tangent × sense`. An edge runs from its start vertex to its end
  vertex in the direction of its oriented curve. XT stores this in
  `curve->sense`.
- **Fin sense.** `Positive` when the fin, and so its loop, runs in the edge
  direction. The forward vertex of a fin is the edge's end vertex when the
  sense is positive and the start vertex otherwise. It is derived, never
  stored.
- **Loop direction.** Seen from above the face, looking along the loop, the
  face is on the left.
- **Fin ring of an edge.** Ordered clockwise about the edge when looking
  along the edge direction.

### 5.3 Body kinds

`BodyKind::{Solid, Sheet, Wire, General}` map to XT `body_type` 1, 3, 2, 6.
An acorn body is a wire body whose only shell is a single vertex. The
restrictions the reference lists for the manifold kinds are enforced by the
checker, not by the type.

### 5.4 Build API

Everything that creates topology, including the primitives and the XT reader,
goes through one small set of `Body` methods. Each call takes complete data
and keeps back-references consistent.

```rust
impl Body {
    pub fn new(kind: BodyKind) -> Body;                 // creates the exterior void region
    pub fn exterior(&self) -> RegionId;

    pub fn add_point(&mut self, position: Point3) -> PointId;
    pub fn add_curve(&mut self, def: impl Into<CurveDef>, sense: Sense) -> CurveId;
    pub fn add_surface(&mut self, def: impl Into<SurfaceDef>, sense: Sense) -> SurfaceId;

    pub fn add_region(&mut self, solid: bool) -> RegionId;
    pub fn add_shell(&mut self, region: RegionId) -> ShellId;
    pub fn add_vertex(&mut self, point: PointId) -> VertexId;
    pub fn add_edge(&mut self, ends: Option<[VertexId; 2]>, curve: Option<CurveId>) -> EdgeId;
    pub fn add_face(&mut self, surface: Option<SurfaceId>, sense: Sense,
                    front: ShellId, back: ShellId) -> FaceId;
    pub fn add_loop(&mut self, face: FaceId, uses: &[(EdgeId, Sense)]) -> Result<LoopId, BuildError>;
    pub fn add_vertex_loop(&mut self, face: FaceId, vertex: VertexId) -> LoopId;
    pub fn add_wire_edge(&mut self, shell: ShellId, edge: EdgeId);
    pub fn set_acorn_vertex(&mut self, shell: ShellId, vertex: Option<VertexId>);

    pub fn set_kind(&mut self, kind: BodyKind);
    pub fn set_resolution(&mut self, res_size: f64, res_linear: f64) -> Result<(), BuildError>;
    pub fn set_region_solid(&mut self, region: RegionId, solid: bool);
    pub fn set_face_surface(&mut self, face: FaceId, surface: Option<SurfaceId>, sense: Sense);
    pub fn set_edge_curve(&mut self, edge: EdgeId, curve: Option<CurveId>);
    pub fn set_fin_curve(&mut self, fin: FinId, curve: Option<CurveId>);
    pub fn set_edge_tolerance(&mut self, edge: EdgeId, tolerance: Option<f64>) -> Result<(), BuildError>;
    pub fn set_vertex_tolerance(&mut self, vertex: VertexId, tolerance: Option<f64>) -> Result<(), BuildError>;
    pub fn set_edge_fin_order(&mut self, edge: EdgeId, ring: &[FinId]) -> Result<(), BuildError>;
    pub fn set_point_position(&mut self, point: PointId, position: Point3);
    pub fn set_node_id(&mut self, entity: impl Into<EntityRef>, node_id: NodeId);
}
```

Read access is by accessor and iterator: `body.face(id) -> &Face`,
`body.faces()`, `body.loop_(id).fins()`, `body.census()` and so on. Entity
fields are public for reading through `&Face` and the like. Mutation is only
through `Body`.

Derived relations are computed, never stored: `fin_vertex`,
`fin_start_vertex`, `fin_face`, `edges_at`, `faces_of_edge`,
`face_orientation` (face sense combined with surface sense), `face_normal`,
`edge_curve` and `edge_interval` (the part of its curve an edge covers, found
by projecting its vertices, since the format stores no parameter bounds on an
edge).

Methods panic when given an id that is not live in the body, as slice
indexing does. Entities cannot yet be deleted. Deletion arrives with the
Euler operators in milestone 2.

### 5.5 Checker

`openkernel_topo::check(&Body) -> Vec<Fault>` reports, without panicking, in
stages:

1. references: dangling ids, and relationships recorded differently at their
   two ends. If any are found the later stages are skipped;
2. node-ids: duplicates;
3. structure: a solid exterior region, empty or malformed shells, loops whose
   fins are not nose to tail, an edge used twice in one direction by a loop,
   a ring edge sharing a loop, wireframe edges filed wrongly, unused vertices;
4. body kind: the restrictions on solid, sheet and wire bodies from the
   reference (regions, dimension, two fins of opposite sense per edge in a
   solid, solid behind and void in front of every face), connectivity of each
   shell, and the Euler–Poincaré formula for each shell of a solid body;
5. geometry: malformed definitions, points outside the size box, missing
   surfaces and curves, tolerant edges with curves of their own, vertices off
   their edge's curve, edge curves off the surfaces of adjacent faces, and
   loops of planar faces that run the wrong way round.

Each `Fault` has a `FaultCode`, the entity at fault and a sentence. An empty
result means the body is valid as far as milestone 1 can tell. The XT crate
runs it after reading and before writing.

The Euler–Poincaré test is `V + R − E + 2F − L ≤ 2` and even, where `R` counts
ring edges, which have no vertex of their own. For a closed orientable
surface of genus `G` whose faces are discs with holes the left side is
`2 − 2G`. A face with handles of its own (a whole torus as one face) adds
twice its genus to the left side, but the surface's genus is at least the sum
of its faces', so the value still cannot exceed 2 and the test never rejects
a valid shell.

Not yet checked: loop orientation on curved faces, the vertex-manifold rule
of solid and sheet bodies, self-intersection of geometry and face/face
clashes.

### 5.6 Comparison

`openkernel_topo::compare(&a, &b) -> Result<(), Difference>` checks that two
bodies are the same model by matching entities on node-id. Topology must
match exactly, where the start of a ring of fins and the order of unordered
sets do not count. Reals must match to the linear resolution, or to the
tolerance given to `compare_with`. It exists for round-trip tests.

### 5.7 Euler operators (milestone 2)

Local operators (make an edge and a vertex, split a face with an edge, and
their inverses) will live in `openkernel_topo::euler`, built on the build API
plus entity deletion. They are the base for sweeps, booleans and blends.
Milestone 1 does not need them: the primitives and the reader use the build
API directly.

## 6. Modelling operations (`openkernel-model`, `crates/model`)

Milestone 1 has the primitives. Each takes a `Frame` (origin, z axis, x axis)
and returns a valid solid `Body`.

| Function | Shape | Topology |
| --- | --- | --- |
| `block(frame, x, y, z)` | Base rectangle centred on the origin in the frame's xy plane, extruded `z` along the axis | 6 planar faces, 12 line edges, 8 vertices |
| `cylinder(frame, radius, height)` | Base circle centred on the origin, extruded `height` along the axis | 3 faces (2 planes, 1 cylinder), 2 circular ring edges, no vertices |
| `sphere(frame, radius)` | Centred on the origin | 1 spherical face with no loops, no edges, no vertices |

The ring edges and the loop-less face follow the XT reference: a loop may be
a single fin on a ring edge with no vertices, and a face may have no loops.

Each solid has two regions, the exterior void and one solid region, with one
shell each. The two shells use the same faces, the void shell on the front
and the solid shell on the back.

## 7. XT interchange (`openkernel-xt`, `xt/`, Astra)

`openkernel-xt` owns the schema view: node types and field order, the text
encoding, node indices, chains, dummy fins, geometric-owner nodes, attributes
and headers. It already has a record layer (`Part`, one typed record per
node). The adapter between records and `openkernel_topo::Body` also lives in
`xt/` and is Astra's to shape. The core asks only for this much:

```rust
// xt/src/lib.rs
pub fn read_text(input: &str) -> Result<Vec<openkernel_topo::Body>, XtError>;
pub fn write_text(bodies: &[&openkernel_topo::Body], options: &WriteOptions) -> Result<String, XtError>;
```

The facade re-exports the crate as `openkernel::xt`. What the reader and
writer support today, and what they refuse, is listed in `xt/README.md`.

Mapping between the two views:

| XT schema view | Core logical view |
| --- | --- |
| `BODY.region` chain, first is infinite | `body.regions()`, first is `body.exterior()` |
| `SHELL.face` and `FACE.next/previous` | uses with `Side::Back` in `shell.faces` order |
| `SHELL.front_face` and `FACE.next_front/previous_front` | uses with `Side::Front` |
| `FACE.shell`, `FACE.front_shell` | `body.shells_of(face)` |
| `LOOP.fin`, `FIN.forward/backward` | `LoopBoundary::Fins` ring order |
| isolated loop's lone fin | `LoopBoundary::Vertex` |
| `FIN.other` ring, `EDGE.fin` | `edge.fins` order. The first positive fin is the natural `EDGE.fin` |
| dummy fins | written when an edge lacks a positive or a negative fin, dropped on read |
| `FIN.vertex`, `VERTEX.fin`, `FIN.next_at_vx` | derived from `edge.ends` and `fin.sense` |
| `EDGE.owner`, `VERTEX.owner`, `BODY.edge`, `BODY.vertex` chains | derived from arena order and shell membership |
| `curve.sense`, `surface.sense`, `FACE.sense`, `FIN.sense` | copied unchanged |
| `next_on_surface`, `next_on_curve` chains, `surface.owner`, `curve.owner` | derived from which faces and edges share an id |
| boundary and construction geometry chains | boundary means referenced by topology, construction means unreferenced |
| `tolerance` null-double | `None` |
| `node_id`, `BODY.highest_node_id` | `NodeId`, `body.highest_node_id()` |
| `res_size`, `res_linear` | `body.res_size`, `body.res_linear` |
| `KNOT_SET` + `KNOT_MULT`, `BSPLINE_VERTICES` | `KnotVector::from_distinct`, `from_homogeneous` |

Anything the core cannot yet represent (attributes, groups, assemblies,
instances, the geometry types listed as later in section 4) is reported by the
reader as a typed "unsupported" error or warning, never silently dropped.
Astra keeps the list of unsupported features in `xt/`.

Round-trip equality is checked with `openkernel_topo::compare`, section 5.6.
The acceptance test for milestone 1 is `crates/openkernel/tests/roundtrip.rs`.

## 8. Roadmap

| Milestone | Content | State |
| --- | --- | --- |
| 1 | Data model, analytic and NURBS geometry, block, cylinder and sphere, checker, XT text round trip of a simple solid | Done |
| 2 | Euler operators and entity deletion, attributes and groups, trimmed curves, SP-curves, tolerant edges, NURBS in XT, cone and torus primitives, sheet and wire bodies in XT, transforms, tessellation, mass properties | Next |
| 3 | Intersection curves, surface/surface and curve/surface intersection, booleans, sweeps | |
| 4 | Offset, swept, spun and blend surfaces, blending, assemblies, XT binary | |

Known gaps and open questions after milestone 1:

- No file written by openkernel has been opened in Parasolid or a
  Parasolid-based application, and no file from one has been read. The
  clean-room rules keep vendor software out of development, so this needs
  someone with a licensed application to try the files in
  `xt/tests/corpus` or from `cargo run -p openkernel --example primitives`.
- The cone is `R(u,v) = P − vA + (X cos u + Y sin u)(r + v tan a)`, with
  the apex on the `+A` side of `P`. The reference defines the natural normal
  as `dP/du × dP/dv`, which for this formula points towards the axis, unlike
  the cylinder, sphere and torus. The formula and the axis remark are
  printed identically in the XT references of October 2006, April 2008 and
  November 2008 and in the XT annexes of the JT file format references up
  to v10.6 (2026), so the core follows it. These are reprints of one text.
  The only stronger check is a cone face in a file written by the vendor's
  software, which is outside what development may use for now.
- The reference does not say in which order `BSPLINE_VERTICES` holds the
  control points of a surface. The core and the XT adapter use `v` varying
  fastest. For periodic B-geometry the reference recommends repeating the
  first `degree` vertices at the end with matching knot intervals, and
  `n_knots = n_vertices + degree + 1` in expanded terms, with the first and
  last `degree` knots outside the defined range. It recommends rather than
  requires this.
- Parameter ranges of periodic geometry are `[0, 2π)` here. The reference
  does not give ranges, and nothing in a file depends on them yet.

## 9. Clean-room rules

- Use only public material: the publicly published XT format reference,
  academic literature, and permissively licensed open source for ideas.
- Never download, open, disassemble or consult vendor binaries, SDKs,
  headers, licensed documentation or leaked code.
- Do not copy vendor API names. The entity and node names that appear in the
  public format reference are used only where the format requires them.
- Log every source in `SOURCES.md` before relying on it.
