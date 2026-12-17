# Imported Boolean recovery

Offline, clean-room robustness checks. Exact remains the default. No Onshape
calls, benchmark calibration changes, per-file dispatch or new parity claims.

The unchanged frozen population is 12 randomly selected cached imports, two
bounds-relative tools and three operations: **72/72 attempted and accepted**,
up from **61/72** on the integrated baseline, with eleven gains and no losses.
The 15-second per-operation deadline, seed, input hashes, healing settings,
selection and volume-bound acceptance policy are unchanged. `plan.json` is
byte-identical to the previously published plan (SHA-256
`adb8ac28f2ac822a5e0e149abc9b03c0fa6fc31a26d6ecd8be1eb5391cbe04c2`).
This is a development robustness population, not an untouched holdout.

The general fixes are:

- Analytic trace windows clear declared rim uncertainty and include occupied
  complementary periodic bands. They do not loosen classification tolerance.
- Intact tolerant periodic seams retain their two directed parameter traces.
  Reuse still requires unchanged spans, endpoints and matching supports.
- Tolerant rims match using their declared budgets and symmetric interior
  distance checks. An unmatched segment still cuts its face even if it lies
  within a rim's uncertainty band. Seven interior checks strengthen matching;
  they are not a whole-curve Hausdorff certificate.
- Simple spherical loops containing intersection curves use geometric side
  classification, with the existing UV fallback for unsupported loops. Paired
  backtracking seam uses have no independent inside/outside region and inherit
  the region containing their midpoint.

Five new unit tests cover 66 scale/pose/shape controls: 18 analytic windows,
12 directed seams, 12 bowed-carrier matches, 12 thin spherical lenses and
12 canceling spherical seams. The seam reuse and canceling-seam before-failure
receipts are retained. The lens test is coverage, not a red/green reproduction:
it also passes on the earlier classifier. `model-controls26.log` records the
49 passing model unit tests and the subsequently corrected test-initializer
Clippy warning. `model-build26.log` records the successful strict-Clippy rerun.
The final combined gate passes **1,055 release all-feature workspace tests**,
formatting, strict default Clippy and strict all-feature Clippy (`gates.log`).

`candidate26.json` pins the executable, base commit and full source patch.
`baseline.json`, `summary.json` and `conservation.json` retain every operation;
empty intersection/difference results remain in the denominator. Diagnostic
elapsed times are not a controlled performance benchmark.

Independent local OCCT checks cover **all eleven original failures**. OCCT
returns valid results for 11/11; maximum relative volume difference is
**9.473e-6**, maximum absolute difference **1.2461e-8 cubic metres**. The exact
native tool is exported to STEP. OCCT uses the original cached import while
OpenKernel uses its registered healed input; both input volumes are recorded.
Native input/result STEP export currently rejects some tolerant-edge/vertex
representations, so this is not independent native-output readback. The eleven
checks are targeted evidence, not certification of all 72 outputs.

`run.py`, `probe.rs` and `check_occt.py` retain reproduction code. Binaries,
licensed source geometry and generated STEP files remain in the ignored cache.
No imported geometry is copied into this evidence package. Remaining frontiers
include overlap below edge uncertainty and arbitrary mixed 4+ fillet networks.

Final publication source: `c327f27` (seams/windows), `17b643f` (cuts/regions).
The final frozen27 replay after importing healing source `54b05f3` also passes
**72/72**, with every recorded input/result field unchanged from candidate26.
`results.json`, `pin.json`, `source.patch` and `validation.json` pin this combined
result. Import publication `c366119` adds metadata only.

`occt-final.json` uses the previously computed OCCT references after verifying
the hashes of all original inputs and four freshly exported exact tools. It
compares those cached independent references to fresh native27 results; it does
not claim a second fresh OCCT evaluation. All eleven comparisons are retained.
The separate mixed-corner experiment is uncommitted and excluded from these
source commits, tests and Boolean results.
