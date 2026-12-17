# Rational boundary sheets — local baseline

Published main `a6e75a434d2f8937ae5e04b4ef6c06e8db27890b` contains exactly the validated code from `c6960de1a8ede34152b1987ae2d0b613e96c11a7`, plus the Sheets publication-window release. Before any production edits, all 24 frozen rational boundary fixtures reject at the polynomial-only Coons guard. The focused test target compiles: its two rational success regressions fail at that guard, while the polynomial rectangle and invalid-input controls pass. `baseline.json` pins the fixture, regression and independent referee hashes; the complete baseline logs are retained here.

The proposed local change is classical Cartesian Coons interpolation of four open boundaries when each opposite pair has proportional aligned positive weights. The planned construction preserves the ordinary linear normalized-parameter blending by forming exact polynomial products with the rational denominators. It does not substitute homogeneous blending or a rational Greville approximation. No periodic/closed boundaries, derivative boundary conditions, caps, solids, global regularity/intersection certificate, Python API extension, or external XT interoperability claim.

The frozen cases combine quarter-cylinder, quarter-cone and bowed rational-side patches; scales 0.01/1, U reversal, rigid poses, differing degrees/knots/domains and global homogeneous weight factors. The independent SciPy oracle uses the original quadratic boundaries and the classical Coons formula, never native output control nets. The executable also checks native STEP/XT topology, area and position/first-derivative readbacks. The referee checks OCCT STEP validity, one face/four boundary edges/no solid, position and first derivatives, area, and independent quadrature convergence. Budgets remain position `1e-6`, relative area `1e-7`, scale-normalized first derivatives `1e-7`, and relative quadrature convergence `1e-9`; volume is inapplicable to these sheets. Previous solid/control budgets remain unchanged.

This is a frozen baseline, not a completed milestone receipt. Full source-guarded standing gates, rebuilt wheel/full pytest, and every prior referee control are still required on the eventual rebased source. **No surfacing milestone push is permitted until fillet publishes first and Amy/coordination explicitly releases the hold.** The coordination-only release is `a6e75a4`, and fillet `a42d283` has the next publication turn.

Baseline commands were run with `CARGO_INCREMENTAL=0` through `../practical-surfacing-20261216/gates.py`, which holds `/tmp/openkernel-cargo-amy.lock`, caps Cargo jobs at four, and checks the disk floor. The source guard was `test "$(git rev-parse HEAD)" = a6e75a434d2f8937ae5e04b4ef6c06e8db27890b` before each invocation:

```sh
cargo run -p openkernel-bench --release --locked --example rational_boundary_sheets -- .referee/rational-boundary-sheets-baseline --record-baseline
cargo test -p openkernel-model --release --locked --test sheet_rational_boundaries -- --nocapture
/usr/bin/python3 crates/bench/results/rational-boundary-sheets-20261217/referee.py --output .referee/rational-boundary-sheets-baseline --analytic-only
```
