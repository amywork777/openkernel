# Classical Coons patches with unrelated rational weights

`boundary_sheet` accepts four open rational boundaries whose opposite denominators differ. Exact spanwise Bernstein products construct a common positive denominator for each opposite pair; the existing classical Cartesian Coons formula still blends linearly in normalized u/v. The original smaller shared-denominator construction and polynomial path remain in place. All four boundaries receive a complete polynomial homogeneous cross-product residual check, allowing equivalent rational representations with nonconstant homogeneous factors.

## Source and frozen baseline

- Fully validated source `48d85c7ef6063a9a66d31238358779a4fffe72c5`, tree `b634562ce84df8b8d7625def9e7c9ac951c36bbf`, based on fetched published main `5c55fdc830df29ab41c9dd2f8952be964c9e0f5c`.
- Frozen published baseline before production edits: `5c55fdc830df29ab41c9dd2f8952be964c9e0f5c`. All 24 fixtures rejected unrelated weights; all three new integration regressions compiled and failed as expected. `baseline.json` pins the unchanged fixture/test/referee hashes. All 24 independent analytic references already met the quadrature budget before production edits.
- Baseline fixture commit: `37fb5cd2aaff8e30af2c39185504caac87fe96f0`, whose production code is identical to the published baseline. Its example accepts `--record-baseline`; run `unpaired_rational_coons` against the chosen output directory, run the `sheet_unpaired_rational_coons` integration target (three expected failures), and run `referee.py --output <directory> --analytic-only`. Use the same shared Cargo lock, four-job limit and disk floor. Exact baseline commands and output are preserved in `baseline.log` and `baseline-regressions.log`.
- Actual publication ownership: release `aa80f67e3adee870023659b77a6988e6656474b1` states Sheets owns the window until explicit handoff; fetched main still carries that ownership. Amy's standing authorization allows a fully green non-force main publication. A final fetch guard must match the validated base; any movement requires rebase and every full gate again.
- **1182 Rust tests (0 ignored), 315 rebuilt-wheel Python tests (2 skipped)**. All 19 fresh source-guarded split batches pass: workspace fmt, strict default/all-feature workspace all-target Clippy, Python default/all-feature Clippy, workspace tests/doctests, rebuilt wheel/full pytest, new independent referees and all prior required surfacing controls. Every model integration target runs exactly once; all 18 prior batch command sequences are retained with the new test/batch added.
- Shared `/tmp/openkernel-cargo-amy.lock`, at most four Cargo jobs, `CARGO_INCREMENTAL=0`, minimum free disk **22,203,478,016 bytes**, strictly above 20 GiB. Each command has before/after source guards; an outer monitor stops before the disk floor. Earlier milestone, baseline and focused runs are excluded from final counts.

Wheel `openkernel-0.1.0-cp310-abi3-macosx_11_0_arm64.whl` SHA-256: `a5718b098c239409580ebf0fe2bf9d5a66ce201fbe51b04e457c9cb7a2d83546`. Installed native extension SHA-256: `05b6b767068f6a8b65e8568358311e8323990b8d0565e95ce5d6ef35b69e963c`, checked against the wheel. `validation.json` retains toolchain/referee versions, source/file/log hashes and all 49 new STEP/XT/case artifact hashes.

## Independent checks and fixed budgets

All **24/24** new cases pass: eight planar rectangles with differing rational parameterizations and exact analytic area, eight quarter-profile patches with differing opposite weights, and eight patches with unrelated weights in both pairs. The frozen grid includes scales 0.01/1, reversed directions, rigid poses, exact degree elevation/knot insertion, distinct input domains and homogeneous weight scalings. Focused regressions additionally use scale 10 and genuine internal spans with nonconic weights. A unit regression checks that the complete-boundary bound accepts an equivalent nonconstant homogeneous factor and rejects interior motion despite matching endpoints.

The independent SciPy oracle evaluates the original quadratic boundary splines and classical Cartesian Coons positions/derivatives without native output control nets. OCCT reads STEP and checks validity, one face/four edges/no solids, positions, normalized first jets and area. Native STEP and XT readbacks check topology, area, position and first derivatives. Independent Gauss orders 12/16 must converge before comparison.

| Quantity | Budget | Maximum |
| --- | ---: | ---: |
| Position | 1e-6 | 1.3907953089887846e-14 |
| Normalized first derivatives | 1e-7 | 3.1915305945335351e-12 |
| OCCT relative area | 1e-7 | 4.7585159592365765e-15 |
| Native relative area | 1e-7 | 1.1238514657772172e-15 |
| Relative quadrature convergence | 1e-9 | 1.3654795309193190e-13 |

Volume and periodic seam jets are inapplicable to these open sheets; prior solid and periodic controls retain their original 1e-7 budgets. Original practical OCCT Coons/filling comparator constraint misses remain explicit in `prior-practical-constraints.json`; all six native constraints and twelve native/OCCT topology controls pass without relabeling those misses as parity.

## Construction limits

Adjacent corners must meet within 1e-9. Complete boundary cross-product control residuals divided by a positive denominator lower bound must be at most 1e-8; there is no sampled-only boundary acceptance. Shared denominator detection retains its prior 64 machine-epsilon relative allowance. Product splines retain full internal knot multiplicity and can increase degree/control count; the represented geometric continuity is preserved without a declared continuity promotion or performance claim.

Rust API only. No closed/periodic boundaries, cross-boundary derivative conditions, Hermite-blend denominator relaxation, caps/solids, automatic reversal/parameter matching, global regularity/intersection certificate, Python API extension or external XT interoperability claim. No Parasolid or Onshape used. The prior rejection of unrelated Coons weights now intentionally expects success; invalid-corner and closed/periodic rejection controls remain intact.

The receipt commit changes documentation/evidence and coordination only. Code, fixtures and tests are identical to the frozen validated source. Exact reproducible gate commands and complete logs are retained alongside this receipt.
