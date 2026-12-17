G1 seam continuation and acute connector validation

A smooth support seam has dependent three-surface normals. Distant G1 corners now follow the existing scalar seam root through increasing radii, retaining bounded displacement, monotone seam progress, contact equations and final endpoint agreement. New connector extents exceed the prior four-radius bound only when both endpoints independently follow the same signed roots from radius zero. Their extent is bounded by those verified endpoint displacements, not an increased radius multiplier. Consumed/reversed source branches still reject.

A regression exercises distant G1 corners at three scales and rejects a deliberately incorrect endpoint.

discovery: baseline 15/24 (24 valid sources), candidate 16/24 (24 valid sources). Gains ['discovery-20']. No previously passing case lost.
confirmation: baseline 11/12 (11 valid sources), candidate 11/12 (11 valid sources). Gains []. No previously passing case lost.
prior-scoped: baseline 11/12 (11 valid sources), candidate 11/12 (11 valid sources). Gains []. No previously passing case lost.
prior-earlier: baseline 12/12 (12 valid sources), candidate 12/12 (12 valid sources). Gains []. No previously passing case lost.
round2: baseline 13/24 (21 valid sources), candidate 14/24 (21 valid sources). Gains ['round2-confirmation-08']. No previously passing case lost.
fresh-mixed: baseline 9/24 (22 valid sources), candidate 10/24 (22 valid sources). Gains ['mixed-confirmation-08']. No previously passing case lost.
fresh-convex: baseline 12/12 (12 valid sources), candidate 12/12 (12 valid sources). Gains []. No previously passing case lost.

All old randomized cases are regression evidence. The new mixed and convex sets were frozen before investigation and remained unopened until the candidate was frozen and all prior controls passed. Every source failure and blend/mesh/exchange rejection is retained. No resampling, tolerance relaxation or post-opening tuning. Randomized baseline is the preregistered 99283cc; geometry and imported Boolean controls use the fresh integration base a00b76da7a979c8a9c5fbba09fec5d3952d22229.

1143 Rust tests, formatting, both strict Clippy modes and release build passed. Sixty native/XT/STEP/OCCT controls passed. All 72 imported Boolean result fields exactly match a fresh integration baseline. Frozen binary and exchange hashes are preserved in raw reports. These finite sampled checks do not establish arbitrary-support solving or independent reference-fillet parity.
