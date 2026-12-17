Continuous focal bounds and trimmed sheet arrangements

The source revision and final gate counts are pinned in gate-manifest.json.
The production APIs are certify_sheet_offset / Sheet.certify_offset,
imprint_sheet / Sheet.imprint, and arrange_sheets. The Python study is
python/examples/surfacing_arrangements.py.

Focal certification uses outward-rounded rational derivative control nets and
positive definiteness of G-d II over adaptive parameter rectangles. It proves
local focal exclusion over the full support and the whole distance interval.
It does not prove global injectivity, fitted offset accuracy, or valid joins.
Non-C2/periodic/singular charts and exhausted budgets remain unresolved.

Arrangements retain every region, using native surface intersections and UV
loops. Original controls cover closed sections, curved outer trims and holes,
separated self-crossing ribbon charts, repeated cuts, and face metadata.
Intrinsic single-chart crossings and a shared tangent seam plus another
crossing remain unresolved. No automatic material-region selection is claimed.

The five study models are independently imported by local OCCT 7.7.2. Their
validity, solid counts, measures and export hashes appear in validation.json.
No Parasolid binaries/docs or Onshape calls were used. Only generated geometry
is involved; no external model corpus is needed.

OCCT's standard BRepGProp area quadrature drifts on the many-span planar
intersection loops, despite reporting tiny estimated error. The raw values
are retained as raw_occt_area_mm2. For planar faces, the referee additionally
integrates the imported OCCT 3D and UV boundary curves, split at every spline
knot, with a 16-point Gauss rule. The two integrals agree, the sampled lifted
pcurve residual is zero, and each inspection plane's regions sum to its
analytic 44*44 area. Curved faces use standard OCCT surface integration.
This numerical cross-check is separate from the interval focal certificate.
No production mass implementation or comparison threshold was changed.

Reproduce from the repository root, with the wheel installed and local OCP:

    python python/examples/surfacing_arrangements.py --out .referee/continuous-surfaces
    python crates/bench/results/sheet-focal-20261216/continuous-occt.py
    python crates/bench/results/sheet-focal-20261216/continuous-compare.py

Build target/release/examples/referee with the shared Cargo lock and four jobs
before the readback comparison. The paths in the gate manifest describe
this session's validation environment; generated STEP/XT/SVG files stay local.
