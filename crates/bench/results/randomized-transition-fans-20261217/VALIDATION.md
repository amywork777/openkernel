Checked isolated centre topology transitions

A reversed projection is not accepted as a reversed guide. A single isolated edge collision is bracketed in radius, both incoming signed roots must reach the same four-support event, and new endpoint roots are followed out of that event under the four local support inequalities. Only then is old adjacency AB replaced by CD. Both original endpoints must be isolated trivalent cells; coupled collisions, G1 endpoint events, unresolved roots, invalid incidence and ambiguous oriented cycles still reject. A different existing edge between the same two supports is permitted only as a separate graph component, not as a duplicate local edge.

The collision connector extent is the sum of its endpoint distances from the independently checked common event. Other existing continuation checks and fitting budgets are unchanged. The consumed original edge is recorded as deleted, not made an ancestor of the new opposite-support edge. Regression tests cover the already opened conical discovery case and signed continuation with a fourth-wall rejection.

discovery: baseline 16/24 (24 valid sources), candidate 17/24 (24 valid sources). Gains ['discovery-22']. No previously passing case lost.
confirmation: baseline 11/12 (11 valid sources), candidate 11/12 (11 valid sources). Gains []. No previously passing case lost.
prior-scoped: baseline 11/12 (11 valid sources), candidate 11/12 (11 valid sources). Gains []. No previously passing case lost.
prior-earlier: baseline 12/12 (12 valid sources), candidate 12/12 (12 valid sources). Gains []. No previously passing case lost.
round2: baseline 14/24 (21 valid sources), candidate 15/24 (21 valid sources). Gains ['round2-confirmation-19']. No previously passing case lost.
previous-mixed: baseline 10/24 (22 valid sources), candidate 11/24 (22 valid sources). Gains ['mixed-confirmation-19']. No previously passing case lost.
previous-convex: baseline 12/12 (12 valid sources), candidate 12/12 (12 valid sources). Gains []. No previously passing case lost.
fresh-mixed: baseline 8/24 (23 valid sources), candidate 9/24 (23 valid sources). Gains ['transition-confirmation-16']. No previously passing case lost.
fresh-convex: baseline 11/12 (12 valid sources), candidate 11/12 (12 valid sources). Gains []. No previously passing case lost.

The first untouched confirmation ran on 27dfd4b before main advanced. It improved mixed cases from 8/24 to 9/24 (23 valid sources, one source failure retained), with convex controls unchanged at 11/12 (one timeout retained on both sides). Main then advanced to a827715. The three candidate commits were rebased without solver edits; byte-identical model-file hashes are preserved. Full gates, controls and all paired randomized cases were rerun on that integration, and the first confirmation results are archived separately rather than replaced.

All old randomized cases are regression evidence. The new mixed and convex sets were frozen before investigation and remained unopened until the candidate was frozen and all prior controls passed. Every source failure and blend/mesh/exchange rejection is retained. No resampling, tolerance relaxation or post-opening tuning. The preserved first-run randomized baseline is a22c2a1. All post-rebase randomized, geometry and imported Boolean controls use the fresh integration base a827715a44a260ce3ce141aebda4c1e52b1424eb.

1148 Rust tests, formatting, both strict Clippy modes and release build passed. Sixty native/XT/STEP/OCCT controls passed. All 72 imported Boolean result fields exactly match a fresh integration baseline. Frozen binary and exchange hashes are preserved in raw reports. These finite sampled checks do not establish arbitrary-support solving or independent reference-fillet parity.
