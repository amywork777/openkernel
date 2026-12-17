# Constant scalar fields on trimmed spherical sheets

Baseline db74df5 rejected all 24 frozen polar fields. Exactly constant scalar fields now reuse analytic sphere offsets after conservative trim control-net coverage checks. Nonconstant fields retain the existing fitting path. No fit, area, projection or topology budgets changed.

Frozen inputs cover two scales, both orientations, trim and extend, north and south polar patches, and wide pole-to-pole lunes with shifted chart origins. Source STEP/XT hashes must match the baseline exactly. Independent OCCT validates all source and offset STEP shapes, sheet orientation, analytic area (relative 1e-7), and sampled normal displacement (absolute 1e-6).

Additional Rust and Python controls cover an oblique translated frame, a larger third scale, positive/negative/zero fields, rational scalar weights, complete-longitude caps, near-pole patches, both exchange formats, unchanged topology/resolution/orientation, source immutability, rejection of undersized field windows, and inward-collapse guards. This is not support for nonconstant polar fields or arbitrary global self-intersection certification.

Full fmt, strict workspace default/all-feature and Python Clippy, Rust workspace tests, rebuilt-wheel Python tests, the 24 new OCCT cases and all prior surfacing controls pass. See summary.json and validation.log for exact counts and source.
