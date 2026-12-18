# General near-coincident-knot diagnosis — parked

Published source `991b20dce24997dddcc2677e52a38a8c60851f38`, before production edits. The constant-jet candidate and its failed receipt remain preserved on local branch `codex/parked-constant-jet-blends-7427e3b` at `7427e3b0f1b85fa45ac63f06efc04aa032742784`. Active work returned to verified main without losing that source. This diagnosis does not validate or revive it.

A minimal polynomial quadratic and a rational quarter circle reproduce the issue without Hermite blends. Insert one redundant knot at 0.19, apply two affine parameter round trips, then align their exact knot union. The normalized knots become `0.19000000000000003` and `0.19000000000000009`. Each separate input retains second derivatives to approximately 1e-14. The first damaging operation is the extra knot insertion required by the union: rounded control values are then differenced over a 5.55e-17 span. Dense native observations include a regular 1/1024 grid, 257 consecutive floating-point values around each knot, and one-sided offsets from 1e-12 through 1e-6.

The native union D2 error reaches 8.485 for the polynomial and 5.806 for the rational case. Independent SciPy evaluation of the stored data also fails. An independent 80-decimal-digit Cox–de Boor derivative evaluation, starting from the exact stored f64 values, still measures D2 errors of 6.669 and 12.168 respectively. This distinguishes damage in the stored representation from additional double-precision evaluation cancellation. OCCT STEP D2 reaches 11.662 and 81.335; at u=0.19 it exposes the bad neighboring span even though native span selection at that particular value does not. The required 1e-7 jet limit is unchanged.

Indiscriminate nearby-knot snapping is unsound. The retained counterexample has genuinely distinct C1 quadratic knots at 0.5 and 0.5000000002: between them, keeping the same controls while snapping changes D2 by about 4800 even though the point difference is only 6e-8. Position checks alone cannot certify merging. A general remedy needs validated redundancy removal or knot adjustment with one-sided rational jet bounds before incompatible refinement; changing only the evaluator cannot recover damaged stored data. That work is parked, with no production change to knot compatibility, insertion, evaluation, or exchange guards.

A separate narrow parameterization bug was found: `NurbsCurve::over` uses the outer stored knot extent instead of the active domain. Unclamped sections consequently mispair normalized interior guides. It receives its own fresh published baseline and validation under `unclamped-guide-lofts-20261218`; correcting it is not a fix for this near-coincident union failure.

Reproduction:

```sh
# Cargo invocation must use the shared lock, maximum four jobs and disk floor.
cargo run -p openkernel-bench --release --locked --example knot_conditioning -- .referee/knot-conditioning
/usr/bin/python3 crates/bench/results/knot-conditioning-20261218/diagnose.py
/usr/bin/python3 crates/bench/results/knot-conditioning-20261218/high_precision.py
```

The additional `regression.py` applies the unchanged 1e-7 D2 gate to every frozen native observation and fails on six union/ruled stages across both cases; its expected failure log is retained. It belongs to the parked investigation, not the active milestone test suite.

The diagnostic scripts report known numerical failures; their successful exit means observation completed, not that geometry passed the jet gate. Frozen input SHA is in `frozen.json`; source guard, command, exit status and minimum disk are in `native-run.json`. Dense native observations are retained losslessly in `native-observations.json.gz`. STEP/native XT artifacts, SciPy/OCCT observations and high-precision observations are retained alongside this receipt. No full validation or external XT interoperability is claimed for the parked candidate.
