# Rational-guide translated-section lofts

`loft_sheet` now accepts one open rational guide when the section shapes are translations with proportional aligned positive weights. The exact tensor sum S(u,v)=P(u)+G(v)-P(guide_parameter) retains fixed section orientation and the guide's degree/knots in V. Complete compatible section controls/normalized weights and the entire guide are checked. Existing polynomial-guide behavior is retained; equivalent constant rational guide weights are now accepted for translated sections.

The actual published release `aa80f67e3adee870023659b77a6988e6656474b1` explicitly hands Sheets the publication window for local milestone `f012e3c`. The candidate was rebased onto that tip and every required gate rerun on the frozen source below. All earlier local 18-batch evidence is excluded from final validation; the historical local receipt is preserved in rebased commit `e90671de74365c5fcde0f29f53bd3fa7de017009` (original local milestone `f012e3cc43a02c6eee9c49cf6dbb4cae4895446a`).

## Source, baseline and validation

- Fully revalidated post-rebase source: `8fc2214a5070d601a992007e61361833ad241e20`; tree `c9f3bf12e4d665159b6b0abfbadb3651560c2029`.
- Frozen published-main baseline before production edits: `6b5a29067594ab6d607cc81871072e393416197a`. All 24 fixtures rejected the polynomial-guide guard. The focused target compiled with two expected success failures and one passing rejection test.
- Validated base and fetched main at receipt: `aa80f67e3adee870023659b77a6988e6656474b1`. A final fetch must still match this tip before the non-force publication; main movement requires rebase and all gates again.
- Baseline fixture/test/referee hashes and complete logs are retained in `baseline.json` and companion files. The independent analytic baseline passes 12/16-point quadrature convergence on all 24 cases.
- **1178 Rust tests (0 ignored), 315 Python tests (2 skipped)**. All 18 source-guarded split batches passed: workspace fmt, strict default/all-feature workspace all-target Clippy, Python default/all-feature Clippy, workspace tests/doctests, rebuilt wheel/full pytest, new independent referees and all required prior surfacing gates. Each model integration target appears exactly once. Previous gate commands are preserved with the new target/batch added.
- Shared `/tmp/openkernel-cargo-amy.lock`, at most 4 Cargo jobs, `CARGO_INCREMENTAL=0`; minimum free disk 23,102,349,312 bytes, strictly above 20 GiB. Source guards surround each command; the outer runner monitors disk and stops before the floor.

Wheel `openkernel-0.1.0-cp310-abi3-macosx_11_0_arm64.whl` SHA-256: `28061272f0b707f08db50ac8e7843e774d1f02e2e6901226ce207a1d7b9412c1`. Installed native extension SHA-256: `5638570c99eec9c4e77b3835300e581b2697f8f5ea1ecd662ff4e0e87fd5f20e`, verified against wheel contents. `validation.json` pins versions, scripts, full logs, source and all 49 new exchange/case artifact hashes.

## Independent referee and unchanged budgets

All 24 cases pass: 12 open quarter sections and 12 periodic rings, circles/ellipses, straight/quarter-circular/bowed rational guides, scale 0.01/1, reversals and a rigid pose, differing degrees/knots/domains and global homogeneous weight scalings. SciPy evaluates original quadratic curves without native output control nets. OCCT reads STEP, checks validity/one sheet face/no solid and four or two physical edges, and compares positions, first derivatives, seams and area. Native STEP/XT readbacks check topology, area and position/derivatives. Straight-guide circle cases also match analytic cylinder area; Gauss orders 12/16 convergence is independently checked.

| Quantity | Limit | Maximum |
| --- | ---: | ---: |
| Position | 1e-6 | 4.6417414268622167e-15 |
| Normalized first derivatives | 1e-7 | 1.1009810362302158e-13 |
| Normalized periodic seam jets | 1e-7 | 7.0962065031246498e-14 |
| OCCT relative area | 1e-7 | 1.4151958284606885e-14 |
| Native relative area | 1e-7 | 2.8303916569213768e-15 |
| Relative quadrature convergence | 1e-9 | 8.0347242545439948e-15 |

Volume is inapplicable to these sheets; previous solid controls retain relative volume 1e-7. Original practical OCCT Coons/filling comparator constraint misses remain explicit in `prior-practical-constraints.json`; all six native constraints and twelve native/OCCT topology controls pass without relabeling those comparator misses as parity.

## Scope and limits

Rust API only. Sections must share shape up to translation and proportional aligned positive weights; stations must meet the guide within 1e-9. Complete control differences are bounded by 1e-8 and aligned weight differences by 64 machine epsilons relative, retaining the existing guided-loft checks. Open sections and consistently periodic sections are supported. Periodic sections produce two rims without a physical seam. No varying section shapes with rational guides, multiple rational guides, periodic/closed guides, rotating section frames, caps, solids, fairness optimization, global regularity/intersection certificate, Python API extension, or external XT interoperability claim. No Parasolid or Onshape used.

`*-gates.sh`, `run-batches.py`, `batch-manifest.json` and `full-gates.log` retain the exact complete post-rebase validation. Only these fresh complete batches count. The receipt commit changes documentation/evidence and coordination only; production code, tests and fixtures are identical to the frozen validated source.
