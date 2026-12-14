# openkernel-step

`write_text(&body, Schema::Ap214)` or `Schema::Ap203` emits a Part 21 file.
`read_text(&text)` returns independent manifold solids and open sheets in metres. Use
`part21::parse` for direct access to the header and entity records.
See [sources](../../SOURCES.md) for the public format references.

This is a geometry interchange subset. Schema labels describe the target
application protocol. Independent conformance testing is pending.

- One connected solid with optional enclosed cavities or a single open
  sheet per root. Planes, cones, spheres, cylinders,
  ring tori, lines, circles, ellipses and polynomial or rational B-splines.
- Cartesian points, axis placements, shared edge uses, face bounds,
  closed curves, vertex loops and reversed face and edge orientations.
- Positive SI length scaling, a single length context and angles in radians.
  Metadata, names, IDs, analytic parameter origins on rings, periodic flags
  and unreferenced construction geometry are not preserved.
- Assemblies, mapped instances, tolerance-bearing edges, closed sheets,
  conversion-based units, complex trimming and p-curves are outside this subset.
  The reader traverses referenced geometry, ignoring unrelated metadata.
  The writer uses a fixed header timestamp to make generated files reproducible.

An assigned positive length uncertainty maps to the body's linear
resolution after SI conversion. Missing uncertainty retains the kernel
default. Conflicting assignments and non-radian plane angle units fail
explicitly. Per-vertex and per-edge accuracy are separate concepts.

The importer accepts surface, seam and intersection curve wrappers when
the 3D space curve is primary. It checks the supporting surface references.
Secondary parameter-space data and these wrappers are omitted on export.
A parameter curve as the primary representation is unsupported.

`write_parts(&[&a, &b], schema)` writes independent bodies in one product
with a common length uncertainty. The result is suitable for disconnected
components. Assembly structure and instance transforms remain unsupported.
