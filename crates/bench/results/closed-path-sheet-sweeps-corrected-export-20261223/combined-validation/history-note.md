# Validation history: sweeps round closed paths

Supplement to `combined-validation/`, written after collection. It is not in the archive, the
index or `validation.json`, which are exactly as the pinned collector wrote them.
All times are Pacific, December 23, 2026.

- Source: `d738f941abf0cc06ea5d5d37f9c3620250073f27`
- Base: `f31e5f772a3a56b4083ee0d8a42f191608c4e8e1`
- Manifest: `e40a412f15efb740ad5c82da805f53d6a2207eb22f984fe2529ca22a059e3253`
- Collector: `f82ca5ebb9c7012cd02fc9b28a778041401c77b1f6c37426e01a6eb8c8c4dc89`

## The run

One full run, started 20:25:55 and finished about 21:17:45. All 40 source batches and all
seven import checks passed. There was no failed or interrupted attempt. The collector ran once,
after `--check-only` passed, and exited 0.

Before the launch, the first preparation audit failed because it expected one more external
input than the previous milestone had. The check was changed to exact equality and reviewed. The
failed log and first manifest are in the archive under `harness-negative-selftests/`.

`orchestration/forge-closed-path-bands-launch.log` is a copy of the launch receipt, made at
collection. It is not the launcher's original printed output.

The logs were reviewed in model-assisted segments, followed by direct checks. The review file
says so and does not claim an unaided human reading.

## Correction: "All published outputs are byte-identical"

That sentence in the `scope` text of `validation.json` is too broad. What was checked is every
STEP, XT and SVG file in the previous published archive:

- 3,857 are byte-identical.
- 6 differ. Each is a STEP file written by OCCT, and the only difference is the time in its
  `FILE_NAME` line: `occt-adjacent-g1-fill`, `occt-g2-face-bridge`, `occt-guided-hood`,
  `occt-imported-untrim`, `occt-imported-window` and `occt-twist-scale-sweep`, all in
  `practical-surfacing/`.

JSON reports and logs are outside that count. They are covered by their own checks, such as the
512-case import comparison, which leaves out run times and folder paths.

## Failures and limits that stand

- The original frozen fixture still fails: 72/88, exit 1. It exports only bodies of one face, so
  16 STEP reads fail. The 88/88 result belongs to a separate, corrected copy of the fixture.
- OCCT pipes of the S profile: 0/8. Halves across curvature jumps: 8/16.
- Three inherited OCCT constructions miss their budgets: `occt-guided-hood`,
  `occt-adjacent-g1-fill` and `occt-g2-face-bridge`.
- A closed path that crosses itself is accepted and gives a sheet through itself. Finding that is
  the caller's job. It is neither refused nor shown to be safe.
- The 32 registered controls had been opened before. They are not fresh holdout evidence.
- OCCT reads STEP only; XT is checked by the native reader. Dense samples are not proofs.

## NumPy warnings

`logs/exchange_closed_path_sweeps.log` holds 15 NumPy warnings: divide by zero, overflow and
invalid value, five of each. All come from the matrix product on line 186 of the frozen
`referee.py`, in the check of sewn rounded rings. The same line then requires every result to be
finite, and it was.

`supplemental-verification/warnings-probe.py` gives the same three warnings on ordinary finite
points with the same Python and NumPy (2.0.2, built on Apple's Accelerate). Its products were
finite and matched plain sums to 7.2e-15. This points to false alarms from the library. The probe
uses made-up points, not the ring samples themselves. The warnings are kept, not suppressed.

## Where the archive is

The archive is 527,934,748 bytes, against 150,772,758 bytes last time. Most of it is the new batch's
geometry, including both the original and the corrected fixture's exports. For that reason it is a
GitHub release asset and not in git: [closed-path-bands-final-20261223-evidence.tar.gz](https://github.com/amywork777/openkernel/releases/download/evidence-closed-path-sweeps-20261223/closed-path-bands-final-20261223-evidence.tar.gz).

- Tag `evidence-closed-path-sweeps-20261223` points at the validated source. It was pushed before
  `main`, because GitHub does not accept a release for a commit it does not have.
- The upload is the collector's archive, unchanged. All of its bytes were downloaded again and
  gave SHA-256 `7ffa04c79d7653bb3f5b988acec36d9d8b828c5076f11e41f9b191b2f0b8b2cd`.
- When this was written the release was a draft. `release-asset.json` says how to fetch it as one.
- `archive-sha256.json` still describes 11 parts, as the collector wrote them. They are the same
  bytes, kept locally and ignored by git. The release asset is whole and needs no joining.
