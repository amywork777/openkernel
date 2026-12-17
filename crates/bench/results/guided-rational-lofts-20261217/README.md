# Single-guide rational section lofts

Frozen published baseline: `ad10e6aba2bcf6d45f00abd60a49ee5a9bae1e73`.
Copy only `crates/bench/examples/guided_rational_lofts.rs` into that revision,
then run under the shared Cargo lock:
`cargo run -p openkernel-bench --release --locked --example guided_rational_lofts -- OUTPUT --record-baseline`.
No production edits precede this baseline. All 24 cases require one valid
rational sheet with two physical boundary rings and no vertices.

The cases cross two scales, two section directions, seam/interior guide
parameters, and circular, tapered elliptical and affine sheared elliptical
sections. The polynomial guide adds a prescribed cubic translation between
section stations. SciPy independently evaluates the rational circle; analytic
formulas give the complete surface and its first derivatives without reading
native control nets. OCCT reads STEP and checks validity, one face, zero
solids and two physical boundary edges (excluding chart seams). Native STEP
and XT readbacks check topology, area and sampled position/first derivatives.
There is no vendor XT reader or external XT interoperability claim.

Fixed budgets: position <1e-6, normalized first derivatives/seam jets <1e-7,
relative native/OCCT area <1e-7, quadrature convergence <1e-9. Independent
spanwise Gauss orders 12 and 16 must agree. Volume is inapplicable to these
sheets; prior solid-volume controls retain their <1e-7 budget. Run
`/usr/bin/python3 crates/bench/results/guided-rational-lofts-20261217/referee.py --output OUTPUT`.

Scope: Rust API lofts through open or periodic sections with proportional
positive rational weights after exact degree/knot alignment, driven by one
open polynomial guide at a prescribed section parameter. The guide supplies
a translation common to the entire section; it must intersect every section
at its prescribed station. Complete aligned control points and normalized
weights check section and guide interpolation. Periodic bands keep two rims.
Existing open polynomial multiple-guide behavior is retained. No rational
rails, multiple rails for rational/periodic sections, automatic seam alignment,
closed longitudinal paths, caps, solids, fairness optimization, global
regularity/intersection certificate or Python API extension is claimed.

All 24 frozen baseline constructors rejected these periodic sections. The
focused baseline compiled and produced two expected failing success tests
(open and periodic rational sections), with its rejection control passing.
Final validation is rebuilt on the source and base pins in validation.json;
pre-rebase success runs are excluded. Internal construction tolerances are
1e-9 at guide/section stations, 1e-8 on complete aligned Cartesian controls,
and 64 machine epsilons relative on normalized positive weights.
