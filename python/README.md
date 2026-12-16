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
- `faces()` and `edges()` return indexable `ShapeList`s with `sort_by(Axis.Z)`
  and `filter_by(Axis.Z)`, `filter_by(GeomType.CIRCLE)`, or callable predicates.
  Face centers/normals are area-weighted tessellation estimates. Axis filtering
  means parallel face normal or straight edge tangent; circle direction is its
  axis. Spline edge positions/directions are evaluated at the parameter midpoint.
- `Locations`, `GridLocations`, and `PolarLocations` support nested translations.
  Polar locations place copies without rotating them. `Shape.rotate()` handles
  rotation explicitly. Context state uses `ContextVar` and restores on errors.
- `mass_properties()` returns volume, area, center of mass and centroidal
  inertia at unit density. `is_valid()` calls the topology checker.
- STEP AP242, text XT and ASCII STL export are available. Native unsupported
  geometry errors propagate as `ValueError`; general/nonmanifold STEP requires
  the separate kernel boundary-exchange API and is not silently downgraded.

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

`Sheet` is separate from the solid builder, with open-shell XT/STEP exchange:

```python
from openkernel import Sheet
sheet = Sheet.plane(u=(0, 20), v=(0, 30))
smaller = sheet.trim((2, 18), (3, 27))
solid = smaller.thicken(2)  # signed normal distance
sheet.offset(5).export_step("offset-sheet.step")
restored = Sheet.read("offset-sheet.step")
```

`Sheet.ruled(first_points, second_points, degree=1)` interpolates compatible
rails and constructs an exact ruled NURBS patch. `untrim()` recovers its full
finite support; `extend(u, v)` polynomially continues a spline support to a
containing rectangle. Trimming replaces the UV boundary rather than clipping
against the previous trim. Planes require explicit finite bounds.

`sew_sheets(sheets)` shares coincident straight edges of consistently oriented
single-face planar polygons. Connected open results remain `Sheet`; closed,
outward oriented results become `Shape` solids. The default kernel linear
resolution controls vertex matching. Disconnected and nonmanifold results
are rejected. Offsetting and thickening currently support one planar face
(thickening requires a polygon without holes). Trims currently use rectangular
UV bounds on planes or nonperiodic NURBS, with noncollapsed sides.

Curved offsets/thickening, curved-edge sewing, arbitrary trim wires, automatic
sewing orientation, N-sided G1/G2 filling, boundary/network surfaces and
continuity-controlled blend sheets remain unsupported. These operations do
not provide a global self-intersection certificate for spline supports.

`Sheet.from_faces(shape, indices)` copies zero-based native face indices from a
solid, retaining analytic/spline supports, trim curves, shared topology and
tolerances. The selection must have an open boundary. Attributes and node IDs
are not copied. Extracted curved faces support exchange; the operation limits
above still apply to further modeling.
