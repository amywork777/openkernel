Closed constant-field offsets

Exactly constant scalar spline control nets on complete analytic sphere and ring-torus sheets now reuse the exact normal-offset path. The finite field window must cover the full support, including both sphere poles. This avoids fitted singular sphere derivatives and empty-wire reconstruction for closed faces. Nonconstant fields and partial faces retain their existing fit path; incomplete fields on closed supports still reject. No tolerances change.

Frozen baseline 7ad7d93 rejects all 24 cases. All 24 now pass native validation, STEP/XT imported-source and offset readbacks, analytic areas, and independent OCCT orientation, normal displacement and area checks. Cases cover both analytic supports, two scales, both orientations and positive, zero and negative fields with shifted periodic charts. Rust adds a third scale, translated oblique pose, rational field weights, metadata, source immutability, incomplete-window and singular/self-intersecting offset guards. Sixteen rebuilt-wheel Python parameter combinations cover both supports/scales/orientations/formats. All prior independent exchange controls pass.

OCCT is an independent referee only. This does not add general nonconstant closed-support deformation. Rebased onto fillet milestone 517b11e and all gates rerun on the combined source before publication.
