Exact torus patch layer rims

Torus constant-U meridians and constant-V latitude rims now use exact rational circular curves. Thickening connects matching exact rims with the existing ruled-wall construction instead of fitted spatial curves. Only straight axis-aligned UV isoparameters use this path. Arbitrary trim curves retain the prior implementation. No tolerances or budgets change.

Frozen baseline on 293263c accepts all 24 cases, but only 20 native volumes and 8 independent OCCT STEP volumes meet the fixed relative 1e-7 budget. All 24 now pass both native and independent exchange checks. Fixtures include partial patches, full-U bands and full-V bands, two scales, both orientations and trim/extend with signed thickness. Source STEP/XT readbacks, offset normals/areas, valid positive single-solid layer volumes are checked. Rust tests add a translated oblique frame and a third scale. Rebuilt-wheel Python tests cover both STEP and XT imports, operations and signed thicknesses. All prior sphere, torus, cone, oriented-sheet and variable-window controls remain mandatory.

OCCT is an independent exchange referee only. This is not general arbitrary trimmed-torus support or a performance claim. Baseline inputs, hashes, results, full gates and tested wheel hash are preserved.
