# Oriented imported sheet layers

Validated source `0d5669d3b989bb40de3a6a41096989184b7a6bd9`. Positive offsets and thickness now follow the oriented face normal, including independently negative face and support entity senses. A private canonical copy preserves UV trims; inputs are untouched. Curved constant/variable offsets retain face/body notes and resolution. No new global intersection guarantee is claimed.

Fmt, strict default/all-feature workspace Clippy, Python Clippy and 1106 full workspace release/all-feature tests including doctests pass. The rebuilt Python3.12 release wheel passes65 tests (2 skips).

Original plane, cylinder and NURBS controls cover both normal directions and distance signs. Rust also covers negative support entities and metadata. Twelve imported STEP offset/layer pairs independently pass OCCT validity, orientation preservation, 169 normal-displacement samples each (<1e-6 model units), single-solid topology and mass agreement (<1e-7 relative). These are sampled support checks, not global injectivity certificates.

Reproduce with the rebuilt wheel using `generate.py`, then system Python with local OCCT using `referee.py`. Generated STEP geometry stays in ignored `.referee/oriented-layers`. Raw data and the combined gate log accompany this receipt. OCCT is a referee only; no Onshape or Parasolid use. Cone support is a subsequent milestone.
