# Rational boundary sheets

`boundary_sheet` now constructs classical Cartesian Coons patches from four open rational boundaries whose opposite pairs have proportional aligned positive weights. Bottom/top run in increasing normalized U, left/right in increasing normalized V. Exact polynomial denominator products preserve ordinary linear parameter blending; every complete boundary is checked through aligned controls and relative weights. The polynomial path remains unchanged.

## Frozen source and baseline

- Fully validated source: `25feb7e04057268b51676b0dc3f60e09555d3194` (tree `79e789a06dd6272b07168156a5f0d49960d521b3`).
- Rebased main and verified publication release: `d54f5324ae600d0b59b81383dfdf7c8eb8d59eb5`. The actual COORDINATION.md release explicitly superseded the fillet-first hold; no unpublished fillet code was integrated.
- Frozen published-main baseline, recorded before production edits: `a6e75a434d2f8937ae5e04b4ef6c06e8db27890b`. Its code is identical to the rebased main except for coordination. All 24 constructors rejected the polynomial-only guard. The regression target compiled with two expected success-test failures and two passing existing/rejection controls.
- `baseline.json` pins the unchanged fixture, regression and independent referee hashes. Earlier `local-*` records describe the pre-rebase candidate only and are excluded from final evidence.

## Complete validation

All 17 source-guarded split batches passed on the source above, using the shared `/tmp/openkernel-cargo-amy.lock`, at most four Cargo jobs and `CARGO_INCREMENTAL=0`. Minimum observed free disk was 22,484,279,296 bytes, strictly above 20 GiB. The outer runner samples disk during each batch and stops its own process group before the floor.

Workspace fmt; strict workspace default/all-feature all-target Clippy; strict Python default/all-feature Clippy; all workspace tests and doctests; rebuilt Python wheel and full pytest; the new referee and all required prior surfacing referee/control gates passed. Known comparator constraint misses remain explicit below. Counts: **1175 Rust tests, 0 ignored; 315 Python tests, 2 skipped**. `batch-manifest.json` verifies exact once-only coverage of every model integration target. Every previous template command is retained, with only the new regression target and new exchange batch added.

Wheel: `openkernel-0.1.0-cp310-abi3-macosx_11_0_arm64.whl`.

- Wheel SHA-256: `2fb05be9c4457f5ec70bc40f3a9d4655f0dffbb9d16d5ba65faa07dbbbf9cdee`.
- Installed native extension SHA-256: `ca65e71813f7a9dfcb7306c32d983d60bff2587f36c79263299a97a22947665c` (verified against the wheel contents).

All 24 new cases pass native STEP/XT topology, area, position and first-derivative round trips, and independent SciPy/OCCT STEP checks. Cases cover quarter-cylinder, quarter-cone and bowed rational-side patches; scales 0.01/1; reversed U; rigid poses; different degrees, knots and domains; and global homogeneous weight scaling. SciPy evaluates the original quadratic boundaries and the classical Coons formula without using native output control nets. OCCT verifies valid one-face, four-edge sheets with no solid. Analytic cylinder/cone areas and independent Gauss-order convergence also pass.

| Quantity | Unchanged limit | Maximum observed |
| --- | ---: | ---: |
| Position | 1e-6 | 6.2685830808342686e-15 |
| Scale-normalized first derivatives | 1e-7 | 1.5580966599124810e-13 |
| OCCT relative area | 1e-7 | 2.8023595910341384e-15 |
| Native relative area | 1e-7 | 1.2639878260820725e-15 |
| Relative quadrature convergence | 1e-9 | 4.8753816148879893e-15 |

Volume is inapplicable to these sheets; all prior solid controls retain the 1e-7 relative volume budget. The original practical OCCT Coons/filling constructions' known constraint misses remain recorded in `prior-practical-constraints.json`; all six native constraints and twelve native/OCCT topology controls pass, without relabeling those comparator misses as parity.

## Scope and limits

Rust API only. Opposite boundaries require proportional aligned positive weights (64 machine epsilons relative). Existing corner tolerance is 1e-9; the whole-boundary rational residual bound is 1e-8. Parameters are normalized independently; supplied directions must agree with the stated boundary convention. Products retain full internal knot multiplicity, so no minimal knot representation or declared continuity promotion is claimed. No periodic/closed boundaries, cross-boundary derivative conditions, caps, solids, global regularity/intersection certificate, Python API extension, or external XT interoperability claim. No Parasolid or Onshape was used.

## Reproduction

`*-gates.sh` and `run-batches.py` retain all exact commands, source guards and resource limits. Run them from the pinned validation source; the receipt commit only adds documentation/evidence and the coordination milestone record. `full-gates.log`, `cases.json`, `referee.json`, artifact hashes and `validation.json` provide the complete final evidence. Incomplete or earlier-source logs do not count. Any later main movement requires a new rebase and complete revalidation before another authorized non-force publication.
