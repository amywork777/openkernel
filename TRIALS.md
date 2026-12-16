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


## Trial 02 · December 16 hold-lift checkpoint

[Registration](onshape-referee/trial-02.plan.json) uses unused seeds 104729
and 130363: 262 distinct inputs, all nine suites and 63 generators, ordinary
and stress cases. The four frozen scripts contain 66, 65, 66 and 65 cases,
with 4,168 local samples and 14 estimator readings. Trial 01 is unchanged;
its original executable remains unavailable on this Mac. This is Amy's
authorized fallback, using the validated Mac build (kernel 19ee832, main
6074575), frozen at `.referee/trial-02/frozen-02`. Script/binary hashes and
calibration verified offline; all 51 referee unit tests pass. No Rust source
changed since gate-17's 934 tests and strict clippy checks.

At 13:06 Pacific the timed hold had expired, but the locked quota preflight
still rejected evaluation: `Onshape endpoint on hold`. REFEREE.md retains
`evaluate=0` and `create=200`; the annual remaining estimate is 1,360. The
required endpoint reset reconciliation has no new verification evidence.
No ledger hold was removed, no credentials were read, and no live requests
or retries were made. All 83 authorized attempts remain. This is a local
preflight blocker, not a newly observed server quota response.

Coverage is **0/262**: the fresh calibrated numerator is unknown, and the
trial is incomplete. Exact, analytic compatibility, estimated compatibility,
native self-consistency and two-way boundary results are all unmeasured.
The denominator remains 262; no partial or cached result establishes parity.
The latest cached development replay remains 183/197 analytic calibrated
and 191/197 estimated calibrated. Its six estimated misses are two shades,
two miters, one lobed case and one race; fourteen analytic misses remain.
Those are known-input diagnostics, not Trial 02 results or fresh parity.

[Checkpoint](onshape-referee/trial-02.checkpoint.json) records the blocker.
Local evidence: `.referee/trial-02/{provenance.json,quota-preflight.json,
verify.log,tests.log}` plus the four frozen `.fs` files and executable.
Resume only after verified endpoint-reset reconciliation under the quota
lock; use these exact frozen assets and stop on any new hold/auth/quota error.


### Trial 02 · Single authorized live reconciliation probe

At 2026-12-16 13:16:27 Pacific (21:16:27 UTC), Amy's explicitly authorized
single lightweight probe to the evaluation endpoint returned **HTTP 200**
and **X-Rate-Limit-Remaining: 100**. No Retry-After or rate-reset header was
supplied. This confirms the endpoint accepts requests; it is not a 429.
The probe returned a constant and measured no trial geometry. No retries,
redirects, additional probes or trial batches were sent.

The locked quota ledger now records evaluate=100, last header 100 and an
annual remaining estimate of 1,359; the independent create=200 hold remains.
REFEREE.md's policy says "At 300 or below, hold that endpoint". Consequently
the existing guard still blocks evaluation despite the successful probe.
Amy's exception authorized one probe, not removal of that endpoint threshold.
Stopped here; 82 authorized attempts remain. No next reset time was supplied.

Trial coverage remains **0/262**, calibrated numerator unknown. The frozen
plan, scripts, executable and denominator are unchanged. Cached development
scores above remain distinct from fresh trial results. Public evidence:
[probe receipt](onshape-referee/trial-02.probe.json) and the updated
[checkpoint](onshape-referee/trial-02.checkpoint.json). Full local response
and request digest: `.referee/trial-02/reset-probe-01/`. Resume requires an
explicit resolution of the endpoint threshold, not another probe loop.

### Trial 02 random subset 01 · explicit trial-only exception

Amy authorizes overriding the <=300 evaluation-endpoint floor for this trial
only, retaining ten of the observed 100 calls. Before any subset requests,
`onshape-referee/subsets/trial-02-subset-01.registration.json` freezes a single
random seed, uniform SHA-256 ranking of the 262 global row indices, the 128
selected identities, denominator, policy, parent/scorer hashes and budget.
Selection does not inspect predictions or outcomes. The selected rows retain
original order and original batching. Only the data/probe arrays are sliced;
their decimal literals, script logic and local predictions remain unchanged.
The original 262-case Trial 02 remains unmodified and incomplete.

The subset needs four evaluation calls and no setup calls, probes, retries
or redirects. This is below both the 82 remaining authorized attempts and
90-call maximum, leaving at least 96 of the observed 100 if headers agree.
Stop on any error/429 or a header reaching the ten-call reserve. Cache each
exact request, response and quota headers, charging uncertain attempts.
Strict and calibrated scores use the original frozen rules and report exact,
compatibility analytic, compatibility estimated and native self-comparison
separately. Report the 10 nm two-way sampled boundary separately. Missing
observations remain missing against denominator 128; no resampling or cached
development results may replace them. The other 134 cases are outside this
preregistered subset, not successes or failures. No target claim from an
incomplete subset. This exception does not change the general quota policy.


### Subset 01 result · setup failure, no fresh observations

Registration was committed as 3482529 before the first request. At
2026-12-16 13:19:33 Pacific, the first 32-case batch returned HTTP 200 and
X-Rate-Limit-Remaining: 99, with no Retry-After or rate-reset header. The
response array was `[-1]`: the frozen script's precondition rejects any
context already containing a solid, before entering its case loop. The
runner incorrectly selected the existing sector Part Studio instead of an
empty Part Studio. This is a harness setup error, not a kernel parity miss,
a quota failure or a reason to alter the frozen benchmark.

Stopped after exactly one evaluation attempt, without retry or additional
requests. Of the preregistered 128 cases, 32 were submitted but returned no
measurements, and 96 were not requested: **0/128 valid observations**, all
128 missing. The 134 randomly unselected parent cases remain outside this
subset. Fresh strict and calibrated numerators are **unknown**, not zero
passes; no percentage or target achievement is established. Exact, analytic,
estimated, native-self and two-way boundary comparisons are all unavailable.
No cached development values were substituted. Full Trial 02 remains 0/262
observed. Native quota reports 99 remaining; 81 authorized attempts remain.
The trial-only floor exception did not remove general endpoint holds.

Committed evidence: `onshape-referee/subsets/trial-02-subset-01.result.json`
and `trial-02-subset-01.response-00.json`; the registration records every
selected identity and hash. Exact request/response and quota receipt are in
`.referee/trial-02/subset-01/live/batch-00/`, with the executed runner saved
alongside run.log and registration-tests.log. All 53 referee tests passed
before registration. No Rust/kernel code or frozen assets changed. A future
attempt needs a verified empty evaluation context and a separately recorded
operational budget before requests; this stopped run must remain visible.

### Authorized setup correction, same subset

Amy explicitly authorizes correcting the empty-context setup and completing
the same preregistered subset. The bb68de1 invalid attempt remains preserved.
The resume-registration JSON freezes the unchanged plan/registration hashes
and a six-call budget: create one dedicated empty Part Studio in the existing
synthetic workspace, verify its zero-solid context once, evaluate the four
identical scripts once each. No existing geometry is changed or deleted.
Budget six new calls against 99 observed, preserving >=10; no selection,
calibration, prediction, script or denominator changes. Stop immediately on
429; no blind retry loops. Raw first failure and corrected-run results are
stored separately. This operational amendment does not replace the original
preregistration or make the 128-case subset full 262-case coverage.

### Fresh subset 01 completed · December 16, 13:21:59 Pacific

The correction created a new dedicated Part Studio and independently verified
zero solids, without modifying/deleting existing geometry. Four unchanged
scripts then returned complete fresh measurements. Plan, selection/seed,
script, executable and calibration hashes are unchanged. All **128/128**
preregistered cases are observed, spanning 9 suites and 61 generators. There
are **zero missing results or outcome exclusions**. The 134 randomly unselected
cases remain outside this subset: parent coverage is **128/262**, not a full
Trial 02 score. No cached development observations enter these results.

| Frozen comparison | Fresh strict | Fresh calibrated |
|---|---:|---:|
| Exact mode, analytic mass | 86/128 (67.19%) | 109/128 (85.16%) |
| Compatibility, analytic mass | 91/128 (71.09%) | 114/128 (89.06%) |
| Compatibility, optional estimate | 94/128 (73.44%) | 121/128 (94.53%) |
| Native transformed self-comparison | 104/128 (81.25%) | 127/128 (99.22%) |

Every score requires all frozen solid/face count, volume, area and centroid
checks. The estimated result is below the ~97% target on this random subset.
The separate 10 nm two-way sampled boundary check passes **126/128**. Two
classic fuse cases pass calibrated compatibility measurements but have forward
boundary residuals 667.5 nm and 229.4 nm; reverse checks are below 10 nm.
Requiring the sampled boundary check as well leaves 112/128 analytic and
119/128 estimated calibrated passes. Finite samples do not certify the whole
boundary, and estimates do not establish geometric agreement.

Seven estimated calibrated misses remain: barrel x2, perfs x1, optic x2,
race x1, shade x1. Analytic compatibility has fourteen calibrated misses;
per-case metrics are retained in the CSV. No tuning or kernel fixes were
performed after observing this subset.

Call accounting: one preserved invalid-context evaluation plus two corrective
setup calls and four valid batch evaluations = **7 subset-related calls**.
The earlier quota-reconciliation probe is separate (8 total since hold lift).
All returned HTTP 200; no 429, retries or redirects. Evaluation remaining
headers were 98 after the empty check and 97, 96, 95, **94** after the batches;
creation returned 3000 for its separate endpoint. No reset/Retry-After headers
were supplied. 75 authorized attempts remain, and the ten-call reserve is
preserved. The general <=300 policy remains in force outside this explicit
trial-only exception.

Evidence: `onshape-referee/subsets/trial-02-subset-01-resume.{jsonl,csv,result.json}`
and `trial-02-subset-01-resume.setup.json`; original invalid evidence and
bb68de1 remain unchanged. Exact request/response payloads and header receipts:
`.referee/trial-02/subset-01/{setup-02,live-02}/`. The original offline scorer
reproduces the CSV byte-for-byte; all 53 referee/registration tests pass.
No kernel code changed. Setup used only the public Onshape Part Studio REST
API: https://onshape-public.github.io/docs/api-adv/partstudios/ .
