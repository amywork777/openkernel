# Mixed four-way seam continuation

Source commit `67fab14` on published base `579f315`. This is an offline
robustness result on original development geometry, not a parity or holdout claim.

The staged rolling construction can cross different seams depending on the
traversal of its primary strips. The change retains the original first attempt,
then tries the reverse traversal with the same geometric, contact, fold,
topology and tolerance guards. Balanced corners may also try the opposite
convexity group as before. There are at most four attempts, independent of
valence. Every attempt works on a clone, and failure preserves the first error.
There are no case identifiers, shape-specific branches or tolerance changes.

The unchanged frozen 27-case plan now passes **21/27**, previously **15/27**.
The six additional successes are asymmetric four-wall networks constructed
from five inputs at three scale/pose combinations and two Boolean expressions.
All successes have four active walls. Input count is not corner valence.

All six remaining failures are retained without exclusions or timeouts:
true five- and six-way mode-zero fans at all three scale/pose combinations.
They require consumed stopping-face topology and remain safely unsupported.
An earlier consumed-fan prototype is not part of this change. Arbitrary
non-spherical mixed networks remain open work.

The focused regression checks all six new successes, one solid, closed
tessellation, and every output edge's sampled carrier distance and adjacent
normal agreement. The frozen native probe additionally checks XT structural
roundtrip and STEP readback. All 21 accepted STEP exports independently read
as valid single solids in OCCT. Maximum relative readback volume difference
is 5.548e-10. This is exchange validation, not independent fillet-construction
equivalence. Existing OCCT construction diagnostics remain in the preceding
`mixed-four-way-20261216` receipt and were not relabeled or rerun here.

Maximum sampled edge/support gap is 6.690e-10 against body tolerance 1e-8.
Maximum sampled normal-vector difference is 5.888e-7 against limit 2e-5.
These are sampled checks, not formal whole-surface certificates.

All **1075** release/all-feature workspace tests, formatting and both strict
Clippy modes pass. An unchanged 72-operation imported Boolean integration
replay retains **72/72** successes, with identical input/result fields except
timing. Both plans are byte-identical to the preceding published receipt.
Deadlines remain 20 seconds per mixed-network case and 15 seconds per imported
Boolean operation. No Onshape calls were made.

`validation.json` records source and executable hashes, status changes,
counts and comparison results. `source.patch` includes the focused regression.
Generated exchanges and frozen executables remain in the ignored referee
cache. Probe manifests and scripts retain this Mac's paths; adjust paths
for another checkout. Timings are diagnostic, not a performance study.
