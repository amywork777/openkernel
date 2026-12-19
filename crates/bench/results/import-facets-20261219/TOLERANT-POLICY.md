# Explicit tolerant import investigation, not implemented

Public specification consulted: https://occt3d.com/dev/doc/overview/html/specification__brep_format.html
It defines edge tolerance as maximum distance from the edge to its representations. A finite projection sample is not that maximum. No OCCT implementation code was consulted.

Keep STRICT, TOLERANT and FACETED separate in APIs, receipts and scoring. Preserve original supports, source curves and placements. The repair displacement budget stays 1e-7 m. A larger declared uncertainty is not permission to move geometry or claim a strict import. Never silently promote a sampled residual to a certified tolerance.

The accompanying NIST diagnostic records preserve previously measured per-edge-use gaps and OCCT-reported edge tolerances as distinct fields. They cover only reported edge uses, not every source edge, and do not establish accepted tolerant solids. Existing independent lower-bound witnesses demonstrate why strict fixed-budget reconstruction failed, not sufficient uncertainty for tolerant acceptance.

Next implementation gate: identify stable native source edge identities and every incident representation. Measure every edge use, preserve native source geometry hashes, and distinguish measured sample maxima from certified upper bounds. Require conservative bounds over the entire relevant parameter intervals before using a residual as an acceptance tolerance. Aggregate incident uses to an edge tolerance and check endpoint/face uncertainty compatibility. If a supported bound cannot be established, return an explicit unresolved result rather than accepting on samples. Add independent validity and mass checks, rejected inconsistent cases, and fresh frozen controls before any tolerant score is published.

No new tolerant acceptance policy, geometry change or score is claimed by this note. Publication of completed faceted work remains under the existing coordination owner's turn.
