# Pole-ending surface revolutions, local investigation

Frozen published baseline is 88a5ace. No production edits preceded baseline capture. The fixture has 24 cases: two scales, both meridian directions, sphere/spheroid/hemisphere profiles and identity/rigid poses.

All 24 baseline bodies construct, pass the current native topology checker and have valid OCCT STEP area readbacks. This is NOT an independent-invalid-STEP bug. The reproducible topology gap is that every construction includes a physical zero-length rim at each axis endpoint, even though the support already identifies that endpoint as a pole. Pole-to-pole profiles should have no boundary edges; hemispheres should have one ring. All 24 miss this topology criterion. The compiled red regression reports two edges instead of zero for a sphere.

Acceptance retains position 1e-6 and relative area 1e-7; independent quadrature convergence is 1e-9. Further work must retain ordinary open rims and near-axis noncollapsed rims, both orientations, STEP/XT native readbacks and all prior controls. No solid, offset or global regularity claim. Work remains local. Current publication permission covered the preceding refined-fill milestone only; this investigation makes no push or handoff.

The local fix removes collapsed V rims using the existing topology layer's full control-hull pole classifier, rather than a new sampled or relaxed tolerance. Two poles leave no physical loop, one pole leaves one ring, and nonzero near-axis rims remain intact. STEP's existing point-on-surface whole-support decoder now also recognizes a periodic ring direction closed by two proven poles. It does not treat an ordinary open spline band as a closed support.

Focused regressions cover both profile directions, posed geometry, scales 0.01 through 10, large translation, near-axis nonzero rims, AP214/AP242 and STEP/XT topology/area/dense support readbacks. The independent referee derives exact rational conics with SciPy, samples each STEP support at 561 points, and compares adaptive analytic and OCCT areas. Its original baseline unit observation was incorrect and is explicitly excluded in the baseline manifest; corrected baseline evidence preserves the original inputs and artifacts.

At this source commit the focused tests and strict model/STEP/bench Clippy pass; the full combined-source and wheel gates have not yet run. No publication claim.

Final combined-source validation passed all 29 fresh, source-guarded batches on 783ff5e above published 88a5ace. Counts are 1,212 Rust tests (zero ignored) and 315 Python tests (two skips), with a rebuilt wheel verified against the installed extension. All 28 preceding control batches were preserved. The 24 new independent cases and all STEP/XT native readbacks passed unchanged tolerances. One runner timeout interrupted exchange2; the incomplete evidence is excluded and a complete fresh rerun passed.

This is a fully validated LOCAL candidate only. No push or new publication authorization is implied. See validation.json and full-gates.log for evidence and explicit limitations.
