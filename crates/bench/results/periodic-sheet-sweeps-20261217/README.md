# Periodic rational section sweeps

Frozen fixture: `crates/bench/examples/periodic_sheet_sweeps.rs`.
Published baseline: `b28d8a78699806506fd5d61b1e77c80bfc24b3dc`.
The fixture adds no production code. Copy only the frozen fixture into that
published revision to reproduce the baseline, then run
`cargo run -p openkernel-bench --release --locked --example periodic_sheet_sweeps -- OUTPUT --record-baseline`.
The same fixture without `--record-baseline` must accept all cases after the fix.

Twenty-four cases cross two scales (0.01 and 1), two section directions,
straight and open circular paths, and constant circular, tapered circular,
and twisted/tapered elliptical sections. Rational quadratic conics supply
exact section geometry. The independent SciPy circle evaluator and analytic
transport/law formulas do not use native exported control nets as references.
OCCT reads each STEP sheet, verifies validity, one face, no solids and two
physical boundary rims (ignoring only OCCT's paired chart seam). Native STEP
and XT readbacks verify topology area and sampled position/first derivatives separately. No vendor XT reader is
used and XT interoperability is not claimed.

Fixed budgets: absolute position <1e-6; normalized first partial derivatives
and seam jets <1e-7; relative OCCT/native area <1e-7; independent quadrature
convergence <1e-9. Volume is inapplicable to these uncapped sheets. Fixture
fitting tolerance is 1e-11 times scale to resolve derivative comparison;
production defaults and acceptance budgets are unchanged. Run the independent
referee with `/usr/bin/python3 crates/bench/results/periodic-sheet-sweeps-20261217/referee.py --output OUTPUT`.

Scope: Rust API periodic rational XY sections along open regular paths with
existing rotation-minimizing transport and twist/scale laws. Closed unmarked
sections, closed paths and singular/cornered paths remain unsupported. No caps,
automatic seam alignment, global injectivity or continuous transport/error
certificate is claimed. Whole-section control-net and weight residual checks
remain active. This change does not extend Python API coverage.

After Amy published fillet b28d8a7, the sweep commits were rebased and all
pre-rebase validation was discarded as final evidence. The baseline was
rerun by temporarily restoring sweeping.rs from published main, with an exact
production-source and manifest diff check against that revision. All 24 cases
still reject and the positive regression fails at the old guard. The committed
feature was then restored before the complete source-guarded validation rerun.

Final acceptance is recorded in validation.json and full-gates.log, including
the exact source, wheel hash, installed native-module hash, interpreter/referee
versions, complete integration-test coverage and strict disk-floor minimum.
The original practical OCCT Coons/filling reference constructions retain their
previously reported constraint misses; native controls and all twelve STEP
topology checks pass. Those historical limits are not relabeled as parity.
