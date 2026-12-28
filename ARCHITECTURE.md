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
    model/    openkernel-model   primitives, tessellation, mass properties Fable
    openkernel/                  facade crate that re-exports the others   Fable
    corpus/   openkernel-corpus  generated test bodies and oracles         Astra
    step/     openkernel-step    STEP reader and writer                    Astra
    bench/    openkernel-bench   benchmarks behind BENCHMARKS.md           both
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
| `Intersection` | a branch of the intersection of two surfaces | the two surfaces and a chart of points with tangents and surface parameters, §4.1 |
| `Trimmed` | the basis curve's own parameter | `basis`, `interval` (low below high) |
| `Sp` | the parameter of a 2D B-curve in a surface | `surface`, `uv` (a `NurbsCurve` with points `(u, v, 0)`) |

Surfaces, `enum Surface`:

| Variant | Parametrisation | Fields |
| --- | --- | --- |
| `Plane` | `R(u,v) = P + uX + vY` | `point`, `normal`, `x_axis`; `Y = normal × x_axis` |
| `Cylinder` | `R(u,v) = P + rX cos u + rY sin u + vA` | `point`, `axis`, `radius`, `x_axis`; `Y = axis × x_axis` |
| `Cone` | `R(u,v) = P + vA + (X cos u + Y sin u)(r + v tan a)` | `point`, `axis`, `radius`, `sin_half_angle`, `cos_half_angle`, `x_axis` |
| `Sphere` | `R(u,v) = C + (X cos u + Y sin u) r cos v + rA sin v` | `centre`, `radius`, `axis`, `x_axis` |
| `Torus` | `R(u,v) = C + (X cos u + Y sin u)(a + b cos v) + bA sin v` | `centre`, `axis`, `major_radius`, `minor_radius`, `x_axis` |
| `Nurbs` | rational or polynomial tensor-product B-spline | see below |

The natural tangent of a curve is the direction of increasing parameter. The
natural normal of a surface is `dR/du × dR/dv`. With the formulas above the
natural normal of a cylinder, cone, sphere and torus points away from the
axis or centre, and the natural normal of a plane is its `normal` field.

The cone is the one formula that is not the reference's. Every edition
prints `P − vA`, with the axis pointing at the apex. Files written by
Parasolid have the axis pointing from the apex into the half in use, the
radius growing along it, and the natural normal outward (§8), and the
kernel holds a cone as those files do. Its apex is at `v = −r / tan a`,
behind `point`.

NURBS (`NurbsCurve`, `NurbsSurface`) store the expanded knot vector
(`n_knots = n_vertices + degree + 1`), control points in 3-space and optional
weights. `KnotVector::from_distinct(knots, multiplicities)` and
`KnotVector::distinct()` convert to and from the distinct-knots plus
multiplicities form used by the XT nodes `KNOT_SET` and `KNOT_MULT`.
`periodic` and `closed` flags are carried. Homogeneous control vertices
(`x·w, y·w, z·w, w`, `vertex_dim = 4`) are converted by
`from_homogeneous` / `to_homogeneous`.

A parameter outside the domain of periodic B-geometry is taken round to
the same point inside it. Elsewhere it is held at the nearer end.

A B-surface of degree below eight each way is evaluated as the sum of its
active control points times their basis functions, with the slopes of
the basis functions for the derivatives, all held on the stack
(`bspline::basis_and_slopes`). Higher degrees and B-curves go through de
Boor's algorithm. `NurbsSurface::iso_curve` gives the curve of the
surface at one value of either parameter as a B-curve.

A trimmed curve says which part of its basis curve is meant. It has no
direction of its own: the sense of the curve entity that holds it says
whether an edge runs from `low` to `high` or back. An SP-curve lies exactly
in its surface, and is how each fin of a tolerant edge says where the edge
is on that fin's face (§5.10). `SpCurve::project` drops a curve into a
surface by fitting a cubic through its surface parameters, with more
points until the fit is within a tolerance. `NurbsCurve::interpolate` puts
a curve through points (chord-length parameters, averaged knots).

`Curve::breaks` gives the parameters between which a curve is smooth: the
knots of a B-curve, the knots of the 2D curve of an SP-curve, the chart
points of an intersection curve. Whatever samples or integrates along a
curve stops at them.

Nearest-point searches on B-geometry start from samples in every knot
span. The samples are worked out once and kept with the curve or surface,
in blocks with bounding boxes (`crates/geom/src/samples.rs`), so a search
measures to few of them. They are no part of the value: equality ignores
them and a copy shares them.

A B-surface can be made over again in three ways that keep every point
at its parameters, all by one fit: the surface on given knots that has
given values at the means of successive knots (the Greville sites), solved
along one direction and then the other with banded elimination.
`NurbsSurface::clamped` repeats the end knots of a surface whose knots run
on past its range. `NurbsSurface::extended` carries a surface on beyond
its edges as the polynomials its first and last spans are, which is exact.
`NurbsSurface::approximating` is the same fit for points that come from a
function and not from a spline: it starts on given knots and halves them
in the directions it is allowed to until the surface is within a
tolerance of the function half way between the sites.
`NurbsSurface::offset(distance, tolerance)` gives a B-surface along the
normals of this one. It first tries this surface's own knots and weights,
which holds the offsets of planes, cylinders, cones, spheres and tori
written as splines exactly. Otherwise it fits a surface of degree five or
more, one step less smooth at the knots than this one but never with
fewer than one continuous slope, to points of the true offset, halving
the knot spans in whichever direction is still out until the fit is
within the tolerance half way between its sites. Degree five is for size:
to the kernel's precision a cubic fit of the wall between a circle and an
ellipse took 35,000 control points and this takes 3,000. The fit has no
weights, since those of a circle turn their slope at its quarter turns,
and in a periodic direction its two ends are given one slope, so it has
one normal everywhere by the way it is written, which XT asks of a
B-surface. A direction along which the offset is already exact, as up
the wall of a prism, keeps its degree, knots and weights. A distance greater than the radius the
surface curves with on that side turns the fit inside out and is refused.

Still to come as variants: foreign geometry, offset, swept, spun and blend
surfaces. The enums are `#[non_exhaustive]` for that reason.

`NurbsSurface::points_on_grid` evaluates a rectangular grid with the
second parameter varying fastest. For ordinary degrees the homogeneous
row values computed for a block of columns are reused until the first
parameter leaves its knot span. The search cloud uses this path.
`seam_deviation` checks both directions of an untrimmed boundary pair
at the combined knot breaks and inside each span. It reports the largest
sampled gap and unsigned tangent-plane angle. A singularity leaves the
angle unknown. The comparison assumes linear parameter correspondence.

### 4.1 Intersections

`intersect_curve_surface(curve, span, surface, tolerance)` gives the
parameters where a curve meets a surface, or says that it lies on it.
Lines against planes, spheres and cylinders are closed form. For a
ring torus, shift the line origin to the closest point to the centre.
The derivative of the implicit quartic is then a depressed cubic. Its
roots partition the line into intervals with at most one crossing each.
The signed tube distance resolves each crossing. A line parallel to the
axis reduces directly to a circle in the meridian plane.

The general search brackets crossings between samples of signed distance
along the curve. It finds touches by following each dip that could reach
zero. B-curves and SP-curves are searched one knot span at a time. At
each end of the span, where there is no sample beyond to show a dip, the
stretch to the next sample is searched as well when the curve starts
close enough to the surface to reach it: a ray from a point of a torus
can go in and come out again before its second sample.

A meeting where the curve grazes a spline surface, running
in its tangent plane, is looked for on the surface's rim: beyond the rim
the distance from a spline is the distance from the rim's tangent
plane, which is nothing all along a curve in that plane, so the dip
that is followed there has no bottom of its own. For each side of the
spline that does not close on itself the nearest approach of the curve
and that side is found, and where they cross within what is known, with
the curve on the surface from the dip's meeting to there, the crossing
is the meeting. A side the curve runs along without crossing is not one.

A circle or an ellipse against a plane is `a cos t + b sin t = h`, and
touches where `h` is the amplitude: the touch is then the extremum
itself, since crossings looked for either side of it are a short spurious
edge apart. How well `h` is known decides when that is. It is a
difference of two places, the plane's point and the circle's centre, each
known no better than its own rounding however close they are, so the
bound is 32 ulps of the places' own sizes and not of the distance between
them: a ball's section a tenth across, thirty from the origin, is not
placed to a part in 10^16 of its size. A circle square to a cylinder's
axis meets it where it meets the radical axis of the two circles, a
plane. When the circles touch, that is told from the distance between
their centres, known to its rounding, and the touch is the point of the
circle towards the cylinder's axis or away from it; the radical axis of a
small circle and a large one is placed from the small one's centre by a
difference of lengths the size of the large one, and what that loses can
put it clear of a circle it touches.

Against a spline surface two things come first. A line, circle, ellipse
or B-curve whose box is clear of the box of the surface's control points
does not meet it, since a surface with positive weights is within its
control points. And a line is not looked along at all when the surface's
kept samples settle the matter (`NurbsSurface::line_meetings`): the
samples divide the surface into patches, the search starts from the
middle of each patch whose corners the line passes among, and it follows
the nearest approach of the surface to the line from there. It gives up,
and the line is looked along after all, when the line touches the
surface or a search does not come to rest near the line.

`intersect_surfaces(a, b, window, tolerance)` gives the curves where two
surfaces meet, or says that they are the same surface and whether their
normals agree. Plane with plane, sphere, cylinder and cone, sphere with
sphere, and coaxial or parallel pairs of quadrics give lines, circles and
ellipses in closed form. So do two cylinders of one radius whose axes
cross: they meet in two ellipses, in the planes through the crossing that
halve the angles between the axes.

A plane and a cone meet in closed form in the two cases a boolean most
needs exact. A plane through the apex meets the cone in two straight
generators, each a line starting at the apex (or in nothing, when the
plane is flatter than the cone's side). A plane that cuts every generator
on one side of the apex meets it in one ellipse. A plane parallel to a
generator or steeper gives a parabola or a hyperbola, which are followed
as intersection curves. Lines from the apex matter because a curve that
is followed numerically stops short of the apex, where the cone has no
normal, and would leave the cut open there.

A plane and a spline surface meet along curves of the surface's own when
the control net shows it. Each control point has a height above the
plane, and the height of the surface is the spline of those heights,
weighted, over the spline of the weights. When the weighted heights are
a product, one positive factor for each row one way and one factor for
each row the other way, the surface is in the plane exactly where the
spline of the second factors is zero, which is at fixed values of one
parameter. The curves are then `NurbsSurface::iso_curve` at those
values: whole rings of a surface of revolution cut square to its axis,
its meridians cut through the axis, the rulings of a ruled surface. A
spline that changes sign fewer times than its factors do, or comes to
zero without crossing, is not decided this way. An end of the surface
whose height is nothing, as nearly as a height is known (a hundredth of
the tolerance), is in the plane, and the curve is that end: where the
surface touches the plane along its end, as a blend's face does the face
it runs into, the height just inside grows as the square of how far in,
and a zero rounded to the far side would otherwise put a crossing short
of the end by the square root of the rounding.

A plane parallel to the axis of a ring torus can cut one or two complete
ovals away from tangencies. The meridian radius and the plane offset
determine the transverse coordinate. A half-angle substitution joins
the two sides of a single oval at its turns. The chart follows each
whole oval before clipping to the face boundaries, so a parameter seam
inside a face cannot stop a cut.

Other pairs use the following marching procedure.

1. the signed distance from `a` to `b` is sampled on a 32 by 32 grid over
   the window, and sign changes along grid lines give points on the curves;
2. a cell that could hide a closed curve smaller than itself is quartered,
   to a depth of 14. A cell is clear when its corners are further from the
   other surface than the cell is wide, or when the slope of the distance
   keeps its direction across it. Before a cell is quartered its corners'
   distances from a spline are taken to the nearest points the spline
   has: the signed distance is measured along the normal and is nothing
   all over the tangent planes of the spline's rim, where the spline
   itself is far away;
3. a side of the window all of whose samples are in `b` (to the `1e-11`
   of the window's size that ends of curves are held to) with the
   surfaces tangent there touches `b` all along. Its samples are on
   neither side of `b`: no sign change is read from them and they are
   left out of a cell's test for a steady slope. The distance beside such
   a side grows as the square of how far off it, so its sign at the side
   is rounding's;
4. each curve is followed from a point on it by stepping along
   `normal_a × normal_b` and pulling the step back onto both surfaces, with
   the step shortened where the curve turns, until it closes or leaves the
   window, where it is landed exactly on the window's edge. A step that
   lands outside the window is pulled and shortened like any other, since
   beside a saddle the curve may turn back before the edge;
5. a start that lies on a curve already followed is dropped.

The result is an `IntersectionCurve`: chart points with tangents, and
between them a point is found by a short Newton pull onto both surfaces,
so the curve is exact to the solver's precision everywhere and not an
interpolation. Tangent contact along a curve inside the window and
surfaces that touch at a point are not handled yet and are reported as
errors: a chart point needs the normals to differ, so a curve cannot
yet end where the surfaces touch, as the one between two blends that
both leave the same face does.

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
   shell, the Euler–Poincaré formula for each shell of a solid body, and the
   rule that the faces at a vertex of a solid or sheet body form one fan;
5. geometry: malformed definitions, points outside the size box, missing
   surfaces and curves, tolerant edges with curves of their own, vertices off
   their edge's curve, edge curves off the surfaces of adjacent faces, and
   loops that do not bound their face (see below).

Each `Fault` has a `FaultCode`, the entity at fault and a sentence. An empty
result means the body is valid as far as the checker can tell. The XT crate
runs it after reading and before writing.

The Euler–Poincaré test is `V + R − E + 2F − L ≤ 2` and even, where `R` counts
ring edges, which have no vertex of their own. For a closed orientable
surface of genus `G` whose faces are discs with holes the left side is
`2 − 2G`. A face with handles of its own (a whole torus as one face) adds
twice its genus to the left side, but the surface's genus is at least the sum
of its faces', so the value still cannot exceed 2 and the test never rejects
a valid shell.

Loop orientation is tested on every surface type through the face's outline
(§5.9). Every loop must have the face where the other loops have it, and the
region on the left of the loops must not run off an open end of the surface.
That catches reversed loops, a hole outside its face, an island inside one,
loops round a cylinder that do not pair up, a single loop round a
cylinder, and loops round a torus that do not turn back as often as they
go round, while accepting either direction for a single loop on a sphere,
which bounds one cap or the other.

Not yet checked: self-intersection of geometry and face/face clashes, which
need the intersection code of milestone 3.

### 5.6 Comparison

`openkernel_topo::compare(&a, &b) -> Result<(), Difference>` checks that two
bodies are the same model by matching entities on node-id. Topology must
match exactly, where the start of a ring of fins and the order of unordered
sets do not count. Reals must match to the linear resolution, or to the
tolerance given to `compare_with`. It exists for round-trip tests.
Trimmed curves and SP-curves are compared by value, basis curve and
surface included. Attribute definitions are matched by name, attributes
and groups by node-id. Intersection curves are not compared yet.

### 5.7 Euler operators

`openkernel_topo` has the local operators as methods of `Body`
(`crates/topo/src/euler.rs`). Each checks its arguments, returns an
`EulerError` and leaves the body untouched if they do not fit, and otherwise
leaves every reference consistent. None attaches geometry to what it makes,
apart from positions for new vertices and, where an edge or face is split,
the curve or surface of the original.

| Operator | Effect | Inverse |
| --- | --- | --- |
| `Body::minimal_solid(position)` | One vertex, one face whose only loop is that vertex, a void and a solid region | |
| `make_edge_vertex(loop, after, position)` | A spur edge to a new vertex, after a given fin or from the vertex of an isolated loop | `kill_edge_vertex(edge)` |
| `split_edge(edge, position)` | A vertex in the middle of an edge. A ring edge gains its first vertex and stays one edge | `join_edges(vertex)` |
| `make_edge_face(from, to)` | An edge between the heads of two fins of one loop, which splits the loop and its face. The same fin twice gives a closed edge | `kill_edge_face(edge)` |
| `make_ring_edge_face(face)` | A ring edge on a face, which splits off a new face on the other side | `kill_edge_face(edge)` |
| `make_edge_kill_loop(from, to)` | An edge between two loops of one face, which become one loop | `kill_edge_make_loop(edge)` |
| `make_edge_kill_isolated_loop(from, loop)` | The same to an isolated vertex loop | `kill_edge_make_loop(edge)` |
| `move_loop(loop, face)` | Moves a loop to another face of the same shells | itself |
| `reverse_edge(edge)` | Turns an edge round: its ends change places and its fins' senses flip, so every loop runs as before | itself |

Entity deletion is internal to the crate and reached through these
operators, so a caller cannot leave a dangling reference.

### 5.8 Transformations

`openkernel_math::Transform` is a similarity: a rotation or a rotation with
a reflection, a uniform positive scale and a translation, the part of the
XT `TRANSFORM` node under which analytic geometry keeps its type. Every
curve and surface has `transformed(&Transform)`, and `Body::transform`
applies one to a whole body, scaling local tolerances.

Under a reflection:

- a curve's image has the image of each point at the same parameter (a
  circle's normal becomes the opposite of its image so that `Y = N × X`
  still holds);
- an analytic surface keeps the image of its natural normal as its natural
  normal, at the cost of one parameter running the other way (`v` on a
  plane, `u` on the others);
- a NURBS surface keeps its parametrisation, so its natural normal flips and
  `Body::transform` flips the sense of the surface entity to compensate;
- the loops of the mirror image would run the wrong way round, so every
  edge is reversed (ends swapped, curve sense flipped) and every loop lists
  its fins in the opposite order. Fin and face senses do not change.

### 5.9 Face outlines

`Body::face_outline` draws the loops of a face as closed polylines in the
parameter space of its surface (`crates/topo/src/outline.rs`). The checker,
the tessellator and the mass properties all use it.

- Outline coordinates are `(u, v)`, or `(−u, v)` when the face normal
  opposes the surface's natural normal, so the face is always on the left
  of its loops.
- Periodic parameters are unwrapped along each loop. A loop records how
  many periods it advances in a circuit (its winding).
- Where a surface closes to a point (the poles of a sphere, the apex of a
  cone) a loop that passes through gets a segment along the edge of the
  parameter range, in the direction that keeps the face on its left.
  The polyline of an edge has a point exactly where the edge passes
  through a pole of a face beside it, vertex or no vertex, for the loop
  to turn at: a great circle through both poles of a sphere is one ring
  edge with no vertices.
- `bounds` is the box of the loops and `reach` the box of the face. They
  differ where the face closes over a pole: the side of a pointed cone
  and the cap of a ball have one loop and lie wholly to one side of it,
  as far as the pole. Boxes round faces and the windows surfaces are
  intersected in go by `reach`.
- `contains` counts signed crossings of an L-shaped path to a point known
  to be inside, which works on closed and periodic surfaces where there is
  no "outside" to cast a ray to. `validate` is the checker's loop rule.
  The side of each segment that the corner of the path is on is found
  once and both legs go by it, so a corner that is all but on a segment
  is never counted twice or not at all. Loops that mirror each other put
  it exactly there, and so does a point on the line of a side of a face
  beyond the side's end, whose first leg runs along the side: the middle
  of an edge that carries on from the rest line of a round, asked of the
  round's cylinder, where the two ends of the side can be a rounding apart
  about the axis. On a surface that closes a loop is there again a period
  on, and each segment is counted the same way wherever it lies between
  the path's ends, with all its periods added to each end at once so that
  a closing segment ends exactly where the loop begins.
- `Body::edge_polyline` samples an edge to a chord and angle tolerance.
  Neighbouring faces share it.

### 5.10 Tolerant edges and vertices

An edge is accurate when it has a curve of its own that lies in the
surfaces of its faces to the body's linear resolution. Where no such curve
exists, as after import from a system that works to a looser precision,
the edge is tolerant: it has a tolerance and no curve, and each of its
fins has a curve of its own, a trimmed SP-curve in the surface of that
fin's face. This is the arrangement the XT reference describes for fins
and edges.

- A fin's curve, with the sense of its curve entity, runs the way the fin
  runs. `Body::fin_curve` and `Body::fin_interval` give it.
- `Body::edge_curve` on a tolerant edge gives the first fin's curve turned
  to the edge's direction. Outlines, facets, mass properties and booleans
  use that as the edge.
- `Body::edge_interval` on a trimmed curve is the trim interval taken in
  the curve's sense, and the vertices are not projected. That is what lets
  an accurate edge end at tolerant vertices that are a little off it.
- The checker requires each fin's curve to lie in its own face's surface
  to the linear resolution, to stay within the edge's tolerance of the
  first fin's curve, and to end within the vertex tolerances of the
  vertices. An accurate edge must be within the linear resolution, or its
  vertices' tolerances at its ends.
- A transformation carries fin curves with it. `Surface::parameter_factors`
  says how a surface's parameters scale and flip, and SP-curves follow.

### 5.11 Attributes and groups

`crates/topo/src/attribute.rs` follows the attribute model printed in the
XT reference.

An `AttributeDef` has a name, the kinds of entity that may own its
attributes, a list of typed fields (integers, reals, strings, Unicode
strings, points, vectors, directions, axes, tags, pointers), and one
`Action` for each of eight events: rotate, scale, translate, reflect,
split, merge, transfer, change. The actions are do nothing, delete,
transform, propagate, keep the sub-dominant, keep if equal, and combine.
The seven standard classes of the reference are tables of actions, and
`AttributeDef::new(name, class, owners, fields)` builds from one.

An `Attribute` belongs to the body, an entity or a group, and holds
values for its definition's fields. A `Group` has a kind that says what
it may hold, and members. Both have node-ids. The body keeps indexes from
owner to attributes and from member to groups.

The kernel carries them through its own operations:

- transformations run the rotate, scale, translate or reflect action on
  every attribute, which for the transform action moves point, vector,
  direction and axis fields;
- the Euler operators that split or merge an edge, face or loop run the
  split or merge action, and a split-off entity joins the groups of the
  original;
- deleting an entity deletes its attributes and its membership;
- a boolean copies the definitions it needs, gives each part of a face or
  edge the attributes its source's split action allows, and carries
  groups across with those of their members that survive.

## 6. Modelling operations (`openkernel-model`, `crates/model`)

### 6.1 Primitives

Each takes a `Frame` (origin, z axis, x axis) and returns a valid solid
`Body`.

| Function | Shape | Topology |
| --- | --- | --- |
| `block(frame, x, y, z)` | Base rectangle centred on the origin in the frame's xy plane, extruded `z` along the axis | 6 planar faces, 12 line edges, 8 vertices |
| `cylinder(frame, radius, height)` | Base circle centred on the origin, extruded `height` along the axis | 3 faces (2 planes, 1 cylinder), 2 circular ring edges, no vertices |
| `cone(frame, base_radius, top_radius, height)` | Base circle tapering to a top circle. One radius may be zero | Frustum: 3 faces, 2 ring edges. Pointed: 2 faces, 1 ring edge and a vertex at the apex as a loop of its own |
| `sphere(frame, radius)` | Centred on the origin | 1 spherical face with no loops, no edges, no vertices |
| `torus(frame, major, minor)` | About the frame's z axis | 1 toroidal face with no loops, no edges, no vertices |

The ring edges and the loop-less faces follow the XT reference: a loop may
be a single fin on a ring edge with no vertices, and a face may have no
loops. A conical face has the sense of its surface, whose axis points from
the narrow end to the wide end and whose natural normal points away from
the axis (§4, §8).

Each solid has two regions, the exterior void and one solid region, with one
shell each. The two shells use the same faces, the void shell on the front
and the solid shell on the back.

### 6.2 Tessellation

`tessellate(&Body, &FacetOptions) -> Result<Mesh, FacetError>` returns
triangles over shared points, anticlockwise seen from the front of their
face, with the face normal at each corner and the face of each triangle.
`FacetOptions` holds a chord tolerance and an angle tolerance.

1. Each edge becomes one polyline (`Body::edge_polyline`). The faces on
   either side use the same points, so the mesh of a solid is watertight.
   An edge is sampled more finely than its own curve asks where the
   normals of the curved faces beside it turn by more than the angle
   tolerance from one point to the next.
2. Each face is triangulated in outline coordinates (§5.9), scaled so that a
   unit in each parameter is the step the surface allows there (step 4),
   which makes triangles long where the surface is straight. A flat face
   is scaled to lengths. Its loops become closed rings of constraint edges:
   - an outer loop and its holes are used as they are, each hole moved to
     the period in which it lies inside the outer loop;
   - two loops that wind round the surface in opposite directions are joined
     into one ring by a cut between their nearest points, which the ring
     runs along once each way, a period apart;
   - one loop that winds round, with a pole beyond it, is closed by a seam
     to the pole and the pole spread along the edge of the parameter range;
   - a face with no outer loop on a closed surface gets a frame round the
     whole parameter range, of seams and poles.
   Points on seams, cuts and poles are shared between their two copies.
3. A constrained Delaunay triangulation (`crates/model/src/cdt.rs`) joins
   the ring points: incremental insertion with Lawson flips, constraints
   forced in by Sloan's flipping, then a flood fill that changes side at
   each edge constrained an odd number of times. The orientation test is
   exact (a floating-point filter, then expansion arithmetic), so the result
   is always a triangulation. The in-circle test is plain floating point,
   since it only affects triangle shape.
4. Points are added inside the face on a grid whose spacing comes from
   sampled second derivatives and normal turn, so that a flat facet stays
   within the chord and angle tolerances, the angle shared between the two
   parameters across a cell. They go into the triangulation
   from coarse to fine, every point at the widest spacing first and then
   those between at half the spacing each time, so that each point
   disturbs only a few triangles. Triangles with two corners at a pole are
   dropped.
5. Each side of a triangle that is not part of an edge is then held to
   the tolerances directly: if the normals at its ends differ by more than
   the angle, or its middle is further from the surface than the chord
   (to second order, an eighth of the side along the change in the
   normal), it gets a point at its middle. A triangle with all three
   corners on one curved edge gets a point inside it, because the face
   across the edge would make the same triangle facing the other way.

The work is spread over the threads the machine has
(`std::thread::scope`, no pool and no dependency), and the mesh does not
depend on how many there are. The polylines of the edges are found on all
threads and their points numbered on one, in the order of the edges.
Faces are then handed out a few at a time from a shared counter. Each
thread numbers the points it adds inside faces after the points of the
edges, as if it worked alone, and notes which points belong to which
face; afterwards the faces are put in their order in the body, each with
its points behind those of the faces before it. A body with few faces and
few edge points is done on the calling thread. Per-edge data sits in
arrays indexed by `EdgeId::index`, and each thread keeps one
triangulation whose storage every face reuses.

Not handled yet, reported as `FacetError::Unsupported`: loops that wind
round both parameters of a torus, holes that leave no gap all the way round
a closed surface, tolerant edges, and closed NURBS surfaces that are not
flagged periodic.

### 6.3 Mass properties

`mass_properties(&Body) -> Result<MassProperties, MassError>` gives volume,
surface area, centre of gravity and the inertia tensor about the centre of
gravity for unit density (`crates/model/src/mass.rs`). No facets are
involved. The divergence theorem turns each volume integral into integrals
over the faces, and Green's theorem turns each of those into a line
integral round the loops in parameter space,
`∫∫ g du dv = ∮ H dv` with `H(u, v) = ∫ g du`. Both integrals use 8-point
Gauss–Legendre panels on the exact curve and surface. Loops that wind
round a surface, and faces with no outer loop, add integrals over whole
turns of `u` for the seams and poles that close them. The primitives match
their closed forms to a relative `1e-10`.

On a surface closed both ways a loop may go round `v`, or round both at
once as a Villarceau circle of a torus does. Such a face is a patch cut
open along one period of each of its loops, whose other two sides are one
path and its copy a period on. Those differ by as many whole turns of `u`
as the loops make, over the `v` between the points the loops were started
from. Which copies of the loops were followed is then settled by the
face's area, which is positive and less than the whole surface's.

The same integral can be taken the other way,
`∫∫ g du dv = −∮ G du` with `G(u, v) = ∫ g dv` from a fixed `v`. Where the
surface does not close along `v`, has no poles, and the loops bound the
whole face, that form needs no seams: `G` has one value at every point of
a surface that closes along `u`. It is used when `v` has fewer panels than
`u`, which is the case for every band round a cylinder, a lofted wall, an
offset wall or a blend: a rim that keeps to one `v` then costs a short sum
across the band at each of its points, not a sum all the way round it.
The rounded spline prism of the blend tests went from 2.8 s to 20 ms
(BENCHMARKS.md).

Panels end at the knots of a spline surface. Where the surface is
periodic the knots are repeated every period, because a face that looks
against its surface's normal is outlined in `−u`, a period away from the
surface's own range.

A body that is not solid reports its area, the centre of its faces, and no
volume or inertia.

`weighted_mass(&body, &Densities)` gives mass, centre of gravity and
inertia where the parts of a body weigh differently. `Densities` holds a
density for the body, densities for single regions, for faces (mass to a
unit of area), for edges (mass to a unit of length) and point masses at
vertices; `Densities::of(&body)` reads them from the attributes that XT
files name `SDL/TYSA_DENSITY`, `…_REGION_DENSITY`, `…_FACE_DENSITY`,
`…_EDGE_DENSITY` and `…_VERTEX_DENSITY`, taking the first real field as
the number and leaving the unit name beside it unread. How they combine
is our own rule, since the public format reference gives the layout of
these attributes and not their arithmetic: a solid region has its own
density, else the body's, else one, and whatever is given for a face, an
edge or a vertex is added on top. The volume integrals of a region come
from the faces of its shells, each face counted with the density of the
region behind it less that of the region in front, so one pass over the
faces serves any number of regions and a face between two solid regions
serves both. Faces carry second moments of area and edges are integrated
along their curves for the same sums.

### 6.4 Booleans

`unite`, `intersect` and `subtract` take two solids and return a new one
(`crates/model/src/boolean`). `boolean(a, b, op, &BooleanOptions)` is the
same with a tolerance and the choice of whether to run the checker over
the result, which is on unless turned off. Neither input is changed. The
stages:

1. **Prepare** (`prepare.rs`). Each face gets its outline in parameter
   space, a bounding box and its fins. Each edge gets its curve, interval,
   ends and tolerance: the linear resolution for an accurate edge.
2. **Arrange** (`arrange.rs`). Pairs of faces whose boxes overlap have
   their surfaces intersected. Each curve is cut wherever an edge of
   either face crosses the other face's surface and at those edges' ends,
   and the stretches inside or on both faces are kept. A tolerant edge is
   anywhere within its tolerance of its curve, so a curve that passes that
   close is cut there and ends at the edge's own point. The ends, with the
   bodies' own vertices, are merged into vertices. Every edge is split at
   the vertices on it. A stretch that lies along an existing piece of edge
   is that piece. Two faces on one surface have no curve between them, so
   each is cut along the pieces of the other's edges that lie inside it.
3. **Split** (`trace.rs`). On each face, the pieces round and across it
   are walked into loops that keep the face on their left, turning as
   sharply as possible at every vertex, and the loops are sorted into
   parts of the face, each with a point strictly inside it. Pieces that
   leave a vertex tangent to each other are put in order by looking a
   little way along them, a hundredth of the shortest piece at the vertex.
   A piece a hair long that leaves another way can hold that look back to
   where the tangent ones have not yet parted, as at the end of a strip a
   ten-thousandth wide between two rounds; each run of pieces that leave
   together is then told apart by itself, by chords as far out as its own
   shortest piece reaches, and keeps its place among the rest. Loops bound
   one part when a point just to the left of each is on the same side of
   every loop, counted by crossings. On a torus a path may also go round
   the other way, so counts that differ by whole circuits are one side,
   which pairs the two rings of a section through the tube.
   The crossings are counted against chords of the pieces, which is
   enough to sort the loops but not to place the point of a part: beside
   an arc, a point between a chord and the arc is inside by the chords
   and outside the face. So a point is taken only if it is also on the
   face's side of the piece nearest to it, by that piece's own curve.
   Without this the crescent a nearly flat round leaves on the end of a
   block, tens to hundreds of times longer than it is thick, was given a
   point outside itself and kept when it should have been cut away.
4. **Classify.** Each part of a face is inside, outside or on the boundary
   of the other body. Parts on a face of the other body are found first,
   with whether the normals agree. Parts joined by an edge that the other
   body's boundary does not pass through are on the same side of it, so
   one point-in-body test from the roomiest inside point decides each
   such set.
5. **Choose.** Unite keeps the outside parts of both, intersect the
   inside parts, subtract the outside of the first and the inside of the
   second reversed. Shared parts are kept once, by the table in the
   module's documentation. Kept faces of the two bodies that lie on one
   surface, face the same way and share an edge become one face. If
   they met at the apex of a cone and nothing of the one face passes
   through it any more, the apex is a loop by itself again.
6. **Build.** The chosen parts become faces, loops, edges and vertices of
   a new body. Vertices that now only join two pieces of one curve are
   removed, and so is one between edges of the two bodies that carry on
   from each other along one line, circle or ellipse, or along contiguous
   spans of an identical spline basis. A spline join must use the same
   parameter at the shared vertex. Identical NURBS surfaces also share
   a chart, so adjacent trims can rejoin without contouring. Two arcs
   that close a ring become a ring edge with no vertex, so the halves
   of a cylinder united again have three faces and two ring edges.
   A vertex between pieces of the same body's own edges stays. Each
   accurate edge gets its curve, trimmed again to its new extent if
   it had a trim. Tolerant edges stay tolerant. A whole edge of
   one body keeps its fin curves when its endpoints survive unchanged
   and both surface charts match uniquely. A reversed fin flips its curve sense.
   Other pieces get a trimmed SP-curve projected into each face. Vertices take
   the tolerance of the loosest thing that meets there.
7. **Nest.** If the faces fall into more than one connected set, each set
   is placed inside or outside the others, so that a void or a separate
   lump lands in the right region and shell.
8. **Annotate and check.** Attributes and groups are carried over
   (§5.11), and the checker runs.

Errors are typed (`BooleanError`). The default options reject a result
that fails the topology checker. Benchmarks can disable this check.

`boolean_many(stock, tools, op, options)` reduces the tools in a balanced
tree and combines the result with the stock once. For subtraction, the
tool represents the union of the removed volumes. Pairwise operations
still have to succeed on the intermediate bodies. Keep sequential calls
when the order of attribute transfers matters.

`imprint(a, b)` stops after the split: every part of every face of the
first body is kept as it faces, and nothing of the second. The result
has the shape of the first body with its faces cut along the curves in
which the second body's faces cross them, and along the second body's
edges where a face of it lies on a face of the first (the footprint of
a boss on the face it stands on). Building, nesting and checking are
the same as for a boolean.

What keeps the work down:

- Faces are boxed by their edges and by a grid over their surface, grown
  by what the surface can bulge between grid points: an eighth of the
  square of the step times the curvature that way.
- A pair of faces whose boxes overlap is still passed over when either
  surface keeps to one side of the other over the part the boxes share
  (`Surface::distance_range`, exact for planes, spheres and cylinders).
- Edges are compared for lying along each other only across the two
  bodies, points are merged through a grid of cells, and a path across
  an outline is tested only against the loops that reach it.
- Preparation is lazy (`Prepared::pair`). Every face first gets a rough
  box from the boxes of its edges (`Curve::box_over`), widened by what
  its kind of surface can stand out beyond its edges: nothing but slack
  for a plane, the diameter for a cylinder or sphere, twice both radii
  for a torus. Only faces whose rough box reaches the box of the other
  body get the accurate box above, and the polyline of an edge and the
  outline of a face are drawn the first time something asks for them.
  A face far from the other body costs a box and nothing else.
- The bookkeeping is in arrays indexed by `EdgeId::index`,
  `VertexId::index` and piece numbers, not in ordered maps: which pieces
  an edge was cut into, which pieces meet at a point, which body a piece
  came from. A piece records the one or two edges it comes from in
  place, and only a piece shared by more spills into a list.

Cuts through the apex of a cone and the poles of a sphere are handled.
The apex of a pointed cone is a vertex in a loop of its own, and it is
put forward as a place where every curve across the cone's face may be
cut, so the generators a plane through it gives end on it. Round the
apex the cone has no normal to sort the pieces that meet there by, and
its axis, which every generator leaves on the same side, stands in for
one. A face whose new loops pass through the apex gives the vertex up to
them. A pole of a sphere needs no vertex. An open curve that ends
inside both faces with nothing there to end on, which is what a curve
followed numerically into the apex of some other surface would be, fails
the boolean (`Intersection(Singular)`) and never leaves an open cut.

Two curves in which one pair of faces meet may cross each other: equal
cylinders whose axes meet share two ellipses that pass through each other
where the cylinders touch. `arrange` cuts both there. Where both are
circles or ellipses the points are those where the first meets the plane
of the second and lies on it. The common part of two such rods has four
faces, four edges and two vertices, and a volume of `16 r³ / (3 sin t)`
for an angle `t` between the axes. One rod less the other is pinched to
nothing at the two points and produces a general volume boundary: two
material regions share vertices and one connected exterior shell.

A curve that is followed numerically ends where the surfaces touch and
cross. `touch::settle` finds the point, the difference of the curvatures
gives the two directions through it, and the tracer sets out along all four
ways. Each `IntersectionCurve` that ends there says so, and `arrange` makes
the point a vertex. Such a curve can leave the point and come back to it, so
an edge on it may have one vertex and still cover the curve's whole domain.
A ring that touches a rod from outside cuts a groove in it that closes to
nothing at the point: one material region and one vertex with two fans.

Which of the four ways a curve has come by is not asked of its last steps.
Beside the point the surfaces lie so close together that a point found on
both may be as far off the curve as it is from the touch, and the
direction found there is no better. It is asked of the nearest point
found, the seed among them, that is clear of the touch by a ten-thousandth
of the least radius of curvature there: over the one step from that point
the curve turns little, so it is close to an arc of a circle, which meets
its chord at the same angle at both ends. The round of a notch's rim and
the round of the upright edge beside it, a ring and a rod of one radius
with the rod's axis through the ring's spine, cross like that where both
touch the notch.

The point is one of both surfaces. A spline's distance is measured, past
its own edge, from the plane it has there, and is nothing all over that
plane, so a curve followed past the edge of a spline ends where the normals
agree and nothing is. Such an end stops the curve as one that could be
followed no further does, and the Boolean is refused: the curve between two
blends that leave the same face, which ends where they touch at the edge of
each one's face, is a cut only if it was followed to that point itself. For
the same reason the vertex at which an edge is taken to touch a spline face
is one on the spline, and not one in that plane.

An edge of one body can touch the surface of a face of the other without
crossing it. The place is a double root along the edge, which rounding
leaves open by the square root of itself, a hundred millionth of the
edge's size and more: further than two points may be apart and still be
one vertex. Where a vertex of the face or of the edge lies there, the
touch is at the vertex. Where none does, it is where the edge comes
nearest to the surface: how far off it is stops changing there, which is
a single root and is found as closely as any crossing. The edge has to
stand clear of the surface a little way off on either hand, on the same
side of it, and to be on it at the nearest point, or it is left where the
root was found: one that lies in the surface, goes through it twice or
keeps off it is not touching. Two rounds of one radius whose edges meet at
a corner of a prism that is not square in plan come to such a place: their
cylinders cross along an ellipse that touches the edge of the first round
that the second is cut to. The other edge that comes there crosses its
surface squarely and gives the same point exactly, and the two were kept
apart, so that two pieces of one curve left it side by side and the cut
was refused.

A straight blend, a run of them or a chamfer that ends at a cylinder, cone,
sphere or torus ends on that surface carried on under the edge, if all of its
section comes to the surface (`blend/mitre.rs`).

Remaining gaps include surfaces that cross and touch along
the same curve, joining spline edges with different bases and joining
bodies at an isolated point such as a cone apex against a block corner.
Surfaces that only touch do not introduce a cut through either face.
Two surfaces can be too singular to follow where they touch at a point,
as the cylinder of a straight blend and the cylinder or cone of a rounded
corner are where the blend of the corner's arc begins. Such a pair is
passed over if the two faces can be seen to share no more than a sheet
twice the tolerance thick, since the edges that cross the other face put
there whatever points they share. That is judged from stretches known to
hold each face (the vertices of a planar face with straight edges; a
cylinder, cone or torus over the parameters the face's outline reaches;
the control points of a spline surface, among which all of it lies)
along the model's axes and along the faces' own directions: a plane's
normal and the ways across its edges, a surface's axis and the ways
round it where the face's turn begins and ends, or the two ways across a
spline's net and the way square to both. The faces' own directions
make the answer the same however the bodies lie in space.
A face that turns more than a quarter of the way round its axis is taken
a quarter turn at a time, since the whole of it lies to no one side of
anything near it: the two faces share no more than such a sheet if no part
of the one shares more with any part of the other, each pair along a way
of its own, the stretch along that way still being checked against the
whole face.
The contact classifier clips analytic contact curves to the face interiors
and checks the local material sectors. For a union it retains independently
closed touching material regions without welding a four-sheet edge. This
covers straight contacts between parallel cylinders or a cylinder and a
plane, and circular contacts involving tori. Assembly follows coincident
face provenance. If a contact pinches one material region, a second pass
retains the contact curves as shared topology. Tangent cuts use this pass
too. Contact endpoints split incident intersection curves before face
assembly, so a contact ending on a new rim does not leave an open cap.

`boolean::general` orders radial fins by surface chords into their faces,
checking the order at three stations along each shared edge. Adjacent
radial sectors connect front/void and back/material face uses separately.
Signed boundary volumes and containment assign the resulting components
to regions; shells touching at an edge or vertex merge only when they
bound the same region. A toroidal cavity touching the exterior therefore
retains its own void region, while a bridge can make two tangent lobes
one material region. The result is `BodyKind::General`, and the checker
verifies adjacent radial uses agree on their intervening region.

The supported profile consists of outward-oriented volume boundaries,
with solid behind every face and void in front. It supports subsequent
Booleans, mass properties, containment, transforms and XT round trips.
This does not enable arbitrary cellular or mixed-dimensional operations
or general-body offsets and blends. Unresolved radial
sectors and an order that changes within an edge remain explicit errors.
Point contacts and conical generators use the existing arrangement and
face classification paths.

Explicit `step::write_general_boundary` / `read_general_boundary` APIs exchange
General faces through AP214/AP242 `NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION`,
`SHELL_BASED_SURFACE_MODEL` and `OPEN_SHELL`. Shared edges, contact vertices and
face orientations survive. Material/void regions and cyclic radial order do
not: the reader returns General surface bodies whose regions are all void.
XT remains the volume-preserving path. Ordinary STEP writers take one kind of
General input: solids whose every edge has two opposite fins, so that they are
pinched at vertices alone. Each fan of faces gets a vertex of its own there and
the shell is a manifold one; the reader returns a Solid with the vertices
apart. An edge that leaves the pinch in one fan and comes back in another is
written in two halves, as between two vertices at one place it could be read
as an edge of no length. Pinched edges, and lumps that share a vertex, are still rejected. Local vertex tolerances become half the shared STEP uncertainty;
individual values are lost and the imported resolution may be coarser. General boundary assemblies, wire/acorn components and AP203
are unsupported. A whole torus with opposite uses of one contact ring is split
at the opposite parameter circle for export, avoiding a zero-width-band
interpretation in OCCT. This changes face partitioning, not boundary geometry.

Sample-cloud nearest queries use a balanced spatial hierarchy with exact
branch-and-bound and stable nearest-index ties. NURBS mass integration contracts
the held parameter once per isoparametric strip, then evaluates a 1D homogeneous
control net for position and both surface partials. Adaptive boundary quadrature
reuses computed child panels. Matching complete isoparametric spline sides can
prove that a face covers the whole patch; corner coincidence alone cannot.
These paths retain the existing integration tolerances.

### 6.5 Sweeps and lofts

`Profile` is a closed flat outline of straight sides, circular arcs and
splines (`crates/model/src/sweep.rs`), given by a start, the normal of
its plane and its sides in order. It must not cross itself.
`Profile::new` takes lines and arcs, and `Profile::with_curves` also
takes splines: each must lie in the plane with one end at the corner
before it, and is followed to its other end, reversed if need be. A
closed spline that is smooth where its ends join is a whole outline by
itself.

- `extrude(&profile, along)` pushes it along a vector that leaves its
  plane: a plane for each straight side, a cylinder for each arc, a ruled
  spline surface for each spline, and the profile and its copy as ends.
  An arc pushed aslant to its plane would be an elliptic cylinder and is
  refused. A spline may be pushed any way.
- `revolve(&profile, origin, axis)` turns it all the way about an axis in
  its plane that it does not cross: a side square to the axis makes a
  plane, one along it a cylinder, a slanted one a cone, an arc centred on
  the axis a sphere, any other arc a torus and a spline a rational
  surface of revolution. Sides lying on the axis make nothing, and their
  ends become apexes or poles. Faces meet in ring edges. A spline that
  reaches the axis is refused, since its surface would close to a point
  that the outline code does not know of.
- `revolve_through(&profile, origin, axis, angle)` turns it through part
  of a turn, anticlockwise for a positive angle. Each side off the axis
  sweeps a face between its two copies and the arcs its corners follow,
  on the same surfaces as the whole turn. A corner on the axis is one
  vertex, so a cone comes to its apex and a slice of a ball to its poles
  through loops of three and two edges. Two flat faces close the ends.
- `taper(&profile, apex, share)` draws it toward a point off its plane:
  the solid between the profile and a copy of it `share` of the way out
  from the apex, a frustum of the cone over the profile, or the whole
  cone for a share of nought. A straight side makes a plane and a spline
  the ruled surface between itself and its copy, which is the cone over
  it exactly. Where the solid comes to a point its sides are loops of
  three edges, and a spline side's surface closes to that point. Arcs
  are refused, since the cone over one is round only from a point on its
  axis.

A profile that is one closed spline has no corners. Its faces lie between
ring edges with no vertices, as a cylinder's do, and turned all the way
round it is one face with no edges, as a torus is.

`loft(&sections, &LoftOptions)` makes a solid through whole circles and
ellipses in any planes (`crates/model/src/loft.rs`). Each section becomes
a rational ring of nine poles on conjugate half-diameters
(`NurbsCurve::conic`), all on one knot vector with one set of weights, and
`NurbsSurface::skin` interpolates the poles from ring to ring: degree up
to three, parameters by the mean distance between rings unless given, and
averaged knots. Every curve of constant `v` on the wall is then an
ellipse. Sections are first turned to run anticlockwise about the way the
loft advances, and with `align` each is started at the angle where its
half-diameters best match those of the section before, which is
`atan2(A·B′ − B·A′, A·A′ + B·B′)`. The wall is refused if at any of a
grid of samples it fails to move on through the plane of its own ring,
which is where it would fold over. The ends are flat faces on the section
curves as given.

A section may also be a closed flat spline (`Curve::Nurbs`) that is
smooth all the way round: closed, with one tangent direction across its
join and across every knot, and all its control points in one plane, or
it is refused. Its plane and the way it goes round come from the area
vector of points along it. With a spline among the sections they are no
longer alike as curves, so `NurbsCurve::made_alike` makes them so: each
is clamped (`clamped`, for knots that run on past the range), raised to
the highest degree among them (`elevated`), laid over the parameter range
of the first (`over`) and given the knots of all the others
(`insert_knot`). Raising a degree is done by solving for the control
points of the one curve of the higher degree, on the knots repeated once
more each, that agrees with the old curve at the means of successive
knots; no knots need removing afterwards. A circle among splines keeps
its weights where the splines have none, so `skin` joins sections whose
weights differ as points of four coordinates, weights included, and
refuses a net in which a weight comes out not positive. The usual
quadratic circle will not do there: it is smooth as a curve, but the slope
of its weights jumps at each quarter turn, and joined to curves with other
weights the jump no longer divides out, which creased the wall by a few
parts in a thousand. Beside a spline a circle or ellipse is therefore
written by `NurbsCurve::smooth_conic`: every weighted point of each
quarter times the quadratic `1, 2 − cos 45°, 1` (Bernstein form), which
moves no point of the curve, makes it of degree four and brings the slope
of its weights to nothing at the quarter turns. A point of one
section is joined to the point of the next at the same fraction of the
way along its parameter range. A spline starts where its curve starts
and is not turned; with `align` a circle or ellipse beside one is turned
to start in the direction in which the spline starts from its centre,
working outwards from the first spline both ways.

`sweep_along(&section, &path, from, to, &SweepOptions)` carries a closed
section along a smooth open path (`crates/model/src/along.rs`). The
section is any that `loft` takes, placed where the sweep starts. It moves
with the point of the path and turns with its direction, and about that
direction it turns no more than the path makes it: the frame is carried
over 2,048 steps of the path by double reflection, each step mirroring
the frame in the plane half way to the next point and then in the plane
that brings its first direction onto the path's direction there. The
solid is a loft through copies of the section at every so many steps,
cubic along the path, at parameters equal to the distance travelled. The
wall is compared half way between every two copies with the section
carried there exactly, and the number of copies is doubled, from five,
until the two agree to `SweepOptions::tolerance` (a millionth by
default). A loft through too few copies may fold where a finer one does
not, so a refusal counts only at the last try. Paths with corners are
refused, and a bend tighter than the section reaches into it is refused
as a fold.

A path that comes back to its start going the way it left gives a ring:
a solid of one face and no edges, on a B-surface that closes both ways.
The carried frame does not in general come back as it left when the path
leaves its plane. The angle it is out by, about the path's direction, is
taken out in proportion to the path's parameter, so the section meets
itself where the ring closes. The surface is not skinned through copies:
round the section it has the section's own degree, knots and weights,
since every copy of the section is the section moved, and along the path
`NurbsSurface::approximating` (§4) fits it at degree five to the section
carried exactly, with the frame at any parameter found by one double
reflection from the nearest of the 2,048 steps before it. A circle
carried round a circle is a torus to the tolerance asked. Along a line or an arc `extrude`
and `revolve_through` give exact analytic faces and are the ones to use
for sections they take.

All of these return solids that pass the checker, with faces outward
whichever way the push, the axis or the sections point.

### 6.6 Edge blends

`blend_edges(&body, &edges, radius)` rounds convex edges and fills concave
ones as a ball of that radius would if rolled along each edge in contact
with the faces on both sides (`crates/model/src/blend.rs`).

Each edge gets a tool, a small solid of its own: the material between the
edge and the ball. Its section is the corner between the two faces out to
the points where the ball touches them, closed by the ball's arc. Along a
straight edge between planes the section is extruded, and the ball's
surface is a cylinder. Round a whole circular edge between planes,
cylinders and cones on one axis it is revolved, and the surface is a
torus. Where three blended straight edges of one convexity meet, the ball
comes to rest touching three faces, and a corner tool comes first: the
corner out to the three planes through the ball's centre square to the
edges, less the ball. The edge tools then stop at those planes. At a
corner that is far from square the ball's centre can lie behind the
vertex as one of the edges goes, so that the plane across that edge
passes the vertex by and cuts the other two edges instead. The corner
tool is the same piece of space all the same, and is put together from
it directly (`Corner::tool_past`): its corners are the points where three
of the six planes meet within the other three, and each plane's face is
the ring of the corners that lie in it.

A convex tool is subtracted from the body and a concave one united with
it, by the ordinary booleans. The tool's faces lie on the body's faces
and touch the blend surface along the contact curves, which is where the
boolean's handling of shared and touching surfaces is leant on, and its
merging of faces that carry on from each other leaves no trace of the
tool's ends. At an end where the other faces lean away from the edge the
tool runs on past the vertex far enough to clear them, so the blend runs
out through them. Where the face at the end is curved and square to the
edge at the vertex, as the wall of a notch is, how far is found by
trying ends a step apart until points sampled over the tool's section,
its two lines of rest among them, are all clear of the body; the tool
then runs one step further, where they must be clear as well, since the
samples are not the whole section and a tool a hair short of the wall
would leave a step. Two blends that meet at a vertex whose third edge
stays sharp mitre along a quarter ellipse.

A ring edge of any other kind, such as the rim of a solid lofted through
splines or the foot of a spline boss on a plate, is rounded where it is,
with no tool and no boolean (`crates/model/src/rolled.rs`). It has no
vertices, so the ball touches each face along a closed curve; the first
face keeps the edge, on the curve where the ball touches it, the second
gets a new ring edge on its curve (`make_ring_edge_face`), and the new
face lies between. At each parameter of the old edge the ball's centre is
found by Newton steps onto three conditions: a radius from each face, and
in the plane across the edge. The arc between the two points of touch is
a quadratic with weights, and `NurbsSurface::approximating` (§4) joins
the arcs into a surface of degree five along the edge, to a fifth of the
body's linear precision, so that its two edges, curves of constant
parameter of it, lie in the two faces to within the precision the checker
asks. Every section of the fitted surface is a circular arc to that
precision; it is not a blend surface entity, and XT sees a B-surface. The
blend is refused as `TooLarge` if the ball's centre cannot be found, if
either curve of touch or the surface turns back on itself, or if the ball
reaches another edge of either face.

An edge with ends beside a spline, or along one, is rolled the same way
between the faces that stop it (`blend/variable/spline.rs`), and each
trace across the ball's section is cut where it meets a stop. Where a
stop is not square to the edge the last of the round is made by balls
whose sections meet the edge past its end and which rest on a wall past
the corner where the wall's face ends. A spline is held only as far as
its border, and evaluating it further gives its border again, so a ball
placed there touches the border and not the wall. When a roll is refused
and a stop leans at an end where the rail or a wall is a spline that
ends there, the roll is made once more with those splines carried on a
few radii (`NurbsCurve::extended`, `NurbsSurface::extended`): their
first and last spans go on as the polynomials they are, so points keep
their parameters and the walls within their borders are the same
surfaces. Only the ball is placed on the splines carried on; the
finished strip is checked against the walls as they are held, and it
lies within the stops, where those are the faces.

Where the edges to be rounded carry on smoothly into one another, as
round the foot of a wall with half-round ends, a ball is placed at each
vertex and a strip rolled along each edge between two of them
(`crates/model/src/blend/network.rs`). A strip's sections are taken on
planes square to its edge. Along a short arc that ends on a smooth seam
they may be taken instead on parallel planes, square to the line between
the two balls' centres, which keeps the sections in order where planes
square to the edge would cross. That needs the edge to pass through
every one of those planes, so it is done only if the edge's direction
keeps a real part along that line all the way, more than a millionth of
its length. A half circle sets off and arrives square to the line
between its ends and lies in its first and last planes, where the ball
has no one place; it takes the planes square to itself.

A straight edge may also have a cylinder beside it whose axis runs along
the edge: the long edges of a D-shaped bar, or the foot of a rod lying
in a plate. Across the edge each face is then a line or a circle, the
ball's centre is where the two, each moved the radius towards the ball,
cross nearest the edge (line and circle, or two circles), and the tool's
side on the cylinder is an arc of it, so the extruded tool has a face on
the body's own cylinder. A chamfer measures the setback on a cylindrical
wall by chord length. Corner tools are not made where such an edge meets
two others.

Beside a cylinder an edge can be a knife edge: a half-round groove as
wide as its block meets each wall along a line where the wall is tangent
to it, and the material between them thins to nothing. The two faces have
one tangent plane there, as two that carry on smoothly into each other
have, but their normals are opposite where those agree; `analyse` tells
the two by that, refuses the smooth pair as before and takes the knife
edge as convex. The normals then do not span the plane across the edge,
so the edge's own direction and the way from it into both faces are kept
(`Rolled::knife`), and of the two places where the moved line and circle
cross, which are equally far from a knife edge, the ball's centre is the
one on the faces' side. The tool is the sliver between the wall, the
groove and the ball, and takes the edge itself away.

The ball of a straight edge's tool rolls on the two faces, so each of
the two lines along which it rests on them must be on the body, as it
stands when the tool is applied, somewhere along the edge. The line is
cut where a ray along it meets the body and one piece between cuts has
only to be on it: a round runs on across the mouth of a hole or a
notch, where the ball rests on nothing for a while, and is right there.
The two pieces of such an edge are then one tool, unless another chosen
edge ends at either side of the gap: its round is joined to the round
that stops there, so each piece is rounded up to the gap by itself.
A ball too large for a face rests on its surface out beyond the face
all the way along; one that reaches past another round rests where that
round has already been cut. Either is refused as `TooLarge`: two rounds
of a groove's knife edges larger than the groove would each rest on the
half the other takes, and a tool made regardless cuts a shape that is
no round between the two faces.

That is asked of each tool as it is applied, and passes where another
round has cut only part of the line. So it is asked once more of the
whole blend, when every tool has been applied: wherever a rest line lay
on the body as it was given, along as much of the edge as the tool was
made for, it must lie on the body still. A mouth the body had beforehand
is no part of that, and where a neighbour at a corner takes the end of
the line, a ball or a mitre, the tool has been made short of it and its
own boundary says so. What is left is a rest that another tool of the
same blend has cut away or covered, and the blend is refused as
`TooLarge`: the round of a pocket's rim and the round of the block's
edge beside it, on a land narrower than the two reach, each cut where
the other rests along part of the land, and came back crossing in a
crease, valid and no round of either edge
(`crates/model/tests/blend_prism.rs`). It is asked of every straight
edge, those of a run sewn into one tool among them, so that the rims of
two pockets with a land between them narrower than they reach are
refused as well; an arc's rest is not asked.

A fill and a round that meet at a vertex and turn a corner of the face
between them cannot be rolled side by side (`unlike_at_a_corner`). Each
lies where the other would rest, the fill on what the round takes of the
face and the round under the fill. Rolled each on its own they left the
fill standing out over the round's cut with its underside bare, and
where the union met that underside along a line the fill only touches,
the body came back with the underside and the face under it both whole,
one on the other: valid by the kernel's check and by Open CASCADE's, with
the right volume and too much area. Found by rounding random choices of
the edges of random prisms and reading each result for two planar faces
lying on each other back to back. Two such edges whose face turns the
other way between them, more than half a turn, do not overlap and are
left to end as they do alone.

Where the third edge of that corner is left sharp, and the corner is one
of three planes whose edges are straight, the two are made in turn
(`mixed_corners`), in the order and to the shape Parasolid gives them.
The edge that is the odd one of the three goes first and is made whole,
as it is when asked for alone: the fill up the inside edge of an L under
a round of its top, the round of an upright edge of a boss over a fill
of its foot. It runs out through the face at the corner and leaves an
arc there. The other is then made on what is left of its edge and goes
on round that arc as a run does. Where the arc ends it runs smoothly
into the wall beside the corner, and the blend does not stop there: the
ball keeps turning about the arc's axis until the wall has cut off the
whole of its section (`turned_out`), so the blend dies in the wall and
has no flat end. At a quarter arc of radius R under a ball of radius r
the section a turn t past the end of the arc lies R + r(1 - cos t) from
the axis at its far side and is all behind the wall once that side has
turned through acos(R / (R + r(1 - cos t))) of its own. Only an arc
that the odd edge of such a corner left runs out so. An arc of the body
as it was given, rounded where the rim beyond it is left sharp, stops
flat at its end as it did: Parasolid was not measured there.

Measured on an L and on a boss on a plate in one FeatureScript
evaluation in Onshape (SOURCES.md), radius 5: the solids here agree with
Parasolid's in volume and in area to nine figures and face for face.
Open CASCADE carries the second blend over the first in a patch
instead, 0.44 of the radius cubed from both, more at the L and less at
the boss. The round at the top of a wall inside an L with the fill up
its inside edge, the fill at the foot of a boss with the round of an
upright edge at corners from 45 to 120 degrees, a boss and a pocket
with an odd edge at both ends of another, and a fill that goes first
with the fill it meets, are each held to volume and area worked out
apart from the kernel, the run-out by quadrature
(`crates/model/tests/blend_mixed.rs`). A corner that is not of three
planes with straight edges is still refused, and so is one whose odd
edge leaves no arc, because it does not stand square to the face it
runs out through. A run-out that reaches into another blend on the same
wall is refused as too large, as two rounds that reach into each other
across a land are.

An edge that goes first takes with it the like edges it meets where
another edge is left sharp (`met_alike`), and those the ones they meet:
two fills, or two rounds, that meet at such a corner are joined there
only when they are rolled together, in the mitre or the swing they make
when nothing else is asked for. Made in the second pass, on what the
first left of its edge, the other would stop a radius short of the
corner in a flat end of its own. That was so of the odd edge of a mixed
corner too: an upright fill in a pocket, made first for the two rims
that meet at its top, left the fill of the floor beside it short of the
corner, a valid solid 0.119 of the radius cubed from the one the two
fills make alone. Found by taking each edge in turn out of random
choices and holding what it adds, with Open CASCADE's solid for the
same choice, against what it adds alone. A corner of three edges all
chosen keeps the order `mixed_corners` gives it, and an edge that would
have to go first at one corner and second at another is refused.

A partial circular rim can run through a planar stop. For a concave
rim the additive tool is first clipped to the stop planes, so the
extended tool cannot add material beyond the flats. Extended chains
and general curved stops are still limited.

`blend_variable(&body, edge, [start, end])` uses the vertex order of
`body.edge_ends(edge)`. The rolling radius changes linearly with distance
along a straight edge between planes or along a circular arc on coaxial
supports with straight meridians. Equal radii use the constant-radius path.
Both ends must meet planar stops. A closed ring has no two distinct ends.

On a straight edge, the centres follow a line and the envelope is a cone.
The sine of its half angle is the change in radius divided by the distance
between centres. Intersect the two wall contact lines independently with
each stop and keep the short arc of its bounded cone section. For square
stops this requires an absolute rate of change below one.

For a circular edge, let V be the centre velocity per radian. Each
envelope normal N satisfies `N · V = -dr/dθ`. The two wall normals
bound an arc of that small circle. Solve for its stop angles separately
at each transverse parameter, extending the radius law locally if the
stop is oblique. The strip is fitted as a NURBS surface and bounded by
its four isoparametric curves. This requires a simple strip with
trivalent ends, a positive centre radius and room on both walls.

`blend_vertex(&body, vertex, primary, [first, side])` rounds the three
full edges of a trivalent planar corner. For unequal radii the primary
edge must be perpendicular to the plane of the other two. The second
ball runs along both side edges and around the arc left by the first
blend. Its centre turns on a radius of `first - side` when all three
edges have the same convexity, so `first` must exceed `side`. If the
primary edge alone differs in convexity, the radius is `first + side`.
Equal radii retain the spherical and mixed corners of `blend_edges`.

`blend_corner(&body, vertex, [(a, ra), (b, rb), (c, rc)])` assigns a separate
radius to each incident edge. Equal radii use the ordinary corner.
Otherwise the three straight edges must be all convex or all concave,
with planar walls, planar stops and clearance for the largest radius.
A constant-radius corner at that size establishes the topology. Each
intact cylindrical strip shrinks to its assigned radius. Scaling its far
section about the old endpoint keeps even an oblique ellipse on its plane.

The transition uses a spherical triangle of wall normals directed
toward the rolling centre. Write
`d` for a normalized positive combination of the normals. The distance
to wall i is `(1 - n_i · d)` times a weighted mean of the other two
radii. The weights use the squared lengths of the two contributions
perpendicular to normal i, with each weight applied to the opposite
edge radius. Along a boundary the two wall distances become those of
the same cylinder. The weights have zero transverse slope there, so
the tangent planes agree. Three fitted NURBS patches cover the triangle.
The construction rejects interrupted strips and sampled folds. It does
not blend a mixture of convex and concave edges at three distinct radii.

Unsupported wall combinations and higher-valence corners can return
`BlendError::Unsupported`. A radius too large for the walls can return
`BlendError::TooLarge`.

`chamfer_edges(&body, &edges, distance)` cuts the same kinds of edge off
with a flat instead (`crates/model/src/chamfer.rs`). The flat joins a
line on each face, each the distance from the edge measured across it,
so the tool's section is a triangle and its new face is a plane along a
straight edge and a cone round a circular one. `chamfer_edges_by` takes
a distance for each face, named by the face that the first is measured
across, and `chamfer_edges_at_angle` a distance across the named face
and the angle at which the flat leaves it, which gives the other
distance by the sines of the triangle. There are no corner tools:
chamfers that meet cut each other, so three on the corner of a block
come to a point where their flats cross, and a block with every edge
chamfered has 18 faces, 48 edges and 32 vertices. A tool runs on past a
slanted end as a blend's does. A distance larger than the faces is not
looked for.

`blend_edges_with_section(&body, &edges, on_face, on_other, &section)`
makes a blend whose section is not an arc of a circle, and makes it as a
chamfer: the same two lines on the faces, the same tool, with a curve
where the chamfer's outline has its flat
(`crates/model/src/blend/section.rs`). The curve is one Bézier span in
the plane across the edge, laid out from the section's two ends and its
corner, the point where the faces' tangents at those ends cross, which
is the edge itself between flat faces and lies off it beside a cylinder.
`BlendSection::Conic { rho }` is the conic with the corner for its
middle control point and `rho / (1 − rho)` for that point's weight, so
that it crosses the line from the middle of its chord to the corner
`rho` of the way along. `Elliptic` is the conic whose middle weight is
the cosine of half the angle the section turns through: an arc of a
circle when the ends are equally far from the corner, and that circle
stretched when they are not. `Curvature` is a quartic whose second and
fourth control points are half way to the corner and whose middle one
stands off each tangent by 4/3 of the face's curvature times the square
of that half, which gives the curve the face's own curvature at each
end; between flat faces the middle point is the corner and the curve
sets off straight. `Bezier` takes control points, and weights if wanted,
in the frame of the corner and the two ends, the first end being the
one on the face named with the edge, and no point may lie
outside that triangle, so the tool stays inside the chamfer's reach. The
new face is the section carried along a straight edge or turned about
the axis of a circular one, a spline surface either way. Blends that
meet at a corner where every edge bends the same way cut each other as
chamfers do, which two that share a face cannot yet do: both touch that
face, the curve they meet in ends where their ends on it cross, and
there they touch each other (§4.1). They are refused. Two that turn a
corner whose third edge bends the other
way are refused, since the piece a chamfer puts there is flat. A
section along an edge that is not a line or a circle is not made. Beside
a cylinder a section has to leave the cylinder to the side its far end
is on: one flatter there than the cylinder would come out through it
before turning back in, and is refused as a profile that cannot be
made. Along each of the two lines where it ends the new face only
touches the face it runs into, which is what the two rules for a
touching end in §4.1 are for.

`blend_edges_with_tapered_section` lets the section grow or shrink
evenly along a straight edge between flat faces: the distances given
hold at one end of the edge, and at the other both are a ratio of them.
Every section is then the first one made larger or smaller about the
edge, and the tool is a piece of the cone over the first section from
the point of the edge's line where the distances would come to nothing
(`taper` in `crates/model/src/sweep.rs`, which draws a profile toward a
point: a flat face for each straight side and, for a spline side, the
ruled surface between the spline and its smaller copy, which is exact).
A tool that runs on past a slanted end goes on growing or shrinking as
it does, so how far it runs is solved for and not read off the end's
own section. A ratio of nought brings the tool, and the blend, to a
point at the far vertex. `blend_tapered(&body, edge, radii)` is that
with the section an arc of a circle and the distances those at which a
circle of each radius touches the two faces: a round whose sections
square to the edge are circular, part of a cone that is not round,
where `blend_variable` gives the envelope of balls of the same radii.
Given part of a circular edge between planes, cylinders and cones about
its axis that ends at flat faces, `blend_tapered` changes the radius
evenly with the angle round the axis and makes every section through
the axis an arc of a circle touching both faces. That is the surface
`blend_variable` fits there (`crates/model/src/blend/variable/arc.rs`)
with each ball's circle of contact stood upright in the plane through
the axis, where the envelope has it leaning away from the way the
radius grows; it is fitted and sewn in the same way, to a tenth of the
body's resolution, and is not exact. A radius of nought at an end is
refused there.

A ball rolled along a straight edge between planes touches each a fixed
distance from the edge. A face that is a strip between that edge and
another running the same way may be narrower than that, as the flat is
where a block's edge has been broken by a small chamfer. The ball then
never touches the strip, and an edge tool made as if it did would end its
arc on the strip's plane out beyond the strip
(`crates/model/src/blend/narrow.rs`). If the edge on the strip's other
side is rounded in the same call, and the ball that touches the two faces
beyond the strip passes clear of it, the strip is swallowed: one tool
takes both edges and the strip, out to where that ball touches the outer
faces, and one round runs from one outer face to the other. This needs
both edges to begin on one plane across them and end on another, with the
faces at their ends on those planes. If only one of the strip's edges is
rounded the blend is refused as `TooLarge`, since no ball of that radius
touches the strip and the face beyond it.

Where three convex and three concave straight edges alternate round one
vertex, as where three square bars leave the corner of a cube along its
edges, no ball touches all six faces, and the answer depends on which
edges are rolled first (`crates/model/src/blend/alternating.rs`).
`blend_edges` rounds the convex edges first;
`blend_edges_ordered(&body, &edges, radius, MixedOrder::ConcaveFirst)`
fills the concave ones first. The faces of such a corner lie on three
planes, each convex edge run on through the vertex being a concave one,
and the planes may cross at any angles. The first family's rounds would
each stop in the plane of the other two edges and run on until the three
cut each other. The second family's ball rolls in along each of its edges
until it comes to one of those rounds, then between that round and the
face it is still on, its centre on the crossing of a plane with a cylinder
of twice the radius, then between two rounds, its centre on the crossing
of two such cylinders, to the place where it touches all three. Where two
rounds reach equally far down the edge between them, as at a square
corner, the ball leaves both faces at once and there is no strip between
a round and a face. What lies under the strips is never made. Each round
of the first family is stopped short of the vertex, level with the plane
of the other two edges and half as far out as the ball ever comes on that
round, and each straight blend of the second family is stopped square to
its edge, a little before the ball comes to a round. The strips' edges
are then drawn on the faces they run over, all that they enclose, the
vertex with it, is made one face by Euler operators alone, and the strips
and the part of the sphere between them are cut from that face. Each
strip is fitted as a rolled ring edge's is, through sections found by
Newton steps, to a billionth of the radius or a tenth of the body's
precision, whichever is less; the middle is part of a sphere, bounded by
three arcs of great circles. The result has 22 faces on the bars above,
and one more for each strip between a round and a face: convex first
leaves a hollow part of a sphere in the middle, concave first a raised
one, and each is the other turned inside out.

A strip is refused where it would fold over itself. The ball's surface
between its two touches goes along with the centre, less far the more the
centre's path bends toward it, and backward once the path bends more
tightly than the ball is round. The bend is had exactly at any station
from the two things the ball rolls on, and the least of what is kept is
looked for along every strip (`kept`, `folds`). Between two rounds of
radius r whose axes cross at an angle a the path is an ellipse, bent at
its ends to 2 r sin(a / 2), so rounds that cross at 60 degrees or less
are refused at every radius. Also refused: a corner where two rounds
reach so nearly equally far that the strip between a round and a face
would be longer than the resolution and shorter than 256 times it,
corners whose faces lie on more than three planes, and alternating
corners of more than six edges. Because the corner is joined up without
cutting, nothing else of the body may stand where that is done, as far
along each of its three directions as the strips and the stopped blends
reach: the blend is refused as `TooLarge` if anything does.

Two rounded edges of one face can meet at the end of a third edge that is
left sharp and is of the other kind, as the top edges of an L-shaped
prism do at its inside corner (`crates/model/src/blend/swing.rs`). The
ball rolling along one of them cannot pass the sharp edge's line. Where
that edge stands square to the face the two rounds share, the ball swings
about the line, touching it at one point and the face in a circle, until
it lies in the other round, and what it sweeps is part of a torus with no
hole, whose tube is as wide as its ring. No tool is made for the corner.
Each straight blend stops a quarter of a radius short of the vertex,
flat, where its end is cut like any other, and the faces round the vertex
are then joined up afresh by Euler operators: each round runs on to the
plane through the sharp edge square to its own edge, the torus takes the
place of the two flat ends, the shared face is trimmed along the circle
the ball touches it in, and the sharp edge ends one radius along, at the
point of the torus. The same is done where the two edges are concave and
the sharp one convex, as round a corner that sticks into a pocket, and
for any angle between the two edges. The sharp edge must be longer than
the radius and nothing else of the body may come within a radius of the
vertex, or the blend is refused as `TooLarge`. Where the sharp edge leans
from the shared face the ball's centre would go round an ellipse, which
is not done: the two rounds stop flat at the vertex as before. A run of
blends sewn into one tool may come straight to such a vertex: it stops as
short of it as a lone edge does, flat, and is joined up there the same
way.

Any other straight end of a run among flat faces is made as a lone
edge's end is. The run's own tool stops flat a little short of the
vertex, and a piece of a lone edge's tool is joined on to it there. The
piece has the section between the two faces, where the run's reaches off
them and past the vertex would be in whatever stands beyond. It runs on
through faces that lean away, is cut off in the plane of a wall that
leans, or is mitred where another blend meets it round a sharp edge, and
it is cut off by itself, since a run that turns may come back past the
same plane further along. A run used to end square at every such vertex.
Where it met a lone edge round a sharp edge that leans, the lone edge was
mitred and the run was not, which left the plane they were to meet in
bare between them, and at a wall that leans it stood short of the wall or
cut into it (`blend_mixed.rs`, a slot with one leaning wall: what the
round along that wall's top takes is the same whether the round it meets
is a lone edge or the end of a run, and what a fill and the turn round it
take is what they take where every wall is square). At a round wall a run
still ends flat at the vertex, and is cut off by the wall where it leans
over.

A run of blends sewn into one tool goes round each arc of the run on a
torus about the arc's axis, and every side of the tool's section sweeps a
surface about that axis too: a plane where the side is level, a cylinder
where it is upright, and a cone otherwise. A drafted wall asks for the
last. Draft the sides of a block whose upright edges are rounded and each
corner becomes part of a cone, so the round of the block's foot, of its
top rim or of the floor of a drafted pocket has sides on cones at every
corner (`crates/model/tests/blend_draft.rs`).

An arc of a run may go any way round: half a turn at each end of an
obround plate, most of a turn round a boss that stands out from a plate's
side, or back again through a reverse arc where a lobe runs into a hollow.
Two points of the tool's section half a turn apart do not say which plane
their arc lies in, and past half a turn the short way between them is the
wrong way, so every arc of a sewn tool is told its axis and which way it
goes about it, two arcs between the same two points are kept apart, and a
face's sense is taken from a point of it at the middle of the run and not
from its corners (`crates/model/tests/blend_plan.rs`). A face that goes
far round its axis lies to no one side of anything near it, so whether two
faces only touch (§6.4) is asked of it a quarter turn at a time.

The round of a rim may be as tight as a corner the rim runs through, as
where a pocket's floor is rounded at the radius of the pocket's corners.
The ball's centre then comes to the corner's axis and stays there while
the ball turns, so the round at that corner is part of the ball itself, a
patch of a sphere with three sides, and whatever of the tool's section
lies on the axis is one point at both ends of the arc
(`crates/model/tests/blend_tight.rs`).

A round wider than the corners its rim runs through has to be eased down
to their radius before it reaches them, and `blend_tapered_chain` rounds a
run with a radius given at places along each edge: it changes evenly
between two places of a straight edge and is one radius round an arc. The
run's tool is the same sewn one, taken a span at a time, a span being a
whole edge or the part of a straight one between two places. Along a span
whose radius changes every section square to the edge is still the ball's
arc, so the round is the cone over that arc from the point of the edge's
line where the radius would come to nothing, ruled between the arcs at
its two ends, which is exact; it touches each face along a straight line
that is not parallel to the edge, and the side of the tool off that face
is the plane through that line square to the face. For those sides and
the ones behind them to be flat from one end of a span to the other, the
tool's far corner beyond the edge is kept as far off each face as the
points off them are. Where the radius stops growing and starts to fall,
and where such a span meets an arc, two faces of the round meet in a
crease along the ball's arc. The cone only touches the wall of the corner
beyond it, at the one point where its line of touch ends, which is why a
spline face has a hold (§6.4). The floor of a pocket rounded to 6 along
its sides and to its corners' own 4 through them holds and shows what the
radius alone gives (`crates/model/tests/blend_eased.rs`). A radius may be
given too wide for what the run goes round, so that one round reaches
into another across the face between them, and each alone has room. The
sections tell: wherever the ball touched the body as it was given, what
is left must have the point of touch on its outside still, and the crown
of the round between two such points; and somewhere along each edge the
ball must have rested on each face. A point of touch that was over the
mouth of a hole to begin with is no witness either way, so a round runs
on across a hole as a round of one radius does.

The sides of a sewn tool stand off the faces beyond the points of touch:
into the room in front of the faces of a convex run, where the tool is to
take nothing, and into the material behind the faces of a concave one,
where it is to add nothing. They go two radii, or half way to whatever
they would come out through if that is nearer: the far side of a floor
thinner than that under a rounded pocket wall, or a wall that stands
close in front of a rounded rim. Rays from the points of touch and from
the edge, at both ends and the middle of every edge of the run, find how
far that is. Rays are not everything that could be in the way, so the
answer is also looked at: a side of the tool that shows as a face of the
result has cut what stood beside the edge or filled what lay behind it,
and the blend is then refused as `Unsupported`. The flat ends of an open
run are left out of that, since a round that stops where its rim carries
on sharp ends in a step. Before this the tool of a concave rim came out
through any floor thinner than two radii and added to the body there,
with no error.

An open run may end at a vertex where three rounds meet in a ball, and
if its last edge is straight it stops there as a lone straight edge
does: its last section is taken in the plane through the ball's centre
square to the edge, and the corner tool has the rest. That is what
rounds every edge of a prism whose outline turns in as well as out, an
L, a T or a channel. At each corner that turns in the upright edge is
filled first, and the two edges of the top beside it then make one run
with the arc round the fill between them, whose far ends are corners
that turn out (`crates/model/tests/blend_prism.rs`, against the volume
worked out by hand). Such a run was refused before. One that comes to
a ball along an arc still is.

An edge that goes first because it is the odd one at one end may come
at its other end to a corner whose three edges are all alike: the
upright edge of a boss is convex between the two concave edges of the
foot, and convex among the convex edges of the top. It is rounded
first from end to end, running out through the top as it does through
the plate, and leaves an arc at each end. The two edges of the top
then make a run with that arc between them, and a round of the edge's
own radius turned about its axis is the ball the three would have met
in, so the result is what rounding the corner at once would give. A
pocket is the same turned inside out. If two edges of such a corner go
first the third goes first with them, and the three meet in the ball at
once: left to the second pass, the two would have mitred and left it no
arc to go round (`blend_mixed.rs`, a boss with two upright edges, the
top between them and one more edge of the top, against volume and area
worked out by hand). If the third must go second for a mixed corner at
its other end the blend is refused as `Unsupported`. Every edge
of a boss on a plate and of a pocket in a block is rounded so
(`blend_prism.rs` again); before, both were refused, as an edge odd at
one corner and not at another.

Where every edge of a convex solid with flat faces is rounded, what is
left is every ball of the radius that fits inside the solid: the solid
shrunk by the radius and grown again
(`crates/model/src/blend/network/polyhedral.rs`). Edge by edge that
cannot be had where a vertex has more than three edges, where a face is
rounded away altogether or where rounds meet past the end of a short
edge, so when the edges asked for are all the edges of such a solid and
the usual way has failed, the inward parallel core is found and grown: a
flat face for every face of the core, part of a cylinder for every edge
and part of a sphere for every vertex. A face of the solid that the core
does not reach as a face leaves none. A core with no thickness, between
two parallel faces exactly two radii apart, gives the full round of a
plate's rim: the two flat faces, half a cylinder along every side and a
lune of a sphere at every corner. A solid too thin for the ball anywhere
has no core and is refused as `TooLarge`
(`crates/model/tests/blend_convex.rs`). The volume and area of the
result are those of Steiner's formula for the core, which is what the
tests hold it to.

Tools cut from a solid or joined to it must leave a solid. If the body
that comes back is of another kind, with sheets left standing or regions
that meet only at points, the blend is refused and the body is not handed
back (`crates/model/tests/blend_solid.rs`).

Both ends of the tube of such a torus are one point in space. The outline
of a face in parameter space (§5.9) takes the end its loop arrives by, and
`Surface::parameters_near` answers there on the side of its guess, so that
mass properties and facets of a face that comes to that point are those
of the face and not of the rest of the tube.

### 6.7 Offset and hollow

`offset_body(&body, distance)` moves every face of a solid outwards along
its normal, or inwards for a negative distance, and
`offset_faces(&body, distance, &distances)` gives chosen faces distances
of their own (`crates/model/src/offset.rs`). The body keeps its faces,
edges and vertices and their order:

1. Each face gets the surface that distance from its own: a plane moves,
   a cylinder, sphere or torus changes radius, and a cone keeps its angle
   and changes radius by the distance over the cosine of the half angle.
   A spline surface gets a spline surface fitted to its offset to the
   linear precision of the body (`NurbsSurface::offset`, §4). It is first
   carried on past each open edge by three times the greatest distance
   any face moves, so that neighbours that have moved away still reach
   it; an edge it closes across or that is one point stays as it is.
2. Each vertex goes to the point near it on the new surfaces of all the
   faces round it, found by Newton steps that are each the least move
   onto all the tangent planes. Surfaces that touch there count once, so
   the same step serves a sharp corner, a vertex on a smooth edge and one
   between rounded faces. A vertex alone on a cone is its apex.
3. Each edge gets the curve its two faces' new surfaces meet in: points
   spread along the old edge are moved onto both surfaces, and a line or
   circle is put through them where the old curve was one and it fits.
   Otherwise the closed-form or marched intersection of the two surfaces
   that passes through the points is used.

An offset that would make a face or edge vanish, or split a vertex, is
refused with an error that names it (`FaceCollapsed`, `EdgeCollapsed`,
`VertexSplits`): an edge that turns round between its ends is caught by
the place of its middle point, and the checker runs over the result.
Faces passing through each other far from any shared edge are not looked
for yet.

`hollow(&body, thickness, &open_faces)` subtracts from the body a copy
moved inwards by the thickness, and outwards by as much through the faces
to be left open, so that the cavity cuts cleanly across them. With no open
faces the cavity is a void region inside the body.

A planar lid tangent to all its neighbours moves inward with them.
A second cut along its normal connects the inner and outer outlines,
leaving the rolled lip intact. This supports a disc or one closed loop
of straight sides and circular arcs, including a rounded rectangle.
The inner lip must survive the offset. A wall as thick as its rounding
can collapse that face.

The offset of a spline face is therefore an approximation held as a
plain B-surface, not an offset surface entity: the body it is in is exact
about itself, since its edges are where its new surfaces meet, and it is
within the body's precision of the true offset. The wall of a prism on a
spline outline keeps two control points up and down, and its new rims are
curves of constant parameter of the new wall.

Not handled yet: tolerant edges, offsets that change the topology, and
spline faces whose neighbours move further away than the surface can be
carried on to reach.

### 6.8 Enquiries

`crates/model/src/query.rs` answers questions about a body without
changing it. A `Probe` is the body made ready, with a box round every
face (it is the boolean's `Prepared`, §6.4), and is kept by a caller with
many questions; `contains_point`, `ray_hits` and `nearest_point` make
one for a single question.

- `Probe::contains(p)` says whether a point is `Inside` a solid,
  `Outside` it, or `On` a face of it, to within the body's linear
  resolution. It is the boolean's own point test: rays in fixed skew
  directions, each given up for the next if it grazes a face or passes
  through an edge.
- `Probe::ray(origin, direction)` gives every place the ray meets the
  body, nearest first, each with its distance, point, face and the
  face's outward normal there (none at the apex of a cone). A place on
  an edge or at a vertex is one hit. A ray that touches a curved face
  has a hit where it touches. A face the ray lies in gives none of its
  own.
- `Probe::nearest(p)` gives the nearest point of the body, how far it
  is, and whether it is on a face, an edge or a vertex. Faces are taken
  in order of the distance to their boxes, and the search stops when
  the next box is further than the best point found. On a face the
  candidates are the feet of perpendiculars from `p` to the surface that
  fall inside the face, and the nearest points of its edges. A plane,
  cylinder, sphere, cone or torus has one foot that is a nearest point
  (the others are furthest points and saddles) and it is closed form.
  A spline surface is sampled over the face's part of it, and from each
  sample nearer than its neighbours the distance is walked downhill by
  Gauss–Newton steps cut short until they go down, since steps that
  only look for a perpendicular can settle on a saddle. An edge on a
  line or a circle is closed form; any other edge is closed in on by
  golden section from the nearest points of its polyline.

- `Probe::distance_to(&other)` and `distance_between(a, b)` give the
  nearest points of two bodies, what each is on, and how far apart they
  are: of their boundaries, so a body inside another is as far from it
  as their faces are. A search starts half way between the boxes of
  each pair of faces, nearest boxes first, and stops when the next pair
  of boxes is further apart than the best found. Each goes down in two
  ways by turns. To and fro, taking the nearest point of one body to
  the point of the other, follows the points from face to edge to
  vertex as they need, but creeps where the bodies are nearly parallel
  and never arrives where they touch. So the two points are also moved
  together on what they are on, by Gauss–Newton steps on the two, three
  or four parameters of a face or an edge each side, cut short until
  they bring the points nearer, and kept only if both points are still
  on their face or edge.
- `clash(a, b)` says how two solids lie: `Apart`, `Touching`,
  `Overlapping`, `FirstInside` or `SecondInside`. Boundaries further
  apart than the resolution mean apart, or one inside the other if a
  point of one is inside the other. Boundaries that meet overlap when
  `intersect` finds volume in common and touch when it finds none.

The search for the least distance is from starts, and does not prove
that no pair of points it was not led to is nearer.

### 6.9 Splitting, patterns and mirror images

These are booleans with a tool made for the purpose.

- `split_by_plane(body, point, normal)` (`crates/model/src/split.rs`)
  gives the part of a solid on each side of a plane, as `Halves { above,
  below }`: the solid intersected with, and less, a block that stands on
  the plane and is big enough to hold everything above it. Either side
  is `None` when the plane leaves nothing there.
- `pattern(body, placements)` (`crates/model/src/pattern.rs`) unites a
  solid with a copy of itself under each of some transformations, and
  `linear_pattern`, `circular_pattern` and `mirror` make the
  transformations for a row, a ring and a mirror image. Copies that
  touch or overlap become one piece and their faces join (§6.4); copies
  that stand clear are separate pieces of one body. `copy_under` and
  `mirror_image` give a copy as a body of its own.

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

Anything the core cannot yet represent (assemblies, instances, the
geometry types listed as still to come in section 4) is reported by the
reader as a typed "unsupported" error or warning, never silently dropped.
Astra keeps the list of unsupported features in `xt/`.

Round-trip equality is checked with `openkernel_topo::compare`, section 5.6.
The acceptance test for milestone 1 is `crates/openkernel/tests/roundtrip.rs`.

## 8. Roadmap

| Milestone | Content | State |
| --- | --- | --- |
| 1 | Data model, analytic and NURBS geometry, block, cylinder and sphere, checker, XT text round trip of a simple solid | Done |
| 2 | Euler operators and entity deletion, transforms, checker rules for curved loops and vertex fans, cone and torus primitives, tessellation, mass properties. In XT (Astra): NURBS, cone and torus, sheet bodies, tolerant edge records | Done |
| 3 | Curve/surface and surface/surface intersection, point-in-body, booleans with tolerant edges. Attributes and groups, trimmed curves and SP-curves in the core | Done |
| 4 | Edge blends, offset and shell (hollow) | Done for bodies of planes, cylinders, cones, spheres and tori; offset and hollow also for spline faces, by fitting, and blends of ring edges between faces of any kind, by fitting the surface the ball sweeps. Blends of spline edges that end at vertices are not done |
| 5 | Sweeps (extrude, revolve) and lofts | Done: extrude, whole and part revolves of profiles of lines, arcs and splines, lofts through circles, ellipses and closed smooth flat splines, and sweeps of such sections along smooth paths, open or closed. Sections with corners and guide curves are not done |
| 6 | Performance: spatial indexing, parallel face work, benchmark tracking in `BENCHMARKS.md` | In progress: booleans reject far faces early and prepare lazily, plane cuts of spline walls are exact, tessellation runs on all threads. Numbers in `BENCHMARKS.md` |

Known gaps and open questions:

- Onshape, which runs on Parasolid, is the referee since 14 December
  2026 (`REFEREE.md`, `onshape-referee/`): generated test parts are
  imported there as XT and STEP, built there natively, measured, and
  exported again as Parasolid text. What it shows outranks our reading
  of the reference. Only what has been through it is confirmed; the
  rest of this list is not.
- The cone. Every edition of the reference prints
  `R(u,v) = P − vA + (X cos u + Y sin u)(r + v tan a)` and says the axis
  points away from the half in use, which puts the apex on the `+A` side
  of `P` and the natural normal towards the axis. Onshape's export of a
  frustum of radius 20 mm at `z = 0` and 10 mm at `z = 30` has
  `pvec = 0`, `axis = (0, 0, −1)`, `radius = .02`, and `+` for both the
  cone and its face. The radius therefore grows along `+A`, and since
  the face of a valid solid looks outward, so does `dR/du × dR/dv`,
  which with `Y = A × X` needs `v` to grow along `+A`:
  `R(u,v) = P + vA + (X cos u + Y sin u)(r + v tan a)`, the same as a
  STEP `CONICAL_SURFACE`. The core held the printed form until then,
  and a file written from it was refused by Onshape. Not confirmed by
  the referee: that a cone's `u` runs anticlockwise about its axis, which
  nothing in a frustum with whole rims shows. It is assumed, as for
  every other surface of revolution.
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
- The one vendor system that may be run is Onshape, through its public
  REST interface, as a black box: parts go in, measurements and exported
  files come out, and only the behaviour seen is used. Its documents are
  public, so only generated test parts are ever uploaded. Keys stay out
  of the repository and out of every log.
- Do not copy vendor API names. The entity and node names that appear in the
  public format reference are used only where the format requires them.
- Log every source in `SOURCES.md` before relying on it.
