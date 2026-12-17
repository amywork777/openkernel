# Closed rational meridian revolutions

Frozen published baseline: `5522dc2991b3a100311be92a1f9ecb18b55e414a`.
Copy only `crates/bench/examples/periodic_sheet_revolutions.rs` into that
revision to reproduce the baseline. Run under the shared Cargo lock with
`cargo run -p openkernel-bench --release --locked --example periodic_sheet_revolutions -- OUTPUT --record-baseline`.
No production edits precede the baseline run. Without the baseline flag, every
case must produce a valid one-face sheet with no physical edges or vertices.
`native_success` distinguishes constructor success from acceptance of the
required closed topology.

Twenty-four frozen cases cross two scales, two meridian directions, world and
oblique poses, and circular, elliptical and sheared elliptical meridians. The
reference is evaluated independently using SciPy rational quadratic circles
and analytic tensor revolution formulas, without reading native control nets.
OCCT reads STEP, checks validity, one face and zero solids/physical boundary
edges. Native STEP and XT readbacks independently check topology, area and
sampled position/first derivatives against the original support. There is no
vendor XT reader or XT interoperability claim.

Fixed budgets: position <1e-6; normalized first partial derivatives and seam
jets <1e-7; relative native/OCCT area <1e-7; independent quadrature convergence
<1e-9. A separate complete-elliptic-integral perimeter formula verifies the
surface area. Volume is inapplicable: these are sheets, not solids. Run
`/usr/bin/python3 crates/bench/results/periodic-sheet-revolutions-20261217/referee.py --output OUTPUT`.

Scope: Rust API full revolutions of periodic rational meridians in a plane
containing the axis, with the complete positive-weight control hull strictly
on one side of that axis. Closed faces have no artificial seam/rim edges.
Axis contact/crossing, nonmeridian profiles and sampled singularities reject.
Local regularity probes are not a continuous regularity or self-intersection
certificate. No sphere-pole, arbitrary spatial-profile, caps, solids or Python
API extension is claimed. Existing open-profile revolutions retain two rims.

All 24 baseline calls returned native bodies, but each retained two physical
rims on the closed periodic support. None met the frozen closed-topology
acceptance criterion. The focused baseline has two failing regressions
(closed topology and axis/nonmeridian rejection); the open-profile control
passes. The fix retains the exact rational support and removes only the
inapplicable boundary construction for supported periodic meridians.
