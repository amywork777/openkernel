# Periodic rational Hermite ring blends

The Rust SheetJet blend API now supports open or periodic spline fields with
a common rational denominator. Compatible fields are put into the same exact
degree and knot space. Their weights must be proportional after alignment.
The existing cubic or quintic Cartesian Hermite control construction then
retains those shared weights along the transverse direction. Periodic blends
keep only two physical boundary rings, without seam edges or caps.

Previously the entry point rejected every periodic or rational field, even
when the requested Hermite patch had an exact shared-denominator representation.
The polynomial-only restriction remains on Coons boundary patches. This change
does not claim arbitrary rational denominators, automatic seam matching, closed
loft directions, caps, global regularity, or an intersection certificate.
Inputs still need consistent periodicity and aligned parameter directions.
Curvature fields are transverse second derivatives, not scalar curvatures.

The frozen baseline on bc9cd6f rejects all 24 cases. The same generator covers
two scales, both ring directions, cubic G1 and quintic G2 endpoint jets, and
cylinder, cone, and wandering nonuniform elliptic-ring shapes.

    cargo run -p openkernel-bench --release --locked --example periodic_sheet_blends -- .referee/periodic-sheet-blends
    /usr/bin/python3 crates/bench/results/periodic-sheet-blends-20261217/referee.py

Native STEP and XT readbacks check one sheet face, two ring edges, no vertices,
valid topology, and unchanged area. Independent OCCT verifies STEP validity,
two physical boundaries without a solid, complete patch positions and first
and second partial derivatives, first-derivative seam continuity, and area.
The oracle uses SciPy rational quadratic circle evaluation and BPoly Hermite
interpolation of the fixture's explicit affine fields, independently of
OpenKernel's spline-net construction. Cylinder and cone areas also have an
analytic check. Quadrature is independently confirmed at orders 12 and 16.

Position budget is 1e-6, normalized derivative and seam budgets 1e-7, relative
area budget 1e-7, and quadrature convergence budget 1e-9. Rust STEP files declare
metres; OCCT is explicitly configured to return metres. Second parameter
derivatives of the standard rational circle have different one-sided limits
at quarter knots. The referee samples both sides rather than imposing an
arbitrary exact-knot convention. Its initial attempt to construct a globally
twice-differentiated numerator spline was corrected to evaluate piecewise
derivatives directly; acceptance budgets were not changed.

Rust regressions also cover differing degrees and knots, projectively scaled
weights, endpoint first and second jets, unchanged inputs, open rational arcs,
periodic polynomial fields, and rejection of unrelated denominators, mixed
periodicity, and one-sided curvature requests. An initial unit-test fixture
incorrectly compared unnormalized circle parameters against normalized blend
parameters and was corrected before validation.
