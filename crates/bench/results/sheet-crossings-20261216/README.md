Single-chart crossings and global spline injectivity

Source, toolchain, binaries, wheel, gates and export hashes are pinned in
gate-manifest.json. The example is python/examples/surfacing_crossings.py.

The global proof covers every pair of parameters with strong monotonicity on
convex chart rectangles or strict exclusion of continuous image bounds.
Outward-rounded homogeneous knot insertion supplies restricted rational
control hulls. Candidate projection directions are heuristic; successful
proof decisions use interval bounds. Original controls cover wide rational
bends, a nonswept curved band, nested curved supports with overlapping control
hulls, scale/pose changes, actual crossings and an exactly closed chart.

arrange_sheet_self_intersections / Sheet.arrange_self_intersections partition
translated NURBS charts at transverse profile crossings. UV arrangements
retain curved trims, holes, orientation and face tags. Cuts extend along whole
rulings and may over-partition partial contacts. Parallel translated sheets
also retain a transverse crossing beside a tangent boundary seam. Numerical
contact construction is separate from interval certification. No material or
interior selection is performed. Arbitrary nonswept self-crossings, nontrivial
tangential self-contact, tolerant self-arrangements and unsupported projected
profiles remain unresolved. The global proof covers the whole support, so
trimmed-away crossings can prevent certification; periodic/singular charts
and exhausted proof budgets also remain unresolved.

Stored SP parameter branches now survive mass integration and mesh normal
estimation, including spatially periodic curves whose UV spline is open.
Finite cornered SP closure is accepted by XT without claiming
smooth periodicity. STEP retains explicit intervals inside UV definitions;
original regressions include reversed directions and invalid parameter bounds.
Bare pcurves retain their existing representation.

Five generated STEP sheets are checked by local OCCT 7.7.2 and ten final
XT/STEP files are independently read by the native CLI. OCCT validity, zero
solid counts, native topology counts and measures are recorded. Generated
geometry stays local. No Parasolid binaries/docs or Onshape calls were used.

OCCT's standard area quadrature does not converge reliably on the perforated
trim, despite reporting small error estimates. quadrature.json retains its
values across five requested tolerances; raw values also remain in the main
report. The additional referee uses imported OCCT surfaces and pcurves only:
it integrates the surface Jacobian with both U and V Green primitives,
splitting at spline knots and adapting a 16-point Gauss rule. The two distinct
boundary integrals must agree within 1e-9 normalized error before comparison
with OpenKernel. The native/reference comparison threshold stays at 1e-6.
This is numerical exchange validation, separate from the interval proof.
Sampled 3D-curve/pcurve lift residuals are retained because OCCT constructs
approximate spatial curves from exact pcurve definitions.

Reproduce from the repository root with the built wheel and local OCP:

    python python/examples/surfacing_crossings.py --out .referee/chart-crossings
    python crates/bench/results/sheet-crossings-20261216/crossings-occt.py
    python crates/bench/results/sheet-crossings-20261216/crossings-compare.py
    python crates/bench/results/sheet-crossings-20261216/crossings-quadrature.py

Build target/release/examples/referee with the shared Cargo lock and four
jobs before comparison. Preserve more than 10 GiB free; clean owned build
artifacts below 20 GiB. All production changes are general geometry/topology
rules, without fixture-specific branches or relaxed acceptance thresholds.
