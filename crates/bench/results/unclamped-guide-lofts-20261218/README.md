# Unclamped active-domain normalization for guided lofts

`NurbsCurve::over` now maps its active parameter interval to the requested interval. Previously it mapped the full stored knot extent, so unclamped curves acquired a smaller active interval and normalized interior guides could reject otherwise valid lofts. The fix transforms all knots with the active-domain affine map, retains external knots without clamping, and preserves controls, rational weights and periodicity. Production changes are limited to that method and its documentation.

## Frozen baseline and combined source

- Original published baseline: `991b20dce24997dddcc2677e52a38a8c60851f38`, recorded before production edits. Two new Rust regressions compiled and failed; all **24/24** guide lofts rejected. All 24 independent analytic references converged before edits. Fixture/test/reference hashes are pinned in `baseline.json`.
- Baseline freeze commits before rebase: `214faf47483071dfd8db4b05a618fccbe443b465` and `554ce19d2537383a933c55d94a4bd3e1f242d2ad`. The second freezes a uniformly refined OCCT integration protocol after restoring published production and rerunning the complete baseline. The original observation failure, all-case refinement and exact protocol history remain in `reference-protocol.md`; no comparison budget or fixture geometry changed.
- Fully validated source: `83eba67de60cc228dc699473a32ce721588c1a1d`, tree `5e708dc8421ae4269bc2bdad6d33303199e9df3d`. It is rebased onto `ead4cdbe1afd55328e7ca2a68a0ba159e4048c7f`, including published fillet milestone `df7788177dade2a43844e61f5c05a0824e193a6f` and the actual Sheets release `ead4cdbe1afd55328e7ca2a68a0ba159e4048c7f`.
- **1185 Rust tests, zero ignored; 315 rebuilt-wheel Python tests, 2 existing skips.** All **21** fresh source-guarded split batches pass: fmt, strict workspace default/all-feature/all-target Clippy, both Python Clippy configurations, workspace tests/doctests, rebuilt wheel/full pytest, the new independent referee and all prior required surfacing controls. Every model integration target is covered exactly once. The 19 published surfacing batch command sequences are preserved, with the new target and referee added, plus the retained two-command periodic-sweep supplement. The latter is explicit because it was absent from the 19-batch template.
- All pre-rebase, pre-handoff, interrupted, baseline and focused runs are excluded from final counts. Only complete batches pinned to the combined source above count. This includes neither the old focused 13-test blend run nor its failed referee as successful validation.

The shared `/tmp/openkernel-cargo-amy.lock`, maximum four Cargo jobs, disabled incremental compilation and strict **>20 GiB** free-disk floor remained active. Minimum observed free disk: **22,074,044,416 bytes**. Each command has source guards before/after; the outer runner monitors disk throughout. Complete commands, logs, coverage manifest and source/artifact hashes are committed alongside this receipt.

Wheel `openkernel-0.1.0-cp310-abi3-macosx_11_0_arm64.whl` SHA-256: `c74e072e78ac990e24ee10ad27f409299ce9a5a378efe967d42530e895f071b6`. Installed native extension SHA-256: `30440660517a48c167669a8e6f74e298d4f6aa0662a3c8a97139001273359cb2`, verified against the wheel. Toolchain/referee versions and all 49 new STEP/XT/case artifact hashes are in `validation.json`.

## Independent checks and unchanged limits

The frozen grid contains **16 open sheets and eight periodic bands**: polynomial quadratic, rational cubic and periodic rational quadratic sections; scales 0.01 and 1; two nontrivial input domains; both directions. Three translated sections meet an interior polynomial guide at normalized section parameter 0.27. The regression tests also check external-knot preservation, unchanged controls/weights/periodicity, input immutability and affine first/second derivative chain rules, including one-sided observations.

The analytic tensor-sum oracle evaluates the original input spline with SciPy, independently of native output control nets. OCCT reads STEP and checks valid single-face topology, physical boundary counts, absence of solids, position, normalized first/second derivatives, periodic point/first-jet seams and area. Native STEP and XT readbacks check valid topology, periodic support, area and all first/second jets. SciPy Gauss orders 12/20 must converge. OCCT area uses the same two stricter integration settings for every case, and their measured relative difference must also converge before comparison; OCCT's own returned error estimate alone was insufficient.

| Quantity | Limit | Maximum |
| --- | ---: | ---: |
| Position | 1e-6 | 2.047338255141143e-15 |
| Normalized first/second jets | 1e-7 | 3.105359087992452e-14 |
| Normalized periodic point/first-jet seam | 1e-7 | 2.775557561562891e-15 |
| OCCT relative area | 1e-7 | 1.673594596240946e-11 |
| Native relative area | 1e-7 | 1.443289932012704e-15 |
| SciPy quadrature convergence | 1e-9 | 1.67355562882071e-11 |
| OCCT integration convergence | 1e-9 | 5.738277630840116e-10 |

Volume is inapplicable to the new uncapped sheets; prior solid controls retain their original limits. All six prior native constraints and twelve prior native/OCCT topology checks pass. Original OCCT Coons/filling comparator constraint misses remain explicitly recorded in `prior-practical-constraints.json`, not relabeled as parity.

## Parked knot-conditioning work and limits

The known-failed constant-jet Hermite prototype remains preserved on local branch `codex/parked-constant-jet-blends-7427e3b` at `7427e3b0f1b85fa45ac63f06efc04aa032742784`. Its source is not part of this milestone. General diagnosis and dense one-sided native/SciPy/OCCT plus 80-digit observations are retained in `../knot-conditioning-20261218`. Exact knot-union insertion after affine roundoff creates an ill-conditioned tiny span and damages stored curvature; blind merging would also destroy genuine nearby-knot features. That problem remains unresolved and parked. The **1e-7** jet limit is unchanged.

This milestone fixes active-domain parameter mapping; it does not claim a near-coincident-knot curvature fix, knot merging, altered insertion/evaluation guards, new Hermite field support, caps/solids, global regularity/intersection certification, Python API extension or external XT interoperability. Existing guide whole-field checks are unchanged. No Parasolid or Onshape was used.

The actual published release assigns Sheets the next turn. Final non-force publication requires an unchanged-main fetch guard; any later main movement requires rebase and every full gate again. The receipt commit changes only documentation, evidence and coordination; production, fixtures and tests remain byte-identical to the validated source.
