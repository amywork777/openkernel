# OpenKernel for Python

An independently written, build123d-inspired interface to OpenKernel. Geometry
is computed by the Rust kernel, with no build123d, OCCT or proprietary runtime
dependency. This is an early API, not a drop-in build123d replacement.

Requires Python 3.10+ and Rust 1.85+. From the repository:

```sh
cd python
python3 -m venv .venv
. .venv/bin/activate
pip install maturin pytest
maturin develop --release
pytest
python examples/bracket.py
```

The standalone Cargo workspace keeps the bindings' dependencies and lockfile
separate from kernel development. Root workspace checks do not cover it; run
`cargo fmt --manifest-path python/Cargo.toml -- --check` and
`cargo clippy --manifest-path python/Cargo.toml --all-targets -- -D warnings` too.

```python
from openkernel import *

with BuildPart() as bracket:
    Box(40, 30, 4)
    Box(4, 30, 30)
    with Locations((20, 15, -1)):
        Cylinder(3, 6, mode=Mode.SUBTRACT)

export_step(bracket.part, 'bracket.step')
print(bracket.part.volume)
top = bracket.faces().sort_by(Axis.Z)[-1]
vertical_edges = bracket.edges().filter_by(Axis.Z)
```

## Conventions and supported operations

Lengths use consistent user-selected units, normally mm. STEP export declares mm
by default; pass `unit="cm"` or `unit="m"` to export_step for those units. XT and
STL preserve numeric model coordinates without unit conversion. Angles are degrees.
Boxes start at the origin; cylinders and cones extend along +Z. Spheres and tori
are centered at the origin. Rectangles and circles are centered on the sketch
plane. This intentionally does not duplicate build123d's alignment defaults.

- `BuildPart` accumulates solids; `Mode.SUBTRACT`, `INTERSECT`, and `PRIVATE`
  control insertion. Standalone shapes support `+`, `-`, and `&`.
- `BuildSketch(Plane.XY.offset(z))` collects outlines. `extrude(amount=h)`,
  `revolve()`, and `loft()` consume pending outlines in a surrounding part.
  Multiple outlines are additive; holes use subtractive extrusions.
- `BuildLine` collects interpolating `Spline` paths. `sweep(section, path)`
  uses the native path interval (interpolated splines use 0–1). Sections must
  meet the kernel's sweep orientation and closure requirements.
- `Rectangle`, `Circle`, `Polygon`, and `Spline` also work without contexts.
  Repeat the first spline point to close it. `offset` supports solids, circles,
  and strictly convex planar polygons with miter corners. Spline sketch offsets
  explicitly raise `NotImplementedError`.
- `fillet(edges, radius)`, `chamfer(edges, length)`,
  `shell(part, thickness, openings)`, and `draft(faces, angle)` return new shapes;
  inside a part builder they replace its current shape. Selections retain their
  owning shape; stale or foreign selections are rejected. Positive shell
  thickness follows the kernel's inward hollow convention.
- `blend(edges, face, on_face, on_other, section=...)` blends edges with a section
  that need not be circular: `"elliptic"`, `"conic"` with `rho`, `"curvature"`
  (curvature-continuous with both faces) or `"bezier"` with control `points` in
  the frame of the corner. `face` is the face beside every edge that `on_face`
  is measured across. `tapered_fillet(edge, r0, r1, start)` rounds one straight
  edge between flat faces with circular sections whose radius changes evenly
  from `r0` at the end nearer `start`; `variable_fillet` takes the same
  arguments and rolls balls of those radii instead. `eased_fillet(edges, radii)`
  rounds a smooth run of straight edges and arcs with circular sections whose
  radius is given at points of the run, `radii` being `(point, radius)` pairs:
  it changes evenly between neighbouring points of a straight edge and is one
  radius round each arc.
- `faces()` and `edges()` return indexable `ShapeList`s with `sort_by(Axis.Z)`
  and `filter_by(Axis.Z)`, `filter_by(GeomType.CIRCLE)`, or callable predicates.
  Face centers/normals are area-weighted tessellation estimates. Axis filtering
  means parallel face normal or straight edge tangent; circle direction is its
  axis. Spline edge positions/directions are evaluated at the parameter midpoint.
  `radius` is that of a circular edge or a cylindrical or spherical face, and
  `None` for the rest; `radii` holds it too, and the major and minor radius of
  a torus. `edges().filter_by(lambda e: e.radius == 3)` picks one of several
  concentric circles.
- `Locations`, `GridLocations`, and `PolarLocations` support nested translations.
  Polar locations place copies without rotating them. `Shape.rotate()` handles
  rotation explicitly. Context state uses `ContextVar` and restores on errors.
- `mass_properties()` returns volume, area, center of mass and centroidal
  inertia at unit density.
- `is_valid()` is true for a single manifold solid with complete edge geometry,
  and `problems()` lists in words what keeps a shape from being one: faults the
  topology checker finds, edges or points at which the shape is pinched to
  nothing, more than one separate solid, and edges without all of their curve.
  A shape can be exact and still not be valid in this sense, such as two blocks
  that touch along an edge.
- STEP AP242, text XT and ASCII STL export are available. Native unsupported
  geometry errors propagate as `ValueError`. A solid pinched at a point is
  written to STEP with a vertex for each side of the pinch; one pinched along
  an edge requires the separate kernel boundary-exchange API and is not
  silently downgraded.

## Mesh display

`tessellate(tolerance=0.1)` returns `(vertices, triangles)` as plain arrays of
triples. `to_trimesh()` optionally creates a trimesh mesh. Jupyter HTML display
uses optional Plotly (`pip install 'openkernel[visualization]'`) and its CDN JS.
For ocp_vscode, install its optional OCP dependencies and use the explicit
STEP bridge: `from ocp_vscode import show; show(shape.to_ocp())`. OpenKernel
still computes the geometry. The bridge returns an OCP TopoDS shape for viewer
compatibility, and fails explicitly if STEP import fails. Direct
`ocp_vscode.show(shape)` compatibility is not claimed.

Examples are small executable designs, including an illustrative polygon-tooth
gear and straight-bladed impeller (not production involute/aerodynamic designs).
All use original code, kernel APIs and public packaging documentation.

### Sheet bodies

`Sheet` is separate from solid Boolean builders and uses open-shell XT/STEP
exchange. `Sheet.read(path, unit="mm")` converts STEP to the requested mm/cm/m
coordinates; XT retains its unitless numeric coordinates.

```python
from openkernel import Sheet
sheet = Sheet.plane(u=(0, 20), v=(0, 30))
smaller = sheet.trim((2, 18), (3, 27))
solid = smaller.thicken(2)
sheet.offset(5).export_step("offset-sheet.step")
restored = Sheet.read("offset-sheet.step")
```

- `Sheet.from_faces(shape, indices)` copies zero-based native face indices,
  preserving trim curves, shared edges and tolerances. The result must have
  an open boundary. Attributes/node identities are not copied.
- `trim(u, v)` replaces trims by a UV rectangle. `trim_wires(wires)` accepts
  loops of Bezier segments, each segment given as UV control points.
  `trim_polygon(outer, holes=())` is the straight-segment convenience form.
  Outer loops run counterclockwise, holes clockwise; input wires must be
  simple, disjoint, closed and contained in their support domain.
- `untrim()` recovers the full finite nonperiodic NURBS support. `extend(u,v)`
  polynomially continues that support to a containing rectangle; planes need
  explicit bounds. Neither operation infers an unbounded plane's extent.
- `offset(distance)` supports one positive-oriented plane, cylinder, sphere,
  torus or NURBS face. Analytic offsets use their exact supports; NURBS offsets
  use the kernel fitter at one quarter of the body's linear resolution.
  Parameter-space trims are retained. Curvature inversions/radius collapse
  are rejected. Cone offsets and reversed input faces remain unsupported.
- `thicken(distance)` supports regular single-face sheets with arbitrary UV
  spline boundaries and holes, including periodic ring boundaries. It builds
  an offset cap and fitted ruled walls with shared topology. Closed boundaries
  are split into bounded wall patches for exchange. Adjacent faces on an identical parametrized support are coalesced.
  Different-support junctions use mitered offset-support intersections and
  shared caps, including planar corners and plane/cylinder junctions. The
  regular intersection solver reconstructs compatible curved caps. A convex
  planar halfspace fallback allows faces to disappear and inward cavities to
  close. It requires straight-sided convex faces and a bounded convex closure;
  a full cylindrical wall closes when its radial cavity collapses, and a wall
  with one planar lid also handles axial cavity collapse. Inward prismatic
  walls with straight or smoothly joined line/circular-arc profiles support
  nonconvex cavity splitting and removal, as described below. General spline
  and nonswept curved topology changes remain unsupported.
  Tolerant line/circle caps retain their original per-fin geometry and budgets;
  reconstruction uses bounded canonical supports. Rim walls retain separate
  parameter curves when cap endpoints differ within those budgets.
  Rounded corners use the separate sheet fillet operations below.
- `sew_sheets(sheets)` accepts multi-face sheets, matching complete line,
  circle and compatible NURBS edges by their support geometry. Partial overlaps
  are split at foreign endpoints on the same support, including ring seams.
  Other curve representations must be structurally identical. Connected open results
  remain `Sheet`; closed outward-oriented results become `Shape`. It rejects
  nonmanifold/disconnected results. Tolerant partial splits retain a separate
  bounded curve on every incident face. `with_tolerance(value)` assigns an
  explicit edge/vertex budget; it cannot reduce an existing larger budget.
  Welding retains those budgets and validates every fin on its own support.
  Tolerant STEP export carries per-face parameter curves and a common file
  uncertainty; importing can therefore coarsen the body's global resolution.
  Sewing does not repair inconsistent face orientations.

Surface construction uses explicit direction conventions:

- `Sheet.bezier_surface(points, weights=None)` constructs a tensor Bezier patch
  from a rectangular control grid (u rows, v columns), optionally rational.
- `Sheet.revolve(profile, origin=(0,0,0), axis=(0,0,1))` revolves Bezier profile
  controls into an exact rational open-ended sheet. The profile must stay
  off the axis; this does not add end caps.
- `Sheet.ruled(first_points, second_points, degree=1)` interpolates compatible
  rails and joins them with an exact ruled NURBS patch.
- `Sheet.boundary(bottom, right, top, left)` takes **Bezier control points**
  for a polynomial Coons patch. Bottom/top run in increasing u; left/right
  in increasing v. Endpoints must agree. Boundary positions are interpolated;
  cross-boundary derivatives are unconstrained.
- `Sheet.network(u_curves, v_parameters, v_curves, u_parameters)` constructs
  a polynomial Gordon patch from Bezier control polygons. Parameter lists
  strictly increase from 0 to 1, and every prescribed crossing must agree.
- `Sheet.blend(first, second, first_tangents, second_tangents,
  first_curvatures=None, second_curvatures=None)` takes Bezier control fields
  for positions and transverse derivatives. Tangents at both ends point in
  increasing patch-v direction. Cubics match first derivatives; quintics
  match first and second derivatives. Both ends must supply the same order.
- `Sheet.fill(polygon, positions, tangents, curvatures=None, degree=3)` fills
  a convex, counterclockwise N-sided UV polygon in the unit square. Each edge
  has Bezier position and derivative control fields. For edge delta `(du,dv)`,
  derivatives are along `(-dv,du)`, **without normalization**. Optional curvature
  fields are second derivatives in that direction. Degree is 2 through 8.
  The solver enforces complete Bernstein polynomial boundary identities;
  the maximum coefficient residual is limited to 1e-8 in model units. It
  rejects constraints incompatible with the requested polynomial space.

- `Sheet.rational_fill(polygon, numerators, weights, degree=3)` solves the
  same boundary constraints in homogeneous coordinates. Each numerator item
  is `(position_controls, transverse_first_controls, transverse_second_controls)`
  for **w*P**, and the corresponding weight item supplies scalar controls for
  **w** and its derivatives. Second fields may be `None` on both. Derivatives
  differentiate the homogeneous fields, not the Euclidean control points.
  A common weight scale is normalized before residual checks. The solved
  denominator must have strictly positive Bernstein coefficients.

Blend/fill derivatives give C1/C2 matching and hence G1/G2 at regular boundaries
when supplied from compatible neighboring supports. These are constrained
polynomial/homogeneous constructions, not automatic extraction of neighboring-face jets
or unrestricted fairing solvers. Coons/Gordon/blend constraints currently use
nonperiodic polynomial curves; fill constraints use single Bezier segments.
Rational constraint networks and unconstrained arbitrary N-sided fairing are
not implemented. Global self-intersections of spline supports, trim wires and
thickened results are not certified; callers must supply regular geometry.


Run the original surface studies from `python/examples` after installing the
package:

```sh
python python/examples/car_fender.py --out surface-output
python python/examples/bottle_surface.py --out surface-output
python python/examples/organic_shell.py --out surface-output
```

Each produces a skin and thickened body, STEP/XT files, a shaded SVG preview,
and a JSON geometry report. The fender uses a cubic wheel-opening trim; the
bottle is an open-ended revolved wall study; the organic shell uses six rational
C2 boundary constraints. Preview rendering needs no optional packages.


Further surface operations:

- `sheet.variable_offset(values, u=(0,1), v=(0,1))` accepts a rectangular scalar
  Bezier control grid in the support's UV chart. Values are signed normal
  distances, not interpolation samples. A NURBS support requires matching
  chart domains. Trims and holes are retained. The fitter uses one quarter
  of the body's resolution, with independent quarter-span position and local
  orientation checks. These checks do not certify global injectivity.
- `sheet.extend_g2(u, v)` replaces the trim with a containing rectangle and
  adds quadratic homogeneous continuation spans beyond a nonperiodic NURBS
  support's natural boundaries. The original support remains exact. Position,
  first derivatives and second derivatives match at the joins, giving G2 on
  regular boundaries. Rational control weights must remain positive; folds
  outside the original domain are not globally certified.
- `Sheet.draft(profile, height, angle, pull=(0,0,1))` takes planar Bezier rail
  controls perpendicular to pull. Each straight generator advances `height`
  along pull and makes `angle` **degrees** with it. Positive angles taper
  towards the rail's left when viewed along pull. The Rust `draft_sheet` API
  accepts general NURBS rails, including periodic circles, and takes radians.
  Singular rails, invalid angles and sampled cusp collapses are rejected.


Sheet joins and global intersection screening:

- `fillet_sheets(first, second, radius, side=-1)` creates an exact cylindrical
  rolling fillet between two convex planar sheets. `side=-1` places the ball
  behind both oriented faces; `+1` places it in front. Contact rails are clipped
  to the straight-sided source trims. It returns only the fillet sheet and
  leaves the source sheets unchanged.
- `sheet.fillet(edge, radius)` rounds an accurate shared closed ring between
  curved faces, reusing the kernel's checked rolling-ball constructor. It
  trims both neighboring faces and inserts a blend band, retaining an open
  sheet body. Open edge chains, tolerant rings and overflowing radii are
  rejected. Edge arguments are zero-based native edge indices.
- `blend_sheets(first, first_edge, second, second_edge, length=1,
  continuity=2)` derives boundary jets from the incident surfaces and fits a
  Hermite bridge. `continuity` is 1 or 2, and `length` is the transverse handle
  length in model units. G2 requires plane/NURBS supports. Endpoints choose the
  rail alignment. Position/first/second derivative residuals are checked at
  quarter knot spans; this is approximate continuity, not a global certificate.
  Source sheets are unchanged. The lower-level supplied-jet `Sheet.blend`
  remains available for exact polynomial boundary constraints.
- `sheet.self_intersections(chord=.01)` and `shape.self_intersections(chord=.01)`
  search the entire faceted surface, including distant portions of one face.
  The result contains one crossing/contact witness per face pair, the mesh
  size and `continuous_certificate=False`. Coplanar overlaps and disconnected
  touches are included; actual shared mesh vertices/edges are excluded.
  Empty reports do not rule out sub-chord contacts, and near-tangent chord
  crossings may be false positives. Reduce `chord` to investigate candidates.
- `sheet.thicken(distance, check_chord=.01)` applies that global screen to both
  the input and the thickened result and rejects reported intersections. The
  default `check_chord=None` preserves the ordinary thickening behavior.

`python python/examples/sheet_joining.py --out surface-output` exports six
original join studies (STEP/XT/SVG), including a disappearing bevel, a closed
inward cavity, tolerant caps, planar/curved fillets and a G2 bridge. Its folded
ribbon control writes a separate intersection report rather than presenting
that self-crossing surface as a valid manufactured part.

`sheet.certify_injective()` returns `"certified"` or `"unresolved"`. This is a
continuous proof independent of tessellation: outward-rounded rational B-spline
derivative bounds establish a strongly monotone fixed planar projection over
the entire support rectangle. A trim subset inherits support injectivity.
Planes are injective directly. Periodic supports and
inconclusive bounds return unresolved; this does not mean a collision exists.
The proof does not certify trim topology, offset regularity or an assembly.
`python/examples/certified_fender.py` exports an original crowned fender skin
with a certificate, STEP/XT geometry and SVG preview.

Multi-face certificates combine support injectivity with continuous pair
exclusion. Strictly separated positive-weight control hulls are certified using
outward-rounded projections. Rectangular trims of an identical carrier may
share exactly owned UV edge intervals (including collinear splits) or vertices; tolerant, merely coincident and unsupported
trim contacts remain unresolved. `Sheet.certify_together([a, b, ...])` also
checks pairs between distinct sheets; unsewn contacts are not certified.

Inward thickening of accurate straight-sided prismatic wall sheets now clips
wall strips and re-entrant miter wedges against the original cell and unions
them. Nonconvex cavities may disappear or split without retaining inverted
inner faces. This path requires two translated polygonal rims and outward
planar walls. Smooth line/circular-arc profiles use the curved path described
below. Multiple profile loops, tolerant seams and outward topology changes
retain the existing supported paths or return an error.

Certificates are recomputed from the available representation. `Sheet.read`
canonicalizes STEP chart vertices after unit conversion: a unique UV endpoint
must belong to every incident accurate linear trace on the same carrier, and
movement cannot exceed the existing resolution. Curves, surfaces, topology and
tolerances remain unchanged. This restores the segmented fender's STEP proof;
it does not replace a failed proof with a tolerance test. The explicit
`sheet.canonicalize_charts()` and Rust `canonicalize_sheet_charts` return a copy;
the generic strict STEP reader is unchanged. Tolerant or ambiguous vertices
are left alone.
Smooth line/circular-arc prismatic walls now use exact inward wall bands clipped
against the original cell. Convex arc radii can collapse; nonconvex cavities can
split and disappear. This requires two translated rims and G1 joins. General
spline walls, arbitrary nonswept surface arrangements and nonsmooth curved
corner reconstruction remain unsupported. An uncapped full cylindrical sheet
also fills completely when its inward radial cavity collapses.
`python/examples/curved_sheet_topology.py` exports a rounded skin and three
thickness stages; `certified_panels.py` verifies both XT and STEP certificates.

For planar pair exclusion, hull bounds include the permitted endpoint/curve/
surface resolution budgets; sub-resolution residuals cannot prove clearance.

Tolerant conversion retains explicit intervals and directions on exact existing
surface curves. STEP sheets converted with `with_tolerance` can round-trip XT
without refitting those traces or weakening format validation.

Different clamped NURBS supports can now certify a shared whole boundary when
the boundary curves agree exactly and every other control lies strictly in
opposite coordinate halfspaces. Positive rational weights and multiple knot
spans are supported. This sufficient test currently requires a coordinate-plane
separator and a complete, accurate shared edge; arbitrary partial seams between
different supports, tolerant contacts and other configurations remain unresolved.
Standalone rational isocurve extraction can round controls; exact UV traces
retain the representation needed for these boundary proofs.

Nonperiodic finite NURBS intersections now terminate on either support's boundary and reject
seeds lying on tangent extensions outside the second support. This enables
Boolean union, intersection and difference of overlapping nonswept thickened
skins through the existing `Shape` operators (`+`, `&`, `-`). It does not resolve
local offset singularities or all self-intersecting offset arrangements.
`python/examples/nonswept_layers.py` exports those three results, the component
layers, certified distinct-support panels, and a tolerant XT readback control.

Closed face selections now form volume-free `Sheet` skins. Sewing a closed skin
restores a solid. Accurate outward sphere and ring-torus skins support radial
thickening through cavity collapse; circular spherical caps also fill when the
inner radius reaches zero. Outward torus layers beyond central-hole closure
retain the analytic positive-radius envelope and discard the overlapping lobe.
The exact horn-torus pinch is rejected as non-manifold. These paths require
whole closed supports or one complete circular spherical-cap rim; arbitrary
trimmed NURBS cusp/envelope arrangements remain unsupported.

NURBS offset fitting rejects sampled principal focal crossings, including the
case where both tangent directions reverse and the normal orientation alone
looks unchanged. This guard does not certify continuous regularity between
samples or absence of global self-intersections.
`python/examples/offset_envelopes.py` exports closed skins and layers on both
sides of the sphere-collapse and torus-hole-closure events.

`sheet.certify_offset(distance)` now returns `certified` or `unresolved` using
outward-rounded homogeneous NURBS derivative bounds and adaptive parameter-cell
subdivision. A certificate proves that neither principal focal distance is
crossed anywhere on the full supporting chart between zero and the requested
signed offset. Rational weights and C2 multi-span nonperiodic charts are handled.
This does not certify global injectivity, fitted offset accuracy or face joins.
Singular charts, non-C2 joins, unsupported carriers and exhausted subdivision
budgets remain unresolved; trims can only reduce the proved region, so a problem
outside a trim can conservatively leave that sheet unresolved.

`sheet.imprint(tool)` partitions a sheet using native surface-intersection curves
and UV loop reconstruction. `arrange_sheets([...])` partitions every input with
the others and returns the same ordered list of skins, retaining all regions.
Curved trims, holes and closed intersection loops are supported by the native
arrangement path. No chord mesh makes the intersection decision. Unresolved
configurations fail explicitly; these operations do not choose solid interiors,
remove crossing regions or resolve intrinsic self-crossings in one NURBS chart.
`python/examples/surfacing_arrangements.py` demonstrates a perforated mold surface
partitioned by two inspection planes, with local focal proof and XT/STEP exports.

Global NURBS injectivity now has an adaptive interval proof beyond a single
fixed planar projection. It covers all parameter pairs using local strong
monotonicity on convex chart rectangles or disjoint continuous image bounds.
It can certify wide rational bends and nonswept curved panels. The full
support is proved, so problematic geometry outside a trim can still leave a
trimmed face unresolved. Closed/periodic or singular charts, actual crossings,
and exhausted proof budgets are never reported as clearance.

`sheet.arrange_self_intersections()` partitions a single NURBS chart while
preserving distinct UV branches. Translated profiles support transverse and
regular tangential contacts. Nonswept supports use exact tensor restrictions,
continuous local projection certificates, native transverse intersections and
UV assembly. Curved outer trims and holes remain, including finite trims across
periodic parameter-curve seams. Rational weights, either parameter direction
and face orientation are retained. Every surface region remains; artificial
chart cuts and full ruling cuts can over-partition the skin.

Numerical contact construction is separate from continuous certification and
does not establish that every contact has been found. Nonswept tangencies,
singular or unresolved charts, tolerant inputs and unsupported projected
profiles remain limitations. No solid interior or material removal is selected.
Parallel translated-sheet intersections also retain a transverse crossing
alongside a shared tangent boundary seam.

`python/examples/surfacing_atlas.py` exports a folded rational panel, a
perforated variant and a regular tangential contact skin through XT and STEP.

`python/examples/surfacing_crossings.py` exports crossing ribbon partitions,
a perforated ribbon, tangent-seam panels and a certified curved panel.

### Practical surfacing

`python/examples/practical_surfacing.py --out out/practical` exports a guided
hood, twisted blade, tangent repair patch, curvature bridge, and imported panel
repairs as STEP, XT, and SVG. The script uses original control-point fixtures;
`python/benchmarks/practical_surfacing.py` measures their construction and checks
both exchange formats.

- `Sheet.loft(sections, parameters=None, degree=3, guides=(),
  guide_parameters=(), weights=None)` takes open Bezier section control points.
  Optional guide curves cross every section at the specified normalized U
  coordinates and section V stations. Single, interior, and boundary guides
  are supported. Guided interpolation is polynomial; unguided sections may
  be rational. Inconsistent section/guide constraints are rejected.
- `Sheet.sweep(profile, path, twist=(0,), scale=(1,), x_axis=(1,0,0),
  tolerance=1e-6, weights=None)` sweeps an open local-XY Bezier profile along
  an open Bezier path using rotation-minimizing frames. Twist **degrees** and
  scale are scalar Bezier control values over normalized path parameter,
  not arc length. Every scale control must be positive. Rational profiles
  are supported; closed paths/profiles and caps are not part of this API.
- `sheet.edges(samples=5)` returns edge indices, boundary status, and sampled
  points for selecting rails. `Sheet.fill_adjacent([(sheet, edge_index), ...],
  polygon=None, degree=3)` fits a G1 patch to an ordered cycle of free edges
  and their incident face normals. The default parameter polygon is a square
  for four sides; other convex CCW polygons can be supplied. Degree 3–8 is
  supported. Position and tangent constraints are checked independently;
  incompatible constraints fail. This is a numerical boundary fit, not a
  global regularity or G2-fill certificate.
- `blend_sheets` also accepts analytic supports for G2 boundary curvature,
  using exact analytic surface second derivatives. Handles and selected
  rails still determine the bridge; it is not an automatic rolling-ball
  fillet between arbitrary faces.
- `Sheet.read_faces(path, indices, unit="mm")` selects faces from one STEP/XT
  solid or sheet. `reversed()` reverses a sheet. `trim`, `trim_wires`, `extend`,
  `extend_g2`, and `untrim` preserve imported face sense, resolution, and
  existing body/face attributes. Extension accepts a requested window inside
  or beyond the old support and retains unused support. Analytic supports
  accept explicit finite windows; automatic untrim requires finite spline
  support. Full doubly-periodic untrim remains unsupported.
- `sheet.parameter_domain`, `sheet.surface_point(u,v)`, and `sheet.area` expose
  native support bounds, evaluation, and sheet area. Support bounds may be
  infinite for analytic surfaces; evaluation does not test trim containment.

The local OCCT comparison and its measured limitations are recorded in
`crates/bench/results/practical-surfacing-20261216`. Boundary fills are nonunique;
valid topology alone does not establish equal geometry or achieved continuity.
