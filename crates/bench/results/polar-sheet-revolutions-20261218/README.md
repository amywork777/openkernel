# Pole-ending surface revolutions, local investigation

Frozen published baseline is 88a5ace. No production edits preceded baseline capture. The fixture has 24 cases: two scales, both meridian directions, sphere/spheroid/hemisphere profiles and identity/rigid poses.

All 24 baseline bodies construct, pass the current native topology checker and have valid OCCT STEP area readbacks. This is NOT an independent-invalid-STEP bug. The reproducible topology gap is that every construction includes a physical zero-length rim at each axis endpoint, even though the support already identifies that endpoint as a pole. Pole-to-pole profiles should have no boundary edges; hemispheres should have one ring. All 24 miss this topology criterion. The compiled red regression reports two edges instead of zero for a sphere.

Acceptance retains position 1e-6 and relative area 1e-7; independent quadrature convergence is 1e-9. Further work must retain ordinary open rims and near-axis noncollapsed rims, both orientations, STEP/XT native readbacks and all prior controls. No solid, offset or global regularity claim. Work remains local. Current publication permission covered the preceding refined-fill milestone only; this investigation makes no push or handoff.
