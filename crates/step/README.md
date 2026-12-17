# openkernel-step

`write_text(&body, schema)` with `Schema::Ap214`, `Schema::Ap203` or `Schema::Ap242` emits a Part 21 file.
`read_text(&text)` returns independent manifold solids and sheets in metres. Use
`part21::parse` for direct access to the header and entity records.
See [sources](../../SOURCES.md) for the public format references.

This is a geometry interchange subset. Schema labels describe the target
application protocol. AP242 selects the managed model-based 3D engineering schema for the same
geometry and product structure. `write_with_tessellation(&body, &mesh.points, &mesh.triangles)`
adds an AP242 triangulated surface set linked to the exact shape. Pass the
mesh from `openkernel_model::tessellate` in the same coordinates. Import
reads the exact shape only. Independent conformance testing is pending.

### General-body boundary exchange

`write_general_boundary(&body, Schema::Ap214 /* or Ap242 */)` exports an
explicit `NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION` of a General body.
`read_general_boundary(&text)` returns General surface bodies with shared
contact edges/vertices and oriented faces. **Material/void regions and radial
fin order are not encoded.** Imported regions are all void and model mass
reports zero volume. Use XT when the General volume structure must survive.
The ordinary STEP writers continue to reject General inputs.

The profile supports face-only boundaries with the geometry listed below.
Full toroidal contact seams may be partitioned at the opposite parameter
circle to avoid a zero-width face interpretation in other readers; area,
orientation and original contact topology are preserved. Local vertex
tolerances become half the common STEP uncertainty; individual tolerances
are lost and the imported body's resolution may become coarser. Edge
tolerances, General assemblies, wire/acorn components, inverted material
faces and AP203 are unsupported.
Local OCCT reimport checks face validity, area and surface centroid, separately
from the ordinary solid exchange controls. Independent conformance testing
remains pending.

### Semantic AP242 tolerances

`write_with_pmi(&body, &specs)` writes a single solid with `FormTolerance`
entries. Each specifies a face and a positive magnitude in metres.
`FormKind` supports flatness on a plane, cylindricity on a cylinder,
roundness on a cylinder, cone or sphere, and surface profile on any
supported face without a datum. Several tolerances on the same face
share one shape aspect.
`read_with_pmi(&text)` returns the solid and these face references with
magnitudes converted to metres. This covers simple tolerances on one
advanced face with an explicit length measure and product shape link.

`write_with_datums(&body, &forms, &orientations)` and
`read_with_datums(&text)` also exchange parallelism and perpendicularity.
Each `DatumTolerance` references a planar target and a distinct planar
datum feature on the same solid. A single uppercase letter identifies
the primary datum. Multiple tolerances can share that datum. The caller
chooses the design requirement. No conformance test is performed on the
nominal geometry. Multiple compartments, dimensions, modifiers, graphics and assembly
PMI are outside the subset. Ordinary `read_text` reads geometry only.

- Each material region exports as its own solid with optional enclosed
  cavities. Material islands inside voids become separate solids on
  import. A single open or closed sheet per root is also supported. Planes, cones, spheres, cylinders,
  ring tori, lines, circles, ellipses and polynomial or rational B-splines.
- Cartesian points, axis placements, shared edge uses, face bounds,
  closed curves, vertex loops and reversed face and edge orientations.
- One length scale and one plane angle scale. Import accepts metres,
  millimetres, centimetres, micrometres, kilometres and conversion-based
  lengths such as inches and feet. Scale comes from the chain of conversion
  factors and base units, independent of the descriptive name. Geometry
  and assembly translations export in metres. Plane angles import in
  radians or through a conversion factor to radians, including degrees.
  Export always writes radians.
  Metadata, names, IDs, analytic parameter origins on rings, periodic flags
  and unreferenced construction geometry are not preserved.
- Mapped instances, local tolerances in the default API,
  complex trimming and general p-curves are outside this subset.
  The reader traverses referenced geometry, ignoring unrelated metadata.
  The writer uses a fixed header timestamp to make generated files reproducible.

An assigned positive length uncertainty maps to the body's linear
resolution using the unit on the uncertainty measure. Missing uncertainty retains the kernel
default. Conflicting assignments or invalid conversion chains fail
explicitly. Per-vertex and per-edge accuracy are separate concepts.

The importer accepts surface, seam and intersection curve wrappers when
the 3D space curve is primary. It checks the supporting surface references.
Secondary parameter-space data and these wrappers are omitted on export.
A primary parameter curve on an explicit plane is lifted exactly into
3D using the plane frame and length scale. Supported 2D geometry includes
lines, circles, ellipses, polylines and polynomial or rational B-splines.
On a cylindrical surface a horizontal parameter line becomes a circle
and a vertical one becomes an axial line. The first coordinate is a
plane angle and the second is a length, each in its assigned unit.
A cylindrical UV spline uses the same mixed units, including on every
rational control point. A 2D polynomial or rational spline on a
cylinder or an explicit B-surface is kept as a surface curve. A
B-surface uses its original knot domains. Control points in nonperiodic
directions must lie in range. The writer can use a plane, cylinder or
B-surface parameter spline directly for an accurate edge incident on
the matching face, reusing the face's surface record. The selected definition must have one
item and a 2D parametric context. A direct PCURVE needs no additional
space curve. In a wrapper the space curve must also be readable.
Agreement with that secondary representation is not checked. Other
parameter masters are unsupported.

`write_parts(&[&a, &b], schema)` writes independent bodies in one product
with a common length uncertainty. The result is suitable for disconnected
components. Use the assembly API for repeated placements.

For regular charts in the core, the writer can emit an intersection
wrapper and reuse the adjacent faces' surfaces. Exact reductions use an analytic master curve. Supported cases are two planes
(line), two spheres or plane and sphere (circle), and a plane cutting a
cylinder (line, circle or ellipse according to inclination). A plane
normal to a ring torus axis gives two circles. A plane through a cone
axis gives two generators. Bounded regular sections of the positive
cone sheet give a circle or ellipse. For an offset plane parallel to
the cone axis, the bounded portion of the hyperbola becomes an exact
rational quadratic. The chart selects a regular branch and its direction.
Import uses the explicit space curve; analytic reductions can change the
XT chart parameterisation.

When no exact space curve is available, the writer fits a cubic B-spline
to the solved intersection. It splits at chart joins, respects each span's
one-sided parameter speed, and checks interior probes against the exact
curve and both supports. Explicit trims can cross the periodic seam.
The original in-memory body stays exact. Parameter-space companions are
supplied where they can be fitted, including when re-exporting imported
space splines, so readers need not reconstruct them by coarse projection.

`write_text_with_options`, `write_parts_with_options` and
`write_graph_with_options` accept `WriteOptions { intersection_tolerance:
Some(tolerance_in_metres) }`. The default is 1% of body linear resolution,
capped at 1e-10 times the chart extent for small features. An explicit
larger tolerance increases the file uncertainty. Fitting uses adaptive
subdivision with a fourfold margin at 15 interior probes per segment;
this is a numerical fitting criterion, not a certified global error bound.
Refinement and floating-point limits return an error rather than silently
exceeding the requested fit tolerance. Exact reductions stay exact.

The reader converts a 3D `HYPERBOLA` bounded by two edge vertices
to a rational quadratic, using a separate interval for each edge.
The endpoints must lie on the positive branch in the specified order.
The reader converts polylines to linear B-splines. A surface of
revolution with a polyline or spline profile becomes a periodic rational
B-surface. Spinning a line parallel to its axis yields a cylinder.
A circular meridian clear of the axis produces a ring torus. Both
respect the direction of the profile. Extruding a line produces a plane. Extruding a circle along
either normal produces a cylinder with the corresponding surface sense.
The writer exports the resulting geometry and omits the sweep history.


## Product assemblies

Use `read_assembly` and `write_assembly` for one parent product with
one solid body (including disconnected material regions and enclosed
voids) or one sheet per child product. Each `Instance` uses a zero-based
part index and a rigid transform. Translations are in metres. The importer
orders instances by occurrence record number and definitions by first
use. It maps source placement coordinates into the parent frame. The
ordinary body reader rejects assemblies to prevent silent flattening.

This subset uses product relationships and item-defined transformations
between 3D axis placements. Reflections, scaling and
multiple unit systems are outside its scope. Product names, original
record numbers and other attributes are not preserved. Conformance
with external assembly readers has not been established.

Use `read_graph` and `write_graph` for nested products. Index zero in
`assemblies` is the root. Children reference either a shared body or
a shared subassembly. Transforms are local to the immediate parent.
The importer discovers definitions breadth first and rejects cycles,
unplaced products and ambiguous roots. The flat API rejects nested input.

## Periodic seam inference

STEP closure flags do not encode the full periodicity metadata.
The reader infers periodicity on geometrically closed splines with
true or unknown closure. It requires matching curve tangent directions
or sampled seam normals across each transverse surface knot span.
This heuristic permits smooth periodic rims to remain vertex-free,
but does not prove continuity across the entire seam.

## Bounded edge curves

The reader accepts a single TRIMMED_CURVE on a 3D edge, including a
primary space curve in a surface wrapper. Limits may use parameters,
Cartesian points or both. Redundant positions must agree within the
body resolution. The adapter combines the trim and edge directions
and checks the resulting endpoints against the vertices. A STEP line
parameter multiplies the vector magnitude in file units. Conic parameters
use the plane angle scale and spline parameters stay in the basis domain. Periodic
trims can cross the seam or cover one complete turn.

For accurate trims on lines and circles, and vertex-free ellipse rings,
the STEP writer uses the analytic basis with directed edge endpoints.
Bounded ellipse arcs use their exact rational quadratic representation,
with each edge's own interval and parameter curves evaluated in that
rational master's domain. This avoids reader reprojection of periodic
ellipse arcs at shared junctions. It changes the curve representation,
not its geometric path. Tolerant edges require the explicit paired-trace
profile; other trims with ambiguous projections remain unsupported.

For a plane intersection along a constant parameter of a B-surface,
the writer evaluates each row or column of the homogeneous net to get
a B-curve in space. All resulting poles must be in the plane within the
body resolution. With positive weights this bounds the entire curve.
The exporter checks the chart positions and tangent directions and
reverses the parameter when needed. Other regular intersection charts
use the tolerance-controlled approximation described above.

For an explicitly trimmed spline the exporter inserts both endpoints
to isolate the selected segment. It writes a bounded B-spline, retaining
rational weights. A trim spanning the periodic seam joins two segments
at a common pole. On a spline surface the second UV segment can be
translated by whole surface periods. A jump between unrelated parameter
values at a singularity is unsupported. The exchange keeps the path
and direction but drops the original untrimmed basis and may shift a
periodic interval by whole periods.

## Parallel analytic surfaces

The reader resolves one OFFSET_SURFACE over a plane, cylinder, sphere,
ring torus or cone into its equivalent primitive. The distance is a
signed length in the file unit. On cones the positive direction is the
outward normal of the positive sheet. The origin and reference radius
both change. The reader rejects a declared self-intersection, a collapsed
radius on a cylinder, sphere or torus, and offsets that cease to be ring
tori. Export writes the resulting primitive and omits construction history.

For a plane containing the axis of a ring torus the two intersection
branches are meridian circles. The exporter selects the side of the
axis from the first chart point and checks every chart point and tangent
against the selected circle. Parallel planes missing the axis generally
give noncircular sections and are excluded from this reduction.

## Exact planar cuts in AP214 and AP242

Use `write_plane_cut(&uncut, plane, schema)` when a cut crosses a torus
away from its axis. The CSG representation intersects the original solid
with an oriented half-space. The normal points away from the retained
material. Both the toroidal surface and the plane remain analytic.
The caller supplies one solid and a cut with a nonempty result.

`read_plane_cut` recovers the operands. Apply
`openkernel_model::split_by_plane(&body, plane.point, plane.normal)?.below`
to evaluate the cut. This reader accepts one product with a single
intersection and a planar half-space as the second operand. B-rep readers
reject CSG so that the uncut operand cannot masquerade as the result.
An already trimmed, noncircular quartic uses a tolerance-controlled
B-spline in `write_text`. This alternative preserves the analytic CSG
operands; recipients must support CSG to use it.

## Paired parameter curves on tolerant edges

Use `write_with_traces` and `read_with_traces` for a single body with
two trimmed spline traces per tolerant edge. One trace must be on a
plane. The second can be on a different plane, a cylinder or an
explicit B-surface. The writer emits a SURFACE_CURVE with a planar
master PCURVE, an exact 3D lift and the other PCURVE, all oriented
along the edge. Reversing a spline reverses the knots and poles.
Closed traces may start at different seams.

This conversion is deliberately opt-in. The shared length uncertainty
is the greater of the body's linear resolution and twice the largest
local tolerance. Import assigns half this uncertainty to each paired
edge. Individual vertex tolerances and smaller edge tolerances are
lost. The ordinary writer still rejects local tolerances. The ordinary
reader keeps only the selected master.

The paired reader checks the planar lift's knots, weights and poles,
matches both supports to adjacent faces, checks direction and endpoints,
then invokes the body checker. Its curve agreement check is sampled.
A SURFACE_CURVE with PCURVE_S1 and two associated items must follow
this profile when using the paired reader. Assemblies and non-manifold
edges are excluded.

## Spline definitions without knot arrays

Bézier, uniform and quasi-uniform curves and surfaces import as explicit
B-splines. Rational complex records retain their weights. With degree p
and n control points in a direction, the Bézier domain is [0,1] with
n = p+1. Uniform knots are consecutive integers starting at zero with
valid range [p,n]. Quasi-uniform knots clamp both ends of [0,n−p]
with unit spacing inside. The writer always emits explicit knot lists.

## Spherical caps

For a sphere trimmed by one vertex-free circle, the writer can turn the
sphere frame so that the rim has constant latitude. This makes the
trim simpler to recover in a reader. The STEP frame may differ from
the original, without moving any 3D geometry. A basis already emitted
for parameter curves or intersections keeps its original frame.
See the [oblique cap measurements](../../REFEREE.md#plane-splits-and-rejoining).

## Periodic STEP input

The importer can remove explicit paired SEAM_CURVE uses on analytic
surfaces. It requires opposite uses of the same edge on one closed
walk, two distinct parameter curves on that face and seam endpoints
on the support and master curve. A band gets two vertex-free ring
loops. A spherical cap gets one. A cone reaching the apex also gets
a vertex loop. A whole torus can have two seam pairs. More complex
cuts, including open arcs remaining after seam removal, are unsupported.
For a toroidal band, the inward seam tangent and the face normal fix
the two ring directions. If correction is necessary, it must agree
on both rims. A solitary Cartesian vertex loop on a whole spherical
shell is treated as a placement marker if on the sphere.

A parameter line of constant longitude or latitude on a sphere, ring
torus or cone becomes a circle or a straight generator. On a cone the
second coordinate is axial distance. Spline poles just outside a sphere
pole or cone apex are brought onto the limit only within the body's
linear resolution, measured along the surface. Existing UV hull checks
then apply. The reader preserves explicit half-circle edges meeting at
the poles of a hemisphere.

Closed sheet skins use `CLOSED_SHELL` within `SHELL_BASED_SURFACE_MODEL`, retaining
zero material volume on readback. The reader rejects a declared closed sheet
with open edges. Sphere, torus and multi-face closed-skin round trips are covered
alongside radial layers before/after cavity collapse and torus hole closure.
Whole apple-torus envelopes export an explicit meridian seam with paired angular
pcurves between their poles. A point-only bound describes the full torus in some
readers and loses the retained envelope. Import recognizes the two-use seam only
when both linear UV rails cover the natural pole interval one turn apart and the
circular master and endpoints agree with that meridian. Malformed seam controls
are rejected.
