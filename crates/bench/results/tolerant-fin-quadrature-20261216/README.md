# Tolerant-fin boundary quadrature

Mass integration now chooses adaptive boundary quadrature from the curve
actually used for each fin, not only the canonical edge curve. An analytic
canonical line can otherwise hide a separate rational surface trace.

The regression keeps both endpoints fixed, uses positive rational weights,
and passes the strict topology checker. Exact knot insertion preserves its
geometry but changed measured area before this fix. Unposed and rotated/scaled
representations now agree within the unchanged regression limits.

Validated source `0a2024422e1d1b2f23485a057f0f94ec0fcc4cfa` includes the complete mixed-fan upstream
milestone. Formatting, strict default and all-feature Clippy, and all
1094 workspace release/all-feature tests pass.

The unchanged 256-file non-KiCad corpus still reports 250 imported models and
245 mass matches, with zero lost matches and no new matches. This is a general
correctness fix, not an improvement in those corpus totals. The fixed native
repair budget is 0.1 micrometre. No file selection, referee, comparison threshold,
or repair budget changed. No Onshape calls or Parasolid implementation material.

A separate projection-fitter experiment was reviewed and withheld because it
needs bounded local curve correspondence checks. It is not in this change.

Local detailed artifacts live in `.referee/import-corpus/phase19`; their hashes
and exact source revision are in `validation.json`.
