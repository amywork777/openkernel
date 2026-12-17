# Practical sheet surfacing — 2026-12-16

This milestone adds guide-curve open lofts, twist/scale law sweeps, G1 fills
using adjacent face normals, analytic G2 sheet bridges, and imported support
window edits. Python exposes the operations and six executable examples.
The clean-room implementation uses original fixtures. Only local OCCT is used
as a referee; no Parasolid binaries/documentation or Onshape calls were used.

## Reproduction

Build with the repository's shared Cargo lock and `CARGO_BUILD_JOBS=4`, then
install the release wheel. Use Python >=3.10 with that wheel for:

```sh
python python/examples/practical_surfacing.py --out .referee/practical-examples
python python/benchmarks/practical_surfacing.py --repeats 5
```

With local `cadquery-ocp` installed, run (the referee does not import OpenKernel):

```sh
python3 crates/bench/results/practical-surfacing-20261216/occt-benchmark.py --repeats 5
python3 crates/bench/results/practical-surfacing-20261216/check-constraints.py
```

The source fixtures live in `python/examples/practical_surface_data.py`.
Raw timings, areas, export hashes, independent sampled constraints, gate logs,
source revision, and wheel hash accompany this receipt. The frozen production
source is `0f0bf96624abe3c305e2f6b226ed0d328c6ff4b8`. Generated geometry is
reproducible in `.referee/practical-surfacing` and is not checked into Git.

## What the comparison means

Each constructor has one warm-up and five measured calls. Timings are local
Python-to-kernel wall times, not a controlled kernel-only microbenchmark.
OpenKernel uses a release Rust wheel with Python 3.12; OCCT 7.7.2 uses its
installed Python 3.9 bindings. Both run on the same machine, with other sessions
active. Native public constructors include their topology validation; the
explicit OCCT `BRepCheck_Analyzer` runs after timing. No timing ratio is a
general performance claim. The imported STEP
support is loaded once before either constructor is timed.

The guide loft retains all three section curves and both longitudinal guides.
The OCCT baseline uses `GeomFill_BSplineCurves` Coons construction from the same
four boundary curves: it does not impose the middle section. Its boundary error
is near roundoff but its interior differs by about 0.09 mm from the analytic
loft target. This is a different constraint set, not a failed OCCT guided loft
or a matched-surface timing comparison.

The law sweep uses the same open quadratic profile, straight 120 mm spine,
90-degree linear twist and linear scale from 1 to 0.6. OCCT uses a fitted
auxiliary helix and `MakePipeShell.SetLaw`; OpenKernel uses explicit scalar
Bernstein laws and rotation-minimizing frames. Both are compared to the
independent analytic motion. Sweep fitting tolerance is 1e-6 mm; independent
38-by-38 sampling avoids the native fitting stations.

The G1 repair uses four curved neighboring faces around a rectangular hole.
The G2 bridge joins two spherical boundary rails with matching meridional
curvature and common quintic side constraints. OCCT uses `MakeFilling` with
G1/G2 edge-and-face constraints. These fills are nonunique. Their areas and
interiors are not expected to match. The chosen OCCT baseline completes with
valid topology but does **not** achieve its requested boundary continuity
budgets: about 2.6e-6 mm / 2.8e-5 tangent sine for G1, and 0.0063 mm / 0.020
sine / 0.50 per-mm normal-curvature error for G2. These are results of this
configuration, not claims about the limits of OCCT. No tolerances were relaxed
to label these as equivalent successes.

The imported-window cases use the same reversed, trimmed STEP panel. Untrim
restores its finite support; window extension grows the trim inside existing
support. Native and OCCT areas agree to floating-point precision. These two
cases do not benchmark extrapolation beyond the original basis. The example
suite separately exercises G2 continuation beyond the imported support.

The constraint checker reads all twelve STEP results through OCCT, requires
valid one-face sheets with zero solids, and projects independent analytic
points onto their supports. It checks 1,444 points for each grid case, 152 G1
boundary contacts, and 76 G2 rail contacts, including endpoints. Normals and
normal curvature come from OCCT surface second derivatives. These are sampled
support checks, not continuous certificates or a proof of global injectivity.
Native results must meet fixed 1e-6 position/tangent/curvature check thresholds;
OCCT baseline residuals are reported without hiding failures.

## Implementation limits

- Guide curves must cross each prescribed station at supplied section U
  parameters. Guided lofts are polynomial; unguided lofts support rational
  sections and differing spline spaces. No automatic rail matching/fairing.
- Sweeps use open planar profiles and open regular paths. Laws use normalized
  path parameter rather than arc length; positive scale controls are required.
  Transport/fitting checks are numerical. Closed paths, caps, and automatic
  path-corner transitions remain unsupported.
- Adjacent-face fill supports convex CCW parameter polygons and degrees 3–8.
  It solves linear position/tangent-plane constraints and independently checks
  boundaries. Inconsistent constraints fail. Adjacent-face G2 N-sided fitting
  and a global regularity guarantee are not provided by this operation.
- G2 sheet bridges use exact analytic second partials but still require
  explicitly selected boundary rails and handle lengths. Automatic arbitrary
  rolling-ball face fillets are outside this milestone.
- Imported support edits preserve face orientation, resolution, and existing
  body/face attributes. Explicit finite windows work on analytic supports.
  Automatic untrim requires finite spline support; complete doubly-periodic
  untrim remains unsupported. Edits select a single face, not an entire assembly.
