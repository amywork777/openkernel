# Flared rational guide prerequisite
The original proposed multi-guide baseline is INCOMPLETE and is not acceptance.
It stops at its first one-guide control, before original OCCT checks or exports.
No successful geometry validation is claimed for the diagnostic.
The failed original fixture, logs, scripts and hashes are retained byte for byte.
The diagnostic copies original construction code and bypasses only local rejection
to inspect it. It is never used for acceptance. The analytic grid is diagnostic.
The first case has aligned guide weights differing by 2.2648549702353193e-14
after degree elevation, with control position disagreement 9.062963147308383e-16.
The relative-weight gate refuses this despite geometric agreement.
This prerequisite will use the existing exact polynomial cross-product boundary
certificate, not a larger tolerance. Its geometric residual budget remains 1e-8.
Original OCCT remains the independent acceptance referee, with unchanged budgets.
The new regression must fail against the frozen source before any behavior fix.
