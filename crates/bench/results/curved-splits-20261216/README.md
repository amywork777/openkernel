# Split spherical-support corners

A convex closed solid whose walls are exact spheres can require several
rolling-ball centres at a higher-valence corner. The new construction intersects
the inward-offset support balls, preserves the resulting split topology, and
restores the original exact walls before constructing strips and vertex caps.
All edges must be selected. Compatible common-ball corners retain their earlier
path. Reentrant corners, other support classes, collapsed supports and arbitrary
mixed-convexity vertices above valence three are not enabled by this change.

Temporary full support balls get sufficient coordinate bounds while retaining
the caller's linear resolution. The finished body restores the caller's bounds.
Split vertex attributes follow the nearest original vertex with matching support
ownership, distinguishing opposite poles that share the same incident walls.
Overflow is transactional and never returns the intermediate offset carrier.

The initial 128-case deterministic sweep exposed two general numerical faults:

* `split-010`: Boolean witness sampling used a poor spherical chart because
  pole clearance was measured against complete supporting circles. Portions
  outside the trimmed arcs wrongly vetoed usable charts. Clearance now uses
  the actual bounded pieces; geometry and tolerance are unchanged.
* `split-123`: dividing endpoint parameter roundoff by a very short split span
  triggered the strip overflow guard. Endpoint overruns are now judged and
  clamped in model-space distance, at the existing linear resolution; reversed
  or collapsed spans and genuine overflows still fail.

`initial-plan.json` and `initial-results.json` retain all 126 passes and both
original failures. `fresh-plan.json` fixes a separate seed before its first run.
These are synthetic offline development controls, not Onshape parity or a frozen
holdout. No Onshape calls or cached parity tuning were performed.

The checked-in `curved_split_fuzz` example accepts each plan's `args` list and
an optional STEP output path. It checks one valid solid, closed tessellation,
contact within model resolution, G1 normal agreement, volume reduction and XT
roundtrip. The cases span valence 4–12, scales 1e-3–1e3, arbitrary rotations,
translations and reflections. Radius and centre-distance variation are randomized.

```sh
python3 import-corpus/cargo_locked.py build --release --locked -p openkernel-bench --example curved_split_fuzz
```

Use `target/release/examples/curved_split_fuzz` (or the chosen target directory)
with each registered argument list. All local raw receipts, diagnostic builds
and independent OCCT checks are retained in `.referee/curved-offset-core/`.

The second seed initially passed126/128, exposing `fresh-016` and `fresh-036`.
Coarse UV polylines grouped distinct spherical regions together across short
circular cuts. `boolean::spherical::Classifier` now uses the nearest real arc or
its vertex sector to determine each loop's side; Euclidean and spherical
distance share the same nearest boundary point. Side witnesses stay inside a
ball clear of the other trims. Their numerical separation is governed by
floating-point position uncertainty, while subsequent physical containment
samples still require the existing model tolerance. A stricter prototype side
cutoff rejected ten small-scale cases; those failed receipts and repairs are
retained under the local evidence directory.

Final development replays pass **128/128 +128/128**. A third seed, generated
after these repairs, passes **64/64 on first evaluation**. Total final offline
controls:320/320; this is not a native-reference parity score. The raw first
encounters remain126/128 and126/128, separately from repaired replays. Six
initial examples and all four repaired geometric failures export as OCCT-valid
solids. Worst independent relative volume/area differences are6.08e-9/5.57e-9.
The separate16-rotation control improved14/16→16/16 after the arc-bound fix.

Regressions also cover distinct ownership at opposite poles, transactional
radius overflow, temporary support bounds, exact retained supports, reflected
scales, short split-edge endpoints, tiny side witnesses and native STEP/XT
roundtrip. General mixed-convexity4+ vertices and non-spherical curved split
networks remain open. The implementation does not remove their guards.

Final integration on shared main0cf8105 passes fmt, strict default/all-feature
Clippy and966 workspace tests. The checked-in driver replays320/320 on that
tree with identical mass/topology/mesh counts. Source and log hashes are in
`validation.json`; the integrated driver hash and per-case receipts are retained.
The full-blisk STEP output also stays byte-identical after integration.
