# Primary spherical fan strips, December 16, 2026

Source commits are recorded in validation.json. The STEP fix and model change are separate commits, validated together before publication.

This milestone supports a **single primary spherical-wall rolling strip** across consumed middle stopping faces in five-/six-way fixtures. It preserves every original support face, adds sphere-intersection bridges, keeps the mesh closed, and checks the two wall rails for G1 continuity. It does not complete a five-/six-way fan network.

## Results

* Six primary controls pass across n=5/6 and three scale/poses. OCCT reads all six exported STEP files as valid single solids, with maximum relative volume disagreement below 1e-9 (required below 1e-8).
* The unchanged full-network plan stays at 21/27. All six mode-0 n=5/6 failures remain recorded. All 21 successful exports pass the existing OCCT solid and volume gate.
* All 72 imported Boolean controls pass with identical input/result fields after recursively excluding timing and captured output.
* Format, both strict Clippy modes, and release/all-feature workspace tests pass. Exact test count including doctests is in validation.json.

## Export repair

Previously, bounded analytic sphere-circle trims had no explicit parameter curves. Independent OCCT readback exposed volume disagreement of roughly 3e-6 to 3.6e-5. The fix reuses the existing checked trace fitter on the bounded interval without extending through unused sphere chart poles. A bounded spherical trace is not reused for another arc. Non-spherical circle caching is unchanged. The existing segmented-cylinder-rim census regression passes. New bounded-pole and multiscale/multischema regressions cover the repair. No tolerances were relaxed.

## Evidence and reproduction

JSON files retain every native response, failure, plan and readback result. validation.json records source IDs and file hashes; source.patch covers both source commits. Logs retain the exact executed gates and replay. Probe sources and scripts are included. These development scripts retain the original local workspace/cache paths and require adapting those paths on another machine, Rust, and Python OCP. They are not portable benchmark commands. Export artifacts remain locally under .referee/mixed-frontier/forge-fan-gated/{exchange,primary/exchange}; readback JSON records their SHA256 hashes. The prior frozen plans and baseline results are in ../mixed-four-way-continuation-20261216.

No external CAD service or Onshape call was made. These are offline development controls, not a parity holdout. Readback agreement does not establish equivalence to an independently constructed reference fillet. Sampled envelope crossing detection is not a certified solver for arbitrary geometry.
