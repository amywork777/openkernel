# Surface modeling studies

From the repository root, with the Python package installed:

```sh
python python/examples/car_fender.py --out surface-output
python python/examples/bottle_surface.py --out surface-output
python python/examples/organic_shell.py --out surface-output
```

| Study | Construction | Thickening |
| --- | --- | --- |
| Car fender | Crowned tensor Bezier support with a cubic wheel-opening trim | 0.8 mm outward |
| Bottle | Exact rational revolution of a Bezier profile, with open end rings | 0.8 mm inward |
| Organic shell | Six-sided rational saddle with homogeneous second-order boundary constraints | 0.6 mm outward |

Each script exposes `build()` and returns both the open skin and the solid
wall. The shared exporter writes STEP, XT, shaded SVG previews and a JSON
report of validity, mesh counts and solid volume. Coordinates are millimetres.
The bottle deliberately retains its two openings; the wall itself is a closed
solid. Rendering uses the kernel's trimmed mesh and the Python standard library.

`python/tests/test_surface_examples.py` checks skin exchange and verifies that
every mesh edge of each thickened body has two oppositely oriented uses.
The core's `sheet_generalized` integration tests cover signed thickening,
holes, ring boundaries, partial sewing and rational quotient derivatives.
See [the Python API documentation](../README.md) for supported inputs and limits.

Local independent check: OCCT 7.7.2 imported all six generated STEP shapes as
valid, with exactly one solid for each wall and no solids for the skins.
Adaptive volume integration agreed with native volumes within 1 ppm. The
native STEP/XT readers also accepted all 12 exports, preserving counts and
volume after unit conversion. This checks these original examples; it does
not establish general interoperability for arbitrary inputs.
