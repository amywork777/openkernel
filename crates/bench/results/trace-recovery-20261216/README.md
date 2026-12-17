# Periodic and thin intersection traces

Offline, clean-room native geometry checks. No Onshape calls, cached parity
claims, calibration changes or approximation-mode changes. Exact stays default.

The tracer now unwraps periodic coordinates before interpolating a window exit,
requires oriented tangent agreement when closing a loop, and projects queries
from the nearest chart interval rather than the nearest chart vertex. Closed
curve projection keeps the first chart parameter at the periodic seam.

The six-cylinder fan previously selected a distant boundary root after an
angular seam crossing, preventing its offset core from splitting. The original
failure is retained in `six-before.log`. The expanded `general_corners` suite
contains 45 construction and ownership controls, including three scaled/posed
six-cylinder cases. Two new geometry tests cover 12 seam exits and 48 thin-loop
support/projection combinations. The existing closed-curve parameter test caught
a seam tie-break regression during validation; the final candidate fixes it.

`plan.json` verifies nine convex fans: the original six-cylinder case and all
cylinder/alternating-sphere-cylinder cases at valences seven through ten. This
is a targeted robustness population, not arbitrary mixed-convexity networks.
The probe checks topology, a closed mesh, XT comparison and STEP readback.
`check_occt.py` independently checks the synthetic STEP outputs and volumes.
Elapsed times in native receipts are diagnostic wall times, not a controlled
performance benchmark.

The exploratory thin-loop family contains sixteen cylinder/sphere ratios and
gaps. Its baseline accepts six; the final result is recorded separately in
`thin-after.log`. The four extreme radius-ratio 10000 cases remain an explicit
surface-tracing frontier. Scale and pose controls at ratios through 1000 are
regressions; this is not a claim that every thin intersection is resolved.

The imported Boolean and arbitrary mixed-convexity network work is separate.
Experimental tolerance-window, tolerant-rim and spherical-region changes are
parked while this geometry milestone is validated and published. None of their
provisional import gains are included here.

Build/test receipts and exact source/executable hashes are in `validation.json`,
`gates.log`, `results.json` and `source.patch`. Binaries and generated geometry
stay in the ignored local referee cache.

Final receipt: **9/9 native fan checks and 9/9 valid OCCT readbacks**;
maximum relative volume difference **6.20e-11**. All **1,028** workspace
tests, formatting and both strict Clippy configurations pass. The exploratory
thin-loop family improves from **6/16 to 12/16**, with four ratio-10000
failures retained. No full imported Boolean replay is claimed in this package.
