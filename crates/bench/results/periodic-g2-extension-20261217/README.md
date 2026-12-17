# G2 continuation of periodic sheet supports

Baseline 721c5b2 rejects all 24 cases because the G2 extender rejects a periodic direction even when that direction is unchanged. These examples grow only the other, open direction. The fix retains the periodic columns/rows and periodic flags while applying the existing quadratic homogeneous end-jet continuation to open directions. Growing the periodic support itself still rejects.

Two scales, both face orientations, low/high/both extensions and both periodic axes are frozen in generate.py. Cylinder-like and torus-band fitted splines are exported before extension; source STEP is independently reimported. Native STEP and XT result readbacks must retain topology and area.

Validation also exposed an existing mass integration failure on singly v-periodic bands, before extension. Their paired v-winding rims already enclose the Green integral because its u primitive is periodic in v. The narrow mass fix returns that integral for paired simple v-winders and still rejects unmatched winders. A separate Rust regression compares unextended fitted torus bands to exact torus area in both orientations at three scales.

Independent OCCT checks include STEP validity and orientation, 899 point checks against the original patch or its quadratic end continuation, all six boundary two-jet vectors and area quadrature. These polynomial fixtures use nonrational source supports, checked by the referee. Position budget remains 1e-6, normalized two-jet budget 1e-7, native/OCCT relative area budget 1e-7 and independent quadrature convergence 1e-9. These are regular examples, not a global fold or self-intersection certificate.
