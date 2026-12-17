# Compatible rational ruled sheets

Frozen published baseline: `ca15167cfe1e7792418a6e3941b7dc7f4ae9ce53`.
Copy only `crates/bench/examples/compatible_ruled_sheets.rs` into that revision
and run under the shared Cargo lock:
`cargo run -p openkernel-bench --release --locked --example compatible_ruled_sheets -- OUTPUT --record-baseline`.
No production edits precede the baseline run.

Twenty-four frozen cases cross two scales, two rail directions, open quarter
arcs/periodic rings, and circular, tapered circular and affine elliptical
rails. The rails have different degrees (3/4), inserted knots (0.19/0.63 in
normalized coordinates), and domains (-2..3 / 4..11). Periodic cases also
scale the second rail's homogeneous weights by three. The exact existing
homogeneous ruling then has Cartesian interpolation fraction 3v/(1+2v),
which the independent reference checks rather than assuming linear v.

SciPy evaluates rational quadratic conics independently. Analytic homogeneous
interpolation supplies positions and normalized first derivatives without
reading native control nets. OCCT reads STEP and checks validity, one face,
zero solids, and two periodic or four open physical boundary edges. Native
STEP and XT readbacks check topology, area and sampled positions/first jets.
No external XT reader or vendor interoperability is claimed.

Budgets remain position <1e-6; normalized first derivatives/periodic seam jets
<1e-7; relative native/OCCT area <1e-7; quadrature convergence <1e-9. Spanwise
Gauss orders 12 and 16 must agree. Analytic cylinder/cone areas independently
check the circular cases. New outputs are sheets, so volume is inapplicable;
all prior solid-volume controls retain <1e-7. Run
`/usr/bin/python3 crates/bench/results/compatible-ruled-sheets-20261217/referee.py --output OUTPUT`.

Scope: Rust ruled_sheet aligns consistently open or periodic rational rails
by degree elevation and exact knot insertion, pairing normalized parameters
while retaining the first rail's domain. Distinct nearby knots are not snapped.
Rail directions and the existing positive homogeneous interpolation are kept.
The complete boundary control points and normalized weights are regression
checked, alongside independent interior geometry/first-jet checks. No automatic
rail reversal/seam alignment, caps, solids, global regularity/intersection
certificate or Python API extension is claimed.

All 24 frozen baseline constructors reject the incompatible spline spaces.
The focused baseline compiled with two failing success regressions and its
compatible-input/rejection control passing. Final validation is rebuilt on
the source/base pins in validation.json; earlier success runs are excluded.
