# Fresh compatibility trials

The [calibration](NOISE.md) stays fixed. Each trial uses complete
synthetic sweeps on new seeds. We register the predictions before
requesting native measurements. A lost or incomplete batch leaves
the trial incomplete. No partial trial can establish the target.

Report strict and calibrated results for each of the following.

* Exact Boolean mode with analytic mass properties.
* Compatibility mode with analytic mass properties.
* Compatibility mode with its optional measurement estimate. Only
  this last reading includes estimates for complete cylindrical spans.
* The native body measured again after a rotation and tenfold scaling,
  then converted to its original units and pose.

A pass requires matching solid count, face count, volume, area and
centroid. The [rules](onshape-referee/noise.py) are identical for all
four comparisons. Report the 10 nm two-way boundary check separately
and identify any passing readings with a boundary miss. Sampled distances
cannot certify the whole shape. In particular a measurement estimate
never establishes geometric agreement.

Report the first complete trial reaching about 97% calibrated agreement
for compatibility readings along with its analytic result and the native
self-comparison. Keep the earlier trials in view. A single trial is
evidence on that sample and gives no guarantee on a new population.

## Trial 01

[Registration](onshape-referee/trial-01.plan.json) · December 15, 2026.
The two seeds 67867967 and 86028121 yield 262 distinct inputs covering
all nine suites and 63 generators, including ordinary and stress runs.
Identical operations with the same arguments occur only once. No input
appears in the previous two archives. The plan contains four synthetic
scripts identified by SHA-256, with 66, 65, 66 and 65 inputs. There are
4,168 local point samples and 14 readings that use the estimator.
Awaiting the end of the rate hold. No new calls at registration.

Mac handoff, December 15: the original executable is on the offline
Vizcom work Mac (MacBook Pro (8)), at
`~/Code/openkernel-ref/.referee/noise/frozen-01`. This Mac rebuilt
`e66d332` and reproduced all four registered script hashes, but its
executable hash differs. Reconstructed scripts are staged locally in
`.referee/trial-01-mac`. Trial 01 remains frozen and unevaluated.

Do not evaluate before December 16, 2026, 12:57pm America/Los_Angeles
(20:57 UTC). Amy authorized this fallback: if the original executable
is still unavailable when the hold lifts, register a new trial from
this Mac's build and use it instead. Use a new trial number and unused
seeds, preserve trial 01, freeze the executable and all scripts, and
run the offline asset verification before any request. The remaining
83-attempt ceiling, one-account restriction, caching and stop-on-429
rules still apply. This fallback has not yet been registered.

## Reproduction

The [trial utility](onshape-referee/trial.py) only works offline.
Registration uses the same generator environment as noise_batch.py.
For a new trial, choose a new number and two unused seeds before
generation. Keep the matching binary and FeatureScript files locally.

```sh
python3 -B onshape-referee/trial.py onshape-referee/trial-NN.plan.json \
  --register SEED1 SEED2 --cache .referee/noise --exe "$exe"
```

Once all registered scripts have cached replies, capture the measurements
using the pinned executable for reverse distances. Subsequent scoring
reads only the numerical records and needs no CAD binaries.

Before any evaluation, verify all frozen assets offline. Copy the original
registered executable and scripts when moving machines. A rebuild of the
same source is not the registered executable; do not replace its hash in
the plan. Verification needs no replies, credentials or network access.

```sh
python3 -B onshape-referee/trial.py onshape-referee/trial-01.plan.json \
  --verify --cache .referee/noise --exe .referee/noise/frozen-01
```

```sh
base=onshape-referee/trial-01
python3 -B onshape-referee/trial.py "$base.plan.json" --capture "$base.jsonl" \
  --cache .referee/noise --exe .referee/noise/frozen-01
python3 -B onshape-referee/trial.py "$base.plan.json" --score "$base.jsonl" \
  --csv "$base.csv"
```

Rows in the plan and observation file begin with suite, seed, stress,
index, generator and arguments. The plan adds exact and compatibility
analytic values, the estimate, adjusted span count and local point count.
Observations add native values, forward and reverse maxima, alternate
centroid, transformed readings and the full native sample list. A reading
contains solid and face counts, volume, area and three centroid coordinates
in SI units.
